# 0008: OpsFloor listens on the laptop alone until it has a sign-in

**Status: Accepted.** The architect proposed it on 2026-12-29, and Terry accepted it on 2026-12-29. Terry wants a "login-with-google-auth protected REST API", and has not said when.

**Decision.**
- The MVP listens on localhost, with no Google sign-in.
- It MUST still refuse other websites and other machines. The page can give orders to agents, so any site that Terry opens in the
  same browser is a risk.
- Google sign-in comes before OpsFloor leaves the laptop (`#0015`). Cloudflare Access is the first idea: swimcoach already sits
  behind it, it can sign people in with Google, and OpsFloor would store no password.
