//! A project's record and its items (ADR-017 §3, ATM-1081): the record atm-lib's rules read is assembled from the
//! items the store holds ([`assemble`]), and a changed record is written back as the item writes that make the items
//! hold it ([`plan`]): each item's fields compared with what it should hold ([`ItemShape`]), so a change writes only the
//! items and fields it changed.
//!
//! - The meta is one `project` item, its statuses, sprints and releases items of their own, each with its place.
//! - A task is a `task` item: its own fields, what its schema doesn't know in [`schema::EXTRA`], and the store's own
//!   (its status kind, key and collection); linked to the tasks it depends on and to its sprint.
//! - Tasks are listed in the order they were created (their items' IDs).

use std::collections::{BTreeSet, HashMap};

use atm_common::{Error, ProjectRecord, Result, Vocabulary};
use serde_json::{Map, Value, json};
use sidedb::{ItemId, LinkId};

use super::convert::scalar_of;
use super::schema::{
    self, COLLECTION, DEPENDS_ON, EXTRA, IN, KEY, LISTED, PLACE, PROJECT, STATUS, STATUS_KIND, TASK,
};

/// One item as the store read it: its fields as JSON, and its links.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredItem {
    pub id: ItemId,
    pub kind: String,
    pub fields: Map<String, Value>,
    pub links: Vec<StoredLink>,
}

/// One of an item's links.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredLink {
    pub id: LinkId,
    pub rel: String,
    pub target: ItemId,
}

/// An item by its kind and the ID atm knows it by (a task's, a status's, a sprint's or a release's `id`; the project
/// item's is empty).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemName {
    pub kind: &'static str,
    pub id: String,
}

impl ItemName {
    fn of(kind: &'static str, id: impl Into<String>) -> Self {
        Self {
            kind,
            id: id.into(),
        }
    }
}

/// What an item should hold for a record: its fields, and its links by the items they name.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemShape {
    pub name: ItemName,
    pub fields: Map<String, Value>,
    pub links: Vec<(&'static str, ItemName)>,
}

/// The item writes that make the items hold a record: the lines of one import, and the links to items those lines
/// create, written once the import has given them their IDs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WritePlan {
    /// One change a line, as `Items::import` reads them.
    pub lines: Vec<Value>,
    /// The items the lines create, by their line.
    pub created: Vec<(usize, ItemName)>,
    /// Links from an item to one the import creates: the item, the relation and the target.
    pub later_links: Vec<(ItemName, &'static str, ItemName)>,
}

impl WritePlan {
    /// Whether it writes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.later_links.is_empty()
    }
}

/// The kind name sidedb gives `kind`, as the schema's constant.
fn known_kind(kind: &str) -> Option<&'static str> {
    [PROJECT, STATUS, schema::SPRINT, schema::RELEASE, TASK]
        .into_iter()
        .find(|k| *k == kind)
}

/// The name of a stored item: its kind and its `id` field.
fn name_of(item: &StoredItem) -> Option<ItemName> {
    let kind = known_kind(&item.kind)?;
    let id = if kind == PROJECT {
        String::new()
    } else {
        item.fields.get("id")?.as_str()?.to_string()
    };
    Some(ItemName::of(kind, id))
}

/// An item's own fields as a JSON object, in `fields`' order, then what its schema doesn't know.
fn object_of(item: &StoredItem, fields: &[String]) -> Map<String, Value> {
    let mut object = Map::new();
    for field in fields {
        if let Some(value) = item.fields.get(field) {
            object.insert(field.clone(), value.clone());
        }
    }
    if let Some(Value::Object(extra)) = item.fields.get(EXTRA) {
        for (k, v) in extra {
            object.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    object
}

fn place(item: &StoredItem) -> i64 {
    item.fields.get(PLACE).and_then(Value::as_i64).unwrap_or(0)
}

/// The record the items hold: the project item's meta with its statuses, sprints and releases in their places, and
/// the tasks in the order they were created.
///
/// # Errors
/// When the items don't make a record atm can read.
pub fn assemble<'a>(items: impl IntoIterator<Item = &'a StoredItem>) -> Result<ProjectRecord> {
    let mut items: Vec<&StoredItem> = items.into_iter().collect();
    items.sort_by_key(|i| i.id);
    let mut meta = items
        .iter()
        .find(|i| i.kind == PROJECT)
        .map(|p| object_of(p, &schema::project_fields()))
        .unwrap_or_default();
    for kind in LISTED {
        let fields = schema::listed_fields(kind);
        let mut listed: Vec<&&StoredItem> = items.iter().filter(|i| i.kind == kind).collect();
        if listed.is_empty() {
            continue;
        }
        listed.sort_by_key(|i| (place(i), i.id));
        let entries: Vec<Value> = listed
            .iter()
            .map(|i| Value::Object(object_of(i, &fields)))
            .collect();
        meta.insert(schema::meta_list(kind).into(), Value::Array(entries));
    }
    let task_fields = schema::task_fields();
    let tasks: Vec<Value> = items
        .iter()
        .filter(|i| i.kind == TASK)
        .map(|i| Value::Object(object_of(i, &task_fields)))
        .collect();
    serde_json::from_value(json!({"meta": meta, "tasks": tasks}))
        .map_err(|e| Error::failed(format!("the items make no task data: {e}")))
}

/// An object split into the fields `known` names and the rest, which goes into [`EXTRA`] (when there is any).
fn split(object: &Map<String, Value>, known: &[String]) -> Map<String, Value> {
    let mut fields = Map::new();
    let mut extra = Map::new();
    for (k, v) in object {
        if known.contains(k) {
            fields.insert(k.clone(), v.clone());
        } else {
            extra.insert(k.clone(), v.clone());
        }
    }
    if !extra.is_empty() {
        fields.insert(EXTRA.into(), Value::Object(extra));
    }
    fields
}

/// The items a record is kept as, each with what it should hold.
///
/// # Errors
/// A task without an ID, two tasks with one ID, or an entry of the meta's lists that isn't an object with an `id`:
/// the store keeps each by its ID.
pub fn shapes(record: &ProjectRecord, vocab: &Vocabulary) -> Result<Vec<ItemShape>> {
    let document = serde_json::to_value(record).map_err(|e| Error::failed(e.to_string()))?;
    let meta = document["meta"].as_object().cloned().unwrap_or_default();
    let mut shapes = vec![ItemShape {
        name: ItemName::of(PROJECT, ""),
        fields: split(
            &meta
                .iter()
                .filter(|(k, _)| !["statuses", "sprints", "releases"].contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            &schema::project_fields(),
        ),
        links: Vec::new(),
    }];
    let collection = record.collection().name();
    for kind in LISTED {
        let fields = schema::listed_fields(kind);
        let entries = meta
            .get(schema::meta_list(kind))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (place, entry) in entries.iter().enumerate() {
            let keyed = entry
                .as_object()
                .and_then(|object| Some((object, object.get("id")?.as_str()?)));
            let Some((object, id)) = keyed else {
                return Err(Error::Invalid(format!(
                    "the meta's {} holds an entry without an id, which the sidedb store can't keep",
                    schema::meta_list(kind)
                )));
            };
            let mut item = split(object, &fields);
            item.insert(PLACE.into(), Value::from(place));
            if kind == STATUS {
                item.insert(COLLECTION.into(), Value::from(collection));
            }
            shapes.push(ItemShape {
                name: ItemName::of(kind, id),
                fields: item,
                links: Vec::new(),
            });
        }
    }
    let task_fields = schema::task_fields();
    let mut seen = BTreeSet::new();
    for task in record.tasks() {
        let id = task.id().ok_or_else(|| {
            Error::Invalid("a task without an id, which the sidedb store can't keep".into())
        })?;
        if !seen.insert(id.to_string()) {
            return Err(Error::Invalid(format!(
                "two tasks with the id {id}, which the sidedb store keeps once"
            )));
        }
        let object = serde_json::to_value(task)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let mut fields = split(&object, &task_fields);
        if let Some(kind) = task.kind(vocab) {
            fields.insert(STATUS_KIND.into(), Value::from(kind.as_str()));
        }
        if let Some(key) = atm_common::keys::key_of(record, task) {
            fields.insert(KEY.into(), Value::from(key.to_string()));
        }
        fields.insert(COLLECTION.into(), Value::from(collection));
        let mut links: Vec<(&'static str, ItemName)> = task
            .dependencies()
            .filter_map(|dep| match dep {
                atm_common::TaskReference::Task(dep) => {
                    Some((DEPENDS_ON, ItemName::of(TASK, dep.to_string())))
                }
                atm_common::TaskReference::Foreign(_) => None,
            })
            .collect();
        if let Some(sprint) = task.sprint() {
            links.push((IN, ItemName::of(schema::SPRINT, sprint.to_string())));
        }
        shapes.push(ItemShape {
            name: ItemName::of(TASK, id.to_string()),
            fields,
            links,
        });
    }
    Ok(shapes)
}

/// The ops that set `field` to `value`: text as an edit of the text, anything else set whole.
fn set_op(field: &str, value: &Value) -> Value {
    match value {
        Value::String(text) if schema::is_text(field) => {
            json!({"op": "set_text", "field": field, "text": text})
        }
        _ => {
            json!({"op": "set", "field": field, "value": serde_json::to_value(scalar_of(value)).unwrap_or(Value::Null)})
        }
    }
}

/// The item writes that make `stored` hold the record `shapes` describes: an item each shape has none for is created,
/// a stored item no shape names is deleted, and every other one gets the fields and links it lacks (fields it shouldn't
/// hold unset).
#[must_use]
pub fn plan(stored: &[&StoredItem], shapes: &[ItemShape]) -> WritePlan {
    let by_name: HashMap<ItemName, &StoredItem> = stored
        .iter()
        .filter_map(|item| name_of(item).map(|name| (name, *item)))
        .collect();
    let wanted: BTreeSet<&ItemName> = shapes.iter().map(|s| &s.name).collect();
    let mut plan = WritePlan::default();
    for shape in shapes {
        let existing = by_name.get(&shape.name);
        let mut ops: Vec<Value> = Vec::new();
        for (field, value) in &shape.fields {
            if existing.and_then(|item| item.fields.get(field)) != Some(value) {
                ops.push(set_op(field, value));
            }
        }
        if let Some(item) = existing {
            for field in item.fields.keys() {
                if !shape.fields.contains_key(field) {
                    ops.push(json!({"op": "unset", "field": field}));
                }
            }
        }
        // The links: those to stored items now, those to items this write creates once it has
        let mut targets = BTreeSet::new();
        for (rel, target) in &shape.links {
            match by_name.get(target) {
                Some(target_item) => {
                    targets.insert((*rel, target_item.id));
                    let linked = existing.is_some_and(|item| {
                        item.links
                            .iter()
                            .any(|l| l.rel == *rel && l.target == target_item.id)
                    });
                    if !linked {
                        ops.push(
                            json!({"op": "link", "rel": rel, "target": target_item.id.to_string()}),
                        );
                    }
                }
                None if wanted.contains(target) => {
                    plan.later_links
                        .push((shape.name.clone(), rel, target.clone()));
                }
                // A dependency the project doesn't have (deleted, or never there): no link
                None => {}
            }
        }
        if let Some(item) = existing {
            for link in &item.links {
                if !targets.contains(&(link.rel.as_str(), link.target)) {
                    ops.push(json!({"op": "unlink", "link": link.id.to_string()}));
                }
            }
        }
        match existing {
            Some(item) if !ops.is_empty() => {
                plan.lines
                    .push(json!({"update": item.id.to_string(), "ops": ops}));
            }
            Some(_) => {}
            None => {
                plan.created.push((plan.lines.len(), shape.name.clone()));
                plan.lines
                    .push(json!({"create": shape.name.kind, "ops": ops}));
            }
        }
    }
    for item in stored {
        if name_of(item).is_none_or(|name| !wanted.contains(&name)) {
            plan.lines
                .push(json!({"update": item.id.to_string(), "ops": [{"op": "delete"}]}));
        }
    }
    plan
}

/// The lines that write a plan's later links, once the import has given the items it created their IDs (`ids`, by
/// name, with every item stored before it).
#[must_use]
pub fn link_lines<S: std::hash::BuildHasher>(
    later: &[(ItemName, &'static str, ItemName)],
    ids: &HashMap<ItemName, ItemId, S>,
) -> Vec<Value> {
    let mut by_item: Vec<(ItemId, Vec<Value>)> = Vec::new();
    for (from, rel, to) in later {
        let (Some(from), Some(to)) = (ids.get(from), ids.get(to)) else {
            continue;
        };
        let op = json!({"op": "link", "rel": rel, "target": to.to_string()});
        match by_item.iter_mut().find(|(id, _)| id == from) {
            Some((_, ops)) => ops.push(op),
            None => by_item.push((*from, vec![op])),
        }
    }
    by_item
        .into_iter()
        .map(|(id, ops)| json!({"update": id.to_string(), "ops": ops}))
        .collect()
}

/// Every stored item by its name.
#[must_use]
pub fn names<'a>(stored: impl IntoIterator<Item = &'a StoredItem>) -> HashMap<ItemName, ItemId> {
    stored
        .into_iter()
        .filter_map(|item| name_of(item).map(|name| (name, item.id)))
        .collect()
}

#[cfg(test)]
mod tests;
