use std::num::NonZeroU16;

use serde_json::json;

use super::*;

fn at() -> Instant {
    Instant::parse("2026-12-14T08:00:00Z").unwrap()
}

fn host(text: &str) -> MachineHost {
    MachineHost::parse(text).unwrap()
}

fn machine(id: &str, host_name: &str) -> Machine {
    Machine::new(
        MachineId::parse(id).unwrap(),
        "Build box",
        host(host_name),
        None,
        None,
        at(),
    )
}

#[test]
fn ids_are_letters_digits_and_dashes() {
    for id in ["build-box", "a", "B0x", &"a".repeat(32)] {
        assert_eq!(MachineId::parse(id).unwrap().as_str(), id);
    }
    for id in [
        "",
        "-box",
        "build.box",
        "build box",
        "box@lan",
        "é",
        &"a".repeat(33),
    ] {
        let error = MachineId::parse(id).unwrap_err().to_string();
        assert!(error.contains("isn't a machine ID"), "{id:?}: {error}");
    }
}

#[test]
fn a_hosts_id_is_its_first_label_made_unique() {
    let none_taken = |_: &MachineId| false;
    assert_eq!(
        MachineId::from_host(&host("build-box.lan"), none_taken).as_str(),
        "build-box"
    );
    assert_eq!(
        MachineId::from_host(&host("Build_Box"), none_taken).as_str(),
        "build-box"
    );
    // An IP address whole: its first label alone names nothing (ATM-1060: "192 couldn't be reached")
    assert_eq!(
        MachineId::from_host(&host("10.0.0.7"), none_taken).as_str(),
        "10-0-0-7"
    );
    assert_eq!(
        MachineId::from_host(&host("fe80::1"), none_taken).as_str(),
        "fe80-1"
    );
    assert_eq!(
        MachineId::from_host(&host("2001:db8:85a3::8a2e:370:7334"), none_taken).as_str(),
        "2001-db8-85a3-8a2e-370-7334"
    );
    // A host name is still its first label
    assert_eq!(
        MachineId::from_host(&host("10.lan"), none_taken).as_str(),
        "10"
    );
    assert_eq!(
        MachineId::from_host(&host("_"), none_taken).as_str(),
        "machine"
    );
    assert_eq!(
        MachineId::from_host(&host("..."), none_taken).as_str(),
        "machine"
    );
    let long = MachineId::from_host(
        &host(&format!("{}-{}", "a".repeat(27), "b".repeat(9))),
        none_taken,
    );
    assert_eq!(
        long.as_str(),
        "a".repeat(27),
        "cut to leave room for a number, no dash left at its end"
    );

    let taken = |id: &MachineId| ["build-box", "build-box-2"].contains(&id.as_str());
    assert_eq!(
        MachineId::from_host(&host("build-box"), taken).as_str(),
        "build-box-3"
    );
}

#[test]
fn hosts_never_read_as_an_option_or_hold_a_shell_character() {
    for text in [
        "build-box.lan",
        "build-box",
        "10.0.0.7",
        "fe80::1",
        "host_1",
        &"a".repeat(253),
    ] {
        assert_eq!(host(text).as_str(), text);
    }
    for text in [
        "",
        "-oProxyCommand=x",
        "a b",
        "a;b",
        "a$(b)",
        "a`b`",
        "'a'",
        "a\nb",
        "user@host",
        "[::1]",
        "é",
    ] {
        let error = MachineHost::parse(text).unwrap_err().to_string();
        assert!(error.contains("isn't a host"), "{text:?}: {error}");
    }
    assert!(MachineHost::parse(&"a".repeat(254)).is_err());
}

#[test]
fn users_are_names_that_never_read_as_an_option() {
    for text in ["me", "first.last", "a_b-c", &"u".repeat(32)] {
        assert_eq!(MachineUser::parse(text).unwrap().as_str(), text);
    }
    for text in ["", "-l", "a b", "me@host", "a;b", "é", &"u".repeat(33)] {
        let error = MachineUser::parse(text).unwrap_err().to_string();
        assert!(error.contains("isn't a user name"), "{text:?}: {error}");
    }
}

#[test]
fn names_are_short_lines() {
    for name in ["Build box", "é", &"n".repeat(64)] {
        assert!(check_machine_name(name).is_ok(), "{name:?}");
    }
    for name in ["", "   ", "a\nb", &"n".repeat(65)] {
        let error = check_machine_name(name).unwrap_err().to_string();
        assert!(error.contains("isn't a machine name"), "{name:?}: {error}");
    }
}

#[test]
fn a_machine_is_written_as_the_design_has_it() {
    let full = Machine::new(
        MachineId::parse("build-box").unwrap(),
        "Build box",
        host("build-box.lan"),
        Some(MachineUser::parse("me").unwrap()),
        NonZeroU16::new(2222),
        at(),
    );
    assert_eq!(
        serde_json::to_value(&full).unwrap(),
        json!({"id": "build-box", "name": "Build box", "host": "build-box.lan", "user": "me", "port": 2222,
               "route": "ssh", "added_at": "2026-12-14T08:00:00Z"})
    );
    assert_eq!(
        (
            full.id().as_str(),
            full.name(),
            full.host().as_str(),
            full.user().map(MachineUser::as_str)
        ),
        ("build-box", "Build box", "build-box.lan", Some("me"))
    );
    assert_eq!(
        (full.port(), full.route(), full.added_at()),
        (NonZeroU16::new(2222), Some(MachineRoute::Ssh), Some(at()))
    );

    let plain = machine("home", "home-server");
    assert_eq!(
        serde_json::to_value(&plain).unwrap(),
        json!({"id": "home", "name": "Build box", "host": "home-server", "route": "ssh", "added_at": "2026-12-14T08:00:00Z"})
    );
}

/// The list entry of `value` and `keys`
fn listed(value: Option<&str>, keys: &[(&str, &str)]) -> ConfigEntry {
    ConfigEntry {
        value: value.map(String::from),
        keys: ConfigValues::of(keys).unwrap(),
    }
}

#[test]
fn a_machine_needs_an_id_and_a_host_and_reads_the_rest_leniently() {
    for refused in [
        listed(None, &[("host", "box")]),
        listed(Some("box"), &[]),
        listed(Some("-x"), &[("host", "box")]),
        listed(Some("box"), &[("host", "-oProxyCommand=sh")]),
    ] {
        assert_eq!(Machine::from_config(&refused), None, "{refused:?}");
    }

    let odd = listed(
        Some("box"),
        &[
            ("host", "box.lan"),
            ("user", "a b"),
            ("port", "0"),
            ("route", "carrier-pigeon"),
            ("added_at", "soon"),
            ("color", "red"),
        ],
    );
    let read = Machine::from_config(&odd).unwrap();
    assert_eq!(
        (
            read.name(),
            read.user(),
            read.port(),
            read.route(),
            read.added_at()
        ),
        ("box", None, None, None, None)
    );
    assert_eq!(read.to_config(), odd, "written back as the file had it");

    let mut renamed = read;
    renamed.rename("The box");
    assert_eq!(renamed.to_config().keys.get("name"), Some("The box"));
}

#[test]
fn a_machine_is_written_with_its_keys_under_its_id() {
    let mut box_ = Machine::new(
        MachineId::parse("box").unwrap(),
        "Box",
        host("box.lan"),
        Some(MachineUser::parse("me").unwrap()),
        NonZeroU16::new(2222),
        at(),
    );
    box_.set_os(MachineOs::Macos);
    let written = box_.to_config();
    assert_eq!(
        written,
        listed(
            Some("box"),
            &[
                ("name", "Box"),
                ("host", "box.lan"),
                ("user", "me"),
                ("port", "2222"),
                ("route", "ssh"),
                ("added_at", "2026-12-14T08:00:00Z"),
                ("os", "macos"),
            ]
        )
    );
    assert_eq!(Machine::from_config(&written), Some(box_));
}

/// ATM-1092: a machine's system, as its connection said, kept for its header's icon; one this atm doesn't name reads
/// as missing and is kept as the file had it
#[test]
fn a_machines_system_is_kept_as_its_connection_said() {
    for (rust, os) in [
        ("linux", Some(MachineOs::Linux)),
        ("macos", Some(MachineOs::Macos)),
        ("windows", Some(MachineOs::Windows)),
        ("freebsd", None),
        ("", None),
    ] {
        assert_eq!(MachineOs::of_rust(rust), os, "{rust:?}");
    }
    let mut box_ = machine("box", "box.lan");
    assert_eq!(box_.os(), None);
    assert!(box_.set_os(MachineOs::Linux), "new");
    assert!(!box_.set_os(MachineOs::Linux), "the same again");
    assert_eq!(box_.os(), Some(MachineOs::Linux));
    let written = box_.to_config();
    assert_eq!(written.keys.get("os"), Some("linux"));
    assert_eq!(Machine::from_config(&written), Some(box_));

    let odd = listed(Some("box"), &[("host", "box.lan"), ("os", "plan9")]);
    let read = Machine::from_config(&odd).unwrap();
    assert_eq!(read.os(), None);
    assert_eq!(read.to_config(), odd);
}

#[test]
fn the_record_lists_machines_in_the_order_they_were_added() {
    let mut record = MachinesRecord::default();
    assert_eq!(record.to_text(), "");
    record.add(machine("build-box", "build-box.lan")).unwrap();
    record.add(machine("home", "home-server")).unwrap();
    let error = record.add(machine("home", "elsewhere")).unwrap_err();
    assert_eq!(
        error.to_string(),
        Error::Invalid("there is a machine home already".into()).to_string()
    );
    let ids = |r: &MachinesRecord| {
        r.machines()
            .iter()
            .map(|m| m.id().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&record), ["build-box", "home"]);

    let home = MachineId::parse("home").unwrap();
    record.machine_mut(&home).unwrap().rename("Home server");
    assert_eq!(record.machine(&home).unwrap().name(), "Home server");

    let text = record.to_text();
    assert!(
        text.starts_with("machines.0 = build-box\nmachines.0.added_at = "),
        "{text}"
    );
    assert_eq!(MachinesRecord::of_text(&text), record);

    assert_eq!(
        record
            .remove(&MachineId::parse("build-box").unwrap())
            .unwrap()
            .host()
            .as_str(),
        "build-box.lan"
    );
    assert_eq!(ids(&record), ["home"]);

    let gone = MachineId::parse("gone").unwrap();
    let not_found = Error::NotFound("no machine gone (see `atm machine list`)".into()).to_string();
    assert_eq!(record.remove(&gone).unwrap_err().to_string(), not_found);
    assert_eq!(
        record.machine_mut(&gone).unwrap_err().to_string(),
        not_found
    );
    assert!(record.machine(&gone).is_none());
}

#[test]
fn a_record_atm_cant_read_is_empty_and_a_machine_it_cant_is_left_out() {
    for text in ["", "not config", "machines = 5", "machines.0.host = box"] {
        assert!(
            MachinesRecord::of_text(text).machines().is_empty(),
            "{text:?}"
        );
    }

    let text = "later = true\nmachines.0 = box\nmachines.0.host = box\nmachines.1 = -bad\nmachines.1.host = x\n";
    let record = MachinesRecord::of_text(text);
    assert_eq!(record.machines().len(), 1);
    assert_eq!(
        record.to_text(),
        "later = true\nmachines.0 = box\nmachines.0.host = box\n",
        "the file's other keys kept, the machine it can't read gone"
    );
}

/// `machines.json`, an earlier atm's, is read leniently to be moved
#[test]
fn a_json_file_is_read_to_be_moved() {
    let text = r#"{"version":1,"machines":[{"id":"box","host":"box","port":"x"},{"id":"-bad","host":"x"}]}"#;
    let moved = MachinesRecord::config_of_json(text).unwrap();
    assert_eq!(moved.to_text(), "machines.0 = box\nmachines.0.host = box\n");
    assert_eq!(MachinesRecord::config_of_json("not json"), None);
    let served = serde_json::to_value(machine("home", "home-server")).unwrap();
    assert_eq!(
        served,
        json!({"id": "home", "name": "Build box", "host": "home-server", "route": "ssh", "added_at": "2026-12-14T08:00:00Z"}),
        "served with what it reads"
    );
}
