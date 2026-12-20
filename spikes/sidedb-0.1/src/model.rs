//! atm's kinds as a sidedb schema (docs/git-ref-store-design.md §2.1), and atm's rules as its hook

use sidedb::{
    Change, ConcurrentWrite, DerivedData, FieldType, Hook, Item, KindSchema, Neighbor, Scalar,
    Schema,
};

pub const NAME: &str = "atm";

/// A task is ready when it is to do and every task it depends on is done (one hop: sidedb's neighbors)
pub const READY: &str = "has(item.fields.status) && item.fields.status == 'todo' && \
    !neighbors.exists(n, n.edge.rel == 'depends_on' && n.edge.from == item.id && !n.item.deleted && \
    !(has(n.item.fields.status) && n.item.fields.status == 'done'))";

/// A task finished, either way
const DONE: &str = "has(n.item.fields.status) && n.item.fields.status in ['done', 'skipped']";

/// A sprint's count of the tasks in it (linking to it by `in`) that match `cond`, over `n`, the linking neighbor
fn sprint_count(cond: &str) -> String {
    format!(
        "neighbors.filter(n, n.edge.rel == 'in' && n.edge.to == item.id && !n.item.deleted && ({cond})).size()"
    )
}

/// The order a status wins in when two replicas set different ones (ADR-012 §6's "a later state wins")
const STATUS_ORDER: [&str; 6] = [
    "todo",
    "in_progress",
    "blocked",
    "in_review",
    "skipped",
    "done",
];

pub fn schema() -> Schema {
    schema_of(true)
}

/// Section 13's: the same without the sprint's derived counts, so a task's write doesn't derive its sprint again
pub fn schema_lean() -> Schema {
    schema_of(false)
}

fn schema_of(sprint_derived: bool) -> Schema {
    let task = KindSchema::new()
        .field("key", FieldType::Scalar)
        .index("key")
        .field("name", FieldType::Scalar)
        .search("name")
        .field("description", FieldType::Text)
        .search("description")
        .field("status", FieldType::Scalar)
        .index("status")
        .field("priority", FieldType::Scalar)
        .index("priority")
        .field("labels", FieldType::Scalar)
        .field("notes", FieldType::List)
        .field("owner", FieldType::Scalar)
        .field("worker", FieldType::Scalar)
        .index("worker")
        .field("heartbeat", FieldType::Scalar)
        .field("sprint", FieldType::Scalar)
        .index("sprint")
        // Section 13: the status the task is counted as in its sprint's counters, and whether a sweep owes it one
        .field("counted", FieldType::Scalar)
        .field("dirty", FieldType::Scalar)
        .index("dirty")
        .link("depends_on", ["task"])
        .link("in", ["sprint"])
        .link("from", ["inbox_item"])
        .derived_as("ready", READY);
    let sprint = KindSchema::new()
        .field("name", FieldType::Scalar)
        .index("name")
        .field("goal", FieldType::Text)
        .field("state", FieldType::Scalar)
        .index("state")
        // Section 13: counts kept as writes go, one counter per status
        .field("n_todo", FieldType::Counter)
        .field("n_in_progress", FieldType::Counter)
        .field("n_done", FieldType::Counter)
        .field("n_skipped", FieldType::Counter);
    let sprint = if sprint_derived {
        sprint
            .derived_as("tasks", sprint_count("true"))
            .derived_as("done", sprint_count(DONE))
            .derived_as("open", sprint_count(&format!("!({DONE})")))
    } else {
        sprint
    };
    let inbox = KindSchema::new()
        .field("key", FieldType::Scalar)
        .index("key")
        .field("text", FieldType::Text)
        .search("text")
        .field("state", FieldType::Scalar)
        .field("replies", FieldType::List)
        .link("became", ["task"]);
    let review = KindSchema::new()
        .field("key", FieldType::Scalar)
        .index("key")
        .field("title", FieldType::Scalar)
        .field("state", FieldType::Scalar)
        .index("state")
        .field("decision", FieldType::Scalar)
        .link("about", ["task"]);
    let round = KindSchema::new()
        .field("number", FieldType::Scalar)
        .field("recipe", FieldType::Scalar)
        .link("of", ["review"]);
    let comment = KindSchema::new()
        .field("body", FieldType::Text)
        .search("body")
        .field("path", FieldType::Scalar)
        .field("lines", FieldType::Scalar)
        .field("state", FieldType::Scalar)
        .link("on", ["review"])
        .link("reply_to", ["comment"]);
    Schema::new()
        .kind("task", task)
        .kind("sprint", sprint)
        .kind("inbox_item", inbox)
        .kind("review", review)
        .kind("round", round)
        .kind("comment", comment)
        .hook(Rules)
}

/// atm's rules over what sidedb merges
#[derive(Debug)]
pub struct Rules;

impl Hook for Rules {
    fn version(&self) -> &str {
        "atm-spike-1"
    }

    fn derive(&self, _item: &Item, _neighbors: &[Neighbor]) -> DerivedData {
        DerivedData::default()
    }

    /// Two statuses set apart: the later one in STATUS_ORDER wins, the same on every replica
    fn resolve(&self, writes: &[ConcurrentWrite]) -> Vec<Change> {
        writes
            .iter()
            .filter(|w| w.field == "status")
            .filter_map(|w| {
                let rank = |s: &Option<Scalar>| match s {
                    Some(Scalar::String(s)) => STATUS_ORDER.iter().position(|x| x == s),
                    _ => None,
                };
                let winner = if rank(&w.ours) >= rank(&w.theirs) {
                    &w.ours
                } else {
                    &w.theirs
                };
                (winner != &w.kept).then(|| {
                    let value = winner.clone().unwrap_or(Scalar::Null);
                    Change::update(w.item)
                        .set("status", value)
                        .message("resolve status")
                })
            })
            .collect()
    }
}
