//! The data model's JSON Schemas (`schema/`), the one source of atm's data model: the dashboard's types are generated
//! from them, and the sidedb store builds its sidedb schema of them (ADR-017 §3, ATM-1081).

/// A task, as a task file keeps it (`schema/task.schema.json`).
pub const TASK_SCHEMA: &str = include_str!("../schema/task.schema.json");

/// A project's meta: its settings, vocabularies, sprints, releases and components (`schema/meta.schema.json`).
pub const META_SCHEMA: &str = include_str!("../schema/meta.schema.json");
