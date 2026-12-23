//! The app's commands (docs/guides/tauri.md): thin mappings to atm-lib's `Workspaces`, `Workspace` and `Member`, the
//! REST API's v2 routes as commands (ADR-003 §5), answering what those routes answer (without `generated_at`). Their
//! arguments and results are serde types, their errors one tagged enum the UI matches on. Live changes come through
//! one channel per subscription, from atm-lib's subscriptions to a workspace or a project (the stores', T-555). (In a
//! module of their own: Tauri's command macros can't be defined at a library's root.)
//!
//! By area (ATM-711): [`state`] (what the commands share, their errors and filters), [`reads`] (the workspaces,
//! projects, tasks, documents and files), [`edits`] (a task's definition, ATM-1171), [`reviews`] (the review and draft
//! commands), [`inbox`] (the inbox's, ATM-761), [`workspaces`] (the workspaces' writes, ATM-840), [`customization`] (the user's, ATM-903), [`remote`]
//! (remote projects' requests and their machines' connections, ATM-1035), [`machines`] (the user's machines and
//! their projects, ATM-1036) and [`windows`] (the subscriptions, the
//! links and the agents' skills). Each is re-exported here, so every command keeps
//! its path.

mod customization;
mod edits;
mod inbox;
mod machines;
mod reads;
mod remote;
mod request_body;
mod reviews;
mod state;
mod timeline;
mod windows;
pub mod workspaces;

pub use customization::*;
pub use edits::*;
pub use inbox::*;
pub use machines::*;
pub use reads::*;
pub use remote::*;
pub use reviews::*;
pub use state::*;
pub use timeline::*;
pub use windows::*;
pub use workspaces::*;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
