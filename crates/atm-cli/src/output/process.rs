//! What atm's own process sets once for its output: whether its terminal is styled and how wide it is, and the folder
//! whose project names the tasks in its lines (ATM-557), labeled by the process's labeler, opened in the runtime atm
//! loads. How lines are styled, cut and labeled is `output.rs`'s and `commands.rs`'s, unit-tested.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::{ColorMode, SETTINGS, Settings};

static PROJECT_DIR: OnceLock<PathBuf> = OnceLock::new();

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

/// The folder atm runs in, once per process: the project whose task keys printed lines show.
pub fn set_project_dir(dir: &Path) {
    let _ = PROJECT_DIR.set(dir.to_path_buf());
}

/// `text` with the task UUIDs in it as the process's project names them; as it is when none was set (a unit test).
pub fn labeled(text: &str) -> String {
    PROJECT_DIR
        .get()
        .map_or_else(|| text.to_string(), |dir| in_folder(dir, text))
}

/// `text` labeled by the process's labeler for `dir`'s project, opened in the runtime atm loads.
fn in_folder(dir: &Path, text: &str) -> String {
    let open =
        |cwd: &Path| crate::commands::Labeler::open(&crate::commands::WorkingFolder::new(cwd));
    crate::commands::labeled_with(dir, text, open)
}
