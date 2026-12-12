## crates/atm-api/src/lib.rs:43-46 · round 1 · t1
>     port: u16,
>     version: String,
>     build: String,
>     home: String,

- [x] **Hakan Serce** · 2026-12-10T18:50:27Z · c1
  these fields repeat in 3 structs, should we just have ServerIdentity here and elsewhere for these?
  - **claude:04883633** · 2026-12-10T18:50:42Z · c2
    Yes. One `ServerIdentity` (`pid`, `port`, `version`, `build`, `home`; the old per-project server’s `folder` stays as an optional field). `ServerRecord` would be that identity flattened in (`#[serde(flatten)] server: ServerIdentity`) plus what only the record says (`plugin_root`, `started_at`). `ServerFacts` would hold its `ServerIdentity` instead of repeating port, version, build and home. This makes `port` required in a whoami answer too, which every atm server since the shared server sends. One visible effect: in `server.json`, `home` would come before `plugin_root` (readers go by name). An agent is editing `server_record.rs` right now for ATM-935 (moving the lenient readers into a shared module), so I will do this as soon as it finishes, then record a round here.
  - **claude:04883633** · 2026-12-10T19:19:14Z · c5
    Done in f917946 (round 2): one `ServerIdentity`, held whole by `ServerFacts` and flattened into `ServerRecord` beside `plugin_root` and `started_at`. Its port is required now; an old per-project server that answered whoami without one gets the port it was asked on. Round 2 also shows baedc7c (ATM-935), because atm kept the range whole; that commit is reviewed in CR-294, so only f917946 belongs to this review.

## crates/atm-common/src/server_record.rs:17-34 · round 1 · t2
>     pub pid: u32,
>     /// The port it listens on, on localhost.
>     pub port: u16,
>     /// The version of the dashboard it serves (atm's).
>     #[serde(
>         default,
>         deserialize_with = "lenient",
>         skip_serializing_if = "Option::is_none"
>     )]
>     pub version: Option<String>,
>     /// The build of that dashboard: it changes when the dashboard is rebuilt.
>     #[serde(
>         default,
>         deserialize_with = "lenient",
>         skip_serializing_if = "Option::is_none"
>     )]
>     pub build: Option<String>,
>     /// The program serving, as atm shows a path: another install's server isn't this one's to restart.

- [x] **Hakan Serce** · 2026-12-10T18:51:57Z · c3
  same here
  - **claude:04883633** · 2026-12-10T18:52:01Z · c4
    Yes, the same change: `ServerRecord` becomes the server’s `ServerIdentity` (flattened, so the file keeps its flat shape) plus `plugin_root` and `started_at`, with no field repeated. I will do it together with c1 once the ATM-935 agent is out of this file.
