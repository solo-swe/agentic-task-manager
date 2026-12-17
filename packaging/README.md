# Releasing atm: the CLI and the app

How the `atm` binary and the atm app reach users ([better-way-to-distribute-atm.md](../docs/better-way-to-distribute-atm.md) §1):
release builds on a tag, the macOS ones signed and notarized, every one with its checksum; the Homebrew formula and
cask in `solo-swe/homebrew-tap` (the tap agentic-status-bar publishes to), so users install and update with
`brew install solo-swe/tap/atm` (the CLI) or `brew install --cask solo-swe/tap/atm-app` (the app, with its own `atm`
on PATH), and `brew upgrade`. The app will also bring its own updates, through Tauri's updater (T-483;
agentic-status-bar, not a Tauri app, uses Sparkle).

**The app and the formula are one or the other** (T-460): the app's DMG bundles the `atm` CLI built with it
(`Agentic Task Manager.app/Contents/MacOS/atm`), and its cask links that onto PATH, so the CLI agents run and the atm
inside the app are always the same build. The bundle is named for the app (`productName`, T-537), as the Dock and ⌘-Tab
show its file's name; until 0.36.0 it was `atm.app`, which an app updated in place keeps until it is reinstalled. Someone with the formula uninstalls it before installing the app (`brew uninstall
solo-swe/tap/atm`), as the cask's caveats say: a cask can declare a conflict only with another cask (the
[Cask Cookbook](https://docs.brew.sh/Cask-Cookbook#stanza-conflicts_with); Homebrew refuses `conflicts_with formula:`,
which 0.34.0's first cask had). With the formula still installed, the cask installs the app but leaves the formula's
`atm` on PATH ("It seems there is already a Binary at '/opt/homebrew/bin/atm' from formula atm; skipping link"):
after `brew uninstall solo-swe/tap/atm`, `brew reinstall --cask atm-app` links the app's (checked with 0.34.0). Without
Homebrew, the DMG alone gives the app; its CLI is inside it.

**An atm from before 0.34.0 on the same machine** (another install, a server still running from it) keeps using
`~/.agentic-task-manager/`, which 0.34.0 moved to the state folder (T-490): its dashboard shows only the projects it
listed since. 0.34.0 adds those to its own `default` workspace and names that older atm's server in
`atm service status` (T-501). `atm version` in a shell says which one is on PATH; upgrade the other, or stop its
server with its own `atm service stop`.

## What's here

| File | What it does |
|---|---|
| `keychain-macos.sh` | Imports the Developer ID certificate into a keychain of the release job's own; the macOS jobs run it first |
| `sign-macos.sh <binary>` | Signs a macOS build with the Developer ID (hardened runtime) and notarizes it; the release workflow runs it |
| `notarize-dmg.sh <dmg>` | Signs the app's DMG, notarizes it and staples the ticket to it (Tauri's bundler has signed and notarized the app inside) |
| `homebrew-formula.sh <version> <SHA256SUMS>` | Prints `Formula/atm.rb` for a release, from its checksums; the Homebrew workflow writes it to the tap |
| `homebrew-cask.sh <version> <SHA256SUMS>` | Prints `Casks/atm-app.rb` for a release: the universal DMG, the app's `atm` on PATH, caveats saying to remove the formula first and how to connect agents (nothing is installed into them) |
| `updater-manifest.mjs <version> <WHATS-NEW.md> <folder>` | Prints `latest.json`, the app's update manifest (T-483): the release's signed app archive for both Mac architectures and its Windows installer (ATM-1011), both found with their signatures in the folder, with the version's What's new as its notes |
| `skills-export.sh <version> <checkout>` | Puts this version's `skills/atm-*` and the README's atm section into a checkout of `solo-swe/skills`, leaving other apps' parts alone ([ADR-002](../docs/adr/ADR-002-atm-public-skills-repo.md)); the Skills workflow commits, tags `atm-v<version>` and pushes |

The app's release build is `pnpm run app:bundle` in `dashboard/` (Tauri's CLI on `app/src-tauri/`, with
`tauri.release.conf.json`: the bundle, the DMG and the bundled CLI, which it expects at
`app/src-tauri/binaries/atm-<target>`; kept out of `tauri.conf.json`, as Tauri's build checks that file exists on
every `cargo build`). Locally, without signing: `cargo build --release -p atm-cli`, copy `target/release/atm` to
`app/src-tauri/binaries/atm-aarch64-apple-darwin`, then `pnpm run app:bundle --bundles app`. On Windows, the same
with `atm.exe` copied to `binaries/atm-x86_64-pc-windows-msvc.exe` and `--bundles nsis` (Tauri downloads NSIS); the
installer's hooks, which stop a running `atm service` (its `atm.exe` is in the app's folder, and Windows doesn't replace
or delete a running program's file) and put the app's folder on the user's Path and take it off again, are
`app/src-tauri/windows/installer-hooks.nsh`. Without the updater key, both need `createUpdaterArtifacts` off
(`--config` with `{"bundle":{"createUpdaterArtifacts":false}}`).

## A release

1. The release PR is merged to `main`; the version is in `Cargo.toml`, with its `CHANGELOG.md` and `WHATS-NEW.md` entries
   (`check-versions.mjs`).
2. Tag the merged `main` as it is on GitHub, from any branch and working tree, and push the tag:

   ```sh
   git fetch origin main
   git tag -a v0.33.0 origin/main -m 'atm 0.33.0'
   git push origin v0.33.0
   ```

   A plain tag (ATM-705): the Release workflow's first job checks it, and builds nothing for a tag whose version isn't
   the tagged commit's `Cargo.toml`, or whose commit isn't on `main`. A wrong tag is deleted with
   `git push origin :refs/tags/v0.33.0` and `git tag -d v0.33.0`, and made again.
3. `.github/workflows/release.yml` builds atm for macOS (arm64, x86_64), Linux (x86_64, arm64, in a pinned Debian 11
   image, so glibc 2.31 is enough to run it) and Windows (x86_64, the VC runtime linked in by `static_vcruntime`, as the
   app's, so it needs no Visual C++ redistributable), signs and notarizes the macOS builds; builds the app as one universal DMG
   (arm64 and x86_64, its CLI a universal binary made with `lipo`), signed and notarized, its ticket stapled, and as a
   Windows installer (x86_64, Tauri's NSIS, per user, its CLI put on the user's Path; ATM-1011); and drafts a GitHub
   release with `atm-<version>-<target>.tar.gz` (`.zip` for Windows), `atm-app-<version>-universal.dmg`,
   `atm-app-<version>-x86_64-setup.exe`, the apps' updates (`atm-app-<version>-universal.app.tar.gz` and the
   installer, each with its `.sig`, signed with the updater key, and `latest.json` naming them) and `SHA256SUMS`.
   **The Windows installer isn't code-signed yet**: SmartScreen warns about an unknown publisher until it is, and users
   go past it with **More info**, then **Run anyway** (the README says so).

   **What it reuses: nothing** (ADR-016 §1, ATM-1006). It builds from the tagged commit alone, with no cache and none
   of CI's artifacts, every job in parallel. Its builds are fast because the release profile is thin LTO over 4
   codegen units (`Cargo.toml`), not fat LTO over one: the app's compile, the longest step, takes about half the time.
   To time the builds without releasing, run the **Release dry run** on a branch
   (`gh workflow run "Release dry run" --ref <branch>`). It runs `release.yml`'s compile steps word for word, and
   signs, notarizes, uploads and drafts nothing. It runs in no environment, so it can't read the release's secrets.
4. Check the draft, then publish it. `.github/workflows/homebrew.yml` writes the formula and the cask to the tap, and
   `.github/workflows/skills.yml` the skills to `solo-swe/skills` (`npx skills add solo-swe/skills`); both can also be
   run by hand with a tag. Without its deploy key, the Skills workflow says so and does nothing.
5. Record it: `atm vcs pushed --pr <n>` records the release PR's merge, and releases the release once all its tasks
   are merged. A release holding a task with no commit (a check done with the user, such as the update's) stays
   planned; once it is published, mark it by hand: `atm release edit <version> --released` (today, or
   `--released YYYY-MM-DD`; it names the tasks done but not merged, and refuses while one is still open unless
   `--force`). `--planned` takes it back.

## Secrets and keys

Set as the secrets of the repository's **`release` environment** (Settings → Environments → `release`; ATM-661,
audit A5), not as repository secrets, so only a job that names the environment can read them. The environment's
deployment rule allows only tags matching `v*`, and a tag ruleset for `v*` (only an admin may create, move or delete a
release tag) goes with it: `.github/rulesets/release-tags.json`, applied as `main.json` is. Both were set up on
2026-11-23 (ATM-741). A secret goes into the environment with `gh secret set <NAME> --env release`; a job in the
environment also reads the repository's secrets, so remove a repository secret once its environment copy is set. The Homebrew and Skills workflows run on a published release (its
tag); run by hand, they name the tag as their ref: `gh workflow run Homebrew --ref v0.43.0 -f tag=v0.43.0`.

| Secret | What it is |
|---|---|
| `DEVELOPER_ID_CERT_P12` | The Developer ID Application certificate with its private key, as a `.p12`, base64 |
| `DEVELOPER_ID_CERT_PASSWORD` | The `.p12`'s password |
| `NOTARY_API_KEY_P8` | An App Store Connect API key for notarization (`.p8`), base64 |
| `NOTARY_API_KEY_ID` | That key's ID |
| `NOTARY_API_ISSUER_ID` | Its issuer ID |
| `HOMEBREW_TAP_DEPLOY_KEY` | The private half of a deploy key with write access to `solo-swe/homebrew-tap` (one per repository: GitHub doesn't share a deploy key between repositories) |
| `SKILLS_DEPLOY_KEY` | The private half of a deploy key with write access to `solo-swe/skills` (the public repo, created once, empty) |
| `TAURI_SIGNING_PRIVATE_KEY` | The app updater's private key (T-483; `tauri signer generate`), as Tauri writes it: it signs the app's update archive. Not the Developer ID |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password |

The release workflow reads the signing secrets only in the macOS jobs (the CLI's and the app's) and the Windows app's
(the updater key alone), and only once
everything is compiled (ATM-661, audit A1): the CLI by `cargo build`, the app by `tauri build --no-bundle`, both with
no secret in their environment, so no build script, proc macro or npm package sees one; the signing step then only
bundles, signs and notarizes. `dashboard/tests/checks/ci-workflow.test.ts` checks the order. Only its last job,
which builds nothing, can write to the repository (its releases). The Homebrew workflow reads only the tap's deploy
key, the Skills workflow only the skills repo's. The app is signed and notarized with the CLI's secrets; its update
archive is signed with the updater key as well, and so is the Windows installer, the Windows app's update. The update
manifest is written by a job of its own, with no secret, from both apps' artifacts.

**The app's updates** (T-483): the app reads `latest.json` from the latest published release
(`releases/latest/download/latest.json`; never a draft or a pre-release), offers a newer version, and installs it only
on the user's click, once its signature verifies against the public key built into the app
(`app/src-tauri/src/updates.rs`, `PUBKEY`). Lose the private key and no installed app can be updated in place again
(users reinstall), so it is kept with the other signing secrets, backed up. The key pair was made once (2026-11-09,
minisign key `D2392A7664649507`): `pnpm --dir dashboard exec tauri signer generate -w ~/.tauri/atm-updater.key` (it
asks for the password), then `gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/atm-updater.key`,
`gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (it prompts), and the `.pub` file's content into `PUBKEY`. Never
paste or commit the private key file (the one without `.pub`); a key that was exposed is replaced the same way, with
`-f`, and the app built with the new public key. A debug build never finds updates. Installed with the cask, the app updates itself too (`auto_updates true`: `brew upgrade`
leaves it alone, `brew upgrade --greedy` updates it).
