//! What atm's own process sets once for its output: whether its terminal is styled and how wide it is. How lines are
//! styled and cut is `output.rs`'s, unit-tested; the tasks in them are labeled by the command's project (ATM-991).

use std::io::IsTerminal;

use super::{ColorMode, SETTINGS, Settings};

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
