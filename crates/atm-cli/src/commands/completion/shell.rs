//! The shell's question for completions (`COMPLETE=<shell> atm …`), answered in the folder it is in, in the runtime the
//! process loaded (ATM-987): what each argument completes to is `candidates_in`'s, unit-tested on a folder of the test's
//! own.

use clap_complete::engine::CompletionCandidate;

use super::{Values, candidates_in};
use crate::commands::WorkingFolder;

/// `values` in the folder the shell is in, in `runtime`, as completion candidates; nothing on any error (completion
/// must never break the shell).
pub(super) fn candidates(
    values: Values,
    runtime: atm_common::Result<atm_lib::AtmRuntime>,
) -> Vec<CompletionCandidate> {
    std::env::current_dir()
        .ok()
        .map(|cwd| candidates_in(values, &mut WorkingFolder::new(&cwd, runtime)))
        .unwrap_or_default()
}
