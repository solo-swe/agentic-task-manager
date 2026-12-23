//! atm-lib's reviews with the tasks they name, through the real review store and a real git repository: the
//! integration tests of `atm_lib::reviews` (ATM-711, docs/guides/rust.md §Tests), a module per group.

#![allow(clippy::disallowed_types, reason = "a test writes the JSON it means")]

mod asking;
mod decisions;
mod doctor;
mod fixtures;
mod keys;
mod lifecycle;
mod listing;
mod live;
mod opening;
mod submodules;
mod table;
