+++
id = "01a2741a-a0f6-7423-adfe-ded0d04c7d72"
number = 391
title = "The Add machine dialog"
status = "approved"
tasks = ["ATM-1037"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T10:30:31Z
updated = 2026-12-14T16:13:37Z
+++

**Rounds 2 and 3** fix only the first round's tests: svelte-check found two type errors in them. The e2e fixture now answers `add_machine` where it answers `install_update`, as an awaited command, and a component test types the suggestions' buttons as `HTMLElement`. Round 3 repeats round 2's range only to put this summary back: a round's summary replaces the review's.

The Add machine dialog ([remote projects](docs/remote-projects-design.md) §3.2, §3.3), in the app only, opened from a new *Machines* heading on the Workspaces screen (ATM-1042 lists the machines there). The test report, with screenshots of each step and failure in both themes: [docs/test-reports/ATM-1037/report.md](docs/test-reports/ATM-1037/report.md).

## What to check

- **atm-lib `remote.rs`**: `LinkState` gets `host_key_changed`, `auth_failed`, `unsupported_platform` and `install_failed`, from corridor's errors, each with words saying what to do. Before, they were `failed` with corridor's own message. `add_machine`'s error carries the same words, through `call_failure`.
- **atm-lib `machines/suggestions.rs`**: `ssh_config_hosts` reads only the `Host` lines of `~/.ssh/config`, leaving out patterns, negations and anything starting with `-`, with at most 64 hosts. `Machines::suggestions` reads the first 256 KiB from the environment's home folder and leaves out hosts already added. A missing file, or one that isn't text, gives none.
- **The app**: the `machine_suggestions` command, its capability and its I27 row in `docs/security-architecture.md`.
- **The dashboard**:
  - `api/machines.ts` gives the suggestions 300 ms, then drops them, as §3.2 asks.
  - `add-machine.ts` holds the rules: the form checked early, the suggestions matched, each state's view.
  - `machines/AddMachineDialog.svelte` holds the steps: connecting, installing with its progress, the Tailscale approval, a new host key to trust, added with its name editable, and each failure with *Try again*.
- **Tests**:
  - atm-lib's `remote` and `machines` tests;
  - the app's `the_hosts_of_the_users_ssh_config_are_suggested`;
  - `add-machine.test.ts`, `api-machines.test.ts`, `AddMachineDialog.component.test.ts` (each step and failure), a `WorkspacesPage` case;
  - the e2e spec `add-machine.spec.ts`, with the commands faked in `helpers.ts`.

## Decisions to look at

- **No tailnet suggestions yet.** `tailscale status --json` would need atm to start `tailscale`, and I24 lets atm start only git, itself and the browser opener. That's your call, so only `~/.ssh/config` is read. A tailnet machine is typed by its MagicDNS name. The design doc says so. Shall I add a task to suggest from the tailnet, extending I24 to start `tailscale status --json`, which reads only?
- **Closing the dialog while connecting** stops listening, but the connection goes on in the app. If atm then answers, the machine is kept. The app has no command to cancel an add.
- **The port field stays.** A port other than 22 is refused with its words, as before (the port question from ATM-1036 is still open).

## Checks

- clippy: clean.
- `cargo make coverage-rust`: 2788 tests, 100% in every crate.
- Dashboard tests: unit 1814 (coverage floor kept), integration 749, checks 910.
- svelte-check: 0 errors on the source in round 1. The tests' two type errors are fixed in round 2 (below).
- e2e: 732 functional, 62 WebKit and 13 timed tests passed. The 67 screenshot tests fail on this host, as they do off Docker; this change touches none of their pages.
