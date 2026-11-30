// Vouch simulation engine — mirrors template/src/lib.rs rules exactly.
// Same checks, same order, same error messages. Used by the browser demo
// and by engine.test.mjs parity tests (same scenarios as tests/engine.rs).

export const TARI = 1_000_000; // 1 TARI = 1,000,000 microTARI (6 decimals)
export const UNSECURED_UNIT = 10 * TARI; // must mirror the template

const STATE_ACTIVE = "Active";
const STATE_SETTLED = "Settled";
const STATE_DEFAULTED = "Defaulted";
const OFFER_OPEN = "Open";
const OFFER_TAKEN = "Taken";
const OFFER_CANCELLED = "Cancelled";

function tierOf(record) {
  return Math.max(0, record.settled - record.defaults);
}

export class SimulationError extends Error {
  constructor(message) {
    super(message);
    this.name = "SimulationError";
  }
}

export function createWallet({ name, pk, account, balance = 1_000 * TARI }) {
  return { name, pk, account, wallet: balance, receipts: [] };
}

export function createEngine({ epoch = 100, wallets = [] } = {}) {
  const state = {
    epoch,
    nextOffer: 1,
    nextLoan: 1,
    nextReceipt: 1,
    offers: new Map(),
    loans: new Map(),
    credit: new Map(), // pk -> { settled, defaults }
    vault: 0,
    log: [],
  };
  const registry = [...wallets];

  const findWallet = (account) => registry.find((w) => w.account === account);

  const log = (method, detail) => {
    state.log.push({ epoch: state.epoch, method, detail });
  };

  const creditFor = (pk) => {
    const rec = state.credit.get(pk);
    if (!rec) return { settled: 0, defaults: 0, tier: 0, max_unsecured: 0 };
    const tier = tierOf(rec);
    return {
      settled: rec.settled,
      defaults: rec.defaults,
      tier,
      max_unsecured: tier * UNSECURED_UNIT,
    };
  };

  const getOffer = (id) => {
    const offer = state.offers.get(id);
    if (!offer) throw new SimulationError("unknown offer");
    return offer;
  };

  const getLoan = (id) => {
    const loan = state.loans.get(id);
    if (!loan) throw new SimulationError("unknown loan");
    return loan;
  };

  function openLoan(offerId, borrower, borrowerAccount, principal, collateral) {
    const offer = getOffer(offerId);
    const id = state.nextLoan++;
    const deadlineEpoch = state.epoch + offer.durationEpochs;
    state.loans.set(id, {
      id,
      offerId,
      lender: offer.lender,
      lenderAccount: offer.lenderAccount,
      borrower,
      borrowerAccount,
      principal,
      totalRepay: offer.totalRepay,
      remaining: offer.totalRepay,
      collateral,
      uncollected: 0,
      deadlineEpoch,
      state: STATE_ACTIVE,
    });
    state.vault -= principal;
    log("accept → vault.withdraw(principal) → borrower.deposit", {
      loan_id: id,
      offer_id: offerId,
      principal,
      collateral,
      deadline_epoch: deadlineEpoch,
    });
    return id;
  }

  const engine = {
    state,
    registerWallet(wallet) {
      registry.push(wallet);
    },

    currentEpoch: () => state.epoch,
    advanceEpochs(n = 1) {
      state.epoch += n;
      log("advance_epoch", { epoch: state.epoch });
    },

    vaultBalance: () => state.vault,
    creditView: (pk) => creditFor(pk),

    offerView: (id) => {
      const o = getOffer(id);
      return {
        id: o.id,
        lender: o.lender,
        principal: o.principal,
        totalRepay: o.totalRepay,
        interest: o.totalRepay - o.principal,
        durationEpochs: o.durationEpochs,
        collateralRequired: o.collateralRequired,
        unsecured: o.collateralRequired === 0,
        state: o.state,
      };
    },

    loanView: (id) => {
      const l = getLoan(id);
      return { ...l };
    },

    listOffers: () =>
      [...state.offers.values()]
        .sort((a, b) => a.id - b.id)
        .map((o) => ({
          id: o.id,
          lender: o.lender,
          principal: o.principal,
          totalRepay: o.totalRepay,
          interest: o.totalRepay - o.principal,
          durationEpochs: o.durationEpochs,
          collateralRequired: o.collateralRequired,
          unsecured: o.collateralRequired === 0,
          state: o.state,
        })),

    listLoans: () =>
      [...state.loans.values()]
        .sort((a, b) => a.id - b.id)
        .map((l) => ({ ...l })),

    /**
     * create_offer(principal, total_repay, duration_epochs,
     *               collateral_required, lender_account)
     * The signer withdraws `principal` from their wallet first — mirrors the
     * manifest pattern: withdraw → pass bucket.
     */
    createOffer({ signer, principal, totalRepay, durationEpochs, collateralRequired }) {
      if (principal <= 0) throw new SimulationError("principal must be greater than zero");
      if (totalRepay < principal)
        throw new SimulationError("total repay must cover the principal");
      if (durationEpochs < 1)
        throw new SimulationError("duration must be at least one epoch");
      if (signer.wallet < principal)
        throw new SimulationError("insufficient wallet balance (simulation)");

      signer.wallet -= principal;
      state.vault += principal;
      const id = state.nextOffer++;
      state.offers.set(id, {
        id,
        lender: signer.pk,
        lenderAccount: signer.account,
        principal,
        totalRepay,
        durationEpochs,
        collateralRequired,
        state: OFFER_OPEN,
      });
      log("create_offer", {
        offer_id: id,
        lender: signer.name,
        principal,
        total_repay: totalRepay,
        duration_epochs: durationEpochs,
        collateral_required: collateralRequired,
      });
      return id;
    },

    cancelOffer({ signer, offerId }) {
      const offer = getOffer(offerId);
      if (offer.lender !== signer.pk)
        throw new SimulationError("only the lender can cancel this offer");
      if (offer.state !== OFFER_OPEN) throw new SimulationError("offer is not open");
      offer.state = OFFER_CANCELLED;
      state.vault -= offer.principal;
      signer.wallet += offer.principal;
      log("cancel_offer → vault.withdraw → lender.deposit", {
        offer_id: offerId,
        principal: offer.principal,
      });
    },

    acceptSecured({ signer, offerId, collateral }) {
      const offer = getOffer(offerId);
      if (offer.state !== OFFER_OPEN) throw new SimulationError("offer is not open");
      if (offer.collateralRequired <= 0)
        throw new SimulationError("this offer is unsecured; use accept_unsecured");
      if (collateral < offer.collateralRequired)
        throw new SimulationError("collateral does not cover the required amount");
      if (signer.wallet < collateral)
        throw new SimulationError("insufficient wallet balance (simulation)");

      offer.state = OFFER_TAKEN;
      signer.wallet -= collateral;
      state.vault += collateral;
      return openLoan(offerId, signer.pk, signer.account, offer.principal, collateral);
    },

    acceptUnsecured({ signer, offerId }) {
      const offer = getOffer(offerId);
      if (offer.state !== OFFER_OPEN) throw new SimulationError("offer is not open");
      if (offer.collateralRequired !== 0)
        throw new SimulationError("this offer requires collateral; use accept_secured");
      const credit = creditFor(signer.pk);
      if (credit.tier < 1)
        throw new SimulationError("unsecured loans require credit tier 1 or higher");
      const limit = credit.tier * UNSECURED_UNIT;
      if (offer.principal > limit)
        throw new SimulationError("principal exceeds your unsecured limit for this tier");

      offer.state = OFFER_TAKEN;
      return openLoan(offerId, signer.pk, signer.account, offer.principal, 0);
    },

    repay({ signer, loanId, amount }) {
      if (amount <= 0) throw new SimulationError("repayment must be greater than zero");
      if (signer.wallet < amount)
        throw new SimulationError("insufficient wallet balance (simulation)");
      const loan = getLoan(loanId);
      if (loan.state !== STATE_ACTIVE) throw new SimulationError("loan is not active");
      if (state.epoch > loan.deadlineEpoch)
        throw new SimulationError("repayment window has passed; loan is in default");
      if (amount > loan.remaining)
        throw new SimulationError(
          "overpayment rejected: pay at most the remaining amount",
        );

      signer.wallet -= amount;
      state.vault += amount;
      loan.remaining -= amount;
      loan.uncollected += amount;
      log("repay", {
        loan_id: loanId,
        amount,
        remaining: loan.remaining,
        uncollected: loan.uncollected,
      });
    },

    collect({ signer, loanId }) {
      const loan = getLoan(loanId);
      if (loan.lender !== signer.pk)
        throw new SimulationError("only the lender can collect");
      if (loan.state !== STATE_ACTIVE) throw new SimulationError("loan is not active");
      if (loan.uncollected <= 0) throw new SimulationError("nothing to collect");

      const amount = loan.uncollected;
      loan.uncollected = 0;
      state.vault -= amount;
      signer.wallet += amount;
      log("collect → vault.withdraw → lender.deposit", { loan_id: loanId, amount });
      return amount;
    },

    settle({ loanId }) {
      const loan = getLoan(loanId);
      if (loan.state !== STATE_ACTIVE) throw new SimulationError("loan is not active");
      if (loan.remaining !== 0)
        throw new SimulationError("loan still has a balance to repay");
      loan.state = STATE_SETTLED;

      const toLender = loan.uncollected;
      const toBorrower = loan.collateral;
      if (toLender > 0) {
        state.vault -= toLender;
        const lender = findWallet(loan.lenderAccount);
        if (lender) lender.wallet += toLender;
        loan.uncollected = 0;
      }
      if (toBorrower > 0) {
        state.vault -= toBorrower;
        const borrower = findWallet(loan.borrowerAccount);
        if (borrower) borrower.wallet += toBorrower;
        loan.collateral = 0;
      }

      const rec = state.credit.get(loan.borrower) ?? { settled: 0, defaults: 0 };
      rec.settled += 1;
      state.credit.set(loan.borrower, rec);
      const tier = tierOf(rec);
      const receipt = {
        receiptId: state.nextReceipt++,
        loanId,
        borrower: loan.borrower,
        tier,
        epoch: state.epoch,
      };
      const borrowerWallet = findWallet(loan.borrowerAccount);
      if (borrowerWallet) borrowerWallet.receipts.push(receipt);

      log("settle → payouts + mint CreditReceipt", {
        loan_id: loanId,
        to_lender: toLender,
        to_borrower: toBorrower,
        tier,
        receipt: receipt.receiptId,
      });
      return receipt;
    },

    defaultLoan({ loanId }) {
      const loan = getLoan(loanId);
      if (loan.state !== STATE_ACTIVE) throw new SimulationError("loan is not active");
      if (state.epoch <= loan.deadlineEpoch)
        throw new SimulationError("loan has not reached its deadline");
      loan.state = STATE_DEFAULTED;

      const collateral = loan.collateral;
      const recovered = loan.uncollected;
      const writtenOff = loan.remaining;
      const payout = collateral + recovered;
      if (payout > 0) {
        state.vault -= payout;
        const lender = findWallet(loan.lenderAccount);
        if (lender) lender.wallet += payout;
      }
      loan.collateral = 0;
      loan.uncollected = 0;

      const rec = state.credit.get(loan.borrower) ?? { settled: 0, defaults: 0 };
      rec.defaults += 1;
      state.credit.set(loan.borrower, rec);

      log("default_loan → collateral + repayments → lender", {
        loan_id: loanId,
        collateral,
        recovered,
        written_off: writtenOff,
        tier: tierOf(rec),
      });
      return { payout, writtenOff };
    },

    /** Vault invariant mirror: Σ open principals + Σ active (collateral + uncollected). */
    expectedVault() {
      let expected = 0;
      for (const o of state.offers.values()) {
        if (o.state === OFFER_OPEN) expected += o.principal;
      }
      for (const l of state.loans.values()) {
        if (l.state === STATE_ACTIVE) expected += l.collateral + l.uncollected;
      }
      return expected;
    },

    invariantOk() {
      return state.vault === engine.expectedVault();
    },
  };

  return engine;
}
