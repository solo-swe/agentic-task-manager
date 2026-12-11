//! The shell's question for completions (`COMPLETE=<shell> atm …`), answered in the folder it is in, in the runtime atm
//! loads there: what each argument completes to is `candidates_in`'s, unit-tested on a folder of the test's own.

use clap_complete::engine::CompletionCandidate;

use super::{Values, WorkingFolder, candidates_in};

/// `values` in the folder the shell is in, as completion candidates; nothing on any error (completion must never break
/// the shell).
pub(super) fn candidates(values: Values) -> Vec<CompletionCandidate> {
    std::env::current_dir()
        .ok()
        .map(|cwd| candidates_in(values, &mut WorkingFolder::new(&cwd)))
        .unwrap_or_default()
}
