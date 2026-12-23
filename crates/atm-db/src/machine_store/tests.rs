//! What every backend promises, each case run on both: the file one in a test's own state folder.

use atm_common::test_dir::TestDir;
use atm_common::{Error, Instant, Machine, MachineHost, MachineId};

use super::{FileMachineStore, MACHINES_FILE, MachineStore, MemoryMachineStore};

/// Each backend, empty, and what keeps it alive (the file one's folder).
fn backends() -> Vec<(&'static str, Box<dyn MachineStore>, Option<TestDir>)> {
    let dir = TestDir::new();
    vec![
        (
            "file",
            Box::new(FileMachineStore::at(&dir.path().join("state"))),
            Some(dir),
        ),
        ("memory", Box::new(MemoryMachineStore::default()), None),
    ]
}

fn machine(id: &str) -> Machine {
    Machine::new(
        MachineId::parse(id).unwrap(),
        id,
        MachineHost::parse(&format!("{id}.lan")).unwrap(),
        None,
        None,
        Instant::parse("2026-12-14T08:00:00Z").unwrap(),
    )
}

fn ids(store: &dyn MachineStore) -> Vec<String> {
    store
        .machines()
        .machines()
        .iter()
        .map(|m| m.id().to_string())
        .collect()
}

#[test]
fn nothing_kept_lists_no_machine() {
    for (backend, store, _dir) in backends() {
        assert!(store.machines().machines().is_empty(), "{backend}");
    }
}

#[test]
fn each_change_is_kept_on_top_of_the_last() {
    for (backend, store, _dir) in backends() {
        store
            .update(&mut |record| record.add(machine("build-box")))
            .unwrap();
        store
            .update(&mut |record| record.add(machine("home")))
            .unwrap();
        assert_eq!(ids(&*store), ["build-box", "home"], "{backend}");
        store
            .update(&mut |record| {
                record
                    .remove(&MachineId::parse("build-box").unwrap())
                    .map(drop)
            })
            .unwrap();
        assert_eq!(ids(&*store), ["home"], "{backend}");
    }
}

#[test]
fn a_change_refused_keeps_nothing() {
    for (backend, store, _dir) in backends() {
        store
            .update(&mut |record| record.add(machine("home")))
            .unwrap();
        let refused = store
            .update(&mut |record| {
                record.add(machine("other"))?;
                record.add(machine("home"))
            })
            .expect_err(backend);
        assert!(matches!(refused, Error::Invalid(_)), "{backend}: {refused}");
        assert_eq!(ids(&*store), ["home"], "{backend}");
    }
}

#[test]
fn a_record_that_isnt_one_lists_none_and_the_next_change_replaces_it() {
    let dir = TestDir::new();
    std::fs::write(dir.path().join(MACHINES_FILE), "not config").unwrap();
    let stores: Vec<(&str, Box<dyn MachineStore>)> = vec![
        ("file", Box::new(FileMachineStore::at(dir.path()))),
        (
            "memory",
            Box::new(MemoryMachineStore::of_text("not config")),
        ),
    ];
    for (backend, store) in stores {
        assert!(store.machines().machines().is_empty(), "{backend}");
        store
            .update(&mut |record| record.add(machine("home")))
            .unwrap();
        assert_eq!(ids(&*store), ["home"], "{backend}");
    }
}

#[test]
fn what_a_newer_atm_kept_stays_through_a_change() {
    let newer =
        "groups.0 = 1\nmachines.0 = phone\nmachines.0.host = phone\nmachines.0.route = direct\n";
    let store = MemoryMachineStore::of_text(newer);
    assert_eq!(
        store.machines().machines()[0].route(),
        None,
        "a route this atm doesn't know"
    );
    store
        .update(&mut |record| record.add(machine("home")))
        .unwrap();
    let kept = store.text();
    for line in [
        "groups.0 = 1",
        "machines.0.route = direct",
        "machines.1 = home",
    ] {
        assert!(kept.lines().any(|l| l == line), "{line} in {kept}");
    }
}
