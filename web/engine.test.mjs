// Parity tests: the browser simulation must reproduce the same scenarios,
// numbers and refusal messages as template/tests/engine.rs.
// Run: node --test web/engine.test.mjs

import { test } from "node:test";
import assert from "node:assert/strict";
import { createEngine, createWallet, TARI, UNSECURED_UNIT } from "./engine.js";

const T10 = 10 * TARI;
const T12 = 12 * TARI;
const T11 = 11 * TARI;
const T5 = 5 * TARI;
const T6 = 6 * TARI;

function world({ epoch = 100 } = {}) {
  const alice = createWallet({ name: "Alice", pk: "pk_alice", account: "acc_alice" });
  const bob = createWallet({ name: "Bob", pk: "pk_bob", account: "acc_bob" });
  const mallory = createWallet({ name: "Mallory", pk: "pk_mallory", account: "acc_mallory" });
  const engine = createEngine({ epoch, wallets: [alice, bob, mallory] });
  return { engine, alice, bob, mallory };
}

// Mirrors engine.rs::full_secured_lifecycle_settles_and_empties_vault
test("full secured lifecycle settles and empties the vault", () => {
  const { engine, alice, bob } = world();
  const offer = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });
  assert.equal(offer, 1);
  assert.equal(engine.vaultBalance(), T10);

  const loan = engine.acceptSecured({ signer: bob, offerId: offer, collateral: T5 });
  assert.equal(loan, 1);
  assert.equal(engine.vaultBalance(), T5);

  engine.repay({ signer: bob, loanId: loan, amount: 6 * TARI });
  assert.equal(engine.vaultBalance(), T5 + 6 * TARI);

  engine.collect({ signer: alice, loanId: loan });
  assert.equal(engine.vaultBalance(), T5);

  engine.repay({ signer: bob, loanId: loan, amount: 6 * TARI });
  assert.equal(engine.state.loans.get(loan).remaining, 0);

  engine.settle({ loanId: loan });
  assert.equal(engine.vaultBalance(), 0);
  assert.ok(engine.invariantOk());
  assert.equal(alice.wallet, 1_000 * TARI - T10 + T12); // principal back + interest
  // Bob paid 12 TARI of repayments; the 5 TARI collateral came back whole.
  assert.equal(bob.wallet, 1_000 * TARI - 12 * TARI);
  assert.equal(bob.receipts.length, 1);
  assert.equal(bob.receipts[0].tier, 1);
  assert.deepEqual(engine.creditView("pk_bob"), {
    settled: 1,
    defaults: 0,
    tier: 1,
    max_unsecured: UNSECURED_UNIT,
  });
});

// Mirrors engine.rs::unsecured_requires_credit_tier
test("fresh borrowers cannot take unsecured offers", () => {
  const { engine, alice, bob } = world();
  const offer = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: 0,
  });
  assert.throws(
    () => engine.acceptUnsecured({ signer: bob, offerId: offer }),
    /unsecured loans require credit tier 1 or higher/,
  );
});

// Mirrors engine.rs::unsecured_limit_scales_with_tier
test("unsecured limit scales with tier", () => {
  const { engine, alice, bob } = world();

  // Loan 1 settles → tier 1.
  const o1 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T10,
    durationEpochs: 5,
    collateralRequired: T5,
  });
  const l1 = engine.acceptSecured({ signer: bob, offerId: o1, collateral: T5 });
  engine.repay({ signer: bob, loanId: l1, amount: T10 });
  engine.settle({ loanId: l1 });

  // Exactly tier 1 × 10 TARI unsecured — passes.
  const o2 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T11,
    durationEpochs: 5,
    collateralRequired: 0,
  });
  const l2 = engine.acceptUnsecured({ signer: bob, offerId: o2 });
  engine.repay({ signer: bob, loanId: l2, amount: T11 });
  engine.settle({ loanId: l2 }); // tier 2 → limit 20 TARI

  // 11 TARI unsecured would fail at tier 1; fits at tier 2.
  const o3 = engine.createOffer({
    signer: alice,
    principal: T11,
    totalRepay: T12,
    durationEpochs: 5,
    collateralRequired: 0,
  });
  const l3 = engine.acceptUnsecured({ signer: bob, offerId: o3 });
  assert.equal(engine.creditView("pk_bob").tier, 2);
  void l3;
});

// The tier-1 limit boundary itself: 10 ok, 10.000001 rejected.
test("unsecured limit boundary is exact", () => {
  const { engine, alice, bob } = world();
  const o1 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T10,
    durationEpochs: 5,
    collateralRequired: T5,
  });
  const l1 = engine.acceptSecured({ signer: bob, offerId: o1, collateral: T5 });
  engine.repay({ signer: bob, loanId: l1, amount: T10 });
  engine.settle({ loanId: l1 });

  const tooBig = engine.createOffer({
    signer: alice,
    principal: T10 + 1,
    totalRepay: T10 + 1,
    durationEpochs: 5,
    collateralRequired: 0,
  });
  assert.throws(
    () => engine.acceptUnsecured({ signer: bob, offerId: tooBig }),
    /principal exceeds your unsecured limit for this tier/,
  );
});

// Mirrors engine.rs::overpayment_is_rejected
test("overpayment is rejected with the template message", () => {
  const { engine, alice, bob } = world();
  const offer = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });
  engine.acceptSecured({ signer: bob, offerId: offer, collateral: T5 });
  assert.throws(
    () => engine.repay({ signer: bob, loanId: 1, amount: T12 + 1 }),
    /overpayment rejected: pay at most the remaining amount/,
  );
});

// Mirrors engine.rs::late_repay_rejected_then_default_pays_lender
test("late repay refused, default pays the lender 6 + 2 TARI", () => {
  const { engine, alice, bob } = world();
  const offer = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T6,
  });
  const loan = engine.acceptSecured({ signer: bob, offerId: offer, collateral: T6 });
  engine.repay({ signer: bob, loanId: loan, amount: 2 * TARI });

  engine.advanceEpochs(11); // epoch 111, deadline was 110
  assert.throws(
    () => engine.repay({ signer: bob, loanId: loan, amount: 10 * TARI }),
    /repayment window has passed; loan is in default/,
  );

  const before = alice.wallet;
  const result = engine.defaultLoan({ loanId: loan });
  assert.equal(alice.wallet - before, T6 + 2 * TARI);
  assert.equal(result.writtenOff, 10 * TARI);
  assert.equal(engine.vaultBalance(), 0);
  assert.ok(engine.invariantOk());
});

// Mirrors engine.rs::default_before_deadline_rejected
test("default before the deadline is rejected", () => {
  const { engine, alice, bob } = world();
  const offer = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });
  engine.acceptSecured({ signer: bob, offerId: offer, collateral: T5 });
  assert.throws(
    () => engine.defaultLoan({ loanId: 1 }),
    /loan has not reached its deadline/,
  );
});

// Mirrors engine.rs::default_costs_a_tier_and_closes_unsecured_door
test("a default costs a tier and closes the unsecured door", () => {
  const { engine, alice, bob } = world();

  const o1 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T10,
    durationEpochs: 5,
    collateralRequired: T5,
  });
  const l1 = engine.acceptSecured({ signer: bob, offerId: o1, collateral: T5 });
  engine.repay({ signer: bob, loanId: l1, amount: T10 });
  engine.settle({ loanId: l1 });
  assert.equal(engine.creditView("pk_bob").tier, 1);

  const o2 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 5,
    collateralRequired: T5,
  });
  const l2 = engine.acceptSecured({ signer: bob, offerId: o2, collateral: T5 });
  engine.advanceEpochs(100); // past the deadline
  engine.defaultLoan({ loanId: l2 });

  const credit = engine.creditView("pk_bob");
  assert.equal(credit.tier, 0);
  assert.equal(credit.settled, 1);
  assert.equal(credit.defaults, 1);

  const o3 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T10,
    durationEpochs: 5,
    collateralRequired: 0,
  });
  assert.throws(
    () => engine.acceptUnsecured({ signer: bob, offerId: o3 }),
    /unsecured loans require credit tier 1 or higher/,
  );
});

// Mirrors engine.rs::offer_cancel_and_take_rules
test("only the lender cancels; cancelled and taken offers are closed", () => {
  const { engine, alice, bob, mallory } = world();
  const o1 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });

  assert.throws(
    () => engine.cancelOffer({ signer: mallory, offerId: o1 }),
    /only the lender can cancel this offer/,
  );

  engine.cancelOffer({ signer: alice, offerId: o1 });
  assert.equal(engine.vaultBalance(), 0);
  assert.throws(
    () => engine.cancelOffer({ signer: alice, offerId: o1 }),
    /offer is not open/,
  );

  const o2 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });
  engine.acceptSecured({ signer: bob, offerId: o2, collateral: T5 });
  assert.throws(
    () => engine.acceptSecured({ signer: bob, offerId: o2, collateral: T5 }),
    /offer is not open/,
  );
  assert.throws(
    () => engine.cancelOffer({ signer: alice, offerId: o2 }),
    /offer is not open/,
  );
});

// Mirrors engine.rs::only_lender_can_collect
test("only the lender can collect", () => {
  const { engine, alice, bob, mallory } = world();
  const offer = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });
  const loan = engine.acceptSecured({ signer: bob, offerId: offer, collateral: T5 });
  engine.repay({ signer: bob, loanId: loan, amount: 4 * TARI });
  assert.throws(
    () => engine.collect({ signer: mallory, loanId: loan }),
    /only the lender can collect/,
  );
});

// Mirrors engine.rs::settle_requires_zero_balance
test("settle requires zero balance; permissionless once paid off", () => {
  const { engine, alice, bob, mallory } = world();
  const offer = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });
  const loan = engine.acceptSecured({ signer: bob, offerId: offer, collateral: T5 });
  engine.repay({ signer: bob, loanId: loan, amount: T10 });

  assert.throws(
    () => engine.settle({ loanId: loan }),
    /loan still has a balance to repay/,
  );

  engine.repay({ signer: bob, loanId: loan, amount: 2 * TARI });
  engine.settle({ loanId: loan }); // no signer needed
  assert.equal(engine.vaultBalance(), 0);
  void mallory;
});

// Mirrors engine.rs::vault_invariant_zero_after_mixed_lifecycle
test("vault is exactly empty after a mixed lifecycle", () => {
  const { engine, alice, bob } = world({ epoch: 500 });

  // Alice settles.
  const o1 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });
  const l1 = engine.acceptSecured({ signer: bob, offerId: o1, collateral: T5 });
  engine.repay({ signer: bob, loanId: l1, amount: T12 });
  engine.settle({ loanId: l1 });

  // Bob defaults with zero repayments.
  const o2 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });
  engine.acceptSecured({ signer: bob, offerId: o2, collateral: T5 });
  engine.advanceEpochs(11);
  engine.defaultLoan({ loanId: 2 });

  // One open offer parked, then cancelled.
  const o3 = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });
  assert.equal(engine.vaultBalance(), T10);
  engine.cancelOffer({ signer: alice, offerId: o3 });

  assert.equal(engine.vaultBalance(), 0);
  assert.ok(engine.invariantOk());
});

// Mirrors engine.rs::accept_gates_are_enforced
test("accept gates cannot be crossed from either side", () => {
  const { engine, alice, bob } = world();
  const secured = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T5,
  });
  assert.throws(
    () => engine.acceptUnsecured({ signer: bob, offerId: secured }),
    /this offer requires collateral; use accept_secured/,
  );

  const unsecured = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: 0,
  });
  assert.throws(
    () => engine.acceptSecured({ signer: bob, offerId: unsecured, collateral: T5 }),
    /this offer is unsecured; use accept_unsecured/,
  );
});

// Mirrors engine.rs::insufficient_collateral_rejected
test("insufficient collateral rejected without moving coins", () => {
  const { engine, alice, bob } = world();
  const offer = engine.createOffer({
    signer: alice,
    principal: T10,
    totalRepay: T12,
    durationEpochs: 10,
    collateralRequired: T6,
  });
  assert.throws(
    () => engine.acceptSecured({ signer: bob, offerId: offer, collateral: T5 }),
    /collateral does not cover the required amount/,
  );
  assert.equal(engine.vaultBalance(), T10);
});

// Invariant check stays true at every step of a long mixed session.
test("invariant holds at every step", () => {
  const { engine, alice, bob } = world();
  const step = (fn) => {
    fn();
    assert.ok(engine.invariantOk(), `invariant broken after step`);
  };

  step(() => {
    engine.createOffer({
      signer: alice,
      principal: T10,
      totalRepay: T12,
      durationEpochs: 3,
      collateralRequired: T5,
    });
  });
  step(() => {
    engine.acceptSecured({ signer: bob, offerId: 1, collateral: T5 });
  });
  step(() => engine.repay({ signer: bob, loanId: 1, amount: 7 * TARI }));
  step(() => engine.collect({ signer: alice, loanId: 1 }));
  step(() => engine.repay({ signer: bob, loanId: 1, amount: 5 * TARI }));
  step(() => engine.settle({ loanId: 1 }));
  assert.equal(engine.vaultBalance(), 0);
});

// --- judge-experience features -------------------------------------------

import { seedJudgeScenario } from "./engine.js";

// The one-click judge board: rich, balanced, invariant-true.
test("seed judge scenario builds the intended board", () => {
  const { engine, alice, bob, mallory } = world();
  seedJudgeScenario(engine, [alice, bob, mallory]);

  assert.equal(engine.currentEpoch(), 111);
  assert.ok(engine.invariantOk());
  assert.equal(engine.vaultBalance(), 38 * TARI);

  // Bob: two receipts, tier 2, 20 TARI unsecured capacity.
  assert.deepEqual(engine.creditView("pk_bob"), {
    settled: 2,
    defaults: 0,
    tier: 2,
    max_unsecured: 20 * TARI,
  });
  assert.equal(bob.receipts.length, 2);

  // Mallory carries the red profile: one historical default, tier 0.
  assert.deepEqual(engine.creditView("pk_mallory"), {
    settled: 0,
    defaults: 1,
    tier: 0,
    max_unsecured: 0,
  });

  // Loan 4: mid-repay (6 collectable now, 6 remaining, window still open).
  const l4 = engine.loanView(4);
  assert.equal(l4.state, "Active");
  assert.equal(l4.remaining, 6 * TARI);
  assert.equal(l4.uncollected, 6 * TARI);
  assert.ok(engine.currentEpoch() <= l4.deadlineEpoch);

  // Loan 5: past deadline — repay refuses, default is live.
  const l5 = engine.loanView(5);
  assert.equal(l5.state, "Active");
  assert.ok(engine.currentEpoch() > l5.deadlineEpoch);
  assert.throws(
    () => engine.repay({ signer: bob, loanId: 5, amount: TARI }),
    /repayment window has passed; loan is in default/,
  );

  // Offers 6 (secured) and 7 (unsecured) are open for business.
  const open = engine.listOffers().filter((o) => o.state === "Open");
  assert.equal(open.length, 2);
  assert.equal(open[1].unsecured, true);
  // At tier 2 (20 TARI limit) Bob can take the 12 TARI unsecured offer —
  // he should do it BEFORE defaulting, because defaults cost tiers...
  const taken = engine.acceptUnsecured({ signer: bob, offerId: open[1].id });
  assert.equal(taken, 6);

  // ...which is exactly what the live default on loan 5 demonstrates:
  // Bob defaults → tier 2 becomes 2 − 1 = 1.
  assert.equal(engine.defaultLoan({ loanId: 5 }).payout, 5 * TARI);
  assert.deepEqual(engine.creditView("pk_bob"), {
    settled: 2,
    defaults: 1,
    tier: 1,
    max_unsecured: 10 * TARI,
  });
});

// Snapshot → restore keeps every coin, record and receipt in place.
test("snapshot roundtrip preserves state exactly", () => {
  const { engine, alice, bob, mallory } = world();
  seedJudgeScenario(engine, [alice, bob, mallory]);
  const snap = engine.snapshot();

  const revivedWallets = [
    createWallet({ name: "Alice", pk: "pk_alice", account: "acc_alice" }),
    createWallet({ name: "Bob", pk: "pk_bob", account: "acc_bob" }),
    createWallet({ name: "Mallory", pk: "pk_mallory", account: "acc_mallory" }),
  ];
  const restored = createEngine({ wallets: revivedWallets, snapshot: snap });

  assert.equal(restored.currentEpoch(), 111);
  assert.equal(restored.vaultBalance(), 38 * TARI);
  assert.ok(restored.invariantOk());
  assert.deepEqual(restored.creditView("pk_bob"), engine.creditView("pk_bob"));
  assert.equal(restored.listLoans().length, 5);
  assert.equal(restored.listOffers().length, 7);
  assert.equal(revivedWallets[1].receipts.length, 2);
  assert.equal(restored.loanView(4).remaining, 6 * TARI);
});
