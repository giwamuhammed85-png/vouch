//! Official Ootle engine tests for Vouch.
//! These exercise the compiled WASM template via tari_template_test_tooling,
//! in-process: no node, no faucet, no funds.

use tari_template_lib::prelude::RistrettoPublicKeyBytes;
use tari_template_lib::types::constants::TARI_TOKEN;
use tari_template_lib::types::{Amount, ComponentAddress, NonFungibleAddress};
use tari_template_test_tooling::byte_type::ToByteType;
use tari_template_test_tooling::crypto::RistrettoSecretKey;
use tari_template_test_tooling::engine_types::commit_result::RejectReason;
use tari_template_test_tooling::engine_types::virtual_substate::{VirtualSubstate, VirtualSubstateId};
use tari_template_test_tooling::support::assert_error::assert_reject_reason;
use tari_template_test_tooling::transaction::args;
use tari_template_test_tooling::TemplateTest;

const TEMPLATE: &str = "Vouch";

const T10: u64 = 10_000_000; // 10 TARI
const T12: u64 = 12_000_000; // 12 TARI (principal 10 + interest 2)
const T11: u64 = 11_000_000; // 11 TARI (principal 10 + interest 1)
const T5: u64 = 5_000_000; // 5 TARI collateral
const T6: u64 = 6_000_000; // 6 TARI collateral

struct Person {
    account: ComponentAddress,
    secret: RistrettoSecretKey,
    proof: NonFungibleAddress,
    pk: RistrettoPublicKeyBytes,
}

struct World {
    test: TemplateTest,
    vouch: ComponentAddress,
    offers: u64,
    loans: u64,
}

fn funded(test: &mut TemplateTest) -> Person {
    let (account, proof, secret, public_key) = test.create_funded_account_with_keypair();
    Person {
        account,
        secret,
        proof,
        pk: public_key.to_byte_type(),
    }
}

fn new_vouch() -> World {
    let mut test = TemplateTest::my_crate();
    let creator = funded(&mut test);
    let template = test.get_template_address(TEMPLATE);

    test.execute_expect_success(
        test.transaction()
            .allocate_component_address("alloc")
            .call_function(template, "new", args![Workspace("alloc")])
            .build_and_seal(&creator.secret),
        vec![creator.proof.clone()],
    );

    let (vouch, _) = test
        .read_only_state_store()
        .get_components_by_template_address(template)
        .unwrap()
        .remove(0);

    World {
        test,
        vouch,
        offers: 0,
        loans: 0,
    }
}

fn set_epoch(world: &mut World, epoch: u64) {
    world.test.set_virtual_substate(
        VirtualSubstateId::CurrentEpoch,
        VirtualSubstate::CurrentEpoch(epoch),
    );
}

/// Lender funds an offer: `principal` now, `total_repay` over `duration`
/// epochs, `collateral` required (0 = unsecured). Returns the offer id —
/// the template assigns ids deterministically starting at 1, and this
/// helper keeps its own counter in lockstep.
fn create_offer(
    world: &mut World,
    lender: &Person,
    principal: u64,
    total_repay: u64,
    duration: u64,
    collateral: u64,
) -> u64 {
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(lender.account, "withdraw", args![TARI_TOKEN, principal])
            .put_last_instruction_output_on_workspace("funds")
            .call_method(
                world.vouch,
                "create_offer",
                args![
                    Workspace("funds"),
                    total_repay,
                    duration,
                    collateral,
                    lender.account
                ],
            )
            .build_and_seal(&lender.secret),
        vec![lender.proof.clone()],
    );
    world.offers += 1;
    world.offers
}

/// Borrower accepts offer `offer_id` posting `collateral` TARI. Returns the
/// loan id (template loan ids also start at 1 and count up).
fn accept_secured(world: &mut World, borrower: &Person, offer_id: u64, collateral: u64) -> u64 {
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(borrower.account, "withdraw", args![TARI_TOKEN, collateral])
            .put_last_instruction_output_on_workspace("col")
            .call_method(
                world.vouch,
                "accept_secured",
                args![offer_id, Workspace("col"), borrower.account],
            )
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
    world.loans += 1;
    world.loans
}

fn accept_unsecured(world: &mut World, borrower: &Person, offer_id: u64) -> u64 {
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(
                world.vouch,
                "accept_unsecured",
                args![offer_id, borrower.account],
            )
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
    world.loans += 1;
    world.loans
}

fn repay(world: &mut World, borrower: &Person, loan_id: u64, amount: u64) {
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(borrower.account, "withdraw", args![TARI_TOKEN, amount])
            .put_last_instruction_output_on_workspace("payment")
            .call_method(world.vouch, "repay", args![loan_id, Workspace("payment")])
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
}

fn settle(world: &mut World, caller: &Person, loan_id: u64) {
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(world.vouch, "settle", args![loan_id])
            .build_and_seal(&caller.secret),
        vec![caller.proof.clone()],
    );
}

fn vault_balance(world: &mut World, signer: &Person) -> Amount {
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(world.vouch, "vault_balance", args![])
            .build_and_seal(&signer.secret),
        vec![signer.proof.clone()],
    );
    world.test.expect_return(0)
}

fn account_balance(world: &mut World, person: &Person) -> Amount {
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(person.account, "get_balance", args![TARI_TOKEN])
            .build_and_seal(&person.secret),
        vec![person.proof.clone()],
    );
    world.test.expect_return(0)
}

fn reject_message(reason: &RejectReason) -> String {
    match reason {
        RejectReason::ExecutionFailure { message, .. } => message.clone(),
        other => format!("{other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 1. Full secured lifecycle: offer → accept → partial repay → lender
//    collects mid-flight → repay rest → settle. Collateral returns to the
//    borrower, the lender ends with principal + interest, and the vault
//    finishes exactly empty.
#[test]
fn full_secured_lifecycle_settles_and_empties_vault() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    set_epoch(&mut world, 100);

    let offer_id = create_offer(&mut world, &lender, T10, T12, 10, T5);
    assert_eq!(offer_id, 1);
    // Offer principal sits in the vault.
    assert_eq!(vault_balance(&mut world, &lender), Amount::from(T10));

    let loan_id = accept_secured(&mut world, &borrower, offer_id, T5);
    assert_eq!(loan_id, 1);
    // Principal went to the borrower; collateral sits in the vault.
    assert_eq!(vault_balance(&mut world, &lender), Amount::from(T5));

    // Partial repayment (6 of 12), lender collects mid-flight.
    repay(&mut world, &borrower, loan_id, 6_000_000);
    assert_eq!(
        vault_balance(&mut world, &lender),
        Amount::from(T5 + 6_000_000)
    );

    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(world.vouch, "collect", args![loan_id])
            .put_last_instruction_output_on_workspace("payout")
            .call_method(lender.account, "deposit", args![Workspace("payout")])
            .build_and_seal(&lender.secret),
        vec![lender.proof.clone()],
    );
    assert_eq!(vault_balance(&mut world, &lender), Amount::from(T5));

    // Second repayment (6 remaining) zeroes the balance.
    repay(&mut world, &borrower, loan_id, 6_000_000);

    // Settle: uncollected repayment → lender, collateral → borrower,
    // CreditReceipt minted to the borrower — all in one call.
    settle(&mut world, &lender, loan_id);

    // Vault empty: every coin accounted for.
    assert_eq!(vault_balance(&mut world, &lender), Amount::zero());
}

// ---------------------------------------------------------------------------
// 2. Fresh borrowers cannot take unsecured offers.
#[test]
fn unsecured_requires_credit_tier() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let fresh = funded(&mut world.test);
    set_epoch(&mut world, 100);

    let offer_id = create_offer(&mut world, &lender, T10, T12, 10, 0);

    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(
                world.vouch,
                "accept_unsecured",
                args![offer_id, fresh.account],
            )
            .build_and_seal(&fresh.secret),
        vec![fresh.proof.clone()],
    );
    assert_reject_reason(reason, "unsecured loans require credit tier 1 or higher");
}

// ---------------------------------------------------------------------------
// 3. Unsecured limit scales with tier: tier 1 covers 10 TARI of unsecured
//    principal; after a second settlement (tier 2) a bigger one fits.
#[test]
fn unsecured_limit_scales_with_tier() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    set_epoch(&mut world, 100);

    // Loan 1 settles → tier 1.
    let offer1 = create_offer(&mut world, &lender, T10, T10, 5, T5);
    let loan1 = accept_secured(&mut world, &borrower, offer1, T5);
    repay(&mut world, &borrower, loan1, T10);
    settle(&mut world, &lender, loan1);

    // Exactly tier 1 × 10 TARI unsecured — must pass.
    let offer2 = create_offer(&mut world, &lender, T10, T11, 5, 0);
    let loan2 = accept_unsecured(&mut world, &borrower, offer2);
    repay(&mut world, &borrower, loan2, T11);
    settle(&mut world, &lender, loan2); // now tier 2 → limit 20 TARI

    // An 11 TARI unsecured offer would have failed at tier 1; at tier 2 it
    // fits comfortably.
    let offer3 = create_offer(&mut world, &lender, 11_000_000, 12_000_000, 5, 0);
    accept_unsecured(&mut world, &borrower, offer3);
}

// ---------------------------------------------------------------------------
// 4. Overpayment is rejected with a clear message.
#[test]
fn overpayment_is_rejected() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    set_epoch(&mut world, 100);

    let offer_id = create_offer(&mut world, &lender, T10, T12, 10, T5);
    accept_secured(&mut world, &borrower, offer_id, T5);

    // One microTARI more than the remaining balance — overpayment must bounce.
    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(borrower.account, "withdraw", args![TARI_TOKEN, T12 + 1])
            .put_last_instruction_output_on_workspace("payment")
            .call_method(world.vouch, "repay", args![1u64, Workspace("payment")])
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
    assert_reject_reason(
        reason,
        "overpayment rejected: pay at most the remaining amount",
    );
}

// ---------------------------------------------------------------------------
// 5. After the deadline repayment is off the table; default hands the
//    lender collateral + everything repaid so far, and the vault zeroes out.
#[test]
fn late_repay_rejected_then_default_pays_lender() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    set_epoch(&mut world, 100);

    let offer_id = create_offer(&mut world, &lender, T10, T12, 10, T6);
    let loan_id = accept_secured(&mut world, &borrower, offer_id, T6);

    // Borrower pays 2 of 12, then goes quiet.
    repay(&mut world, &borrower, loan_id, 2_000_000);

    // Deadline is epoch 110; at 111 repayment is refused.
    set_epoch(&mut world, 111);

    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(borrower.account, "withdraw", args![TARI_TOKEN, 10_000_000])
            .put_last_instruction_output_on_workspace("payment")
            .call_method(world.vouch, "repay", args![loan_id, Workspace("payment")])
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
    assert_reject_reason(
        reason,
        "repayment window has passed; loan is in default",
    );

    // Snapshot the lender's balance (both queries charge the lender the same
    // fee, so the delta isolates the default payout), then default.
    let before = account_balance(&mut world, &lender);
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(world.vouch, "default_loan", args![loan_id])
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
    let after = account_balance(&mut world, &lender);

    // Lender recovered collateral (6) + repayments (2) = 8 TARI.
    assert_eq!(after - before, Amount::from(T6 + 2_000_000));
    // Vault empty again — nothing stranded.
    assert_eq!(vault_balance(&mut world, &lender), Amount::zero());
}

// ---------------------------------------------------------------------------
// 6. default_loan before the deadline is rejected.
#[test]
fn default_before_deadline_rejected() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    set_epoch(&mut world, 100);

    let offer_id = create_offer(&mut world, &lender, T10, T12, 10, T5);
    accept_secured(&mut world, &borrower, offer_id, T5);

    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(world.vouch, "default_loan", args![1u64])
            .build_and_seal(&lender.secret),
        vec![lender.proof.clone()],
    );
    assert_reject_reason(reason, "loan has not reached its deadline");
}

// ---------------------------------------------------------------------------
// 7. A default costs a tier: settle once (tier 1), default once → tier 0,
//    and the unsecured door slams shut again.
#[test]
fn default_costs_a_tier_and_closes_unsecured_door() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    set_epoch(&mut world, 100);

    // Loan 1: settles → tier 1.
    let offer1 = create_offer(&mut world, &lender, T10, T10, 5, T5);
    let loan1 = accept_secured(&mut world, &borrower, offer1, T5);
    repay(&mut world, &borrower, loan1, T10);
    settle(&mut world, &lender, loan1);

    // Loan 2: goes bad. Note this offer requires collateral, so a default
    // is not the borrower's plan — they simply never repay.
    let offer2 = create_offer(&mut world, &lender, T10, T12, 5, T5);
    let loan2 = accept_secured(&mut world, &borrower, offer2, T5);
    set_epoch(&mut world, 200); // deadline was 105
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(world.vouch, "default_loan", args![loan2])
            .build_and_seal(&lender.secret),
        vec![lender.proof.clone()],
    );

    // Tier is 1 − 1 = 0: an unsecured offer must now be refused.
    let offer3 = create_offer(&mut world, &lender, T10, T10, 5, 0);
    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(
                world.vouch,
                "accept_unsecured",
                args![offer3, borrower.account],
            )
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
    assert_reject_reason(reason, "unsecured loans require credit tier 1 or higher");
}

// ---------------------------------------------------------------------------
// 8. Offer rules: only the lender cancels; cancel returns the principal;
//    cancelled/taken offers are closed for good.
#[test]
fn offer_cancel_and_take_rules() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    let mallory = funded(&mut world.test);
    set_epoch(&mut world, 100);

    // Mallory cannot cancel the lender's open offer.
    let offer1 = create_offer(&mut world, &lender, T10, T12, 10, T5);
    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(world.vouch, "cancel_offer", args![offer1])
            .build_and_seal(&mallory.secret),
        vec![mallory.proof.clone()],
    );
    assert_reject_reason(reason, "only the lender can cancel this offer");

    // Lender cancels: the principal comes back as a bucket they deposit.
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(world.vouch, "cancel_offer", args![offer1])
            .put_last_instruction_output_on_workspace("refund")
            .call_method(lender.account, "deposit", args![Workspace("refund")])
            .build_and_seal(&lender.secret),
        vec![lender.proof.clone()],
    );
    assert_eq!(vault_balance(&mut world, &lender), Amount::zero());

    // Double-cancel fails.
    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(world.vouch, "cancel_offer", args![offer1])
            .build_and_seal(&lender.secret),
        vec![lender.proof.clone()],
    );
    assert_reject_reason(reason, "offer is not open");

    // A fresh offer is taken; taking it twice must fail.
    let offer2 = create_offer(&mut world, &lender, T10, T12, 10, T5);
    accept_secured(&mut world, &borrower, offer2, T5);
    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(borrower.account, "withdraw", args![TARI_TOKEN, T5])
            .put_last_instruction_output_on_workspace("col")
            .call_method(
                world.vouch,
                "accept_secured",
                args![offer2, Workspace("col"), borrower.account],
            )
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
    assert_reject_reason(reason, "offer is not open");

    // And the taken offer cannot be cancelled either.
    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(world.vouch, "cancel_offer", args![offer2])
            .build_and_seal(&lender.secret),
        vec![lender.proof.clone()],
    );
    assert_reject_reason(reason, "offer is not open");
}

// ---------------------------------------------------------------------------
// 9. Only the lender can collect repayments.
#[test]
fn only_lender_can_collect() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    let mallory = funded(&mut world.test);
    set_epoch(&mut world, 100);

    let offer_id = create_offer(&mut world, &lender, T10, T12, 10, T5);
    let loan_id = accept_secured(&mut world, &borrower, offer_id, T5);
    repay(&mut world, &borrower, loan_id, 4_000_000);

    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(world.vouch, "collect", args![loan_id])
            .build_and_seal(&mallory.secret),
        vec![mallory.proof.clone()],
    );
    assert_reject_reason(reason, "only the lender can collect");
}

// ---------------------------------------------------------------------------
// 10. settle with a remaining balance is refused; once paid off, anyone
//     (even a stranger) may call settle — it only moves money to where the
//     rules say it goes.
#[test]
fn settle_requires_zero_balance() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    let stranger = funded(&mut world.test);
    set_epoch(&mut world, 100);

    let offer_id = create_offer(&mut world, &lender, T10, T12, 10, T5);
    let loan_id = accept_secured(&mut world, &borrower, offer_id, T5);
    repay(&mut world, &borrower, loan_id, T10); // 2 TARI still owed

    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(world.vouch, "settle", args![loan_id])
            .build_and_seal(&stranger.secret),
        vec![stranger.proof.clone()],
    );
    assert_reject_reason(reason, "loan still has a balance to repay");

    repay(&mut world, &borrower, loan_id, 2_000_000);

    settle(&mut world, &stranger, loan_id);
    assert_eq!(vault_balance(&mut world, &lender), Amount::zero());
}

// ---------------------------------------------------------------------------
// 11. Invariant: after a mix of settled, defaulted and cancelled lifecycles
//     the vault is exactly empty — every coin went where the rules said.
#[test]
fn vault_invariant_zero_after_mixed_lifecycle() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let alice = funded(&mut world.test);
    let bob = funded(&mut world.test);
    set_epoch(&mut world, 500);

    // Alice settles.
    let o1 = create_offer(&mut world, &lender, T10, T12, 10, T5);
    let l1 = accept_secured(&mut world, &alice, o1, T5);
    repay(&mut world, &alice, l1, T12);
    settle(&mut world, &lender, l1);

    // Bob defaults with zero repayments.
    let o2 = create_offer(&mut world, &lender, T10, T12, 10, T5);
    let l2 = accept_secured(&mut world, &bob, o2, T5);
    set_epoch(&mut world, 511); // past Bob's deadline (510)
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(world.vouch, "default_loan", args![l2])
            .build_and_seal(&lender.secret),
        vec![lender.proof.clone()],
    );

    // One open offer parked in the vault, then cancelled.
    let o3 = create_offer(&mut world, &lender, T10, T12, 10, T5);
    assert_eq!(vault_balance(&mut world, &lender), Amount::from(T10));
    world.test.execute_expect_success(
        world
            .test
            .transaction()
            .call_method(world.vouch, "cancel_offer", args![o3])
            .put_last_instruction_output_on_workspace("refund")
            .call_method(lender.account, "deposit", args![Workspace("refund")])
            .build_and_seal(&lender.secret),
        vec![lender.proof.clone()],
    );

    assert_eq!(vault_balance(&mut world, &lender), Amount::zero());
}

// ---------------------------------------------------------------------------
// 12. A zero principal offer is refused outright.
#[test]
fn zero_principal_offer_rejected() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    set_epoch(&mut world, 100);

    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(lender.account, "withdraw", args![TARI_TOKEN, 0u64])
            .put_last_instruction_output_on_workspace("funds")
            .call_method(
                world.vouch,
                "create_offer",
                args![Workspace("funds"), T12, 10u64, T5, lender.account],
            )
            .build_and_seal(&lender.secret),
        vec![lender.proof.clone()],
    );
    let msg = reject_message(&reason);
    assert!(
        msg.contains("principal must be greater than zero") || msg.contains("amount"),
        "unexpected reject: {msg}"
    );
}

// ---------------------------------------------------------------------------
// 13. The secured and unsecured gates cannot be crossed from either side:
//     an unsecured offer rejects collateral-path accepts and vice versa.
#[test]
fn accept_gates_are_enforced() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    set_epoch(&mut world, 100);

    // Secured offer rejects the unsecured entry point.
    let secured = create_offer(&mut world, &lender, T10, T12, 10, T5);
    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(
                world.vouch,
                "accept_unsecured",
                args![secured, borrower.account],
            )
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
    assert_reject_reason(reason, "this offer requires collateral; use accept_secured");

    // Unsecured offer rejects the collateral entry point.
    let unsecured = create_offer(&mut world, &lender, T10, T12, 10, 0);
    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(borrower.account, "withdraw", args![TARI_TOKEN, T5])
            .put_last_instruction_output_on_workspace("col")
            .call_method(
                world.vouch,
                "accept_secured",
                args![unsecured, Workspace("col"), borrower.account],
            )
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
    assert_reject_reason(reason, "this offer is unsecured; use accept_unsecured");
}

// ---------------------------------------------------------------------------
// 14. Insufficient collateral is rejected without moving a coin.
#[test]
fn insufficient_collateral_rejected() {
    let mut world = new_vouch();
    let lender = funded(&mut world.test);
    let borrower = funded(&mut world.test);
    set_epoch(&mut world, 100);

    let offer_id = create_offer(&mut world, &lender, T10, T12, 10, T6);
    let reason = world.test.execute_expect_failure(
        world
            .test
            .transaction()
            .call_method(borrower.account, "withdraw", args![TARI_TOKEN, T5])
            .put_last_instruction_output_on_workspace("col")
            .call_method(
                world.vouch,
                "accept_secured",
                args![offer_id, Workspace("col"), borrower.account],
            )
            .build_and_seal(&borrower.secret),
        vec![borrower.proof.clone()],
    );
    assert_reject_reason(reason, "collateral does not cover the required amount");
    // Offer still open, vault untouched by the failed attempt.
    assert_eq!(vault_balance(&mut world, &lender), Amount::from(T10));
}
