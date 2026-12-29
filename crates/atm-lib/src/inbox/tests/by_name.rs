use atm_common::Collection;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::{NOW, empty_inbox, read, task};
use crate::inbox::{ItemReference, ReplyKind};
use crate::project::Project;
use crate::runtime::MemoryRuntime;

fn project(by_name: bool) -> Project {
    let store = MemoryStore::new(
        vec![
            task(json!({"id": "T-1", "name": "One"})),
            task(json!({"id": "T-2", "name": "Two"})),
        ],
        Vec::new(),
        &serde_json::Map::new(),
    )
    .unwrap()
    .with_inbox(read(empty_inbox()), read(empty_inbox()));
    let store = if by_name {
        store.with_archive_support(atm_db::ArchiveSupport::NotNeeded("kept as items"))
    } else {
        store
    };
    MemoryRuntime::of(store)
        .at(NOW)
        .open("p1")
        .with_actor(Some("Ana".into()))
}

fn item(n: u64) -> ItemReference {
    ItemReference {
        key: None,
        number: n,
    }
}

fn run(p: &mut Project) -> Vec<Value> {
    let tid = |id: &str| atm_common::TaskId::parse(id).unwrap();
    let mut seen = Vec::new();
    for text in ["first", "second", "third"] {
        seen.push(json!(crate::inbox::add(p, text, None).unwrap().item));
    }
    seen.push(json!(
        crate::inbox::edit(p, &item(1), "first, edited")
            .unwrap()
            .item
    ));
    seen.push(json!(
        crate::inbox::reply(p, &item(1), ReplyKind::Question, None, "why?", None).unwrap()
    ));
    seen.push(json!(
        crate::inbox::discard(p, &item(2), "not needed")
            .unwrap()
            .item
    ));
    seen.push(json!(crate::inbox::restore(p, &item(2)).unwrap().item));
    seen.push(json!(
        crate::inbox::inject(p, &item(3), &[tid("T-1"), tid("T-2")], Some("both"))
            .unwrap()
            .item
    ));
    seen.push(json!(
        crate::inbox::edit(p, &item(3), "too late")
            .unwrap_err()
            .to_string()
    ));
    seen
}

fn stored(p: &Project, collection: Collection) -> Vec<Value> {
    p.collection_data(collection)
        .unwrap()
        .tasks(&atm_db::Query::new())
        .unwrap()
        .iter()
        .map(|t| {
            let mut stored = json!(t);
            if collection == Collection::Inbox {
                stored["id"] = Value::Null;
            }
            stored
        })
        .collect()
}

#[test]
fn the_inboxs_commands_on_a_store_read_by_name_do_what_they_do_on_one_read_whole() {
    let mut whole = project(false);
    let mut by_name = project(true);
    assert_eq!(run(&mut by_name), run(&mut whole));
    for collection in [Collection::Inbox, Collection::Tasks] {
        assert_eq!(
            stored(&by_name, collection),
            stored(&whole, collection),
            "{collection:?}"
        );
    }
    let injected = crate::inbox::show(&by_name, &item(3)).unwrap();
    assert_eq!(json!(injected)["tasks"], json!(["T-1", "T-2"]));
}
