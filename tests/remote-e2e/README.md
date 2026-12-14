# Remote projects end to end, against Docker machines

[Remote projects](../../docs/remote-projects-design.md) tested on real SSH connections, as a user meets them: the CLI's
`atm machine` and `atm workspace add-project --machine` commands, and the app, driven through its window. It is run by
hand, before a release that changes remote projects, and **never by CI**: no workflow, no `cargo make ci` or
`pnpm run verify` step calls it. Its last report is in [docs/test-reports/ATM-1049](../../docs/test-reports/ATM-1049/report.md).

## What it needs

- Docker with the Compose plugin, and your user allowed to use it.
- Linux, on the same Ubuntu release as the image (`Dockerfile`, 26.04): the containers run this checkout's debug
  build, so build it first, the dashboard before the binaries, as atm embeds it:

  ```sh
  pnpm --dir dashboard run build
  cargo build -p atm-cli -p atm-app
  ```

  `ATM_BIN` and `ATM_APP_BIN` name other builds of `atm` and the app.
- Node.js (the dashboard's), for `run.mjs`.

## Running it

```sh
node tests/remote-e2e/run.mjs --out docs/test-reports/ATM-1049
```

It prints each step, what was expected and what happened, and saves the screenshots to `--out` (by default `out/`
here, which git ignores). `--keep` leaves the containers running afterwards (`docker compose -p atm-remote-e2e down`
stops them); `--cli-only` skips the app.

## What it starts

`compose.yaml`, all of one image (`Dockerfile`), with the user `ubuntu` on each:

| Container | What it is |
|---|---|
| `box` | A machine: `sshd` on port 22 and `atm service`, seeded with `alpha` and `beta` in its default workspace and `gamma` in `team` |
| `alt` | A machine with `sshd` on **port 2222**, reached through a `Host alt-ssh` entry: `delta` |
| `gone` | A machine the run stops and starts again: `omega` |
| `client` | Where you are: the CLI, and the app under Xvfb, started for each WebDriver session by WebKitWebDriver (port 4444, on the host's loopback only) |

Each project (`seed.sh`) is a git repository with three tasks (one in progress), a document and a review of its last
commit.

## Its SSH key

`run.mjs` makes a throwaway SSH key, an ssh config and an empty known-hosts file in a new temporary folder for each
run, mounted as the client's `~/.ssh`; the machines get the key's public half as their only authorized key. It never
reads or uses your `~/.ssh`, and nothing of it is committed. The machines make their host keys on their first start.
The folder is deleted with the containers at the end of the run (kept with `--keep`).

## By hand

With `--keep`, the containers stay up: `docker compose -p atm-remote-e2e exec -u ubuntu client atm machine list`
runs the CLI there, and `docker compose -p atm-remote-e2e stop gone` takes a machine away.
