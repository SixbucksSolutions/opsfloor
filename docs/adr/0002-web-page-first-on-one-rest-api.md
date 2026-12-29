# 0002: A web page first, on one REST API that a native client can use later

**Status: Accepted.** Terry, 2026-12-29.

**Why.** Terry: "I think a web UI is plenty for MVP". He likes the new native apps in Rust, "but I think that just slows down MVP".
His order: "Use the web UI to get the backend API in good shape then create a fast af native GUI client".

**Decision.**
- The MVP is a web page.
- The page MUST use only the public REST API, with no private shortcut, so that a native client replaces the page and not the
  back end.
- The API MUST have a documented schema with a version.
- The native Windows client starts after the API has held still for a few weeks of real use (`#0016`).
