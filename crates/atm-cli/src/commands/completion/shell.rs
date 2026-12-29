use clap_complete::engine::CompletionCandidate;

use super::{CompletionSource, Values, candidates_in};
use crate::commands::WorkingFolder;

pub(super) fn candidates(values: Values, source: CompletionSource) -> Vec<CompletionCandidate> {
    source
        .folder
        .map(|folder| candidates_in(values, &mut WorkingFolder::new(&folder, source.runtime)))
        .unwrap_or_default()
}
