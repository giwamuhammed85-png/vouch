# Setup checklist — do these 3 in your browser, then paste results to me

**Deadline: tonight Dec 1, 00:00 UTC = 01:00 AM (Abuja).** We have ~8 hours — relax, this is ~15 min of work.

---

## 1️⃣ GitHub (code hosting + demo hosting) — ~6 min

1. **Sign up:** https://github.com/signup (username, email, password — verify email)
2. **Create the repo:** https://github.com/new
   - Repository name: `vouch`
   - Visibility: **Public** (rules require it)
   - **Do NOT** check "Add a README" or .gitignore (I'm pushing the full code)
   - Create repository
3. **Generate a push token:**
   - Avatar (top right) → **Settings** → left sidebar **Developer settings**
   - **Personal access tokens → Tokens (classic) → Generate new token (classic)**
   - Note: `vouch-push` · Expiration: **7 days** is fine
   - Scopes: check **`repo`** (the whole top block) — nothing else
   - **Generate token** → copy the `ghp_...` string (shown ONCE)
4. **Paste the token + your GitHub username here in chat.**

   ⚠️ You can revoke it right after we push (Settings → Developer settings →
   delete the token) — I'll remind you.

## 2️⃣ Tari wallet (required: payment address for winnings) — ~6 min

**Option A — Sapient (Chrome extension, made by the Tari community):**
1. Chrome/Brave/Edge → install: https://chromewebstore.google.com/detail/tari-ootle-wallet/demkeckolenopkgnfbnpflkpbbdhpgkl
2. Open it → **Create new wallet** → write down the recovery phrase (keep it safe!)
3. Find your **receive address** — it starts with `12...` (long base58 string)
4. **Paste the address here in chat.**

**Option B — Tari Universe app:** download from https://www.tari.com → create
wallet → copy the `12...` XTM receive address.

(Both work. Sapient is faster. The address looks like:
`12AkA1PP1qJUYK48GnfnmjsRcMqkou8XTVjSxF3vjBtf8BbLmLQsAkKz...`)

## 3️⃣ Bluesky (required announcement) — ~4 min

1. Get the app (iOS/Android) or https://bsky.social → **Create account**
   (handle like `yourname.bsky.social`, email verify)
2. **Don't post yet** — I'll hand you the final text with the live GitHub
   Pages link in it the moment the site is deployed. Just have the account ready.

---

## What happens after you paste the token + address

1. I push the full repo to `github.com/<you>/vouch` (2 commits, clean history)
2. You flip on GitHub Pages (I'll give you the exact click path — 3 clicks)
3. Site goes live at `https://<you>.github.io/vouch/` → I verify it loads
4. I finalize the Bluesky post text → you post → copy the post link
5. I fill all 4 links + your address into the forum draft → you post the ONE
   submission reply on community.tari.com
6. Done hours before deadline 🎉
