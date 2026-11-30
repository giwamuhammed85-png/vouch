# Social announcement drafts (one platform required: Bluesky / Reddit / Medium / YouTube)

Pick ONE, post it publicly, then link it in the forum submission.

## Bluesky (shortest path — account takes ~2 minutes)

> 🧵 I built **Vouch** for the Tari November Build Contest: P2P lending on the
> Ootle where your repayment history *is* your collateral. Repay a loan →
> tier goes up → unlock bigger unsecured loans. Default → tier drops, lender
> keeps the collateral. Ownerless contract, 14 engine tests green.
>
> 🔗 demo + code: [github.io/vouch link]
> #Tari #Ootle #Web3 #MVP

## Reddit r/tari (title + body)

**Title:** Vouch — lending with a portable credit history on Tari Ootle (November MVP entry)

**Body:**

> Hey r/tari — my November Build Contest (MVP) entry is live.
>
> **Vouch** is peer-to-peer lending where the borrower's repayment history is
> the collateral: secured loans first, then unsecured capacity that scales
> with an on-chain tier (`tier × 10 TARI`), built by settlements and spent by
> defaults. Lenders get interest + collateral; borrowers get a credit record
> that follows their key.
>
> - Live walletless demo (no wallet, no faucet): [link]
> - Code (MIT): [github link]
> - Rust template + 14 official-engine tests + 15 simulation parity tests
> - Honest limits documented (not published on-chain yet, unaudited, public amounts)
>
> Feedback welcome — especially on the unsecured curve.

## Medium (if you prefer a longer read)

Title: **Vouch: what a loan looks like when the chain keeps the score**
Outline:
1. The problem: escrow everywhere, credit nowhere (40+ November entries, zero lenders)
2. The mechanism: offers, epochs, collateral, the exact-complement window
3. The credit line: `tier = settled − defaults`, `unsecured = tier × 10 TARI`
4. The vault invariant and what the 14 engine tests actually prove
5. Honest v1 limits + what v2 would need (accrual, oracles, sybil resistance)

## Submission post template (forum thread #520)

See `docs/SUBMISSION-DRAFT.md` — fill the `[BRACKETS]` and post as ONE reply.
