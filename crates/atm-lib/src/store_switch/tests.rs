use std::sync::Arc;

use atm_common::project_config::{DataLocation, ProjectStores, ReviewStoreKey, TaskStoreKey};
use atm_common::{CommitSha, CoordinationRecord, ObjectId, ProjectConfig, StatusId, Task};
use atm_db::{
    LocalRecord, MemoryLocalRecord, MemoryStore, Query, SharedMemoryStore, StoreNeed,
    StoreRegistry, TaskStore, UserStep,
};
use serde_json::{Map, Value, json};

use super::{
    OpeningStep, StorePart, StoreSwitch, SwitchOrigin, follow_checked_out, follow_upstream,
    follows_upstream, named_stores, opening_step, record_conversion, record_first_sync,
};
use crate::AtmRuntime;
use crate::runtime::MemoryRuntime;

const REVIEWS: &str = atm_review::open::DEFAULT_REVIEW_STORE;

fn task(status: &str, clock: &str) -> Task {
    serde_json::from_value(json!({
        "id": "01a00000-0000-7000-8000-000000000001",
        "name": "Alpha",
        "status": status,
        "clocks": {"status": clock},
    }))
    .unwrap()
}

fn meta() -> Map<String, Value> {
    json!({"project": "Demo", "key": "DEM"})
        .as_object()
        .unwrap()
        .clone()
}

fn shared(tasks: Vec<Task>) -> SharedMemoryStore {
    SharedMemoryStore::new(MemoryStore::new(tasks, Vec::new(), &meta()).unwrap())
}

fn sha(c: char) -> CommitSha {
    CommitSha::parse(&c.to_string().repeat(40)).unwrap()
}

struct Clone {
    files: SharedMemoryStore,
    items: SharedMemoryStore,
    local: MemoryLocalRecord,
    runtime: AtmRuntime,
}

impl Clone {
    fn with(files: Vec<Task>, items: Vec<Task>) -> Self {
        let (files, items) = (shared(files), shared(items));
        let mut stores = StoreRegistry::default();
        for (key, store) in [("files", files.clone()), ("items", items.clone())] {
            stores.register(
                key,
                Arc::new(move |_: &ProjectConfig, _: Option<&atm_common::Actor>| Ok(store.open())),
            );
        }
        Self {
            files,
            items,
            local: MemoryLocalRecord::default(),
            runtime: MemoryRuntime::default().runtime().with_stores(stores),
        }
    }

    fn recording(self, stores: &str) -> Self {
        let mut held = self.local.hold().unwrap();
        held.record.set_data(at(stores, Some(sha('b'))));
        self.local.write(held).unwrap();
        self
    }

    fn opened(&self, store: &str) -> ProjectConfig {
        self.opening(store).0
    }

    fn opening(&self, store: &str) -> (ProjectConfig, Option<StoreSwitch>) {
        follow_checked_out(config(store), &self.runtime, &self.local, None).unwrap()
    }

    fn recorded(&self) -> Option<DataLocation> {
        self.local.read().data().cloned()
    }
}

fn on(store: &str) -> ProjectStores {
    ProjectStores {
        store: TaskStoreKey::new(store),
        reviews: ReviewStoreKey::new(REVIEWS),
    }
}

fn at(store: &str, since: Option<CommitSha>) -> DataLocation {
    DataLocation {
        stores: on(store),
        since,
    }
}

fn config(store: &str) -> ProjectConfig {
    ProjectConfig::default().with("store", store)
}

fn statuses(store: &TaskStore) -> Vec<String> {
    crate::pages::every(&store.task_dao().unwrap(), &Query::new())
        .unwrap()
        .iter()
        .filter_map(|t| t.status().map(|s| StatusId::as_str(s).to_owned()))
        .collect()
}

#[test]
fn the_stores_a_config_names_should_be_its_own_else_the_defaults_known_to_this_atm_or_not() {
    let named = named_stores(&ProjectConfig::default());
    assert_eq!(
        (named.store.as_str(), named.reviews.as_str()),
        (atm_db::DEFAULT_STORE, REVIEWS)
    );
    assert_eq!(named_stores(&config("items")), on("items"));
    let later = ProjectConfig::default()
        .with("store", "laterdb")
        .with("reviews", "laterdb");
    assert_eq!(named_stores(&later).reviews.as_str(), "laterdb");
}

#[test]
fn a_project_should_open_on_its_configs_stores_its_records_or_follow_a_newer_config() {
    let rewritten = sha('a');
    let newer = |since: &CommitSha| *since != rewritten;
    let head = sha('e');
    let step =
        |recorded: Option<DataLocation>, named: &str, head: Option<&CommitSha>, available| {
            opening_step(recorded.as_ref(), &on(named), &newer, head, available)
        };
    let (files, items) = (Some(sha('b')), Some(sha('b')));
    for (case, got, expected) in [
        (
            "no record: never synced",
            step(None, "items", Some(&head), true),
            OpeningStep::Named,
        ),
        (
            "the record names the config's, its commit in the history",
            step(Some(at("items", items.clone())), "items", Some(&head), true),
            OpeningStep::Named,
        ),
        (
            "the record names the config's, its commit rewritten away",
            step(
                Some(at("items", Some(rewritten.clone()))),
                "items",
                Some(&head),
                true,
            ),
            OpeningStep::Restamp(head.clone()),
        ),
        (
            "the record names the config's and no commit",
            step(Some(at("items", None)), "items", Some(&head), true),
            OpeningStep::Restamp(head.clone()),
        ),
        (
            "no history to stamp from",
            step(Some(at("items", None)), "items", None, true),
            OpeningStep::Named,
        ),
        (
            "a config naming stores this atm hasn't",
            step(
                Some(at("files", files.clone())),
                "laterdb",
                Some(&head),
                false,
            ),
            OpeningStep::Recorded(on("files")),
        ),
        (
            "an older branch, or a followed switch not pulled",
            step(
                Some(at("files", Some(rewritten.clone()))),
                "items",
                Some(&head),
                true,
            ),
            OpeningStep::Recorded(on("files")),
        ),
        (
            "a newer config, the record's commit in its history",
            step(Some(at("files", files.clone())), "items", Some(&head), true),
            OpeningStep::Follow(on("files")),
        ),
        (
            "a record of no commit never follows",
            step(Some(at("files", None)), "items", Some(&head), true),
            OpeningStep::Recorded(on("files")),
        ),
    ] {
        assert_eq!(got, expected, "{case}");
    }
}

#[test]
fn a_clone_should_follow_only_a_switch_the_upstream_made_that_head_hasnt() {
    let (json, side, later) = (on("json-git"), on("sidedb"), on("laterdb"));
    for (case, here, upstream, base, available, follows) in [
        (
            "the upstream switched since the merge base",
            &json,
            &side,
            Some(&json),
            true,
            true,
        ),
        ("no merge base", &json, &side, None, true, true),
        (
            "only HEAD switched: its own switch waiting to be pushed",
            &side,
            &json,
            Some(&json),
            true,
            false,
        ),
        (
            "the data is on the upstream's stores already",
            &side,
            &side,
            Some(&json),
            true,
            false,
        ),
        (
            "the upstream names stores this atm hasn't",
            &json,
            &later,
            Some(&json),
            false,
            false,
        ),
        (
            "a switch back upstream while this clone waits for its pull",
            &side,
            &json,
            Some(&side),
            true,
            true,
        ),
    ] {
        assert_eq!(
            follows_upstream(here, upstream, base, available),
            follows,
            "{case}"
        );
    }
}

#[test]
fn a_clone_that_never_synced_should_open_on_its_configs_stores_and_record_nothing() {
    let clone = Clone::with(vec![task("todo", "1000.0@aa")], Vec::new());
    assert_eq!(clone.opened("items"), config("items"));
    assert_eq!(clone.recorded(), None);
    assert!(statuses(&clone.items.open()).is_empty(), "nothing carried");
}

#[test]
fn a_newer_config_should_carry_the_clones_data_by_the_merge_rule_and_record_it_last() {
    let clone = Clone::with(
        vec![task("done", "2000.0@aa")],
        vec![task("todo", "1000.0@bb")],
    )
    .recording("files");
    assert_eq!(clone.opened("items"), config("items"));
    assert_eq!(
        statuses(&clone.items.open()),
        ["done"],
        "the later clock kept"
    );
    assert_eq!(clone.recorded(), Some(at("items", None)));
    let older = Clone::with(
        vec![task("done", "1000.0@aa")],
        vec![task("todo", "2000.0@bb")],
    )
    .recording("files");
    older.opened("items");
    assert_eq!(
        statuses(&older.items.open()),
        ["todo"],
        "nothing newer lost"
    );
}

#[test]
fn a_config_this_atm_hasnt_the_stores_of_should_leave_the_clone_on_its_own() {
    let clone = Clone::with(vec![task("done", "2000.0@aa")], Vec::new()).recording("files");
    assert_eq!(clone.opened("laterdb").get("store"), Some("files"));
    assert_eq!(clone.recorded().unwrap().stores, on("files"));
    assert_eq!(statuses(&clone.files.open()), ["done"]);
}

#[test]
fn a_switch_should_wait_on_the_store_that_isnt_ready_the_task_stores_need_first_unless_reviews_need_another_atm()
 {
    let mut stores = StoreRegistry::default();
    for key in ["files", "cloud"] {
        stores.register(
            key,
            Arc::new(|_: &ProjectConfig, _: Option<&atm_common::Actor>| {
                Ok(shared(Vec::new()).open())
            }),
        );
    }
    let sign_in = UserStep::new("sign in with `cloud login`");
    stores.require_step("cloud", sign_in.clone());
    let runtime = MemoryRuntime::default().runtime().with_stores(stores);
    let both = |store: &str, reviews: &str| ProjectStores {
        store: TaskStoreKey::new(store),
        reviews: ReviewStoreKey::new(reviews),
    };
    let needs_user = StoreNeed::UserStep(sign_in);
    for (case, to, waits) in [
        ("both ready", both("files", REVIEWS), None),
        (
            "a task store this atm lacks",
            both("laterdb", REVIEWS),
            Some((StorePart::Tasks, StoreNeed::Atm)),
        ),
        (
            "a task store needing the user's step",
            both("cloud", REVIEWS),
            Some((StorePart::Tasks, needs_user.clone())),
        ),
        (
            "a review store this atm lacks",
            both("files", "laterdb"),
            Some((StorePart::Reviews, StoreNeed::Atm)),
        ),
        (
            "the user's step, and a review store this atm lacks",
            both("cloud", "laterdb"),
            Some((StorePart::Reviews, StoreNeed::Atm)),
        ),
        (
            "neither store known",
            both("laterdb", "laterdb"),
            Some((StorePart::Tasks, StoreNeed::Atm)),
        ),
    ] {
        let got = StoreSwitch::of(&runtime, &to, SwitchOrigin::CheckedOut)
            .map(|switch| (switch.part, switch.needs));
        assert_eq!(got, waits, "{case}");
    }
}

#[test]
fn a_switch_should_say_where_the_project_moved_what_to_do_and_to_wait_with_the_pull_it_hasnt_had() {
    let mut stores = StoreRegistry::default();
    stores.register(
        "cloud",
        Arc::new(|_: &ProjectConfig, _: Option<&atm_common::Actor>| Ok(shared(Vec::new()).open())),
    );
    stores.require_step("cloud", UserStep::new("sign in with `cloud login`"));
    let runtime = MemoryRuntime::default().runtime().with_stores(stores);
    let said = |store: &str, reviews: &str, origin| {
        let to = ProjectStores {
            store: TaskStoreKey::new(store),
            reviews: ReviewStoreKey::new(reviews),
        };
        StoreSwitch::of(&runtime, &to, origin)
            .unwrap()
            .line()
            .to_owned()
    };
    let sentence = "laterdb is out. Agents: first run ./setup.sh here, then";
    for (got, line) in [
        (
            said("laterdb", REVIEWS, SwitchOrigin::CheckedOut),
            "this project moved to laterdb: update atm to follow it",
        ),
        (
            said("laterdb", REVIEWS, SwitchOrigin::Upstream),
            "this project moved to laterdb: update atm to follow it, before you pull",
        ),
        (
            said("cloud", "vaults", SwitchOrigin::CheckedOut),
            "this project moved to vaults: update atm to follow it",
        ),
        (
            said("cloud", REVIEWS, SwitchOrigin::CheckedOut),
            "this project moved to cloud: sign in with `cloud login` to follow it",
        ),
        (
            said(sentence, REVIEWS, SwitchOrigin::Upstream),
            "this project moved to a store this atm doesn't know: update atm to follow it, before you pull",
        ),
    ] {
        assert_eq!(got, line);
    }
    let to = ProjectStores {
        store: TaskStoreKey::new(sentence),
        reviews: ReviewStoreKey::new(REVIEWS),
    };
    assert_eq!(
        serde_json::to_value(StoreSwitch::of(&runtime, &to, SwitchOrigin::CheckedOut).unwrap())
            .unwrap(),
        json!({
            "needs": {"kind": "atm"},
            "line": "this project moved to a store this atm doesn't know: update atm to follow it",
        }),
        "the keys from the config file never served"
    );
}

#[test]
fn opening_should_name_a_newer_switch_this_atm_cant_follow_and_no_other() {
    let recorded = Clone::with(Vec::new(), Vec::new()).recording("files");
    let (config_opened, waiting) = recorded.opening("laterdb");
    assert_eq!(config_opened.get("store"), Some("files"));
    let waiting = waiting.unwrap();
    assert_eq!(
        (waiting.to, waiting.part, waiting.origin, waiting.needs),
        (
            on("laterdb"),
            StorePart::Tasks,
            SwitchOrigin::CheckedOut,
            StoreNeed::Atm
        )
    );
    assert_eq!(recorded.opening("files").1, None, "the stores it is on");
    let never_synced = Clone::with(Vec::new(), Vec::new());
    assert_eq!(never_synced.opening("items").1, None, "no record");
    let no_commit = Clone::with(Vec::new(), Vec::new());
    let mut held = no_commit.local.hold().unwrap();
    held.record.set_data(at("files", None));
    no_commit.local.write(held).unwrap();
    assert_eq!(
        no_commit.opening("laterdb").1,
        None,
        "a record of no commit tells no switch"
    );
}

#[test]
fn a_project_should_wait_on_its_upstreams_switch_while_its_stores_arent_ready() {
    let runtime = MemoryRuntime::of(MemoryStore::new(Vec::new(), Vec::new(), &meta()).unwrap());
    let project = runtime.open("p1");
    assert_eq!(project.store_switch(), None);
    let set = |stores: Option<ProjectStores>| {
        let mut held = project.local_record().hold().unwrap();
        held.record.set_upstream_switch(stores);
        project.local_record().write(held).unwrap();
    };
    set(Some(on("laterdb")));
    assert_eq!(
        project
            .store_switch()
            .map(|switch| (switch.to, switch.origin)),
        Some((on("laterdb"), SwitchOrigin::Upstream))
    );
    let known = project.runtime().stores().keys().next().unwrap().to_owned();
    set(Some(on(&known)));
    assert_eq!(project.store_switch(), None, "atm has them now");
    set(None);
    assert_eq!(project.store_switch(), None);
}

#[test]
fn a_conversion_should_record_its_stores_since_its_commit() {
    let clone = Clone::with(Vec::new(), Vec::new()).recording("items");
    let commit = ObjectId::parse(&"c".repeat(40)).unwrap();
    record_conversion(&clone.local, on("files"), Some(&commit)).unwrap();
    assert_eq!(clone.recorded(), Some(at("files", Some(sha('c')))));
    record_conversion(&clone.local, on("items"), None).unwrap();
    assert_eq!(clone.recorded(), Some(at("items", None)), "no commit known");
}

#[test]
fn data_that_synced_should_be_recorded_where_it_is_once() {
    let runtime = MemoryRuntime::of(MemoryStore::new(Vec::new(), Vec::new(), &meta()).unwrap());
    let project = runtime.open("p1");
    record_first_sync(&project).unwrap();
    let recorded = project.local_record().read().data().cloned().unwrap();
    assert_eq!(recorded.stores, named_stores(project.config()));
    let mut held = project.local_record().hold().unwrap();
    held.record.set_data(at("items", None));
    project.local_record().write(held).unwrap();
    record_first_sync(&project).unwrap();
    assert_eq!(
        project.local_record().read().data().unwrap().stores,
        on("items"),
        "kept"
    );
}

#[test]
fn a_project_with_no_version_control_or_branch_should_have_no_upstream_to_follow() {
    let runtime = MemoryRuntime::of(MemoryStore::new(Vec::new(), Vec::new(), &meta()).unwrap());
    assert_eq!(follow_upstream(&runtime.open("p1")).unwrap(), None);
    assert_eq!(
        runtime.open("p1").local_record().read(),
        CoordinationRecord::default()
    );
}
