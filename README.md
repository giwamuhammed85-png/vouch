# Vouch — lending with credit history on Tari Ootle

**Peer-to-peer loans where your repayment history *is* your collateral.**

A lender opens a funded offer. A borrower takes it with collateral — or, once
their history earns them a **credit tier**, with none at all. Every repaid loan
mints a **CreditReceipt** NFT and raises the tier by one; every default costs
one. The chain doesn't judge people; it keeps the score and moves the money
exactly where the rules say.

> **Tari November Build Contest: MVP** — entry repository.
> This month's theme rewards a product you could go to market with today.

## Why this is an MVP you could launch today

- **The users already exist.** Informal lending and borrowing are universal;
  on-chain credit is the primitive every lending market is missing. No entry
  in the November thread covers lending, credit building, or interest-bearing
  loans.
- **Two clicks to market for either side.** Lenders park TARI in an offer and
  cancel anytime while it's open. Borrowers accept in one call; the principal
  lands in their account in the same transaction.
- **The incentive is enforced, not promised.** Unsecured borrowing is gated by
  a tier the borrower can only build by repaying — and a default visibly costs
  one. Lenders are protected by collateral on every unproven borrower.
- **No custodian, no platform, no owner.** The component is created with
  `OwnerRule::None`; only the vault rules and the signer checks in code move
  money.

## The rules (mirrored exactly by the browser demo)

| Rule | Detail |
| --- | --- |
| Offers | Funded at creation with TARI; `total_repay ≥ principal`; duration ≥ 1 epoch; cancellable by the lender while open |
| Secured acceptance | `collateral ≥ collateral_required`; principal moves to the borrower **in the same call** |
| Unsecured acceptance | Requires **tier ≥ 1** and `principal ≤ tier × 10 TARI`; the borrower's history is the collateral |
| Repayment | TARI only; only while `epoch ≤ deadline`; **overpayment is rejected** — pay exactly what the view shows, or less |
| Collect | Lender only, anytime while the loan is active — no waiting for the end |
| Settle | Permissionless once `remaining == 0`: repayments → lender, collateral → borrower, CreditReceipt NFT minted, **tier += 1** |
| Default | Permissionless once `epoch > deadline`: collateral + collected repayments → lender, outstanding balance written off, **tier −= 1** (floored at 0) |
| Credit | `tier = settled − defaults`, keyed by the borrower's signer public key; portable across every lender on this component |
| Vault invariant | `balance = Σ open offers' principal + Σ active loans' (collateral + uncollected)` — checked in every test |

Every refusal has a fixed message (e.g. `overpayment rejected: pay at most
the remaining amount`), identical in the Rust engine tests and the browser
simulation tests.

## What's in the box

```
template/           Rust Ootle template (tari_template_lib 0.42)
  src/lib.rs        the Vouch component — ownerless, 704 lines
  tests/engine.rs   14 engine tests against the official Ootle engine
docs/               GitHub Pages site root = the walletless browser MVP
  index.html        demo: 3 personas, market, loans, credit, tx log, blueprint
  engine.js         simulation engine mirroring template rules 1:1
  engine.test.mjs   17 parity tests (node --test), same scenarios/messages
  blueprint.js      embeds the real lib.rs for the in-app blueprint view
  MECHANISM.md      state machine, money-flow invariant, threat notes
submit/             forum submission + announcement drafts
```

## Run it

**Browser demo** (no wallet, no network):

```bash
cd docs && python3 -m http.server 8080   # or any static file server
# open http://localhost:8080
```

The demo's *Run guided demo* walks the full loop: secured loan → mid-flight
collection → settlement + receipt → unsecured loan → default → tier drop.

**Engine tests** (compiles the WASM template, runs it in-process — no node, no
faucet, no funds):

```bash
cd template && cargo test
```

**Simulation parity tests**:

```bash
cd docs && node --test engine.test.mjs
```

## Status, honestly

- ✅ Rust template compiles to WASM — release build **293 KiB**
  (`target/wasm32-unknown-unknown/release/vouch.wasm`, pre-wasm-opt)
- ✅ **14/14 engine tests pass** against the official Ootle engine in-process
  (`cargo test`, `tari_template_test_tooling` 0.57 — no node, no faucet, no funds)
- ✅ **17/17 simulation parity tests pass** (`node --test docs/engine.test.mjs`)
  — same scenarios, numbers and refusal messages as the Rust suite
- ⬜ Not yet published to Esmeralda or mainnet (requires a funded wallet;
  publish instructions and fee estimate in `docs/MECHANISM.md`)
- ⬜ Unaudited. Keep amounts small if you publish.
- Amounts are public (vault accounting). Receipts are ordinary NFTs and could
  be transferred; the authoritative score is `credit_view` in component state.
- The simulation omits network fees and uses demo personas.

## License

MIT. Built with AI coding assistance under the submitter's direction, as the
contest rules allow; all code written fresh for the November round.
