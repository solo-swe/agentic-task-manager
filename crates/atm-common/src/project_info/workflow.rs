//! The project's workflow (`meta.workflow`, docs/v4/skills-and-workflows.md §1): direct or pull-request, its base,
//! verify, CI rounds, commit template and trailer rule. Each setting typed and read leniently: one of the wrong type is
//! kept as the file has it, and the vocabulary's check names it ([`crate::vocabulary`]).

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::BranchName;
use crate::json_record::{Layout, json_record, lenient};

/// How the project's work reaches its base branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum WorkflowType {
    /// Commits pushed straight to the base branch.
    Direct,
    /// Through pull requests.
    PullRequest,
}

impl WorkflowType {
    /// Every type, in the order atm lists them.
    pub const ALL: [WorkflowType; 2] = [WorkflowType::Direct, WorkflowType::PullRequest];

    /// Its name, as the task file writes it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::PullRequest => "pull-request",
        }
    }

    /// The type named `name`, if there is one.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == name)
    }
}

/// Where a task's commits land (ADR-018 §5.1, `meta.workflow.branches`): any review mode works with either.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum Branches {
    /// One shared branch: each task's commits land on it among the others' (the default, ADR-014).
    #[default]
    Shared,
    /// A branch per task, `atm/<KEY>`, made from the shared branch and merged back into it on approval (§5.2).
    Task,
}

impl Branches {
    /// Every way, in the order atm lists them.
    pub const ALL: [Branches; 2] = [Branches::Shared, Branches::Task];

    /// Its name, as the task file writes it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::Task => "task",
        }
    }

    /// The way named `name`, if there is one.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.as_str() == name)
    }
}

/// The trailer lines a commit must have (`{"require": [...]}`): every line a text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct TrailerRequirement {
    require: Vec<String>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(TrailerRequirement, Serialize);

impl TrailerRequirement {
    /// The lines.
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.require
    }
}

/// What the workflow does with a commit's trailers: removes its Co-Authored-By lines (`"forbid"`), or adds the lines
/// it requires that it lacks.
#[derive(Debug, Clone, PartialEq)]
pub enum TrailerRule {
    /// `"forbid"`: no Co-Authored-By lines.
    Forbid,
    /// `{"require": [...]}`: these lines.
    Require(Box<TrailerRequirement>),
}

impl TrailerRule {
    /// A rule requiring `lines`.
    #[must_use]
    pub fn require(lines: Vec<String>) -> Self {
        Self::Require(Box::new(TrailerRequirement {
            require: lines,
            layout: Layout::default(),
        }))
    }
}

/// How the task file writes a rule: a text, or an object.
#[derive(Deserialize)]
#[serde(untagged)]
enum TrailerText {
    Word(String),
    Lines(Box<TrailerRequirement>),
}

impl<'de> Deserialize<'de> for TrailerRule {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match TrailerText::deserialize(deserializer)? {
            TrailerText::Word(word) if word == "forbid" => Ok(Self::Forbid),
            TrailerText::Word(word) => Err(serde::de::Error::custom(format!(
                "{word:?} is no trailer rule"
            ))),
            TrailerText::Lines(requirement) => Ok(Self::Require(requirement)),
        }
    }
}

// Its TypeScript type: `"forbid"`, or the lines required, as it is served
const _: () = {
    #[derive(Serialize, specta::Type)]
    #[expect(dead_code, reason = "only its type is read, for TypeScript")]
    enum ForbidWord {
        #[serde(rename = "forbid")]
        Forbid,
    }
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "TrailerRule", untagged)]
    #[expect(dead_code, reason = "only its type is read, for TypeScript")]
    enum TrailerRuleText {
        Forbid(ForbidWord),
        Require(Box<TrailerRequirement>),
    }
    impl specta::Type for TrailerRule {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <TrailerRuleText as specta::Type>::definition(types)
        }
    }
};

impl Serialize for TrailerRule {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Forbid => serializer.serialize_str("forbid"),
            Self::Require(requirement) => requirement.serialize(serializer),
        }
    }
}

/// The verify setting a workflow has without one.
const DEFAULT_VERIFY: bool = true;
/// The CI rounds a workflow has without a number of them.
const DEFAULT_MAX_ROUNDS: u64 = 3;
/// The commit message a workflow has without a template.
pub const DEFAULT_COMMIT_TEMPLATE: &str = "feat({id}): {name}";
/// What a workflow's base must be ([`crate::ids::valid_branch`]), as atm's refusals say it.
pub const BASE_BRANCH_RULE: &str =
    "a branch name (letters, digits, `.`, `_`, `/`, `-`; not starting with `-`)";

/// The refusal of a base that isn't one ([`BASE_BRANCH_RULE`]): doctor's, and `atm project workflow set`'s.
#[must_use]
pub fn base_refusal() -> crate::Error {
    crate::Error::failed(format!("meta.workflow.base must be {BASE_BRANCH_RULE}"))
}

/// The project's workflow as the task file has it; [`Workflow::with_defaults`] fills in what it leaves out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct Workflow {
    #[serde(
        rename = "type",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = WorkflowType)]
    kind: Option<WorkflowType>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = BranchName)]
    base: Option<BranchName>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = bool)]
    verify: Option<bool>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = u64)]
    max_rounds: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    commit_template: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = TrailerRule)]
    trailers: Option<TrailerRule>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = bool)]
    shared: Option<bool>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Branches)]
    branches: Option<Branches>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(Workflow, Serialize);

impl Workflow {
    /// Its type, when it has one atm knows.
    #[must_use]
    pub fn kind(&self) -> Option<WorkflowType> {
        self.kind
    }

    /// The branch PRs target, or that direct pushes go to.
    #[must_use]
    pub fn base(&self) -> Option<&BranchName> {
        self.base.as_ref()
    }

    /// Whether the project's verify runs before pushing.
    #[must_use]
    pub fn verify(&self) -> Option<bool> {
        self.verify
    }

    /// The CI fix rounds before `/atm-push` stops.
    #[must_use]
    pub fn max_rounds(&self) -> Option<u64> {
        self.max_rounds
    }

    /// The commit message's template.
    #[must_use]
    pub fn commit_template(&self) -> Option<&str> {
        self.commit_template.as_deref()
    }

    /// The trailer rule.
    #[must_use]
    pub fn trailers(&self) -> Option<&TrailerRule> {
        self.trailers.as_ref()
    }

    /// Whether several people work on one shared branch (ATM-900, ADR-014): the loops pull before taking a task, push
    /// its start at once and push its done status with their work.
    #[must_use]
    pub fn shared(&self) -> Option<bool> {
        self.shared
    }

    /// Where tasks' commits land (ADR-018 §5.1), as the file says it: none when absent or not one atm knows, which
    /// [`Workflow::branches_or_default`] reads as the shared branch.
    #[must_use]
    pub fn branches(&self) -> Option<Branches> {
        self.branches
    }

    /// Where tasks' commits land: the file's way, else the shared branch (the default; a malformed value read as
    /// absent, `atm doctor` names it).
    #[must_use]
    pub fn branches_or_default(&self) -> Branches {
        self.branches.unwrap_or_default()
    }

    /// Tasks' commits land as `branches` says.
    pub fn set_branches(&mut self, branches: Branches) {
        self.layout.forget("branches");
        self.layout.place("branches");
        self.branches = Some(branches);
    }

    /// Whether the branch is shared is `shared`.
    pub fn set_shared(&mut self, shared: bool) {
        self.layout.forget("shared");
        self.layout.place("shared");
        self.shared = Some(shared);
    }

    /// Its type is `kind`.
    pub fn set_kind(&mut self, kind: WorkflowType) {
        self.layout.forget("type");
        self.layout.place("type");
        self.kind = Some(kind);
    }

    /// Its base is `base`.
    pub fn set_base(&mut self, base: &BranchName) {
        self.layout.forget("base");
        self.layout.place("base");
        self.base = Some(base.clone());
    }

    /// Whether verify runs is `verify`.
    pub fn set_verify(&mut self, verify: bool) {
        self.layout.forget("verify");
        self.layout.place("verify");
        self.verify = Some(verify);
    }

    /// Its CI rounds are `rounds`.
    pub fn set_max_rounds(&mut self, rounds: u64) {
        self.layout.forget("max_rounds");
        self.layout.place("max_rounds");
        self.max_rounds = Some(rounds);
    }

    /// Its commit template is `template`.
    pub fn set_commit_template(&mut self, template: &str) {
        self.layout.forget("commit_template");
        self.layout.place("commit_template");
        self.commit_template = Some(template.to_string());
    }

    /// Its trailer rule is `rule`; none removes it.
    pub fn set_trailers(&mut self, rule: Option<TrailerRule>) {
        if rule.is_some() {
            self.layout.forget("trailers");
            self.layout.place("trailers");
        } else {
            self.layout.remove("trailers");
        }
        self.trailers = rule;
    }

    /// The workflow with its defaults filled in (verify, max rounds, the commit template), written first, then
    /// what it sets.
    #[must_use]
    pub fn with_defaults(&self) -> Self {
        let mut filled = self.clone();
        filled.verify.get_or_insert(DEFAULT_VERIFY);
        filled.max_rounds.get_or_insert(DEFAULT_MAX_ROUNDS);
        filled
            .commit_template
            .get_or_insert_with(|| DEFAULT_COMMIT_TEMPLATE.to_string());
        filled
            .layout
            .lead_with(&["verify", "max_rounds", "commit_template"]);
        filled
    }
}

#[cfg(test)]
mod tests;
