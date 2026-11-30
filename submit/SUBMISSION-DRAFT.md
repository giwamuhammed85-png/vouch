# Vouch — forum submission draft (Tari November Build Contest: MVP)

> **STATUS: draft.** Replace `[BRACKETS]` with the final links before posting.
> One post per submission, per the rules. Edit-able for ~24h after posting.

---

**Vouch — lending with a portable credit history on Tari Ootle**

**Code (MIT):** [https://github.com/giwamuhammed85-png/vouch](https://github.com/giwamuhammed85-png/vouch)

**MVP app (live demo, no wallet needed):** [https://giwamuhammed85-png.github.io/vouch/](https://giwamuhammed85-png.github.io/vouch/)

**Tari payment address:** `1215xczki5YP7PsH1iyRaLV9BLcaByBiYL444oKU91REyGhzfKGWEsypTBEgu97nS1JefXjuWvqha9nNysyE3YYdQb3`

**Announcement:** [BLUESKY / REDDIT / MEDIUM / YOUTUBE LINK — one of these four is required]

**What it is**

Vouch is peer-to-peer lending where the borrower's repayment history *is* the collateral. A lender opens a funded offer (principal, total repay, duration, collateral). A borrower accepts it with collateral — or, once their history earns them a credit tier, with none at all: unsecured capacity is `tier × 10 TARI`, and a tier is only built by settled loans. Every settlement mints a CreditReceipt NFT and raises the tier; every default costs one and hands the lender the collateral plus everything repaid so far. There is no bank, no underwriter and no platform: the component is ownerless (`OwnerRule::None`) and every payout path was fixed before the money moved.

**Why it is not a reskin**

- vs **Stake** (private goal staking): that locks money against a personal goal — Vouch moves principal against a repayment schedule with interest, and keeps a per-key credit record.
- vs the four **ROSCA/ajo entries**: circles rotate a pot among savers; Vouch prices risk, charges interest and lends to people who are not in your circle.
- vs **CapPurse / Allowance**: those cap *spending* of money you already gave an agent; Vouch is credit — money that must be paid back, with a score that survives the loan.
- vs **Ootle Escrow / RentVault / OotleEscrow**: escrow holds funds for a bilateral event; Vouch has amortised state over epochs (deadline, partial repayments, mid-flight lender collections, default after deadline) and minted credit.
- Nothing in the November thread (40+ entries surveyed) does lending, interest, or credit building.

**The rules the chain enforces (all covered by tests)**

- Overpayment is rejected (`overpayment rejected: pay at most the remaining amount`) — no accidental stranding of funds.
- Repayment window and default path are exact complements: repay while `epoch ≤ deadline`, default only after.
- Unsecured acceptance requires `tier ≥ 1` AND `principal ≤ tier × 10 TARI`, checked at acceptance, in that order after the offer's own gates.
- `settle` is permissionless once `remaining == 0` and can only route money to the destinations stored at creation; `collect` is lender-only; `cancel` is lender-only and impossible after the offer is taken.
- Vault invariant (asserted in every lifecycle test): `balance = Σ open principals + Σ active (collateral + uncollected)`; vault ends exactly zero after mixed settled/defaulted/cancelled runs.
- CreditReceipts can only be minted by the component (`mintable(rule!(component(addr)), UpdateRule::Locked)`).

**What's included and tested**

- Rust template (`tari_template_lib` 0.42) compiled to WASM.
- **14 engine tests** on the official Ootle engine in-process via `tari_template_test_tooling` 0.57 — no node, no faucet, no funds needed (`cargo test` in `template/`).
- Walletless browser MVP: three personas (lender / borrower / stranger), live offer book, loan actions, consensus-epoch control, credit profiles with receipts, and a transaction log where every line is the Ootle call the click maps to. A guided demo walks secured loan → mid-flight collection → settlement + receipt → unsecured loan → default → tier drop in ~20 seconds.
- **17 simulation parity tests** (`node --test web/engine.test.mjs`) running the same scenarios, numbers and refusal messages as the Rust engine tests.
- `docs/MECHANISM.md`: state machine, money-flow invariant table, 13-case threat matrix, honest v1 limitations.

**Honest notes**

- The template is not yet published to Esmeralda or mainnet (needs a funded wallet); the default judge path is the simulation + the in-process engine tests, same as many entries this month.
- Unaudited. Amounts are public (vault accounting). The score is keyed per public key — sybil (fresh key = fresh score) is the known v1 limitation and is documented, not hidden.
- Built with AI coding assistance under the submitter's direction, as the rules allow. All code written fresh for the November round.

**Feedback welcome** — especially from lenders: is `tier × 10 TARI` the right unsecured curve, and should v2 add per-epoch accrual or over-collateralisation?

---

### Checklist before posting (rules of thread #520)

- [ ] GitHub repo public, MIT license visible
- [ ] GitHub Pages deployed from `web/` (site loads with demo)
- [ ] Tari payment address (from a wallet you control)
- [ ] Announcement on **Bluesky, Reddit, Medium, or YouTube** (required this month)
- [ ] **ONE post** in the contest thread with all five items
- [ ] Post before **Dec 1, 00:00 UTC** (= 01:00 Abuja tonight)
