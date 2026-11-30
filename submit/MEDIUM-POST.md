# Medium announcement — paste into medium.com (free account → "Write a story")

TITLE:
Vouch: lending with a portable credit history — my entry for the Tari November Build Contest

BODY (paste below this line — Medium auto-links bare URLs; bold the lines marked **like this**):

---

Banks say no. Your on-chain history says yes.

That's the pitch for **Vouch**, the peer-to-peer lending app I'm submitting to the
Tari November Build Contest (theme: MVP).

**What it is**

Vouch is a lending market where the borrower's repayment history *is* the collateral.
A lender opens a funded offer — principal, total repay, duration, collateral. A borrower
accepts it with collateral, or — once their history earns them a credit tier — with none
at all.

The rules are enforced by the chain, not a company:

• Repay on time → a CreditReceipt NFT mints, your tier rises, and unsecured borrowing
  opens up at tier × 10 TARI.
• Miss the deadline → the lender keeps the collateral plus everything repaid so far,
  and your tier drops.
• No bank, no underwriter, no admin: the component is ownerless (OwnerRule::None),
  and every payout path was fixed before the money moved.

**What I built**

• A Rust Ootle template (tari_template_lib 0.42) compiling to a 293 KiB release WASM
• 14/14 engine tests on the official Ootle engine — in-process, no node, no faucet needed
• A walletless browser demo anyone can click through in 60 seconds, with a one-click
  "judge scenario" board, a guided tour, and a live view of the 704-line Rust source
• 17/17 simulation parity tests — the demo runs the exact same scenarios, numbers and
  refusal messages as the Rust suite

**Try it (no wallet, no setup):**

Demo: https://vouch-ashy-sigma.vercel.app

Code (MIT): https://github.com/giwamuhammed85-png/vouch

Contest thread: https://community.tari.com/t/november-build-contest-thread-mvp/520

**Honest notes:** the template is not yet published to Esmeralda or mainnet (that needs
a funded wallet); the default judge path is the simulation plus the in-process engine
tests. It's unaudited, and the credit score is keyed per public key — sybil resistance
is the known v1 limitation, documented rather than hidden. Built with AI coding
assistance under my direction, as the contest allows.

Feedback welcome — especially from lenders: is tier × 10 TARI the right unsecured curve?

#Tari #Ootle #MVP

---

After publishing: click Share → Copy link → paste that URL back here.
