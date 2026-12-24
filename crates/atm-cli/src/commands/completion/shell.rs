use clap_complete::engine::CompletionCandidate;

use super::{Values, candidates_in};
use crate::commands::WorkingFolder;

pub(super) fn candidates(
    values: Values,
    runtime: atm_common::Result<atm_lib::AtmRuntime>,
) -> Vec<CompletionCandidate> {
    std::env::current_dir()
        .ok()
        .map(|cwd| candidates_in(values, &mut WorkingFolder::new(&cwd, runtime)))
        .unwrap_or_default()
}
