//! What every [`WorkspaceStore`] promises, each case run on both backends (the files in a test's own state folder,
//! and memory), so they can't drift apart; and the rules they share. The file backend's own cases (its layout, a
//! damaged file, the legacy file, its lock) are `files::tests`.

use atm_common::{Error, Order, ProjectEntry, ProjectId, WorkspaceId, WorkspaceRecord};
use serde_json::json;

use super::{
    FileWorkspaceStore, LookEdit, MemoryWorkspaceStore, WorkspaceStore, accessed_first,
    display_order, moved,
};
use atm_common::test_dir::TestDir;

fn w(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).unwrap()
}

fn p(id: &str) -> ProjectId {
    ProjectId::parse(id).unwrap()
}

fn ids(list: &[&str]) -> Vec<WorkspaceId> {
    list.iter().map(|id| w(id)).collect()
}

fn entry(id: &str) -> ProjectEntry {
    let at = atm_common::Instant::parse("2026-12-10T00:00:00Z").unwrap();
    ProjectEntry::new(&p(id), id, &format!("/w/{id}"), at)
}

fn listed(store: &dyn WorkspaceStore, workspace: &str, order: Order) -> Vec<String> {
    store
        .projects(&w(workspace), order)
        .iter()
        .map(|e| e.id().map(ToString::to_string).unwrap_or_default())
        .collect()
}

fn add(store: &dyn WorkspaceStore, workspace: &str, project: &str) {
    store
        .update(&w(workspace), &mut |record| {
            record.add(entry(project));
            Ok(true)
        })
        .unwrap();
}

fn look(name: Option<&str>, icon: Option<&str>, color: Option<&str>) -> LookEdit {
    LookEdit {
        name: name.map(String::from),
        icon: icon.map(String::from),
        color: color.map(String::from),
    }
}

/// Each case, on a store in a test's own state folder and on one in memory.
macro_rules! on_both {
    ($($case:ident),* $(,)?) => {
        mod files {
            $(#[test] fn $case() {
                let dir = atm_common::test_dir::TestDir::new();
                super::$case(&super::FileWorkspaceStore::at(dir.path(), None));
            })*
        }
        mod memory {
            $(#[test] fn $case() { super::$case(&super::MemoryWorkspaceStore::new()); })*
        }
    };
}

on_both!(
    only_default_is_there_at_first_and_always,
    a_workspace_is_made_once_and_listed_default_first_then_by_id,
    a_workspace_is_deleted_unless_it_is_default_or_not_there,
    a_workspace_is_renamed_to_a_free_id_and_default_takes_no_part,
    workspaces_move_and_the_order_follows_renames_deletes_and_new_ones,
    a_look_is_set_cleared_and_checked_and_kept_with_the_projects,
    projects_are_changed_in_one_step_and_a_failed_change_keeps_nothing,
    a_change_to_a_workspace_that_isnt_there_is_refused,
    what_was_accessed_comes_first_and_follows_its_workspace,
    the_revision_changes_with_the_record_and_only_then,
    remote_projects_are_read_by_machine_in_the_files_order,
);

/// ATM-1043: a workspace's remote projects are read without a change, a group per machine as kept; none for one with
/// none or a workspace that isn't there
fn remote_projects_are_read_by_machine_in_the_files_order(store: &dyn WorkspaceStore) {
    let at = atm_common::Instant::parse("2026-12-10T00:00:00Z").unwrap();
    let machine = |id: &str| atm_common::MachineId::parse(id).unwrap();
    assert_eq!(store.machine_groups(&w("default")), []);
    store
        .update(&w("default"), &mut |record| {
            record.add_remote(
                &machine("box"),
                atm_common::RemoteEntry::project(w("default"), p("atm"), "ATM", "/src/atm", at),
            );
            record.add_remote(
                &machine("home"),
                atm_common::RemoteEntry::all(w("work"), at),
            );
            Ok(true)
        })
        .unwrap();
    let groups: Vec<(String, usize)> = store
        .machine_groups(&w("default"))
        .iter()
        .map(|g| (g.machine().to_string(), g.entries().len()))
        .collect();
    assert_eq!(groups, [("box".to_string(), 1), ("home".to_string(), 1)]);
    assert_eq!(store.machine_groups(&w("nowhere")), []);
}

fn only_default_is_there_at_first_and_always(store: &dyn WorkspaceStore) {
    assert_eq!(store.workspaces(Order::Display), ids(&["default"]));
    assert_eq!(store.workspaces(Order::LastAccessed), ids(&["default"]));
    assert!(store.exists(&w("default")));
    assert!(!store.exists(&w("work")));
    assert!(!store.create(&w("default")).unwrap(), "there already");
    assert_eq!(
        listed(store, "default", Order::Display),
        Vec::<String>::new()
    );
    assert!(store.look(&w("default")).is_empty());
    assert_eq!(
        listed(store, "nowhere", Order::Display),
        Vec::<String>::new(),
        "none for one not there"
    );
}

fn a_workspace_is_made_once_and_listed_default_first_then_by_id(store: &dyn WorkspaceStore) {
    for id in ["zeta", "alpha", "-x"] {
        assert!(store.create(&w(id)).unwrap(), "{id}");
    }
    assert!(!store.create(&w("alpha")).unwrap(), "made once");
    assert!(store.exists(&w("alpha")));
    assert_eq!(
        store.workspaces(Order::Display),
        ids(&["default", "-x", "alpha", "zeta"])
    );
}

fn a_workspace_is_deleted_unless_it_is_default_or_not_there(store: &dyn WorkspaceStore) {
    store.create(&w("work")).unwrap();
    add(store, "work", "one");
    store.delete(&w("work")).unwrap();
    assert!(!store.exists(&w("work")));
    assert!(matches!(store.delete(&w("work")), Err(Error::NotFound(_))));
    assert!(matches!(
        store.delete(&w("default")),
        Err(Error::Refused(_))
    ));
    assert_eq!(store.workspaces(Order::Display), ids(&["default"]));
    // Made again, it is empty: what it listed went with it
    store.create(&w("work")).unwrap();
    assert_eq!(listed(store, "work", Order::Display), Vec::<String>::new());
}

fn a_workspace_is_renamed_to_a_free_id_and_default_takes_no_part(store: &dyn WorkspaceStore) {
    store.create(&w("work")).unwrap();
    store.create(&w("taken")).unwrap();
    add(store, "work", "one");
    assert!(matches!(
        store.rename(&w("work"), &w("default")),
        Err(Error::Refused(_))
    ));
    assert!(matches!(
        store.rename(&w("default"), &w("other")),
        Err(Error::Refused(_))
    ));
    let error = store.rename(&w("work"), &w("taken")).unwrap_err();
    assert_eq!(error.to_string(), "there is a workspace taken already");
    assert!(matches!(
        store.rename(&w("nope"), &w("other")),
        Err(Error::NotFound(_))
    ));
    store.rename(&w("work"), &w("job")).unwrap();
    assert!(!store.exists(&w("work")));
    assert_eq!(
        listed(store, "job", Order::Display),
        ["one"],
        "its projects follow it"
    );
}

fn workspaces_move_and_the_order_follows_renames_deletes_and_new_ones(store: &dyn WorkspaceStore) {
    for id in ["work", "home", "lab"] {
        store.create(&w(id)).unwrap();
    }
    assert_eq!(
        store.move_before(&w("work"), Some(&w("default"))).unwrap(),
        ids(&["work", "default", "home", "lab"])
    );
    assert_eq!(
        store.move_before(&w("default"), None).unwrap(),
        ids(&["work", "home", "lab", "default"])
    );
    assert!(matches!(
        store.move_before(&w("lab"), Some(&w("lab"))),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        store.move_before(&w("nope"), None),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.move_before(&w("lab"), Some(&w("nope"))),
        Err(Error::NotFound(_))
    ));
    assert_eq!(
        store.workspaces(Order::Display),
        ids(&["work", "home", "lab", "default"]),
        "unchanged"
    );
    store.rename(&w("home"), &w("house")).unwrap();
    store.delete(&w("lab")).unwrap();
    store.create(&w("new")).unwrap();
    assert_eq!(
        store.workspaces(Order::Display),
        ids(&["work", "house", "default", "new"])
    );
}

fn a_look_is_set_cleared_and_checked_and_kept_with_the_projects(store: &dyn WorkspaceStore) {
    store.create(&w("work")).unwrap();
    add(store, "work", "one");
    let set = store
        .edit_look(
            &w("work"),
            &look(Some("Work"), Some("briefcase"), Some("blue")),
        )
        .unwrap();
    assert_eq!(
        json!(set),
        json!({"name": "Work", "icon": "briefcase", "color": "blue"})
    );
    store
        .edit_look(&w("work"), &look(Some(""), None, Some("")))
        .unwrap();
    assert_eq!(
        json!(store.look(&w("work"))),
        json!({"icon": "briefcase"}),
        "empty clears, absent stays"
    );
    assert_eq!(listed(store, "work", Order::Display), ["one"]);
    assert!(matches!(
        store.edit_look(&w("work"), &look(None, None, Some("teal"))),
        Err(Error::Invalid(_))
    ));
    assert_eq!(
        json!(store.look(&w("work"))),
        json!({"icon": "briefcase"}),
        "refused, nothing kept"
    );
    store
        .edit_look(&w("default"), &look(Some("Everything"), None, None))
        .unwrap();
    assert_eq!(
        store.look(&w("default")).name.as_deref(),
        Some("Everything")
    );
    assert!(matches!(
        store.edit_look(&w("nope"), &look(Some("x"), None, None)),
        Err(Error::NotFound(_))
    ));
}

fn projects_are_changed_in_one_step_and_a_failed_change_keeps_nothing(store: &dyn WorkspaceStore) {
    add(store, "default", "one");
    add(store, "default", "two");
    assert_eq!(
        listed(store, "default", Order::Display),
        ["one", "two"],
        "in the order added"
    );
    let failed = store.update(&w("default"), &mut |record: &mut WorkspaceRecord| {
        record.take(|_| true);
        Err(Error::Invalid("no".into()))
    });
    assert!(matches!(failed, Err(Error::Invalid(_))));
    assert_eq!(
        listed(store, "default", Order::Display),
        ["one", "two"],
        "nothing kept"
    );
    let unchanged = store.update(&w("default"), &mut |record| {
        record.take(|_| true);
        Ok(false)
    });
    assert_eq!(unchanged.unwrap().damaged, None);
    assert_eq!(
        listed(store, "default", Order::Display),
        ["one", "two"],
        "said unchanged: not kept"
    );
    let tried = store
        .try_update(&w("default"), &mut |record| {
            record.take(|e| e.id() == Some(&p("one")));
            Ok(true)
        })
        .unwrap();
    assert!(tried.is_some(), "nothing else under way");
    assert_eq!(listed(store, "default", Order::Display), ["two"]);
}

fn a_change_to_a_workspace_that_isnt_there_is_refused(store: &dyn WorkspaceStore) {
    let mut called = false;
    let refused = store.update(&w("nope"), &mut |_| {
        called = true;
        Ok(true)
    });
    assert!(matches!(refused, Err(Error::NotFound(_))));
    assert!(!called, "the change isn't asked");
    assert!(!store.exists(&w("nope")), "nor made");
    // Nor is one opened: nothing is kept of it
    assert!(matches!(
        store.accessed(&w("nope"), Some(&p("a"))),
        Err(Error::NotFound(_))
    ));
    assert_eq!(store.workspaces(Order::LastAccessed), ids(&["default"]));
}

fn what_was_accessed_comes_first_and_follows_its_workspace(store: &dyn WorkspaceStore) {
    for id in ["work", "home"] {
        store.create(&w(id)).unwrap();
    }
    for project in ["a", "b", "c"] {
        add(store, "work", project);
    }
    store.accessed(&w("home"), None).unwrap();
    store.accessed(&w("work"), Some(&p("c"))).unwrap();
    store.accessed(&w("work"), Some(&p("b"))).unwrap();
    assert_eq!(
        store.workspaces(Order::LastAccessed),
        ids(&["work", "home", "default"])
    );
    assert_eq!(
        store.workspaces(Order::Display),
        ids(&["default", "home", "work"]),
        "the display order stays"
    );
    assert_eq!(listed(store, "work", Order::LastAccessed), ["b", "c", "a"]);
    assert_eq!(listed(store, "work", Order::Display), ["a", "b", "c"]);
    // A project opened that the workspace no longer lists is left out
    store.accessed(&w("work"), Some(&p("gone"))).unwrap();
    assert_eq!(listed(store, "work", Order::LastAccessed), ["b", "c", "a"]);
    store.rename(&w("work"), &w("job")).unwrap();
    assert_eq!(
        store.workspaces(Order::LastAccessed),
        ids(&["job", "home", "default"])
    );
    assert_eq!(listed(store, "job", Order::LastAccessed), ["b", "c", "a"]);
    store.delete(&w("home")).unwrap();
    store.create(&w("home")).unwrap();
    assert_eq!(
        store.workspaces(Order::LastAccessed),
        ids(&["job", "default", "home"]),
        "made again, never opened"
    );
}

fn the_revision_changes_with_the_record_and_only_then(store: &dyn WorkspaceStore) {
    assert_eq!(
        store.revision(&w("work")),
        None,
        "none while it has none kept"
    );
    store.create(&w("work")).unwrap();
    let made = store.revision(&w("work"));
    assert!(made.is_some());
    // A file's time can be as coarse as the file system's: a change of size is certain
    add(store, "work", "a-project-with-a-long-id");
    let added = store.revision(&w("work"));
    assert_ne!(added, made);
    store.update(&w("work"), &mut |_| Ok(false)).unwrap();
    assert_eq!(store.revision(&w("work")), added, "unchanged");
    store.accessed(&w("work"), None).unwrap();
    assert_eq!(
        store.revision(&w("work")),
        added,
        "an access isn't a change of its record"
    );
}

#[test]
fn the_display_order_is_the_moved_ones_then_the_rest_and_never_one_gone() {
    let all = ids(&["default", "a", "b", "c"]);
    assert_eq!(display_order(&all, &[]), all);
    assert_eq!(
        display_order(&all, &ids(&["c", "gone", "a", "c"])),
        ids(&["c", "a", "default", "b"])
    );
}

#[test]
fn moving_puts_it_just_before_the_other_or_last() {
    let order = ids(&["a", "b", "c"]);
    assert_eq!(
        moved(order.clone(), &w("c"), Some(&w("a"))).unwrap(),
        ids(&["c", "a", "b"])
    );
    assert_eq!(
        moved(order.clone(), &w("a"), None).unwrap(),
        ids(&["b", "c", "a"])
    );
    assert_eq!(
        moved(order.clone(), &w("a"), Some(&w("c"))).unwrap(),
        ids(&["b", "a", "c"])
    );
    assert_eq!(
        moved(order.clone(), &w("a"), Some(&w("a")))
            .unwrap_err()
            .to_string(),
        "a can't move before itself"
    );
    assert!(matches!(
        moved(order, &w("x"), None),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn accessed_first_keeps_the_accessed_order_then_the_rest_in_theirs() {
    let listed = ["a", "b", "c", "d"];
    let key = |t: &&str| Some((*t).to_string());
    let accessed = |list: &[&str]| list.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    assert_eq!(
        accessed_first(&listed, &accessed(&["c", "gone", "a"]), key),
        ["c", "a", "b", "d"]
    );
    assert_eq!(accessed_first(&listed, &accessed(&[]), key), listed);
    let unkeyed = |t: &&str| (*t != "b").then(|| (*t).to_string());
    assert_eq!(
        accessed_first(&listed, &accessed(&["d"]), unkeyed),
        ["d", "a", "b", "c"],
        "one with no key stays"
    );
}

#[test]
fn a_look_edit_checks_each_part_it_sets_and_clearing_always_may() {
    assert!(look(None, None, None).is_empty());
    assert!(!look(Some(""), None, None).is_empty());
    assert!(
        look(Some(""), Some(""), Some("")).check().is_ok(),
        "clearing"
    );
    assert!(
        look(Some("Work"), Some("house"), Some("red"))
            .check()
            .is_ok()
    );
    assert!(
        look(Some(&"x".repeat(64)), None, None).check().is_ok(),
        "at the limit"
    );
    let long = "x".repeat(65);
    for (edit, says) in [
        (look(Some("   "), None, None), "isn't a workspace name"),
        (look(Some("a\nb"), None, None), "isn't a workspace name"),
        (look(Some(&long), None, None), "isn't a workspace name"),
        (look(None, Some("💼"), None), "isn't a workspace icon"),
        (look(None, Some("Heart"), None), "isn't a workspace icon"),
        (look(None, None, Some("teal")), "isn't a workspace color"),
    ] {
        let error = edit.check().unwrap_err();
        assert!(
            matches!(error, Error::Invalid(_)) && error.to_string().contains(says),
            "{edit:?}: {error}"
        );
    }
}

#[test]
fn a_memory_store_tells_its_changes_to_its_subscriptions_until_dropped() {
    let store = MemoryWorkspaceStore::new();
    let (on_change, received) = crate::test_support::told();
    let subscription = store.subscribe(on_change).unwrap();
    store.create(&w("work")).unwrap();
    assert!(received.try_recv().is_ok(), "told of a workspace made");
    assert!(!store.create(&w("work")).unwrap());
    assert!(received.try_recv().is_err(), "nothing made, nothing told");
    store.update(&w("work"), &mut |_| Ok(false)).unwrap();
    assert!(
        received.try_recv().is_err(),
        "nothing changed, nothing told"
    );
    drop(subscription);
    store.delete(&w("work")).unwrap();
    assert!(received.try_recv().is_err(), "nothing once dropped");
}

#[test]
fn a_memory_store_can_start_with_a_workspace_listing_projects() {
    let store =
        MemoryWorkspaceStore::new().with_projects(&w("work"), vec![entry("one"), entry("two")]);
    assert!(store.exists(&w("work")));
    assert_eq!(listed(&store, "work", Order::Display), ["one", "two"]);
    let store = store.with_projects(&w("work"), vec![entry("three")]);
    assert_eq!(
        listed(&store, "work", Order::Display),
        ["three"],
        "nothing else"
    );
}

/// A store in files subscribes by watching its workspaces' folder, and stops when dropped; what it is told is the
/// integration tests' (`files/integration_tests.rs`), on a real watcher's timing
#[test]
fn a_store_in_files_watches_its_workspaces_folder() {
    let dir = TestDir::new();
    let store = FileWorkspaceStore::at(dir.path(), None);
    store.create(&w("work")).unwrap();
    drop(store.subscribe(std::sync::Arc::new(|| {})).unwrap());
}

#[test]
fn a_store_in_a_folder_of_its_own_is_another_store() {
    let (one, two) = (TestDir::new(), TestDir::new());
    FileWorkspaceStore::at(one.path(), None)
        .create(&w("work"))
        .unwrap();
    assert!(!FileWorkspaceStore::at(two.path(), None).exists(&w("work")));
    assert_eq!(FileWorkspaceStore::at(one.path(), None).home(), one.path());
}
