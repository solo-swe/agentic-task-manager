use super::*;

/// The key is a minisign public key as Tauri writes it (its `.pub` file, base64), never a secret key: the base64
/// of "untrusted comment: minisign public key:", then the key; a secret key's file says "secret key"
#[test]
fn the_key_is_the_public_half() {
    assert!(
        PUBKEY.starts_with("dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6"),
        "not a minisign public key"
    );
    // A public key's file is two short lines; a secret key's is several times longer
    assert!(PUBKEY.len() < 200, "{} characters", PUBKEY.len());
    assert!(
        PUBKEY
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
    );
    assert!(
        ENDPOINT.starts_with("https://github.com/solo-swe/agentic-task-manager/releases/latest/")
    );
}

/// The download's progress goes to the page every 256 KB and at its end, not on every chunk the updater reports
#[test]
fn progress_is_sent_in_steps_and_at_the_end() {
    let total = Some(600 * 1024);
    let mut progress = Progress::new();
    let sent: Vec<u32> = (0..75)
        .filter_map(|_| downloaded(progress.chunk(8 * 1024, total)))
        .map(|(bytes, _)| bytes / 1024)
        .collect();
    // The first chunk, then every 256 KB, then the last
    assert_eq!(sent, [8, 264, 520, 600]);
    // Without a size, every 256 KB still
    let mut unsized_download = Progress::new();
    let count = (0..100)
        .filter(|_| unsized_download.chunk(8 * 1024, None).is_some())
        .count();
    assert_eq!(count, 4);
}

fn downloaded(message: Option<UpdateProgress>) -> Option<(u32, Option<u32>)> {
    match message? {
        UpdateProgress::Downloading { downloaded, total } => Some((downloaded, total)),
        UpdateProgress::Installing => None,
    }
}

/// A step is due at exactly `STEP` bytes since the last message, not a byte before
#[test]
fn progress_is_due_at_exactly_one_step() {
    let step = usize::try_from(Progress::STEP).expect("a step");
    let mut progress = Progress::new();
    assert_eq!(downloaded(progress.chunk(1, None)), Some((1, None)));
    assert_eq!(downloaded(progress.chunk(step - 1, None)), None);
    assert_eq!(
        downloaded(progress.chunk(1, None)),
        Some((u32::try_from(step).expect("fits") + 1, None))
    );
    assert_eq!(downloaded(Some(UpdateProgress::Installing)), None);
}

/// The end is sent once the size is reached, however little came since the last message; a single chunk that is
/// the whole archive is one message
#[test]
fn the_end_is_sent_even_within_a_step() {
    let mut progress = Progress::new();
    assert_eq!(
        downloaded(progress.chunk(10, Some(30))),
        Some((10, Some(30)))
    );
    assert_eq!(downloaded(progress.chunk(10, Some(30))), None);
    assert_eq!(
        downloaded(progress.chunk(10, Some(30))),
        Some((30, Some(30)))
    );
    let mut whole = Progress::new();
    assert_eq!(
        downloaded(whole.chunk(500, Some(500))),
        Some((500, Some(500)))
    );
    // A server that said too small a size: every chunk past it is the end
    let mut short = Progress::new();
    short.chunk(10, Some(5));
    assert_eq!(downloaded(short.chunk(1, Some(5))), Some((11, Some(5))));
}

/// Sizes past what a `u32` holds are sent as its largest, never wrapped
#[test]
#[cfg(target_pointer_width = "64")]
fn sizes_past_u32_are_capped() {
    let mut progress = Progress::new();
    let huge = 5 * 1024 * 1024 * 1024_u64;
    let chunk = usize::try_from(huge).expect("a 64-bit usize");
    assert_eq!(
        downloaded(progress.chunk(chunk, Some(2 * huge))),
        Some((u32::MAX, Some(u32::MAX)))
    );
}

/// ATM-677, audit A10: only a release newer than the running one is installable
#[test]
fn only_a_newer_release_is_installable() {
    for (current, offered) in [
        ("0.42.0", "0.43.0"),
        ("0.42.0", "v0.42.1"),
        ("0.9.9", "0.10.0"),
        ("0.42.0", "1.0.0"),
    ] {
        assert_eq!(
            installable(current, offered),
            Ok(()),
            "{current} → {offered}"
        );
    }
    for (current, offered, why) in [
        ("0.42.0", "0.42.0", "isn't newer"),
        ("0.42.0", "0.41.9", "isn't newer"),
        ("0.10.0", "0.9.9", "isn't newer"),
        ("0.42.0", "0.43.0-rc.1", "isn't a release's"),
        ("0.42.0", "0.43", "isn't a release's"),
        ("0.42.0", "0.43.0.1", "isn't a release's"),
        ("0.42.0", "", "isn't a release's"),
        ("0.42.0", "x.y.z", "isn't a release's"),
        ("dev", "0.43.0", "this app's version"),
    ] {
        let refused = installable(current, offered).expect_err(offered);
        assert!(refused.contains(why), "{current} → {offered}: {refused}");
    }
}

/// A release the updater found, at `version`, for an app running 0.46.0
fn release(version: &str) -> UpdateInfo {
    UpdateInfo {
        version: version.into(),
        current_version: "0.46.0".into(),
        notes: Some("New things".into()),
    }
}

/// ATM-908: a newer release is available, with its notes; none found, the same or an older one is up to date
#[test]
fn the_check_says_available_or_up_to_date() {
    for version in ["0.48.0", "v0.46.1", "1.0.0"] {
        assert_eq!(
            status_of("0.46.0", Some(release(version))),
            Ok(ReleaseStatus::Available {
                update: release(version)
            }),
            "{version}"
        );
    }
    let up_to_date = Ok(ReleaseStatus::UpToDate {
        current_version: "0.46.0".into(),
    });
    assert_eq!(status_of("0.46.0", None), up_to_date, "none found");
    for version in ["0.46.0", "0.45.9", "v0.9.0"] {
        assert_eq!(
            status_of("0.46.0", Some(release(version))),
            up_to_date,
            "{version}"
        );
    }
}

/// ATM-908: a version that isn't a release's, the latest's or the running app's, is an error the check reports,
/// never an update offered that the install would refuse
#[test]
fn a_malformed_version_is_an_error() {
    for (current, version, why) in [
        (
            "0.46.0",
            "0.48.0-rc.1",
            "the latest release's version \"0.48.0-rc.1\"",
        ),
        ("0.46.0", "0.48", "the latest release's version \"0.48\""),
        ("0.46.0", "", "the latest release's version \"\""),
        ("dev", "0.48.0", "this app's version \"dev\""),
    ] {
        let error = status_of(current, Some(release(version))).expect_err(version);
        assert!(error.starts_with(why), "{current} → {version}: {error}");
    }
    // None found needs no version: a dev build is up to date with nothing newer
    assert!(status_of("dev", None).is_ok());
}

/// What the page reads: `status`, and the update or the running version
#[test]
fn the_status_is_tagged() {
    let available = ReleaseStatus::Available {
        update: release("0.48.0"),
    };
    assert_eq!(
        serde_json::to_value(available).unwrap(),
        serde_json::json!({"status": "available", "update": {"version": "0.48.0", "current_version": "0.46.0", "notes": "New things"}})
    );
    for (status, name) in [
        (
            ReleaseStatus::UpToDate {
                current_version: "0.46.0".into(),
            },
            "up_to_date",
        ),
        (
            ReleaseStatus::NotUpdatable {
                current_version: "0.46.0".into(),
            },
            "not_updatable",
        ),
    ] {
        assert_eq!(
            serde_json::to_value(status).unwrap(),
            serde_json::json!({"status": name, "current_version": "0.46.0"})
        );
    }
}

/// What the check answers the page: the versions and the notes, by these names
#[test]
fn an_update_is_its_version_the_running_one_and_its_notes() {
    let update = UpdateInfo {
        version: "0.42.0".into(),
        current_version: "0.41.0".into(),
        notes: None,
    };
    assert_eq!(
        serde_json::to_value(update).unwrap(),
        serde_json::json!({"version": "0.42.0", "current_version": "0.41.0", "notes": null})
    );
}

/// What the page reads: `step`, and the bytes while downloading
#[test]
fn progress_is_tagged_by_its_step() {
    let downloading = UpdateProgress::Downloading {
        downloaded: 10,
        total: Some(20),
    };
    assert_eq!(
        serde_json::to_value(downloading).unwrap(),
        serde_json::json!({ "step": "downloading", "downloaded": 10, "total": 20 })
    );
    assert_eq!(
        serde_json::to_value(UpdateProgress::Installing).unwrap(),
        serde_json::json!({ "step": "installing" })
    );
}

/// The bundler checks the update archive's signature against `plugins.updater.pubkey` in tauri.conf.json, and the
/// plugin starts from it: the same key as the app checks updates with
#[test]
fn the_config_has_the_same_key() {
    let conf: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).expect("tauri.conf.json");
    assert_eq!(conf["plugins"]["updater"]["pubkey"], PUBKEY);
}
