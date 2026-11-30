# FINAL FORUM POST — paste into community.tari.com/t/november-build-contest-thread-mvp/520

Rules: ONE post only. Post as a reply to the thread. You can edit for ~24h after.
(Only the ANNOUNCEMENT line still needs your Bluesky link before you post.)

---8<--- copy everything between the markers ---8<---

**Vouch — lending with a portable credit history on Tari Ootle**

**Code (MIT):** [https://github.com/giwamuhammed85-png/vouch](https://github.com/giwamuhammed85-png/vouch)

**MVP app (live demo, no wallet needed):** [https://giwamuhammed85-png.github.io/vouch/](https://giwamuhammed85-png.github.io/vouch/)

**Tari payment address:** `1215xczki5YP7PsH1iyRaLV9BLcaByBiYL444oKU91REyGhzfKGWEsypTBEgu97nS1JefXjuWvqha9nNysyE3YYdQb3`

**Announcement:** [PASTE YOUR BLUESKY POST LINK HERE]

**What it is**

Vouch is peer-to-peer lending where the borrower's repayment history *is* the collateral. A lender opens a funded offer (principal, total repay, duration, collateral). A borrower accepts it with collateral — or, once their history earns them a credit tier, with none at all: unsecured capacity is `tier × 10 TARI`, and a tier is only built by settled loans. Every settlement mints a CreditReceipt NFT and raises the tier; every default costs one and hands the lender the collateral plus everything repaid so far. There is no bank, no underwriter and no platform: the component is ownerless (`OwnerRule::None`) and every payout path was fixed before the money moved.

**Why it is not a reskin**

- vs **Stake** (private goal staking): that locks money against a personal goal — Vouch moves principal against a repayment schedule with interest and keeps a per-key credit record.
- vs the **ROSCA/ajo entries**: circles rotate a pot among savers; Vouch prices risk, charges interest and lends to people who are not in your circle.
- vs **CapPurse / Allowance**: those cap *spending* of money you already gave an agent; Vouch is credit — money that must be paid back, with a score that survives the loan.
- vs **Ootle Escrow / OotleEscrow / RentVault**: escrow holds funds for a bilateral event; Vouch has amortised state over epochs (deadline, partial repayments, mid-flight lender collections, default after deadline) and minted credit.
- Nothing in the November thread does lending, interest, or credit building — the primitive every lending market is missing.

**Rules the chain enforces (all covered by tests)**

- Overpayment is rejected (`overpayment rejected: pay at most the remaining amount`) — no accidental stranding of funds.
- Repayment window and default path are exact complements: repay while `epoch ≤ deadline`, default only after.
- Unsecured acceptance requires `tier ≥ 1` AND `principal ≤ tier × 10 TARI`, checked at acceptance.
- `settle` is permissionless once `remaining == 0` and can only route money to destinations stored at creation; `collect` is lender-only; `cancel` is lender-only and impossible after the offer is taken.
- Vault invariant (asserted in every lifecycle test): `balance = Σ open principals + Σ active (collateral + uncollected)`; the vault ends exactly zero after mixed settled/defaulted/cancelled runs.
- CreditReceipts can only be minted by the component (`mintable(rule!(component(addr)), UpdateRule::Locked)`).

**What's included and tested**

- Rust template (`tari_template_lib` 0.42) compiling to a 293 KiB release WASM.
- **14/14 engine tests** on the official Ootle engine in-process via `tari_template_test_tooling` 0.57 — no node, no faucet, no funds needed (`cargo test` in `template/`).
- Walletless browser MVP: three personas (lender / borrower / stranger), live offer book, loan actions, consensus-epoch control, credit profiles with receipts, a transaction log where every line is the Ootle call the click maps to, a one-click **judge scenario** (seeded board with a collectable loan, a defaultable loan, open secured + unsecured offers), and an in-app view of the full 704-line `lib.rs` blueprint.
- **17/17 simulation parity tests** (`node --test docs/engine.test.mjs`) running the same scenarios, numbers and refusal messages as the Rust suite.
- `docs/MECHANISM.md`: state machine, money-flow invariant table, 13-case threat matrix, honest v1 limitations.

**Honest notes**

- The template is not yet published to Esmeralda or mainnet (needs a funded wallet); the default judge path is the simulation plus the in-process engine tests, same as several entries this month.
- Unaudited. Amounts are public (vault accounting). The score is keyed per public key — sybil (fresh key = fresh score) is the known v1 limitation and is documented, not hidden.
- Built with AI coding assistance under the submitter's direction, as the rules allow. All code written fresh for the November round.

**Feedback welcome** — especially from lenders: is `tier × 10 TARI` the right unsecured curve, and should v2 add per-epoch accrual or over-collateralisation?

---8<--- end ---8<---
