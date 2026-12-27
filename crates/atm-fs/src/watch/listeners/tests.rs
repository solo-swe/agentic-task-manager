use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use atm_common::Result;
use atm_common::subscription::OnChange;
use atm_common::test_dir::TestDir;
use notify::RecursiveMode;
use notify::event::{CreateKind, Event, EventKind, Flag};
use notify_debouncer_full::DebouncedEvent;

use super::{FolderWatch, FolderWatcher, Listeners, SharedWatch};

fn counter() -> (Arc<AtomicUsize>, OnChange) {
    let count = Arc::new(AtomicUsize::new(0));
    let told = Arc::clone(&count);
    (
        count,
        Arc::new(move || {
            told.fetch_add(1, Ordering::Relaxed);
        }),
    )
}

fn created(path: &str) -> DebouncedEvent {
    DebouncedEvent::new(
        Event::new(EventKind::Create(CreateKind::File)).add_path(PathBuf::from(path)),
        std::time::Instant::now(),
    )
}

fn told(listeners: &Listeners, events: Vec<DebouncedEvent>) {
    for on_change in listeners.told(&Ok(events)) {
        on_change();
    }
}

fn folder(path: &str) -> PathBuf {
    PathBuf::from(path)
}

#[test]
fn a_folder_is_watched_once_with_its_subfolders_while_anyone_wants_them_and_unwatched_when_nobody_does()
 {
    let mut listeners = Listeners::default();
    let (alone, first) = listeners.add(
        vec![folder("/a")],
        RecursiveMode::NonRecursive,
        None,
        counter().1,
    );
    assert_eq!(
        first,
        [FolderWatch::Watch(
            folder("/a"),
            RecursiveMode::NonRecursive
        )]
    );
    let (again, second) = listeners.add(
        vec![folder("/a")],
        RecursiveMode::NonRecursive,
        None,
        counter().1,
    );
    assert_eq!(second, [], "already watched so");
    let (tree, deeper) = listeners.add(
        vec![folder("/a")],
        RecursiveMode::Recursive,
        None,
        counter().1,
    );
    assert_eq!(
        deeper,
        [FolderWatch::Watch(folder("/a"), RecursiveMode::Recursive)]
    );
    assert_eq!(listeners.remove(alone), []);
    assert_eq!(
        listeners.remove(tree),
        [FolderWatch::Watch(
            folder("/a"),
            RecursiveMode::NonRecursive
        )],
        "back to the folder alone"
    );
    assert_eq!(
        listeners.remove(again),
        [FolderWatch::Unwatch(folder("/a"))]
    );
    assert_eq!(
        listeners.remove(again),
        [],
        "a listener gone twice changes nothing"
    );
}

#[test]
fn each_listener_is_told_of_the_changes_in_its_own_folders_only() {
    let mut listeners = Listeners::default();
    let (flat, flat_told) = counter();
    let (tree, tree_told) = counter();
    let (other, other_told) = counter();
    listeners.add(
        vec![folder("/a")],
        RecursiveMode::NonRecursive,
        None,
        flat_told,
    );
    listeners.add(
        vec![folder("/a")],
        RecursiveMode::Recursive,
        None,
        tree_told,
    );
    listeners.add(
        vec![folder("/b")],
        RecursiveMode::Recursive,
        None,
        other_told,
    );
    told(&listeners, vec![created("/a/x.json")]);
    told(&listeners, vec![created("/a/deep/y.json")]);
    assert_eq!(flat.load(Ordering::Relaxed), 1, "not of a subfolder's");
    assert_eq!(tree.load(Ordering::Relaxed), 2);
    assert_eq!(other.load(Ordering::Relaxed), 0);
}

#[test]
fn a_listeners_filter_judges_its_own_paths_and_a_rescan_or_a_failure_tells_everyone() {
    let mut listeners = Listeners::default();
    let (kept, kept_told) = counter();
    let (plain, plain_told) = counter();
    let only_json: super::PathFilter = Arc::new(|paths: &[PathBuf]| {
        paths
            .iter()
            .any(|p| p.extension().is_some_and(|e| e == "json"))
    });
    listeners.add(
        vec![folder("/a")],
        RecursiveMode::Recursive,
        Some(only_json),
        kept_told,
    );
    listeners.add(
        vec![folder("/b")],
        RecursiveMode::Recursive,
        None,
        plain_told,
    );
    told(&listeners, vec![created("/a/x.txt"), created("/b/y.json")]);
    assert_eq!(
        kept.load(Ordering::Relaxed),
        0,
        "another listener's json isn't its own"
    );
    assert_eq!(plain.load(Ordering::Relaxed), 1);
    let rescan = DebouncedEvent::new(
        Event::new(EventKind::Other).set_flag(Flag::Rescan),
        std::time::Instant::now(),
    );
    told(&listeners, vec![rescan]);
    assert_eq!(kept.load(Ordering::Relaxed), 1);
    for on_change in listeners.told(&Err(vec![notify::Error::generic("lost")])) {
        on_change();
    }
    assert_eq!(
        (kept.load(Ordering::Relaxed), plain.load(Ordering::Relaxed)),
        (2, 3)
    );
}

#[derive(Default)]
struct WatcherCalls {
    asked: Arc<Mutex<Vec<String>>>,
    starts: Arc<AtomicUsize>,
}

struct FakeWatcher(Arc<Mutex<Vec<String>>>);

impl FolderWatcher for FakeWatcher {
    fn watch(&mut self, folder: &Path, mode: RecursiveMode) -> Result<()> {
        self.0.lock().unwrap().push(format!(
            "watch {} {mode:?}",
            folder.file_name().unwrap().to_string_lossy()
        ));
        Ok(())
    }

    fn unwatch(&mut self, folder: &Path) {
        self.0.lock().unwrap().push(format!(
            "unwatch {}",
            folder.file_name().unwrap().to_string_lossy()
        ));
    }
}

fn shared(fake: &WatcherCalls) -> &'static SharedWatch {
    let (asked, starts) = (Arc::clone(&fake.asked), Arc::clone(&fake.starts));
    Box::leak(Box::new(SharedWatch::new(Box::new(move || {
        starts.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(FakeWatcher(Arc::clone(&asked))) as Box<dyn FolderWatcher>)
    }))))
}

#[test]
fn one_watcher_is_started_for_the_first_listener_and_asked_for_what_each_listener_changes() {
    let (dir, fake) = (TestDir::new(), WatcherCalls::default());
    let a = dir.path().join("a");
    std::fs::create_dir(&a).unwrap();
    let watch = shared(&fake);
    let (count, on_change) = counter();
    let missing = watch
        .listen(
            &[dir.path().join("gone")],
            RecursiveMode::NonRecursive,
            None,
            counter().1,
        )
        .unwrap();
    assert_eq!(
        fake.starts.load(Ordering::Relaxed),
        0,
        "nothing there to watch"
    );
    let first = watch
        .listen(
            std::slice::from_ref(&a),
            RecursiveMode::NonRecursive,
            None,
            on_change,
        )
        .unwrap();
    let second = watch
        .listen(
            std::slice::from_ref(&a),
            RecursiveMode::Recursive,
            None,
            counter().1,
        )
        .unwrap();
    let real = std::fs::canonicalize(&a).unwrap();
    watch.tell(&Ok(vec![created(&real.join("x").to_string_lossy())]));
    assert_eq!(count.load(Ordering::Relaxed), 1);
    drop((first, second, missing));
    assert_eq!(fake.starts.load(Ordering::Relaxed), 1);
    assert_eq!(
        *fake.asked.lock().unwrap(),
        ["watch a NonRecursive", "watch a Recursive", "unwatch a"]
    );
}

#[cfg(unix)]
#[test]
fn a_folder_named_through_a_link_is_told_of_changes_the_system_names_by_its_real_path() {
    let (dir, fake) = (TestDir::new(), WatcherCalls::default());
    let real = dir.path().join("real");
    std::fs::create_dir(&real).unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let watch = shared(&fake);
    let (count, on_change) = counter();
    let _listening = watch
        .listen(&[link], RecursiveMode::NonRecursive, None, on_change)
        .unwrap();
    let real = std::fs::canonicalize(&real).unwrap();
    watch.tell(&Ok(vec![created(&real.join("x").to_string_lossy())]));
    assert_eq!(count.load(Ordering::Relaxed), 1);
    assert_eq!(*fake.asked.lock().unwrap(), ["watch real NonRecursive"]);
}

#[test]
fn a_watcher_that_cant_start_refuses_the_listener_and_keeps_none() {
    let dir = TestDir::new();
    let watch: &'static SharedWatch = Box::leak(Box::new(SharedWatch::new(Box::new(|| {
        Err(atm_common::Error::failed("no watcher"))
    }))));
    let refused = watch.listen(
        &[dir.path().to_path_buf()],
        RecursiveMode::Recursive,
        None,
        counter().1,
    );
    assert_eq!(
        refused.unwrap_err(),
        atm_common::Error::failed("no watcher")
    );
    assert!(watch.listeners.lock().unwrap().listening.is_empty());
}
