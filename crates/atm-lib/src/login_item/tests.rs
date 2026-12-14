use std::fs;
use std::path::{Path, PathBuf};

use atm_common::environment::FakeEnvironment;
use atm_common::test_dir::TestDir;

use super::*;

const ATM: &str = "/usr/local/bin/atm";

fn home_of(dir: &TestDir) -> String {
    dir.path().to_string_lossy().into_owned()
}

fn item(os: &str, dir: &TestDir) -> LoginItem {
    LoginItem::on(os, &FakeEnvironment::of(&[("HOME", &home_of(dir))])).unwrap()
}

#[test]
fn the_item_is_a_launch_agent_on_macos_and_a_systemd_unit_on_linux() {
    let dir = TestDir::new();
    let home = dir.path();
    let mac = item("macos", &dir);
    assert_eq!(
        (mac.file, mac.link),
        (
            home.join("Library/LaunchAgents/com.solo-swe.atm.service.plist"),
            None
        )
    );
    let linux = item("linux", &dir);
    let units = home.join(".config/systemd/user");
    assert_eq!(
        (linux.file, linux.link),
        (
            units.join("atm-service.service"),
            Some(units.join("default.target.wants/atm-service.service"))
        )
    );
}

/// `XDG_CONFIG_HOME` names Linux's config folder when it is absolute; a relative one is ignored, as the XDG rule says
#[test]
fn linux_units_are_in_xdg_config_home_when_it_is_absolute() {
    let dir = TestDir::new();
    let home = home_of(&dir);
    let elsewhere = dir.path().join("cfg");
    let set = LoginItem::on(
        "linux",
        &FakeEnvironment::of(&[
            ("HOME", &home),
            ("XDG_CONFIG_HOME", &elsewhere.to_string_lossy()),
        ]),
    )
    .unwrap();
    assert_eq!(set.file, elsewhere.join("systemd/user/atm-service.service"));
    let relative = LoginItem::on(
        "linux",
        &FakeEnvironment::of(&[("HOME", &home), ("XDG_CONFIG_HOME", "cfg")]),
    )
    .unwrap();
    assert_eq!(
        relative.file,
        dir.path().join(".config/systemd/user/atm-service.service")
    );
}

#[test]
fn no_home_folder_or_another_system_is_refused() {
    let refused = LoginItem::on("linux", &FakeEnvironment::default()).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "no home folder (HOME) to install atm's login item in"
    );
    let dir = TestDir::new();
    let windows = LoginItem::on("windows", &FakeEnvironment::of(&[("HOME", &home_of(&dir))]));
    assert_eq!(
        windows.unwrap_err().to_string(),
        "atm can't start at login on windows yet: only on macOS and Linux"
    );
}

#[test]
fn the_launch_agent_starts_atm_service_at_load_and_leaves_its_server_running() {
    let dir = TestDir::new();
    let text = item("macos", &dir).text(Path::new(ATM));
    assert!(text.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist"));
    assert!(text.contains(
        "<!-- Written by `atm service install`; `atm service uninstall` removes it. -->"
    ));
    assert!(text.contains("<key>Label</key>\n\t<string>com.solo-swe.atm.service</string>"));
    assert!(text.contains(
        "<array>\n\t\t<string>/usr/local/bin/atm</string>\n\t\t<string>service</string>\n\t\t<string>start</string>\n\t\t<string>--all</string>\n\t</array>"
    ));
    assert!(text.contains("<key>RunAtLoad</key>\n\t<true/>"));
    assert!(text.contains("<key>AbandonProcessGroup</key>\n\t<true/>"));
    // A path with XML's own characters is escaped
    let odd = item("macos", &dir).text(Path::new("/Users/a&b/<x>/atm"));
    assert!(
        odd.contains("<string>/Users/a&amp;b/&lt;x&gt;/atm</string>"),
        "{odd}"
    );
}

#[test]
fn the_unit_is_a_oneshot_that_stays_active_wanted_at_login() {
    let dir = TestDir::new();
    let text = item("linux", &dir).text(Path::new(ATM));
    assert_eq!(
        text,
        "# Written by `atm service install`; `atm service uninstall` removes it.
[Unit]
Description=atm's dashboard server (atm service)

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=\"/usr/local/bin/atm\" service start --all

[Install]
WantedBy=default.target
"
    );
    // One word whatever the path holds: a space, a quote, a backslash, a specifier's %
    let odd = item("linux", &dir).text(Path::new("/home/a b/\"q\"\\%h/atm"));
    assert!(
        odd.contains("ExecStart=\"/home/a b/\\\"q\\\"\\\\%%h/atm\" service start --all"),
        "{odd}"
    );
}

#[test]
fn a_launch_agent_is_installed_unchanged_updated_and_uninstalled() {
    let dir = TestDir::new();
    let mac = item("macos", &dir);
    assert!(!mac.installed());
    assert_eq!(
        mac.install(Path::new(ATM)).unwrap(),
        LoginItemAction::Installed
    );
    assert!(mac.installed());
    assert_eq!(
        fs::read_to_string(&mac.file).unwrap(),
        mac.text(Path::new(ATM))
    );
    assert_eq!(
        mac.install(Path::new(ATM)).unwrap(),
        LoginItemAction::Unchanged
    );
    let moved = Path::new("/opt/homebrew/bin/atm");
    assert_eq!(mac.install(moved).unwrap(), LoginItemAction::Updated);
    assert_eq!(fs::read_to_string(&mac.file).unwrap(), mac.text(moved));
    // Removed exactly: the file, and nothing else in its folder
    let other = mac.file.with_file_name("com.example.other.plist");
    fs::write(&other, "theirs").unwrap();
    assert!(mac.uninstall().unwrap());
    assert!(!mac.file.exists() && !mac.installed());
    assert_eq!(fs::read_to_string(&other).unwrap(), "theirs");
    assert!(!mac.uninstall().unwrap(), "nothing left to remove");
}

#[cfg(unix)]
#[test]
fn a_systemd_unit_is_installed_with_its_link_and_uninstalled_with_it() {
    let dir = TestDir::new();
    let linux = item("linux", &dir);
    let link = linux.link.clone().unwrap();
    assert_eq!(
        linux.install(Path::new(ATM)).unwrap(),
        LoginItemAction::Installed
    );
    assert!(linux.installed());
    assert_eq!(fs::read_link(&link).unwrap(), linux.file);
    assert_eq!(
        linux.install(Path::new(ATM)).unwrap(),
        LoginItemAction::Unchanged
    );
    // The link gone (disabled by hand), installing puts it back; one elsewhere is pointed at the unit again
    fs::remove_file(&link).unwrap();
    assert!(!linux.installed());
    assert_eq!(
        linux.install(Path::new(ATM)).unwrap(),
        LoginItemAction::Updated
    );
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("/elsewhere", &link).unwrap();
    assert_eq!(
        linux.install(Path::new(ATM)).unwrap(),
        LoginItemAction::Updated
    );
    assert_eq!(fs::read_link(&link).unwrap(), linux.file);
    // Removed exactly: the unit and its link, not the folders' other units
    let other = linux.file.with_file_name("other.service");
    fs::write(&other, "theirs").unwrap();
    assert!(linux.uninstall().unwrap());
    assert!(!linux.file.exists() && fs::symlink_metadata(&link).is_err());
    assert_eq!(fs::read_to_string(&other).unwrap(), "theirs");
    assert!(!linux.uninstall().unwrap());
}

/// A file (not a link) where the link goes is the user's: refused, and left as it is; uninstall leaves it too
#[cfg(unix)]
#[test]
fn a_file_in_the_links_place_is_refused_and_kept() {
    let dir = TestDir::new();
    let linux = item("linux", &dir);
    let link = linux.link.clone().unwrap();
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    fs::write(&link, "mine").unwrap();
    let refused = linux.install(Path::new(ATM)).unwrap_err().to_string();
    assert!(
        refused.contains("in the way of atm's login item, and not a link"),
        "{refused}"
    );
    assert!(!linux.installed());
    assert!(
        linux.uninstall().unwrap(),
        "the unit written before the refusal"
    );
    assert_eq!(fs::read_to_string(&link).unwrap(), "mine");
}

#[test]
fn a_file_that_cant_be_written_is_refused() {
    let dir = TestDir::new();
    // HOME a file: no folder can be made under it
    let file = dir.path().join("home");
    fs::write(&file, "").unwrap();
    let mac = LoginItem::on(
        "macos",
        &FakeEnvironment::of(&[("HOME", &file.to_string_lossy())]),
    )
    .unwrap();
    assert!(mac.install(Path::new(ATM)).is_err());
    assert!(!mac.installed());
}

#[test]
fn a_homebrew_cellar_path_lasts_as_its_prefixs_bin() {
    let cases = [
        (
            "/opt/homebrew/Cellar/atm/0.50.0/bin/atm",
            "/opt/homebrew/bin/atm",
        ),
        (
            "/home/linuxbrew/.linuxbrew/Cellar/atm/1.2.3_1/bin/atm",
            "/home/linuxbrew/.linuxbrew/bin/atm",
        ),
        ("/usr/local/bin/atm", "/usr/local/bin/atm"),
        (
            "/opt/homebrew/Cellar/other/1.0/bin/atm",
            "/opt/homebrew/Cellar/other/1.0/bin/atm",
        ),
        (
            "/opt/homebrew/Cellar/atm/0.50.0/libexec/atm",
            "/opt/homebrew/Cellar/atm/0.50.0/libexec/atm",
        ),
        ("Cellar/atm/0.50.0/bin/atm", "Cellar/atm/0.50.0/bin/atm"),
    ];
    for (program, lasting) in cases {
        assert_eq!(
            lasting_program(Path::new(program)),
            PathBuf::from(lasting),
            "{program}"
        );
    }
}
