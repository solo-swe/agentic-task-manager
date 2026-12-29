use serde::Serialize;
use specta::Type;

pub(crate) mod check;
pub(crate) mod install;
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

/// Where the running app stands against the latest published release (ATM-908): what `check_update` answers, so a
/// check always says something, the menu's Check for Updates included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ReleaseStatus {
    /// A newer release, which the app can install.
    Available { update: UpdateInfo },
    /// The running version is the latest release (or newer).
    UpToDate { current_version: String },
    /// A build that doesn't update itself (a debug build): never offered a release.
    NotUpdatable { current_version: String },
}

fn status_of(current: &str, found: Option<UpdateInfo>) -> Result<ReleaseStatus, String> {
    let up_to_date = || ReleaseStatus::UpToDate {
        current_version: current.to_string(),
    };
    let Some(update) = found else {
        return Ok(up_to_date());
    };
    let Some(offered) = release_of(&update.version) else {
        return Err(format!(
            "the latest release's version {:?} isn't a release's",
            update.version
        ));
    };
    let Some(running) = release_of(current) else {
        return Err(format!("this app's version {current:?} isn't a release's"));
    };
    Ok(if offered > running {
        ReleaseStatus::Available { update }
    } else {
        up_to_date()
    })
}

fn release_of(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.strip_prefix('v').unwrap_or(version).split('.');
    let mut number = || parts.next()?.parse::<u64>().ok();
    let release = (number()?, number()?, number()?);
    parts.next().is_none().then_some(release)
}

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
    Downloading { downloaded: u32, total: Option<u32> },
    /// Downloaded and verified: the new version is being put in place.
    Installing,
}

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
