//! The reviews on sidedb (ATM-1084, ADR-017 §1 as amended): a project's reviews as items of a database of their own,
//! whose schema is atm-review's ([`schema`]). A review, each of its rounds, chains and comments, and each rewrite atm
//! recorded is an item ([`items`]). A review keeps its tasks' keys, as the folders do, never a link into the tasks'
//! database: what spans tasks and reviews is atm-lib's to work out.

pub mod items;
pub mod schema;
pub mod store;
