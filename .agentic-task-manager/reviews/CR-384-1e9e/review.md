+++
id = "01a27393-886d-74e4-bdc0-67fc2cbc1e9e"
number = 384
title = "AtmProtocol: corridor 0.4 and atm's one HTTP call"
status = "approved"
tasks = ["ATM-1032"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T08:02:58Z
updated = 2026-12-14T08:11:54Z
+++

`AtmProtocol`, atm's protocol over corridor 0.4 (remote access design §5.4), in a new crate, `atm-protocol`.

**Where it lives.** A crate of its own rather than atm-common: corridor brings tokio, sha2 and rustix, and atm-common is what every crate builds on, so every crate would wait for them to compile. It holds no rule of atm's, only the types both sides share (the app's corridor client, ATM-1035, and `atm service`'s socket, ATM-1033). `docs/layered-architecture.md` now says the front ends may depend on it beside atm-lib and atm-common.

**Please check**
- **Two dependencies for your approval:** `corridor = 0.4` with its default feature off (it embeds its bridge builds, about 2 MiB each, which only the app needs: ATM-1035 turns it on there), and `base64 = 0.22`, already in the tree through Tauri, so bodies are a string in the call's JSON rather than an array of numbers. `cargo deny check`: advisories, bans, licenses and sources ok.
- **The protocol:** `NAME = "atm"`, `VERSION = 1`, `COMPATIBLE = 1` (raised with the REST API), `ENDPOINT = Endpoint::unix("~/.local/share/atm/corridor.sock")`, as agreed in the task's question. `Call::Http { method, path, headers, body }`, `Reply::Http { status, headers, body }`. Subscriptions and events are empty enums: nothing can be sent, and one read off the wire is refused.
- **Checked values, on both sides:** each type is checked when it is made and when it is read (`try_from`), so the server's handler only ever gets a request the router can take:
  - the method is one of GET, HEAD, POST, PUT, PATCH, DELETE;
  - the path is from the server's root, as the page's API URLs are: no leading slash, no whitespace, control characters, `#` or `..` parts, at most 8 KiB;
  - a header name is an HTTP token; its value has no CR, LF or NUL (no header injection), with at most 100 headers of 64 KiB together;
  - a status is 100 to 599.
- **The size limit:** corridor's frames are at most 4 MiB (`MAX_MSG` in its source; not public). A body is at most 3 MiB less 128 KiB, so with base64's third more and the largest headers and path, a call or reply stays under it (a test builds the largest of each). A body too large in base64 is refused before it is decoded. A response over the limit is ATM-1033's handler to answer (413 or 502, to decide there).
- **The design's socket paragraph** (§5.4) now says why the path is fixed (corridor sends it before knowing the platform; atm's state folder differs and can move), and that the folder is its own, not the state folder.

**Tests:** 12 unit tests: the protocol's values and corridor's documented patterns for the name and the socket path (corridor has no public check), a call and a reply round-tripping as JSON, each method, each refusal, the limits at and past each edge, and the largest call and reply fitting. Coverage 100%, clippy clean.
