+++
id = "01a273ae-2531-729e-8e14-587b5ea6af59"
number = 386
title = "atm service serves corridor's socket, each call to its REST router"
status = "approved"
tasks = ["ATM-1033"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T08:32:02Z
updated = 2026-12-14T08:35:31Z
+++

`atm service` serves corridor's socket and hands each call to its own REST router ([remote access](docs/remote-access-design.md) §5.4, I39).

**What it does**
- On Linux and macOS, the server opens `~/.local/share/atm/corridor.sock` beside its port and removes it when it stops, if it is still its own (compared by inode). Only the server of the platform's state folder does this. A server with `ATM_STATE_DIR` or `ATM_HOME` set, such as the tests' or the CLI suite's, opens none, since the fixed path can't follow a moved state folder.
- The socket is 0600, and its folder `~/.local/share/atm` is made 0700. That folder is atm's alone and separate from the state folder (`com.solo-swe.atm`).
- **A file already in its place:**
  - a stale socket, with nothing answering on it (a crash), is replaced;
  - a live socket, or anything that isn't a socket, is left alone, and no socket is served.
  - Either way the reason goes to the service's log, and the server still serves its port.
- **Each `Call::Http` becomes a request to the same `serve_request`, in-process, as from the server's own page:**
  - its Host is `localhost:<port>`, its `Origin` is that, and this start's session token is filled in;
  - the caller's own Host, `Origin`, `X-Atm-Session`, `Sec-Fetch-Site`, `Content-Length` and `Transfer-Encoding` are dropped;
  - so every route decides it with its own checks (I10, I11), as the machine's user.
  - The response goes back whole. Headers that aren't text are left out, and a body over `MAX_BODY` is refused as `too_large`. A request the router can't be given (a path or header value `http` refuses) is `bad_request`.
  - Subscriptions and byte streams are corridor's default `unsupported` (ATM-1048 adds subscriptions).

**Please check**
- **Which requests the socket reaches.** It reaches the whole router, not only `api/`: the page, `/assets/` (CompMD's registry proxy too) and whoami. That is the design's "the routes stay the only implementation". The caller is the SSH user, who could run atm there anyway. I can narrow it to `api/` and `__atm/` if you prefer.
- **`MAX_BODY` (about 2.9 MiB).** A very large project's tasks could exceed it and be refused as `too_large` rather than carried. For now that is reported, not split. A follow-up could page it, or move such reads to a byte stream.
- **macOS CI.** The `Local`-transport integration test passes on Linux with corridor's default features off, so its bridge didn't need the embedded Linux builds here. macOS CI will show whether it does there.

**Code**
- **atm-api `corridor_link.rs`** holds the rules and the handler, unit-tested:
  - where the socket is and which server opens it (`socket_path`, `served_socket`, `open_beside`, which logs a failure and goes on);
  - what is in its place and what to do about it (`SocketFile::of`, `SocketPlan::for_file`);
  - `CorridorLink::answer`.
- **atm-api `corridor_socket.rs`** is the adapter (in `floors.json`'s allowlist): only the system calls. It makes the folder and the socket owner-only, binds, serves with `corridor::remote::serve` on tokio, removes its own, and implements `Handle<AtmProtocol>`. `server.rs` adds four lines for it.
- **atm-common** gains `home::is_platform_state_dir`, which `legacy_folder_of` now uses too: the same rule, named.
- **Docs:**
  - `security-architecture.md`: the actor, B9, B10 and I39;
  - `multi-project-api.md` §1: a line on calls over corridor;
  - the design's §5.4: no "unless asked" switch was built; tests use a home folder of their own.

**Tests**
- **Unit, on a memory runtime:**
  - a read reaches its route with its status, headers and body, and an unchanged one gets 304 (`If-None-Match`), HEAD included;
  - a change is made as from the server's own page even when the caller forges its Origin, Host, token, `Sec-Fetch-Site` and `Content-Length`; `If-Match` and the body reach the route, and a stale revision gets the route's 409;
  - refused changes get the same status and body as over HTTP: 404 unknown workspace, 400 not JSON, 415 not said to be JSON, 405;
  - a request that can't be made is `bad_request`;
  - a response at `MAX_BODY` is carried and one over it is `too_large`; a header that isn't text is left out;
  - the socket's path and which server serves it, opened with its own handler, and a server that can't open it serving on;
  - each file found in its place, and only a socket asked whether it answers.
- **Integration:**
  - the socket's and folder's modes; a stale socket replaced; a live one and a plain file left alone; only its own removed on close;
  - the server of the platform's state folder opening it, and a second one finding it taken;
  - a whoami call over corridor's `Local` transport, through the socket, answered by the router.

Clippy is clean.
