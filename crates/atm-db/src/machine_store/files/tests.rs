//! The file backend's own cases: where its file is, and that it is written whole, readable by its owner only, in a
//! state folder made when there is none. What every backend promises is `machine_store::tests`.

use atm_common::test_dir::TestDir;
use atm_common::{Instant, Machine, MachineHost, MachineId};

use super::{FileMachineStore, MACHINES_FILE};
use crate::machine_store::MachineStore;

fn add_home(record: &mut atm_common::MachinesRecord) -> atm_common::Result<()> {
    record.add(Machine::new(
        MachineId::parse("home").unwrap(),
        "Home",
        MachineHost::parse("home-server").unwrap(),
        None,
        None,
        Instant::parse("2026-12-14T08:00:00Z").unwrap(),
    ))
}

#[test]
fn a_change_writes_the_file_in_a_state_folder_made_for_it() {
    let dir = TestDir::new();
    let home = dir.path().join("state");
    FileMachineStore::at(&home).update(&mut add_home).unwrap();

    let text = std::fs::read_to_string(home.join(MACHINES_FILE)).unwrap();
    assert_eq!(
        text,
        "machines.0 = home\nmachines.0.added_at = 2026-12-14T08:00:00Z\nmachines.0.host = home-server\n\
         machines.0.name = Home\nmachines.0.route = ssh\n"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(home.join(MACHINES_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

/// `machines.json`, an earlier atm's, is moved to config the first time it is read
#[test]
fn an_earlier_atms_json_file_is_moved_to_config() {
    let dir = TestDir::new();
    let json = dir.path().join("machines.json");
    std::fs::write(
        &json,
        r#"{"version":1,"machines":[{"id":"home","host":"home-server","name":"Home"}]}"#,
    )
    .unwrap();
    let store = FileMachineStore::at(dir.path());
    assert_eq!(store.machines().machines()[0].name(), "Home");
    assert!(!json.exists());
    assert_eq!(
        std::fs::read_to_string(dir.path().join(MACHINES_FILE)).unwrap(),
        "machines.0 = home\nmachines.0.host = home-server\nmachines.0.name = Home\n"
    );
}

#[test]
fn a_state_folder_that_cant_be_made_is_the_stores_failure() {
    let dir = TestDir::new();
    // A file where the state folder would be
    let home = dir.path().join("state");
    std::fs::write(&home, "").unwrap();
    let failed = FileMachineStore::at(&home)
        .update(&mut add_home)
        .unwrap_err();
    assert!(
        matches!(failed, atm_common::Error::Failed { .. }),
        "{failed}"
    );
}

#[test]
fn a_file_that_cant_be_written_is_the_stores_failure() {
    let dir = TestDir::new();
    // A folder where the file would be
    std::fs::create_dir(dir.path().join(MACHINES_FILE)).unwrap();
    let failed = FileMachineStore::at(dir.path())
        .update(&mut add_home)
        .unwrap_err();
    assert!(
        matches!(failed, atm_common::Error::Failed { .. }),
        "{failed}"
    );
}
