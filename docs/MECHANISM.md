# Vouch — mechanism, money-flow invariant and threat notes

## State machine

### Offer

```
            create_offer(principal bucket)
                     │
                     ▼
                  ┌──────┐   cancel_offer (lender)     ┌───────────┐
                  │ Open │ ───────────────────────────▶│ Cancelled │ (principal → lender)
                  └──┬───┘                             └───────────┘
       accept_secured│  accept_unsecured
       (collateral)  │  (tier ≥ 1)
                     ▼
                  ┌───────┐
                  │ Taken │
                  └───────┘
```

### Loan

```
accept ──▶ ┌────────────────────────────────────────────┐
           │ Active   deadline = epoch_at_accept + duration
           └───┬───────────────────────────┬────────────┘
   repay*      │                           │ epoch > deadline
   collect*    │ remaining == 0            ▼
   (many)      ▼                    ┌────────────┐
           ┌─────────┐              │ Defaulted  │
           │ Settled │              └────────────┘
           └─────────┘   collateral + collected → lender
  settle (permissionless)  outstanding → written off
  repayments → lender      tier −= 1
  collateral → borrower    (anyone may call)
  CreditReceipt minted
  tier += 1
  (anyone may call)
```

Checks on `repay`: state == Active **and** `epoch ≤ deadline` **and**
`amount ≤ remaining`. The window and the default path are exact complements —
at every epoch a loan is in exactly one of {repayable, defaultable}.

## Money-flow invariant

The component holds one TARI vault for every offer and loan. At any quiescent
moment:

```
vault.balance = Σ principal(offers ∈ Open)
              + Σ collateral + Σ uncollected   (loans ∈ Active)
```

| Call | Δ principal terms | Δ collateral+uncollected | Outside movement |
| --- | --- | --- | --- |
| `create_offer` | +principal | — | signer → vault |
| `cancel_offer` | −principal | — | vault → lender |
| `accept_*` | −principal | +collateral (secured only) | vault → borrower; borrower → vault |
| `repay` | — | +paid | signer → vault |
| `collect` | — | −uncollected | vault → lender |
| `settle` | — | −(collateral + uncollected) | vault → borrower, vault → lender; receipt NFT → borrower |
| `default_loan` | — | −(collateral + uncollected) | vault → lender |

Settled and Defaulted loans always carry `collateral = uncollected = 0`, so
closed loans contribute nothing. Every engine test asserts
`vault_balance == 0` after all lifecycles complete, and the browser demo
recomputes the invariant after every click (`expectedVault()`).

## Roles and authorization

There is **no owner and no admin**: `OwnerRule::None`, every method
`allow_all` at the access-rule layer, authorization by signer check in code:

- `cancel_offer`, `collect` — `CallerContext::transaction_signer_public_key()`
  must equal the stored lender.
- `accept_*`, `repay` — any transaction signer; the signer becomes (or pays
  for) the loan. Anyone may even repay your loan for you — money only flows
  *into* the vault from a repayment.
- `settle`, `default_loan` — permissionless *by design*: they can only move
  funds to the destinations fixed when the loan was created. There is no path
  for a stranger to redirect money.
- Payout destinations (`lender_account`, `borrower_account`) are supplied by
  the parties themselves at creation/acceptance. Supplying someone else's
  address only misroutes your own funds.

## Credit score

```
tier(pk) = max(0, settled(pk) − defaults(pk))
max_unsecured(pk) = tier(pk) × 10 TARI
```

- Keyed by the **signer public key**, not an account address: the score
  follows the key across accounts.
- One settlement: +1 tier. One default: −1 tier (floored at 0).
- Unsecured offers are rejected at acceptance when
  `tier < 1` or `principal > max_unsecured`.

## Threat notes (sketch)

| # | Attempt | Outcome |
| --- | --- | --- |
| 1 | Borrower pays 1 µT more than owed | `repay` panics; whole transaction reverts; no partial state |
| 2 | Borrower repays after the deadline to dodge default | `repayment window has passed; loan is in default` |
| 3 | Lender calls `default_loan` early | `loan has not reached its deadline` |
| 4 | Fresh wallet jumps to an unsecured loan | `unsecured loans require credit tier 1 or higher` |
| 5 | Tier-1 borrower takes an 11 TARI unsecured offer | `principal exceeds your unsecured limit for this tier` |
| 6 | Stranger calls `collect` | `only the lender can collect` |
| 7 | Stranger calls `settle` before payoff | `loan still has a balance to repay` |
| 8 | Stranger calls `settle` after payoff | Allowed — payouts are fixed by the stored loan; nothing to redirect |
| 9 | Lender cancels after the offer is taken | `offer is not open` |
| 10 | Re-take a taken offer | `offer is not open` |
| 11 | Under-collateralised accept | `collateral does not cover the required amount`; no coin moves |
| 12 | Mint fake credit receipts | Impossible: mint rule `component(<vouch>)`, `UpdateRule::Locked` at creation |
| 13 | Borrower "fixes" their score by moving to a new account | Score is per public key; a default follows the key. (A fresh key starts at 0 — sybil is the known limit of any first-version credit system; stated openly.) |

### Known limitations (v1)

- **No transfer of the receipt**: the score lives in component state; the
  receipt NFT is a portable *artifact*, and `credit_view(pk)` is the
  authority. Receipts are technically transferable NFTs — a buyer would gain
  a trophy, not a score.
- **No partial default / no restructuring / no early-repay discount**:
  `total_repay` is fixed; repaying in 2 calls or 20 is economically equal
  (no time-value maths on chain — interest does not accrue per epoch).
- **Collateral is not price-aware**: it is TARI, locked at acceptance; no
  oracle, no liquidation engine (a v2 direction: over-collateralisation
  ratios + keeper calls).
- **Amounts are public** (vault accounting), consistent with most Ootle
  escrow entries this month.
- **Lender's worst case on an unsecured default** is the written-off
  remainder — that risk is priced by the interest the lender chose at
  creation. Nothing backstops it; that is the nature of unsecured credit.

## Publishing the template (when a funded wallet exists)

```bash
cd template
cargo build --target wasm32-unknown-unknown --release
# then publish with the tari CLI / wallet daemon against Esmeralda first,
# e.g.:  tari-ootle publish --network esmeralda \
#          --wasm target/wasm32-unknown-unknown/release/vouch.wasm
```

Estimate from sibling November entries: publishing ~200 KiB costs on the
order of a few TARI (one measured 2.29 tTARI for 205,934 bytes on Esmeralda).
No publish has been performed from this repository — see README status.
