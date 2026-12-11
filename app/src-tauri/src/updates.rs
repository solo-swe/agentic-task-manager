//! The app's own updates (T-483): Tauri's updater checks the update manifest (`latest.json`) on the latest GitHub
//! release, and installs an update only when the user says so, after checking its signature against the public key
//! built in here. The page gets three commands, `check_update`, `install_update` (with its progress on a channel,
//! T-526) and `restart_app`, not the plugin's own API: the endpoint, the key and the install are this module's, never
//! the page's to choose.
//!
//! Installed with the Homebrew cask, the app updates itself too (the cask says `auto_updates true`); the bundled `atm`
//! CLI is inside the app, so it updates with it.

use serde::Serialize;
use specta::Type;

/// The updater and its check (`check_update`), as a release build has it.
pub(crate) mod check;
/// The install (`install_update`).
pub(crate) mod install;
/// The restart into it (`restart_app`).
pub(crate) mod restart;

/// Where the update manifest is: the latest published release's `latest.json` (never a draft or a pre-release).
pub const ENDPOINT: &str =
    "https://github.com/solo-swe/agentic-task-manager/releases/latest/download/latest.json";

/// The updater's public key (`tauri signer generate`, the `.pub` file as Tauri writes it, base64; minisign key
/// `D2392A7664649507`, made by Hakan, 2026-11-09): an update whose signature it doesn't verify is refused. Its private
/// half is the release secret `TAURI_SIGNING_PRIVATE_KEY`, never in the repository. The same key is in tauri.conf.json
/// (`plugins.updater.pubkey`), which the bundler checks the archive's signature against (a test keeps them equal).
pub const PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEQyMzkyQTc2NjQ2NDk1MDcKUldRSGxXUmtkaW81MHZsaFpiTUJVdW5Cek5JanhaV0JDQmZyOVR5d25UcjRDKzdLTVVQV0tPV0sK";

/// An update the app can install.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct UpdateInfo {
    /// Its version.
    pub version: String,
    /// The running version.
    pub current_version: String,
    /// Its release notes, as the manifest has them.
    pub notes: Option<String>,
}

/// A version as atm's releases have them, `MAJOR.MINOR.PATCH` (a leading `v` allowed): its numbers, or none.
fn release_of(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.strip_prefix('v').unwrap_or(version).split('.');
    let mut number = || parts.next()?.parse::<u64>().ok();
    let release = (number()?, number()?, number()?);
    parts.next().is_none().then_some(release)
}

/// Whether the manifest's `offered` version may replace the `current` one (ATM-677, audit A10): a release of atm's
/// form, newer than the one running, so neither a downgrade nor a version that isn't a release is ever installed,
/// whatever the manifest says. Why not, when it may not.
fn installable(current: &str, offered: &str) -> Result<(), String> {
    let Some(offered_release) = release_of(offered) else {
        return Err(format!(
            "the update's version {offered:?} isn't a release's"
        ));
    };
    match release_of(current) {
        Some(running) if offered_release > running => Ok(()),
        Some(_) => Err(format!(
            "the update's version {offered} isn't newer than this one, {current}"
        )),
        None => Err(format!("this app's version {current:?} isn't a release's")),
    }
}

/// How an install goes, step by step, on the channel `install_update` takes (T-526): the bytes downloaded so far (of
/// the archive's size, when the server says it), then the install once the download is done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum UpdateProgress {
    /// The archive is downloading (sizes in `u32`, which TypeScript's numbers hold: the archive is tens of MB).
    Downloading {
        /// Bytes downloaded so far.
        downloaded: u32,
        /// The archive's size, when the server says it.
        total: Option<u32>,
    },
    /// Downloaded and verified: the new version is being put in place.
    Installing,
}

/// The download's progress, sent at most once per `STEP` bytes (the updater reports every chunk, a few KB each) and
/// once at its end.
struct Progress {
    downloaded: u64,
    sent: Option<u64>,
}

impl Progress {
    const STEP: u64 = 256 * 1024;

    fn new() -> Self {
        Self {
            downloaded: 0,
            sent: None,
        }
    }

    /// A chunk of `len` bytes arrived: the message to send, if one is due.
    fn chunk(&mut self, len: usize, total: Option<u64>) -> Option<UpdateProgress> {
        self.downloaded += len as u64;
        let done = total.is_some_and(|t| self.downloaded >= t);
        let due = self
            .sent
            .is_none_or(|sent| self.downloaded - sent >= Self::STEP);
        let bytes = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
        (due || done).then(|| {
            self.sent = Some(self.downloaded);
            UpdateProgress::Downloading {
                downloaded: bytes(self.downloaded),
                total: total.map(bytes),
            }
        })
    }
}

#[cfg(test)]
mod tests;
