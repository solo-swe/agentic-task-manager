//! The model (task, sprint, release, …), the vocabularies, errors and the JSON schema: what every layer shares. Depends
//! on nothing of atm.
//!
//! Part of atm's Rust port (T-415): docs/porting-to-rust.md, docs/layered-architecture.md, docs/guides/rust.md.

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]

pub mod access_record;
pub mod actor;
pub mod api_version;
pub mod archive;
pub mod byte_count;
pub mod clash;
pub mod clock;
pub mod collection;
pub mod component;
pub mod components;
pub mod config;
pub mod coordination;
pub mod customization;
pub mod dashboard;
pub mod date;
pub mod document;
pub mod environment;
pub mod error;
pub mod field_change;
pub mod hlc;
pub mod home;
pub mod ids;
pub mod inbox;
pub mod instant;
#[allow(
    clippy::disallowed_types,
    reason = "the lenient reading: a stored value of any shape read to see whether it is the type"
)]
mod json_record;
pub mod json_text;
pub mod keys;
pub mod kind_counts;
pub mod machine;
pub mod manual_order;
pub mod merge_rule;
pub mod pathtext;
pub mod person;
pub mod processes;
pub mod project;
pub mod project_address;
pub mod project_config;
pub mod project_entry;
pub mod project_record;
pub mod quote;
pub mod record_fields;
pub mod record_version;
pub mod release;
pub mod remote_entry;
pub mod repository;
pub mod review;
pub mod review_draft;
pub mod review_watch;
pub mod revision_history;
pub mod rules;
#[cfg(test)]
mod scratch;
pub mod search;
pub mod secrets;
pub mod server_record;
pub mod sha1;
pub mod sha256;
pub mod shortcuts;
pub mod skills;
pub mod sprint;
pub mod sprint_names;
pub mod stamp;
pub mod store_findings;
pub mod subscription;
pub mod sync_status;
pub mod task;
pub mod task_page;
#[cfg(any(test, feature = "test-dir"))]
pub mod test_dir;
#[cfg(any(test, feature = "test-dir"))]
pub mod test_path;
mod time;
pub mod timings;
pub mod vocabulary;
pub mod workspace_icons;
pub mod workspace_ids;
pub mod workspace_order;
pub mod workspace_record;

pub use access_record::AccessRecord;
pub use actor::{Actor, AgentId, Harness};
pub use api_version::{API_VERSION, ApiFit, ApiVersion, MalformedApiVersion};
pub use byte_count::ByteCount;
pub use clock::{Clock, FixedClock, SystemClock, WakeUp};
pub use collection::Collection;
pub use component::Component;
pub use config::{ConfigEntry, ConfigFile, ConfigValues};
pub use coordination::{Claim, CoordinationRecord};
pub use customization::{
    CardChip, ChipLook, Customization, CustomizationRecord, FEATURES, FeatureSwitch, PillStyle,
    ViewTab,
};
pub use date::Date;
pub use environment::{Environment, FakeEnvironment, SystemEnvironment};
pub use error::{Error, Result};
pub use field_change::FieldChange;
pub use hlc::{FieldClocks, Hlc, ReplicaId};
pub use ids::{
    BranchName, CommitSha, ComponentId, DocumentPath, ForeignReference, ItemId, Label, ObjectId,
    PriorityId, ProjectKey, ProjectPath, ProjectReference, ProjectUid, ReleaseId, ReplyId, Source,
    SprintId, StatusId, TagName, TaskAlias, TaskHandle, TaskId, TaskKey, TaskReference, TypeId,
    WorktreePath,
};
pub use instant::{Instant, InvalidInstant};
pub use json_record::{
    MalformedField, MalformedValue, RecordPlace, field_names, lenient, lenient_elements,
};
pub use kind_counts::KindCounts;
pub use machine::{
    Machine, MachineHost, MachineId, MachineOs, MachineRoute, MachineUser, MachinesRecord,
};
pub use manual_order::{ManualOrder, ManuallyOrdered};
pub use merge_rule::{ClockedRecord, resolve};
pub use pathtext::PathText;
pub use person::Person;
pub use processes::{CommandLine, EnvironmentVariable, FakeProcesses, ProcessIdentity, Processes};
pub use project::Project;
pub use project_address::ProjectAddress;
pub use project_config::ProjectConfig;
pub use project_entry::ProjectEntry;
pub use project_record::ProjectRecord;
pub use record_fields::RecordFields;
pub use record_version::RecordVersion;
pub use release::{PullRequestRef, Release, ReleaseState};
pub use remote_entry::{MachineGroup, RemoteEntry, RemoteEntryKey, RemoteEntryKind};
pub use server_record::{ServerIdentity, ServerRecord};
pub use shortcuts::{KeyCombo, PlatformFamily, ShortcutAction, ShortcutChoice};
pub use sprint::{Sprint, SprintReport, SprintState};
pub use stamp::{ChangeCursor, FileStamp, Revision};
pub use store_findings::StoreFindings;
pub use task::{
    BlockedOn, Collaborator, Outcome, ReviewMode, ReviewState, SprintNaming, SprintReviewState,
    Task, TaskResolution,
};
pub use vocabulary::{Kind, Progress, Vocabulary};
pub use workspace_ids::{Order, ProjectId, WorkspaceId};
pub use workspace_order::WorkspaceOrder;
pub use workspace_record::{WorkspaceListing, WorkspaceLook, WorkspaceRecord};

/// atm's version: the workspace's, its one source (the dashboard is stamped with it).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The checkout a build was made from, as `raw` gives it (`option_env!("ATM_BUILD")`, the branch and commit the cargo
/// make targets that install or run atm pass): none for a build without one, an empty one too.
#[must_use]
pub const fn checkout_label(raw: Option<&str>) -> Option<&str> {
    match raw {
        Some(label) if !label.is_empty() => Some(label),
        _ => None,
    }
}

/// atm's version as a build shows it: [`VERSION`], with `checkout` ([`checkout_label`]) after a `+`, as semver build
/// metadata, each character it can't hold a `-`.
#[must_use]
pub fn shown_version(checkout: Option<&str>) -> String {
    match checkout {
        None => VERSION.to_string(),
        Some(label) => {
            let metadata: String = label
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' })
                .collect();
            format!("{VERSION}+{metadata}")
        }
    }
}

/// The project's task folder, at its root.
pub const TASK_DIR: &str = ".agentic-task-manager";
/// The task file, in the task folder.
pub const TASKS_FILE: &str = "tasks.json";
/// The archive of finished tasks, in the task folder.
pub const ARCHIVE_FILE: &str = "tasks-archive.json";

/// Whether `label` is a label atm accepts: lowercase letters, digits, `-` and `_`, 1 to 32 characters.
#[must_use]
pub fn valid_label(label: &str) -> bool {
    (1..=32).contains(&label.len())
        && label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn version_is_a_semantic_version() {
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(parts.len(), 3, "{VERSION}");
        assert!(parts.iter().all(|p| p.parse::<u32>().is_ok()), "{VERSION}");
    }

    #[test]
    fn a_build_without_a_label_shows_the_plain_version() {
        assert_eq!(shown_version(None), VERSION);
    }

    #[test]
    fn an_empty_label_is_no_label() {
        assert_eq!(checkout_label(None), None);
        assert_eq!(checkout_label(Some("")), None);
        assert_eq!(checkout_label(Some("main.4499dac")), Some("main.4499dac"));
    }

    #[test]
    fn a_builds_label_follows_the_version_as_build_metadata() {
        for (label, metadata) in [
            ("main.4499dac", "main.4499dac"),
            ("simpler-ui-round2.4499dac.dirty", "simpler-ui-round2.4499dac.dirty"),
            ("dev/v4.abc1234", "dev-v4.abc1234"),
            ("fix_it ü.abc1234", "fix-it--.abc1234"),
        ] {
            assert_eq!(shown_version(Some(label)), format!("{VERSION}+{metadata}"));
        }
    }

    #[test]
    fn a_tasks_id_is_a_task_id_only() {
        let task = |v: serde_json::Value| serde_json::from_value::<Task>(v).unwrap();
        assert_eq!(
            task(json!({"id": "T-1"})).id(),
            Some(&TaskId::parse("T-1").unwrap())
        );
        for not_one in [json!(7), json!("T 1"), json!("")] {
            assert_eq!(task(json!({ "id": not_one })).id(), None);
        }
        assert_eq!(task(json!({})).id(), None);
    }

    #[test]
    fn a_label_is_lowercase_letters_digits_dash_and_underscore_up_to_32() {
        for (label, ok) in [
            ("ux", true),
            ("spike-2", true),
            ("a_b", true),
            (&"a".repeat(32), true),
            (&"a".repeat(33), false),
            ("", false),
            ("UX", false),
            ("a b", false),
            ("é", false),
        ] {
            assert_eq!(valid_label(label), ok, "{label:?}");
        }
    }
}
