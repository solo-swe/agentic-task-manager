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
