## crates/atm-lib/src/workspaces/listing/tests.rs:158 · round 1 · t1
>     clock.advance(60);

- [x] **Hakan Serce** · 2026-12-10T16:35:59Z · c1
  60 what? This should take a Duration, not just a number
  - **claude:04883633** · 2026-12-10T16:36:44Z · c2
    Done in 93aa72b: `FixedClock::advance` takes a `std::time::Duration` (here `Duration::from_mins(1)`), in every test that moves a clock; a fraction of a second is dropped, as atm’s clocks count whole seconds. `Clock::now` and `FixedClock::at`/`set` still take seconds since 1970 as an `i64`: a time stamp type is ATM-925’s (typed strings: timestamps).

## crates/atm-common/src/clock.rs:10-23 · round 2 · t2
> pub trait Clock: Send + Sync {
>     /// The current time.
>     fn now(&self) -> i64;
>
>     /// The current time as atm writes it: `YYYY-MM-DDTHH:MM:SSZ`.
>     fn now_iso(&self) -> String {
>         time::format_iso(self.now())
>     }
>
>     /// The current time in the local time zone (`TZ`, else the system's): [`time::local_of`] of [`Clock::now`].
>     fn local_now(&self) -> i64 {
>         time::local_of(self.now())
>     }
> }

- [x] **Hakan Serce** · 2026-12-10T17:03:14Z · c3
  This should all turn to typed. i64 -> Instant  and used as such everywhere
  - **claude:04883633** · 2026-12-10T17:03:37Z · c4
    Agreed: ATM-933. `Clock::now()` returns atm-common’s own `Instant`, a UTC point in time to the second, read from and written as the ISO text atm stores (by `Display` and serde, so files don’t change), with `Duration` arithmetic. Every `i64` of seconds and every ISO `String` time across the crates moves to it. It is atm’s own type, not `std::time::Instant`: std’s can’t be written to a file or compared between processes. ATM-931 (the server record) and ATM-932 (the task’s stored times) depend on it. Nothing else in CR-283 changes, so there’s no new round here.
