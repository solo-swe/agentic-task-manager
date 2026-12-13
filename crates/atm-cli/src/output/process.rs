//! What atm's own process sets once for its output: whether its terminal is styled and how wide it is, and the folder
//! whose project names the tasks in its lines (ATM-557), labeled by the process's labeler, opened in the command's
//! runtime (ATM-987). How lines are styled, cut and labeled is `output.rs`'s and `commands.rs`'s, unit-tested.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::{ColorMode, SETTINGS, Settings};

/// The folder whose project labels the process's lines, and the runtime the command runs in
static LABELING: OnceLock<(PathBuf, atm_common::Result<atm_lib::AtmRuntime>)> = OnceLock::new();

/// Decide, once per process, whether to style and how wide the terminal is. `--json` is never styled.
pub fn init(when: ColorMode, json: bool) {
    when.choice().write_global();
    let stdout = std::io::stdout();
    let color = !json && anstream::AutoStream::choice(&stdout) != anstream::ColorChoice::Never;
    let width = stdout
        .is_terminal()
        .then(terminal_size::terminal_size)
        .flatten();
    let width = width.map(|(w, _)| usize::from(w.0));
    let _ = SETTINGS.set(Settings { color, width });
}

/// The folder atm runs in and the command's runtime, once per process: the project whose task keys printed lines show.
pub fn label_in(dir: &Path, runtime: atm_common::Result<atm_lib::AtmRuntime>) {
    let _ = LABELING.set((dir.to_path_buf(), runtime));
}

/// `text` with the task UUIDs in it as the process's project names them; as it is when none was set (a unit test).
pub fn labeled(text: &str) -> String {
    LABELING.get().map_or_else(
        || text.to_string(),
        |(dir, runtime)| {
            let open = |cwd: &Path| {
                crate::commands::Labeler::open(&crate::commands::WorkingFolder::new(
                    cwd,
                    runtime.clone(),
                ))
            };
            crate::commands::labeled_with(dir, text, open)
        },
    )
}
