//! atm's login item (ATM-1046, [remote access](../../../docs/remote-access-design.md) §5.4): what starts
//! `atm service start --all` when the user logs in, so the dashboard and the projects another machine reaches are
//! served without anyone starting them. On macOS a launch agent (launchd loads `~/Library/LaunchAgents` at login), on
//! Linux a systemd user unit and the link in `default.target.wants` that `systemctl --user enable` would make (the
//! user's systemd reads both when it starts, at login). atm writes and removes the files only, and runs no service
//! manager (I24: atm starts only git, itself and the browser opener): the item starts at the next login.

use std::fs;
use std::path::{Component, Path, PathBuf};

use atm_common::environment::Environment;
use atm_common::{Error, PathText, Result};

/// The launch agent's label, and its file's name without `.plist`.
pub const LAUNCH_AGENT_LABEL: &str = "com.solo-swe.atm.service";

/// The systemd user unit's name.
pub const SYSTEMD_UNIT: &str = "atm-service.service";

/// The first line of every file atm writes, so the user reading it knows where it came from.
const WRITTEN_BY: &str = "Written by `atm service install`; `atm service uninstall` removes it.";

/// What starts atm at login on one system, and the files it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginItem {
    kind: LoginItemKind,
    /// The file that says what to start: the launch agent's plist, or the systemd unit
    pub file: PathBuf,
    /// systemd's link in `default.target.wants` to the unit, which starts it at login; none for a launch agent
    pub link: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoginItemKind {
    LaunchAgent,
    SystemdUnit,
}

/// What an install did to the login item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LoginItemAction {
    Installed,
    /// Its file said something else (another atm's path, say), and was written again
    Updated,
    /// It was there as it should be
    Unchanged,
}

impl LoginItem {
    /// The login item on the operating system `os` (as Rust names it), in the user's folders `environment` names:
    /// its home folder, and on Linux `XDG_CONFIG_HOME` when it is an absolute path (the XDG rule), else `~/.config`.
    ///
    /// # Errors
    /// No home folder; an operating system without one atm writes (Windows, for now).
    pub fn on(os: &str, environment: &dyn Environment) -> Result<Self> {
        let home = environment
            .home_folder()
            .ok_or_else(|| Error::failed("no home folder (HOME) to install atm's login item in"))?;
        match os {
            "macos" => Ok(Self {
                kind: LoginItemKind::LaunchAgent,
                file: home
                    .join("Library")
                    .join("LaunchAgents")
                    .join(format!("{LAUNCH_AGENT_LABEL}.plist")),
                link: None,
            }),
            "linux" => {
                let config = environment
                    .var("XDG_CONFIG_HOME")
                    .map(PathBuf::from)
                    .filter(|folder| folder.is_absolute())
                    .unwrap_or_else(|| home.join(".config"));
                let units = config.join("systemd").join("user");
                Ok(Self {
                    kind: LoginItemKind::SystemdUnit,
                    file: units.join(SYSTEMD_UNIT),
                    link: Some(units.join("default.target.wants").join(SYSTEMD_UNIT)),
                })
            }
            other => Err(Error::Invalid(format!(
                "atm can't start at login on {other} yet: only on macOS and Linux"
            ))),
        }
    }

    /// The file's text, starting `program`, atm's own path.
    #[must_use]
    pub fn text(&self, program: &Path) -> String {
        let program = program.to_string_lossy();
        match self.kind {
            LoginItemKind::LaunchAgent => launch_agent(&program),
            LoginItemKind::SystemdUnit => systemd_unit(&program),
        }
    }

    /// Whether it is installed: its file there, and its link where it has one.
    #[must_use]
    pub fn installed(&self) -> bool {
        self.file.is_file() && self.link.as_deref().is_none_or(is_link)
    }

    /// Writes the file, starting `program`, and the link where it has one. Idempotent.
    ///
    /// # Errors
    /// A file can't be written; something not a link is where the link goes.
    pub fn install(&self, program: &Path) -> Result<LoginItemAction> {
        let text = self.text(program);
        let before = fs::read_to_string(&self.file).ok();
        let linked = self
            .link
            .as_deref()
            .is_none_or(|link| links_to(link, &self.file));
        if before.as_deref() == Some(text.as_str()) && linked {
            return Ok(LoginItemAction::Unchanged);
        }
        if before.as_deref() != Some(text.as_str()) {
            write(&self.file, &text)?;
        }
        if let Some(link) = &self.link
            && !linked
        {
            self.link_to_file(link)?;
        }
        Ok(if before.is_some() {
            LoginItemAction::Updated
        } else {
            LoginItemAction::Installed
        })
    }

    /// Removes the file and the link, exactly those: whether there was anything to remove.
    ///
    /// # Errors
    /// A file or the link can't be removed.
    pub fn uninstall(&self) -> Result<bool> {
        let mut removed = false;
        if let Some(link) = &self.link
            && is_link(link)
        {
            fs::remove_file(link).map_err(io(link))?;
            removed = true;
        }
        if self.file.is_file() {
            fs::remove_file(&self.file).map_err(io(&self.file))?;
            removed = true;
        }
        Ok(removed)
    }

    fn link_to_file(&self, link: &Path) -> Result<()> {
        if is_link(link) {
            fs::remove_file(link).map_err(io(link))?;
        } else if fs::symlink_metadata(link).is_ok() {
            return Err(Error::failed(format!(
                "{}: in the way of atm's login item, and not a link: remove it, then install again",
                link.shown()
            )));
        }
        make_folder_of(link)?;
        symlink(&self.file, link).map_err(io(link))
    }
}

/// atm's path as it lasts across upgrades: a Homebrew cellar's `<prefix>/Cellar/atm/<version>/bin/atm` is gone after
/// the next upgrade, so the item starts the prefix's `<prefix>/bin/atm`, the link Homebrew keeps to the latest. Any
/// other path is kept as it is.
#[must_use]
pub fn lasting_program(program: &Path) -> PathBuf {
    let parts: Vec<Component<'_>> = program.components().collect();
    let in_cellar = parts.len() >= 6
        && matches!(
            &parts[parts.len() - 5..],
            [Component::Normal(cellar), Component::Normal(name), Component::Normal(_), Component::Normal(bin), Component::Normal(file)]
                if *cellar == "Cellar" && *name == "atm" && *bin == "bin" && *file == "atm"
        );
    if !in_cellar {
        return program.to_path_buf();
    }
    let prefix: PathBuf = parts[..parts.len() - 5].iter().collect();
    prefix.join("bin").join("atm")
}

fn launch_agent(program: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<!-- {WRITTEN_BY} -->
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{LAUNCH_AGENT_LABEL}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{}</string>
		<string>service</string>
		<string>start</string>
		<string>--all</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>AbandonProcessGroup</key>
	<true/>
</dict>
</plist>
"#,
        xml_text(program)
    )
}

/// The unit: a oneshot that stays active once `atm service start` has started the server and returned, so the server
/// it started runs on in the unit's group until the user's systemd stops it, at logout.
fn systemd_unit(program: &str) -> String {
    format!(
        "# {WRITTEN_BY}
[Unit]
Description=atm's dashboard server (atm service)

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart={} service start --all

[Install]
WantedBy=default.target
",
        systemd_word(program)
    )
}

/// `text` in an XML element: its `&`, `<` and `>` escaped.
fn xml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `word` as one word of a systemd command line: in double quotes, its `\` and `"` escaped, and its `%` doubled (a
/// specifier otherwise).
fn systemd_word(word: &str) -> String {
    let escaped = word
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    format!("\"{escaped}\"")
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> Error + '_ {
    move |e| Error::failed(format!("{}: {e}", path.shown()))
}

/// The folder `path` is in, made with the folders above it (each of the item's paths is in one).
fn make_folder_of(path: &Path) -> Result<()> {
    let folder = path.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(folder).map_err(io(folder))
}

fn write(file: &Path, text: &str) -> Result<()> {
    make_folder_of(file)?;
    fs::write(file, text).map_err(io(file))
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

fn links_to(link: &Path, target: &Path) -> bool {
    is_link(link) && fs::read_link(link).is_ok_and(|to| to == target)
}

fn symlink(target: &Path, link: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(target, link)
    }
}

#[cfg(test)]
mod tests;
