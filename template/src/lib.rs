// Copyright (c) 2026 Vouch contributors
// SPDX-License-Identifier: MIT
//
// Vouch — P2P lending with a portable on-chain credit history for Tari Ootle.
//
// A lender opens an offer and funds it. A borrower accepts with collateral
// (or, once their credit tier allows, with none). Repayments flow back to the
// lender; on-time settlement mints a CreditReceipt NFT and raises the
// borrower's tier; a missed deadline hands the collateral to the lender and
// costs the borrower a tier. Their repayment history IS the collateral.

use tari_template_lib::prelude::*;

#[template]
mod vouch {
    use std::collections::HashMap;

    use super::*;

    const STATE_ACTIVE: &str = "Active";
    const STATE_SETTLED: &str = "Settled";
    const STATE_DEFAULTED: &str = "Defaulted";

    const OFFER_OPEN: &str = "Open";
    const OFFER_TAKEN: &str = "Taken";
    const OFFER_CANCELLED: &str = "Cancelled";

    /// One credit tier unlocks this much unsecured borrowing power,
    /// in microTARI. 10_000_000 µT = 10 TARI per tier.
    const UNSECURED_UNIT: u64 = 10_000_000;

    pub struct Vouch {
        /// Holds open offer principals, active loan collateral and pending
        /// repayments. At every moment:
        ///   balance = Σ(open offers' principal)
        ///           + Σ(active loans' collateral + uncollected repayments)
        vault: Vault,
        credit_resource: ResourceAddress,
        next_offer: u64,
        next_loan: u64,
        next_receipt: u64,
        offers: HashMap<u64, Offer>,
        loans: HashMap<u64, Loan>,
        credit: HashMap<RistrettoPublicKeyBytes, CreditRecord>,
    }

    pub struct Offer {
        id: u64,
        lender: RistrettoPublicKeyBytes,
        lender_account: ComponentAddress,
        principal: Amount,
        total_repay: Amount,
        duration_epochs: u64,
        collateral_required: Amount,
        state: String,
    }

    pub struct Loan {
        id: u64,
        offer_id: u64,
        lender: RistrettoPublicKeyBytes,
        lender_account: ComponentAddress,
        borrower: RistrettoPublicKeyBytes,
        borrower_account: ComponentAddress,
        principal: Amount,
        total_repay: Amount,
        remaining: Amount,
        collateral: Amount,
        uncollected: Amount,
        deadline_epoch: u64,
        state: String,
    }

    pub struct CreditRecord {
        settled: u64,
        defaults: u64,
    }

    pub struct OfferView {
        pub id: u64,
        pub lender: RistrettoPublicKeyBytes,
        pub principal: Amount,
        pub total_repay: Amount,
        pub interest: Amount,
        pub duration_epochs: u64,
        pub collateral_required: Amount,
        pub unsecured: bool,
        pub state: String,
    }

    pub struct LoanView {
        pub id: u64,
        pub offer_id: u64,
        pub borrower: RistrettoPublicKeyBytes,
        pub lender: RistrettoPublicKeyBytes,
        pub principal: Amount,
        pub total_repay: Amount,
        pub remaining: Amount,
        pub collateral: Amount,
        pub uncollected: Amount,
        pub deadline_epoch: u64,
        pub state: String,
    }

    pub struct CreditView {
        pub settled: u64,
        pub defaults: u64,
        pub tier: u64,
        pub max_unsecured: Amount,
    }

    impl Vouch {
        /// Creates the ownerless Vouch component. Every method checks the
        /// transaction signer itself; there is no admin, no owner and no
        /// upgrade path.
        pub fn new(alloc: ComponentAddressAllocation) -> Component<Self> {
            let component_addr = alloc.get_address();
            // Credit receipts can only ever be minted by this component, and
            // the rule is locked at creation.
            let credit_resource = ResourceBuilder::non_fungible()
                .metadata("name", "Vouch Credit Receipt")
                .with_token_symbol("VCR")
                .mintable(rule!(component(component_addr)), UpdateRule::Locked)
                .build();

            let access = ComponentAccessRules::new()
                .method("create_offer", rule![allow_all])
                .method("cancel_offer", rule![allow_all])
                .method("accept_secured", rule![allow_all])
                .method("accept_unsecured", rule![allow_all])
                .method("repay", rule![allow_all])
                .method("collect", rule![allow_all])
                .method("settle", rule![allow_all])
                .method("default_loan", rule![allow_all])
                .method("offer_view", rule![allow_all])
                .method("loan_view", rule![allow_all])
                .method("credit_view", rule![allow_all])
                .method("list_offers", rule![allow_all])
                .method("list_loans", rule![allow_all])
                .method("vault_balance", rule![allow_all]);

            Component::new(Self {
                vault: Vault::new_empty(TARI_TOKEN),
                credit_resource,
                next_offer: 1,
                next_loan: 1,
                next_receipt: 1,
                offers: HashMap::new(),
                loans: HashMap::new(),
                credit: HashMap::new(),
            })
            .with_address_allocation(alloc)
            .with_owner_rule(OwnerRule::None)
            .with_access_rules(access)
            .create()
        }

        /// A lender funds an offer. `principal` sits in the component vault
        /// until the offer is taken or cancelled. `total_repay` is what the
        /// borrower must pay back in total (principal + interest); it must be
        /// at least the principal. `collateral_required == 0` makes this an
        /// unsecured offer, which only borrowers with credit tier >= 1 whose
        /// principal fits their tier limit can accept.
        pub fn create_offer(
            &mut self,
            principal: Bucket,
            total_repay: Amount,
            duration_epochs: u64,
            collateral_required: Amount,
            lender_account: ComponentAddress,
        ) -> u64 {
            assert_eq!(
                principal.resource_address(),
                TARI_TOKEN,
                "offers must be funded with TARI"
            );
            let amount = principal.amount();
            assert!(amount.is_positive(), "principal must be greater than zero");
            assert!(
                total_repay >= amount,
                "total repay must cover the principal"
            );
            assert!(duration_epochs >= 1, "duration must be at least one epoch");
            let lender = CallerContext::transaction_signer_public_key();

            let id = self.next_offer;
            self.next_offer += 1;
            self.vault.deposit(principal);
            self.offers.insert(
                id,
                Offer {
                    id,
                    lender,
                    lender_account,
                    principal: amount,
                    total_repay,
                    duration_epochs,
                    collateral_required,
                    state: OFFER_OPEN.to_string(),
                },
            );

            emit_event(
                "OfferCreated",
                metadata![
                    "offer_id" => id.to_string(),
                    "lender" => lender.to_string(),
                    "principal" => amount.to_string(),
                    "total_repay" => total_repay.to_string(),
                    "duration_epochs" => duration_epochs.to_string(),
                    "collateral_required" => collateral_required.to_string(),
                ],
            );
            id
        }

        /// The lender cancels an open offer and takes the principal back.
        pub fn cancel_offer(&mut self, offer_id: u64) -> Bucket {
            let lender = CallerContext::transaction_signer_public_key();
            let offer = self
                .offers
                .get_mut(&offer_id)
                .expect("unknown offer");
            assert_eq!(offer.lender, lender, "only the lender can cancel this offer");
            assert_eq!(offer.state, OFFER_OPEN, "offer is not open");
            offer.state = OFFER_CANCELLED.to_string();
            let amount = offer.principal;

            let refund = self.vault.withdraw(amount);
            emit_event(
                "OfferCancelled",
                metadata![
                    "offer_id" => offer_id.to_string(),
                    "principal" => amount.to_string(),
                ],
            );
            refund
        }

        /// A borrower accepts an offer that requires collateral. The
        /// collateral bucket must cover `collateral_required`; everything in
        /// it is held until the loan settles (returned) or defaults (paid to
        /// the lender). The principal moves to `borrower_account` in this
        /// same call.
        pub fn accept_secured(
            &mut self,
            offer_id: u64,
            collateral: Bucket,
            borrower_account: ComponentAddress,
        ) {
            assert_eq!(
                collateral.resource_address(),
                TARI_TOKEN,
                "collateral must be TARI"
            );
            let borrower = CallerContext::transaction_signer_public_key();

            let (principal, collateral_held) = {
                let offer = self
                    .offers
                    .get_mut(&offer_id)
                    .expect("unknown offer");
                assert_eq!(offer.state, OFFER_OPEN, "offer is not open");
                assert!(
                    offer.collateral_required.is_positive(),
                    "this offer is unsecured; use accept_unsecured"
                );
                assert!(
                    collateral.amount() >= offer.collateral_required,
                    "collateral does not cover the required amount"
                );
                offer.state = OFFER_TAKEN.to_string();
                let held = collateral.amount();
                (offer.principal, held)
            };

            self.vault.deposit(collateral);
            self.open_loan(offer_id, borrower, borrower_account, principal, collateral_held);
        }

        /// A borrower accepts an unsecured offer. No collateral is posted.
        /// This is only possible with credit tier >= 1 and a principal that
        /// fits the tier's unsecured limit — the borrower's repayment
        /// history is what backs this loan. A default here costs one tier.
        pub fn accept_unsecured(&mut self, offer_id: u64, borrower_account: ComponentAddress) {
            let borrower = CallerContext::transaction_signer_public_key();

            // Validate the offer first (open? really unsecured?), then the
            // borrower's credit.
            let principal = {
                let offer = self
                    .offers
                    .get_mut(&offer_id)
                    .expect("unknown offer");
                assert_eq!(offer.state, OFFER_OPEN, "offer is not open");
                assert!(
                    offer.collateral_required.is_zero(),
                    "this offer requires collateral; use accept_secured"
                );
                offer.principal
            };

            let credit = self.credit_for(&borrower);
            assert!(
                credit.tier >= 1,
                "unsecured loans require credit tier 1 or higher"
            );
            let limit = Amount::from(credit.tier.saturating_mul(UNSECURED_UNIT));
            assert!(
                principal <= limit,
                "principal exceeds your unsecured limit for this tier"
            );

            {
                let offer = self
                    .offers
                    .get_mut(&offer_id)
                    .expect("unknown offer");
                offer.state = OFFER_TAKEN.to_string();
            }

            self.open_loan(offer_id, borrower, borrower_account, principal, Amount::zero());
        }

        /// The borrower pays down the loan. The bucket must be TARI, the
        /// loan must be active and inside its repayment window, and the
        /// amount must not exceed what remains (overpayment is rejected —
        /// pay exactly what the loan view shows, or less). Money lands in
        /// the vault as `uncollected`; the lender pulls it with `collect`.
        pub fn repay(&mut self, loan_id: u64, funds: Bucket) {
            assert_eq!(funds.resource_address(), TARI_TOKEN, "repayments must be TARI");
            let now = Consensus::current_epoch();
            let paid = funds.amount();
            assert!(paid.is_positive(), "repayment must be greater than zero");

            let (remaining_before, uncollected_after) = {
                let loan = self
                    .loans
                    .get_mut(&loan_id)
                    .expect("unknown loan");
                assert_eq!(loan.state, STATE_ACTIVE, "loan is not active");
                assert!(
                    now <= loan.deadline_epoch,
                    "repayment window has passed; loan is in default"
                );
                assert!(
                    paid <= loan.remaining,
                    "overpayment rejected: pay at most the remaining amount"
                );
                let remaining = loan.remaining - paid;
                loan.remaining = remaining;
                loan.uncollected = loan.uncollected + paid;
                (remaining, loan.uncollected)
            };

            self.vault.deposit(funds);
            emit_event(
                "Repaid",
                metadata![
                    "loan_id" => loan_id.to_string(),
                    "amount" => paid.to_string(),
                    "remaining" => remaining_before.to_string(),
                    "uncollected" => uncollected_after.to_string(),
                ],
            );
        }

        /// The lender pulls every repayment collected so far, at any point
        /// while the loan is active. Returns the bucket to the caller.
        pub fn collect(&mut self, loan_id: u64) -> Bucket {
            let lender = CallerContext::transaction_signer_public_key();
            let amount = {
                let loan = self
                    .loans
                    .get_mut(&loan_id)
                    .expect("unknown loan");
                assert_eq!(loan.lender, lender, "only the lender can collect");
                assert_eq!(loan.state, STATE_ACTIVE, "loan is not active");
                assert!(
                    loan.uncollected.is_positive(),
                    "nothing to collect"
                );
                let amount = loan.uncollected;
                loan.uncollected = Amount::zero();
                amount
            };

            let bucket = self.vault.withdraw(amount);
            emit_event(
                "Collected",
                metadata![
                    "loan_id" => loan_id.to_string(),
                    "amount" => amount.to_string(),
                ],
            );
            bucket
        }

        /// Close a fully repaid loan: any repayments the lender has not
        /// collected yet go to the lender, the collateral returns to the
        /// borrower, and a CreditReceipt NFT is minted to the borrower that
        /// raises their credit tier by one. Anyone may call this once the
        /// remaining balance is zero.
        pub fn settle(&mut self, loan_id: u64) {
            let (borrower, borrower_account, lender_account, collateral, uncollected) = {
                let loan = self
                    .loans
                    .get_mut(&loan_id)
                    .expect("unknown loan");
                assert_eq!(loan.state, STATE_ACTIVE, "loan is not active");
                assert!(
                    loan.remaining.is_zero(),
                    "loan still has a balance to repay"
                );
                loan.state = STATE_SETTLED.to_string();
                let collateral = loan.collateral;
                let uncollected = loan.uncollected;
                loan.collateral = Amount::zero();
                loan.uncollected = Amount::zero();
                (
                    loan.borrower,
                    loan.borrower_account,
                    loan.lender_account,
                    collateral,
                    uncollected,
                )
            };

            if uncollected.is_positive() {
                let bucket = self.vault.withdraw(uncollected);
                ComponentManager::get(lender_account).invoke("deposit", args![bucket]);
            }
            if collateral.is_positive() {
                let bucket = self.vault.withdraw(collateral);
                ComponentManager::get(borrower_account).invoke("deposit", args![bucket]);
            }

            // Raise the borrower's tier, then mint them the receipt.
            let record = self
                .credit
                .entry(borrower.clone())
                .or_insert(CreditRecord { settled: 0, defaults: 0 });
            record.settled += 1;
            let tier = tier_of(record);
            let receipt_id = self.next_receipt;
            self.next_receipt += 1;
            let receipt = ResourceManager::get(self.credit_resource).mint_non_fungible(
                NonFungibleId::from_u64(receipt_id),
                &metadata![
                    "receipt_id" => receipt_id.to_string(),
                    "loan_id" => loan_id.to_string(),
                    "borrower" => borrower.to_string(),
                    "tier" => tier.to_string(),
                    "epoch" => Consensus::current_epoch().to_string(),
                ],
                &(),
            );
            ComponentManager::get(borrower_account).invoke("deposit", args![receipt]);

            emit_event(
                "LoanSettled",
                metadata![
                    "loan_id" => loan_id.to_string(),
                    "borrower" => borrower.to_string(),
                    "tier" => tier.to_string(),
                    "receipt" => receipt_id.to_string(),
                ],
            );
        }

        /// Called after the deadline with a balance still owed: the lender
        /// receives the collateral and every repayment collected to date,
        /// the outstanding balance is written off, and the borrower's credit
        /// record takes one default (tier -= 1, floored at zero). Anyone may
        /// call this once the deadline has passed.
        pub fn default_loan(&mut self, loan_id: u64) {
            let now = Consensus::current_epoch();
            let (borrower, lender_account, collateral, uncollected, written_off) = {
                let loan = self
                    .loans
                    .get_mut(&loan_id)
                    .expect("unknown loan");
                assert_eq!(loan.state, STATE_ACTIVE, "loan is not active");
                assert!(
                    now > loan.deadline_epoch,
                    "loan has not reached its deadline"
                );
                loan.state = STATE_DEFAULTED.to_string();
                let collateral = loan.collateral;
                let uncollected = loan.uncollected;
                let written_off = loan.remaining;
                loan.collateral = Amount::zero();
                loan.uncollected = Amount::zero();
                (
                    loan.borrower,
                    loan.lender_account,
                    collateral,
                    uncollected,
                    written_off,
                )
            };

            let payout = collateral + uncollected;
            if payout.is_positive() {
                let bucket = self.vault.withdraw(payout);
                ComponentManager::get(lender_account).invoke("deposit", args![bucket]);
            }

            let record = self
                .credit
                .entry(borrower.clone())
                .or_insert(CreditRecord { settled: 0, defaults: 0 });
            record.defaults += 1;
            let tier = tier_of(record);

            emit_event(
                "LoanDefaulted",
                metadata![
                    "loan_id" => loan_id.to_string(),
                    "borrower" => borrower.to_string(),
                    "collateral" => collateral.to_string(),
                    "recovered" => uncollected.to_string(),
                    "written_off" => written_off.to_string(),
                    "tier" => tier.to_string(),
                ],
            );
        }

        pub fn offer_view(&self, offer_id: u64) -> OfferView {
            let offer = self.offers.get(&offer_id).expect("unknown offer");
            OfferView {
                id: offer.id,
                lender: offer.lender,
                principal: offer.principal,
                total_repay: offer.total_repay,
                interest: offer.total_repay - offer.principal,
                duration_epochs: offer.duration_epochs,
                collateral_required: offer.collateral_required,
                unsecured: offer.collateral_required.is_zero(),
                state: offer.state.clone(),
            }
        }

        pub fn loan_view(&self, loan_id: u64) -> LoanView {
            let loan = self.loans.get(&loan_id).expect("unknown loan");
            LoanView {
                id: loan.id,
                offer_id: loan.offer_id,
                borrower: loan.borrower,
                lender: loan.lender,
                principal: loan.principal,
                total_repay: loan.total_repay,
                remaining: loan.remaining,
                collateral: loan.collateral,
                uncollected: loan.uncollected,
                deadline_epoch: loan.deadline_epoch,
                state: loan.state.clone(),
            }
        }

        /// The borrower's live credit record, keyed by the same public key
        /// that signs their transactions. Tier = settled − defaults (floored
        /// at zero): every repaid loan raises it, every default costs one.
        pub fn credit_view(&self, account_pk: RistrettoPublicKeyBytes) -> CreditView {
            let credit = self.credit_for(&account_pk);
            CreditView {
                settled: credit.settled,
                defaults: credit.defaults,
                tier: credit.tier,
                max_unsecured: Amount::from(credit.tier.saturating_mul(UNSECURED_UNIT)),
            }
        }

        pub fn list_offers(&self) -> Vec<OfferView> {
            let mut views: Vec<OfferView> = self
                .offers
                .values()
                .map(|o| OfferView {
                    id: o.id,
                    lender: o.lender,
                    principal: o.principal,
                    total_repay: o.total_repay,
                    interest: o.total_repay - o.principal,
                    duration_epochs: o.duration_epochs,
                    collateral_required: o.collateral_required,
                    unsecured: o.collateral_required.is_zero(),
                    state: o.state.clone(),
                })
                .collect();
            views.sort_by_key(|v| v.id);
            views
        }

        pub fn list_loans(&self) -> Vec<LoanView> {
            let mut views: Vec<LoanView> = self
                .loans
                .values()
                .map(|l| LoanView {
                    id: l.id,
                    offer_id: l.offer_id,
                    borrower: l.borrower,
                    lender: l.lender,
                    principal: l.principal,
                    total_repay: l.total_repay,
                    remaining: l.remaining,
                    collateral: l.collateral,
                    uncollected: l.uncollected,
                    deadline_epoch: l.deadline_epoch,
                    state: l.state.clone(),
                })
                .collect();
            views.sort_by_key(|v| v.id);
            views
        }

        pub fn vault_balance(&self) -> Amount {
            self.vault.balance()
        }

        /// Shared creation path for both accept flavours.
        fn open_loan(
            &mut self,
            offer_id: u64,
            borrower: RistrettoPublicKeyBytes,
            borrower_account: ComponentAddress,
            principal: Amount,
            collateral: Amount,
        ) {
            let (lender, lender_account, total_repay, duration_epochs) = {
                let offer = self.offers.get(&offer_id).expect("unknown offer");
                (
                    offer.lender,
                    offer.lender_account,
                    offer.total_repay,
                    offer.duration_epochs,
                )
            };

            let id = self.next_loan;
            self.next_loan += 1;
            let deadline_epoch = Consensus::current_epoch() + duration_epochs;
            self.loans.insert(
                id,
                Loan {
                    id,
                    offer_id,
                    lender,
                    lender_account,
                    borrower: borrower.clone(),
                    borrower_account,
                    principal,
                    total_repay,
                    remaining: total_repay,
                    collateral,
                    uncollected: Amount::zero(),
                    deadline_epoch,
                    state: STATE_ACTIVE.to_string(),
                },
            );

            // Move the principal from the vault to the borrower's account.
            let funds = self.vault.withdraw(principal);
            ComponentManager::get(borrower_account).invoke("deposit", args![funds]);

            emit_event(
                "LoanAccepted",
                metadata![
                    "loan_id" => id.to_string(),
                    "offer_id" => offer_id.to_string(),
                    "borrower" => borrower.to_string(),
                    "principal" => principal.to_string(),
                    "total_repay" => total_repay.to_string(),
                    "collateral" => collateral.to_string(),
                    "deadline_epoch" => deadline_epoch.to_string(),
                ],
            );
        }

        fn credit_for(&self, pk: &RistrettoPublicKeyBytes) -> CreditView {
            match self.credit.get(pk) {
                Some(record) => {
                    let tier = tier_of(record);
                    CreditView {
                        settled: record.settled,
                        defaults: record.defaults,
                        tier,
                        max_unsecured: Amount::from(tier.saturating_mul(UNSECURED_UNIT)),
                    }
                }
                None => CreditView {
                    settled: 0,
                    defaults: 0,
                    tier: 0,
                    max_unsecured: Amount::zero(),
                },
            }
        }
    }

    fn tier_of(record: &CreditRecord) -> u64 {
        record.settled.saturating_sub(record.defaults)
    }
}
