//! atm's kinds as a sidedb schema (docs/git-ref-store-design.md §2.1), and atm's rule for a status set apart as the
//! schema's resolve rule (sidedb 0.2: `KindSchema::resolve`, in place of 0.1's `Hook`)

use sidedb::{Aggregate, FieldType, KindSchema, SchemaChange};

pub const NAME: &str = "atm";

/// A task is ready when it is to do and every task it depends on is done (one hop: sidedb's neighbors)
pub const READY: &str = "has(item.fields.status) && item.fields.status == 'todo' && \
    !neighbors.exists(n, n.edge.rel == 'depends_on' && n.edge.from == item.id && !n.item.deleted && \
    !(has(n.item.fields.status) && n.item.fields.status == 'done'))";

/// A task finished, either way
const DONE: &str = "has(n.item.fields.status) && n.item.fields.status in ['done', 'skipped']";
/// The same, of an aggregate's linking item (which reads `item` only)
const ITEM_DONE: &str = "has(item.fields.status) && item.fields.status in ['done', 'skipped']";

/// A sprint's count of the tasks in it (linking to it by `in`) that match `cond`, over `n`, the linking neighbor
fn sprint_count(cond: &str) -> String {
    format!(
        "neighbors.filter(n, n.edge.rel == 'in' && n.edge.to == item.id && !n.item.deleted && ({cond})).size()"
    )
}

/// The order a status wins in when two replicas set different ones (ADR-012 §6's "a later state wins"), latest first
const STATUS_ORDER: [&str; 6] = [
    "done",
    "skipped",
    "in_review",
    "blocked",
    "in_progress",
    "todo",
];

/// atm's rule as CEL over the two values set apart: the latest status in atm's order, the same on every replica
pub fn status_rule() -> String {
    let mut rule = String::from("null");
    for status in STATUS_ORDER.iter().rev() {
        rule = format!("'{status}' in values ? '{status}' : ({rule})");
    }
    rule
}

/// How a sprint's counts are had
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SprintCounts {
    /// Derived over the sprint's neighbors (0.1's section 10)
    Neighbors,
    /// None on the sprint: counted by queries, or from events (0.1's sections 13 to 15)
    None,
    /// sidedb 0.2's aggregates over the tasks linking to the sprint (ADR-008)
    Aggregates,
}

pub fn schema() -> SchemaChange {
    schema_of(SprintCounts::Neighbors)
}

/// Section 13's: the same without the sprint's derived counts, so a task's write doesn't derive its sprint again
pub fn schema_lean() -> SchemaChange {
    schema_of(SprintCounts::None)
}

/// Section 16's: the sprint's counts as aggregates
pub fn schema_aggregates() -> SchemaChange {
    schema_of(SprintCounts::Aggregates)
}

pub fn task_kind() -> KindSchema {
    KindSchema::new()
        .field("key", FieldType::Scalar)
        .index("key")
        .field("name", FieldType::Scalar)
        .search("name")
        .field("description", FieldType::Text)
        .search("description")
        .field("status", FieldType::Scalar)
        .index("status")
        .resolve("status", status_rule())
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
        .derived("ready", READY)
}

fn schema_of(counts: SprintCounts) -> SchemaChange {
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
    let sprint = match counts {
        SprintCounts::Neighbors => sprint
            .derived("tasks", sprint_count("true"))
            .derived("done", sprint_count(DONE))
            .derived("open", sprint_count(&format!("!({DONE})"))),
        SprintCounts::None => sprint,
        SprintCounts::Aggregates => sprint
            .aggregate("tasks", Aggregate::count("task", "in"))
            .aggregate("done", Aggregate::count("task", "in").when(ITEM_DONE))
            .aggregate(
                "open",
                Aggregate::count("task", "in").when(format!("!({ITEM_DONE})")),
            )
            .aggregate(
                "in_progress",
                Aggregate::count("task", "in")
                    .when("has(item.fields.status) && item.fields.status == 'in_progress'"),
            )
            .aggregate(
                "blocked",
                Aggregate::count("task", "in")
                    .when("has(item.fields.status) && item.fields.status == 'blocked'"),
            ),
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
    SchemaChange::first()
        .kind("task", task_kind())
        .kind("sprint", sprint)
        .kind("inbox_item", inbox)
        .kind("review", review)
        .kind("round", round)
        .kind("comment", comment)
}
