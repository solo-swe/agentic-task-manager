//! The schemes on their own: the registry opens an address by its scheme or refuses it, a later scheme of a name takes
//! the earlier one's place, and a memory project is one project however often it is opened.

use std::sync::{Arc, Mutex};

use atm_common::{Error, ProjectAddress, Result, Task};
use atm_db::MemoryStore;
use serde_json::{Map, json};

use super::{FileScheme, MemoryProject, MemoryScheme, ProjectScheme, ProjectSchemes};
use crate::Project;
use crate::project::ProjectRuntime;
use crate::runtime::MemoryRuntime;

fn address(text: &str) -> ProjectAddress {
    ProjectAddress::parse(text).unwrap()
}

/// The atm a scheme opens its projects in: one of memory parts, listing none
fn runtime() -> Arc<dyn ProjectRuntime> {
    Arc::new(MemoryRuntime::default().runtime())
}

/// A scheme that records the addresses it was asked to open, and opens an empty project
#[derive(Default)]
struct RecordingScheme(Mutex<Vec<(String, bool)>>);

impl ProjectScheme for RecordingScheme {
    fn scheme(&self) -> &'static str {
        "memory"
    }

    fn open(
        &self,
        address: &ProjectAddress,
        runtime: Arc<dyn ProjectRuntime>,
        tolerant: bool,
    ) -> Result<Project> {
        self.0.lock().unwrap().push((address.to_string(), tolerant));
        Ok(MemoryProject::new(MemoryStore::without_data()).open(runtime, address.clone()))
    }
}

#[test]
fn the_registry_opens_an_address_by_its_scheme_and_refuses_one_it_has_none_of() {
    let recording = Arc::new(RecordingScheme::default());
    let schemes = ProjectSchemes::files().with(recording.clone());
    schemes
        .open(&address("memory:app"), runtime(), true)
        .unwrap();
    assert_eq!(
        *recording.0.lock().unwrap(),
        [("memory:app".to_string(), true)]
    );
    let refused = ProjectSchemes::files().open(&address("memory:app"), runtime(), false);
    assert!(
        matches!(refused, Err(Error::Invalid(why)) if why == "memory:app: atm opens no memory: projects")
    );
}

#[test]
fn a_later_scheme_of_a_name_takes_the_earlier_ones_place() {
    let first = Arc::new(RecordingScheme::default());
    let second = Arc::new(RecordingScheme::default());
    let schemes = ProjectSchemes::files()
        .with(first.clone())
        .with(second.clone());
    schemes
        .open(&address("memory:app"), runtime(), false)
        .unwrap();
    assert!(first.0.lock().unwrap().is_empty());
    assert_eq!(second.0.lock().unwrap().len(), 1);
}

#[test]
fn the_file_scheme_opens_folders_only() {
    assert_eq!(FileScheme.scheme(), "file");
    let refused = FileScheme.open(&address("memory:app"), runtime(), false);
    assert!(
        matches!(refused, Err(Error::Invalid(why)) if why == "memory:app: not a folder's address")
    );
}

/// A folder in a project opens the project at its root, as its version control names it (here, outside git: the
/// nearest folder with a task folder), configured by the config file there
#[test]
fn the_file_scheme_opens_the_project_at_the_folders_root() {
    let dir = atm_common::test_dir::TestDir::new();
    let task_dir = dir.path().join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(
        task_dir.join("config"),
        "store = json-git\nfuture.key = x\n",
    )
    .unwrap();
    let deep = dir.path().join("src/lib");
    std::fs::create_dir_all(&deep).unwrap();
    let project = FileScheme
        .open(&ProjectAddress::of_folder(&deep), runtime(), false)
        .unwrap();
    assert_eq!(project.root(), Some(dir.path()));
    assert_eq!(project.config().unknown_keys(), ["future.key"]);
}

#[test]
fn a_memory_project_is_one_project_however_often_it_is_opened() {
    let project =
        MemoryProject::new(MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap());
    let scheme = MemoryScheme::default().with("app", project.clone());
    assert_eq!(scheme.scheme(), "memory");
    let mut first = scheme
        .open(&address("memory:app"), runtime(), false)
        .unwrap();
    first
        .change(|work| {
            work.tasks()
                .push(serde_json::from_value::<Task>(json!({"id": "T-1"})).unwrap());
            Ok(())
        })
        .unwrap();
    let t1 = atm_common::TaskId::parse("T-1").unwrap();
    for tolerant in [false, true] {
        let again = scheme
            .open(&address("memory:app"), runtime(), tolerant)
            .unwrap();
        assert!(again.store().get_task(&t1).unwrap().is_some());
        assert_eq!(again.address(), Some(address("memory:app")));
    }
    assert!(
        project
            .open(runtime(), address("memory:app"))
            .store()
            .get_task(&t1)
            .unwrap()
            .is_some()
    );
    for missing in ["memory:other", "file:///app"] {
        assert!(
            matches!(
                scheme.open(&address(missing), runtime(), false),
                Err(Error::NotFound(_))
            ),
            "{missing}"
        );
    }
}

/// Its review store and version control, the same ones each time it is opened; a review store of its own when given
/// none (ATM-929)
#[test]
fn a_memory_project_is_opened_with_its_review_store_and_version_control() {
    let bare = MemoryProject::new(MemoryStore::without_data());
    let (once, twice) = (
        bare.open(runtime(), address("memory:app")),
        bare.open(runtime(), address("memory:app")),
    );
    assert!(once.vcs().is_none());
    assert!(Arc::ptr_eq(&once.review_store(), &twice.review_store()));
    let reviews: Arc<Mutex<dyn atm_review::ReviewStore + Send>> =
        Arc::new(Mutex::new(atm_review::memory::MemoryStore::new()));
    let vcs = atm_vcs::Vcs::new(Arc::new(atm_vcs::MockVersionControl::new()));
    let project = MemoryProject::new(MemoryStore::without_data())
        .with_reviews(Arc::clone(&reviews))
        .with_vcs(vcs);
    let opened = project.open(runtime(), address("memory:app"));
    assert!(Arc::ptr_eq(&opened.review_store(), &reviews));
    assert!(opened.vcs().is_some());
    assert!(!Arc::ptr_eq(&once.review_store(), &reviews));
}
