//! A yes-or-no question asked on the terminal (`atm machine add`'s new host key, ATM-1044): never answered yes when
//! atm's input isn't a terminal, so nothing piped in confirms a key.

use std::io::{BufRead, IsTerminal, Write};

/// Whether the user answers yes to `question` on the terminal: `y` or `yes`; no without a terminal.
pub fn ask(question: &str) -> bool {
    let input = std::io::stdin();
    if !input.is_terminal() {
        eprintln!("{question}no: atm's input isn't a terminal, so it can't be confirmed here");
        return false;
    }
    eprint!("{question}");
    let _ = std::io::stderr().flush();
    let mut answer = String::new();
    if input.lock().read_line(&mut answer).is_err() {
        return false;
    }
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}
