# ADR-010: Documents import CompMD packs from a registry when they are viewed

- **Status:** proposed, 2026-11-27; replaces R4 and R5 of [compmd-rendering-design.md](../compmd-rendering-design.md)
  (and §3c's "the Mermaid pack is the only one"); builds on [ADR-006](ADR-006-compmd-0-7-bundle-one-build-for-both-hosts.md)
- **Decided by:** Hakan Serce ("the whole point of CompMD is giving the user freedom to build or reuse components",
  ATM-783)
- **Context:** ATM-783; CompMD 0.11.0 as published: `@compmd/registry` (its README: the policy before any download,
  the checks, who fetches, the proxy, the cache), `@compmd/sandbox` (the trust levels, the strict frame's policy and
  runtime, "What a browser can't stop"), `@compmd/vite` (`registries`, `fetch`, `maxPackSize`), the crates
  `compmd-host` (`Store`, `FolderStore`, `respond`) and `tauri-plugin-compmd`; CompMD's inbox item CMD:IN-5;
  [security-architecture.md](../security-architecture.md) I11, I13 and I26

## Problem

atm renders three kinds of text with CompMD: task text, review comments and the project's documents in the viewer.
Today a document can use only the packs atm bundles at build time (`dashboard/compmd.config.json`: Mermaid, ambient)
with `imports: "listed"`; any other pack is refused (F026) and shows its fallback. Adding a pack means a new atm
release. R4 ("nothing leaves localhost … no pack downloads") and R5 ("the only code that runs for it is atm's choice")
decided that in T-284, before CompMD had a way to do better.

CompMD's point is that a document's author picks the components: `@comp-markdown/wireframe`, a card or gallery pack,
or one of their own on npm. CompMD 0.11.0 has the machinery for a host that shows documents _others_ write, which is
atm's case (the authors are agents, collaborators, merged pull requests):

- **The trust level is the host's, never the document's** (`HostComponent.trust`, from the host's configuration).
- **A strict frame confines a pack's code to its box:** an opaque origin; `default-src 'none'`, `frame-src 'none'`,
  `worker-src 'none'`, `form-action 'none'`; images only `data:` and `blob:`; the module loaded as checked code (a
  `blob:` module, or by URL with `<script integrity>`); WebRTC's constructors (`RTCPeerConnection`, `RTCDataChannel`
  and six more) redefined as non-configurable `undefined` before any component loads, so no CSP gap and no fresh realm
  gives them back; no `host` API; every message from the frame checked against one table, a `link` through `safeUrl`.
- **`@compmd/registry` resolves a document's packs with the host's policy first:** a refused pack or one past the size
  cap (10 MB unpacked by default) is never asked for; each tarball is fetched only from its registry's origin, bounded
  while it downloads and unpacks, checked against the registry's `dist.integrity` and the import's pinned
  `integrity`, and only its text files are kept (no links, nothing that leaves the package).
- **`fetch: "host"`:** the page reaches registries only through a proxy on its own origin, which passes on nothing of
  the reader's request, so a registry learns a pack's name and version and never the document or who reads it.

What's missing is on the Rust side: `compmd-host` keeps and serves packs fetched later (`Store`, `FolderStore`,
`respond`) but has nothing that fetches them, and `tauri-plugin-compmd` has no registry route. The JavaScript proxy
(`registryProxy`) runs in Node or a worker, not in `atm serve` or the app. Asked for in CompMD's inbox (CMD:IN-5).

## Decision

1. **Documents may import packs from a registry**, in all three places atm renders them, when the user hasn't turned
   it off (5). npm's registry by default (`{"*": "https://registry.npmjs.org/"}`); the bundled packs (Mermaid) stay
   bundled and ambient, and come first.
2. **A registry pack is always strict.** Never permissive, never trusted, whatever the document or the pack says; a
   pack that only works permissive shows its fallback. The page renders in host mode as today (ADR-006), each strict
   use in its own frame.
3. **Only atm reaches the registry (`fetch: "host"`):** never the reader's browser or webview. Under `atm serve`, the
   proxy is a route on its own origin (beside `/assets/compmd/<version>/compmd/`); in the app, whose page is on
   Tauri's origin, the page's resolver reaches atm through a `Registry` of atm's own (`@compmd/registry`'s interface:
   `versions`, `tarball`) over the app's scheme, or through CompMD's route once `tauri-plugin-compmd` has it. One Rust
   implementation serves both: CompMD's (CMD:IN-5) if it lands, else atm's own, keeping every rule of
   `registryProxy` (the metadata's tarball URLs rewritten, tarballs only from the registry's origin, no credentials,
   nothing of the reader's request passed on, bounded).
4. **Releases are kept on the user's disk, in the state folder** (a `FolderStore`), each checked before it is kept,
   and served through `respond` as bundled packs are. One copy for every page, project and restart, and for offline: a
   release once fetched never needs the network again. The page's own cache (`defaultCache`) stays in front of it.
5. **A user switch turns registry packs off** (offline, a company network, a cautious user): a per-user setting, the
   dashboard's and the CLI's, read by `atm serve` and the app. Off, nothing is fetched, nothing kept is removed, and an
   import of a pack that isn't bundled shows its fallback, with the processor's F026 saying why in the diagnostics
   agents read.
6. **The rest of R4 and R5 stays:** no remote data and no remote images without the reader's answer (CompMD's
   `loadData` and `ImageGate`, which atm doesn't enable: they stay refused), no component defined in the text runs
   (`packComponents`), no `host:` data but the task's own, no raw HTML beyond the allowlist, inputs change nothing.

R4 becomes: **Nothing leaves localhost but a pack's name and version, from atm to the registries the user
configured, when a document imports a pack atm doesn't have and the user hasn't turned it off.** R5 becomes: **The
only code that runs for a text is CompMD, the packs atm bundles, and registry packs in strict frames.**

## Threats weighed

| Threat                                                                                       | Answer                                                                                                                                                                                 |
| -------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Text chooses code that runs on the reader's machine                                          | It runs strict: in its box, with its params, no network, no host API, no frames or workers. This is CompMD's design for documents others write                                         |
| A strict frame reaches the network through WebRTC, which no CSP covers                       | CompMD's frame runtime removes the constructors before any component loads (checked in its 0.11.0 build)                                                                               |
| A malicious or hijacked pack is published                                                    | The integrity checks prove only that the registry served what was published; the frame is the boundary, as for the first row. A document can pin `integrity`                           |
| The registry learns who reads which document                                                 | Only atm fetches; the registry sees atm's request for a name and version, once per release (4)                                                                                         |
| A pack's publisher learns that a document was opened, from npm's per-version download counts | Remains: a slow, public signal, once per release per machine. Noted in CMD:IN-5 for CompMD's registry companion                                                                        |
| A pack spins and freezes the page                                                            | Remains in WebKit (the app on macOS, Safari), which runs frames in the page's process and can't stop one; Chrome stops it (W118). The user can reload, and turn registry packs off (5) |
| A huge pack, or a tarball bomb                                                               | The size cap before download, bounded downloads and unpacking (CompMD 0.11.0)                                                                                                          |
| Offline, or the registry is down                                                             | Kept releases render; others show their fallback (R1)                                                                                                                                  |
| Text fills the disk by importing many packs                                                  | Each release is capped; the state folder's store gets a total cap and drops the least recently used (implementation, below)                                                            |

## Alternatives considered

- **Keep build-time packs only** (today). Safe, but every pack costs an atm release, and a user can't use their own.
  Rejected: it defeats CompMD's purpose, and CompMD already contains what R4 and R5 feared.
- **Packs the user installs** (`atm compmd pack add …`), fetched once into the state folder, with text using only
  those. Proposed first in ATM-783's discussion. It keeps text from choosing code at all, but the strict frame already
  makes that choice harmless, and it puts a step between a document and its rendering that CompMD's model doesn't
  have. Kept as a possible policy, not the default: the switch (5) could become "off / listed / any".
- **`fetch: "direct"`, the reader's browser fetching from npm**, with the page's CSP opened to it. Rejected: the
  registry learns the reader's address and the documents' imports, and the page's policy loosens.
- **Permissive registry packs** (network to their own origins). Rejected: that is remote data at view time, which
  stays behind the reader's answer (6).

## Implementation (tasks to create when this is accepted)

1. CompMD 0.11.0: the packages and crates bumped together (`packFiles` replaces `packImages`; the frames speak protocol
   version 4), with its notes in the security doc, as for 0.10.0.
2. The registry fetcher, proxy and store in Rust, for both hosts: CompMD's if CMD:IN-5 lands, else atm's own in its own
   crate (it is atm's first network client; the layer rule decides where it sits, ADR-003 §4), with the store's total
   cap. Unit tests for each refusal: an unknown scope, past the cap, a bad integrity, a tarball from another origin, a
   path leaving the package, a link.
3. `atm serve`: the proxy route and the store behind `respond`; the app: its `Registry` over its scheme (or CompMD's
   route). The CLI suite and the app's tests for the routes and their refusals.
4. The dashboard: `resolvePacks` before processing, packs pending meanwhile (spec §6.4), registry packs strict, the
   bundled ones first; the switch read from atm. Unit tests (a pack resolved, pending, refused, off) and an e2e flow
   on the `tasksServer` fixture with a local registry (no request leaves localhost in tests).
5. The switch: the per-user setting, its CLI command and the dashboard's settings entry.
6. `docs/agent/` and the CompMD guide atm ships (`atm docs compmd`): agents may import packs; strict only; what shows
   when it's off. Then the agent sandbox run, or the written skill review (security doc §3.3).
7. `docs/security-architecture.md`: the new entry point (the proxy route), atm's first outbound requests, I11 and I26
   rewritten, the threats above in the threat model; `compmd-rendering-design.md`'s R4, R5 and §3c pointing here.

Tasks 2 to 5 depend on 1; 3 depends on 2; 6 and 7 go in the same release as 3 and 4.

## Consequences

- atm makes outbound requests for the first time: to the configured registries only, for a pack's name and version,
  from `atm serve` or the app, never from the page.
- A document's rendering can wait for the network the first time it imports a pack; it shows the pack's uses as
  loading, then the drawing or the fallback (30 s at most).
- The user's state folder grows by the packs their documents import, up to the store's cap.
- Agents can write richer task text and documents (wireframes, cards, galleries) without an atm release.
