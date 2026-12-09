//! The registry's files watched by the file system, for real. Through its files alone, its tests are `tests`.

use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atm-db-registry-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn a_project(dir: &Path, id: &str) -> String {
    let folder = dir.join(id);
    std::fs::create_dir_all(folder.join(TASK_DIR)).unwrap();
    std::fs::write(
        folder.join(TASK_DIR).join(TASKS_FILE),
        to_json(&json!({"meta": {"id": id, "project": id}, "tasks": []})),
    )
    .unwrap();
    folder.shown()
}

/// T-555: a workspace's subscription tells when its list changes, and when a workspace is made; nothing once dropped
#[test]
fn a_registry_subscription_tells_when_the_list_or_the_workspaces_change() {
    use crate::subscription::{quiet, told};
    use std::time::Duration;
    let dir = scratch("subscribe");
    let home = dir.join("state");
    let registry = FileRegistry::at(&home);
    write_registry(&registry.file(), &WorkspaceRecord::empty()).unwrap();
    let (on_change, received) = told();
    let subscription = registry.subscribe(on_change).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    registry
        .add_project(Some(&a_project(&dir, "one")), &dir)
        .unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the list's change");
    let _ = quiet(&received);
    assert!(FileRegistry::workspace(&home, "work").create().unwrap());
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of a workspace made");
    drop(subscription);
    std::thread::sleep(Duration::from_millis(100));
    registry.remove_project("one", &dir).unwrap();
    assert!(quiet(&received), "nothing once dropped");
    std::fs::remove_dir_all(&dir).unwrap();
}
