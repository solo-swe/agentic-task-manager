//! What atm was given on its standard input: a harness's hook's JSON (`claim heartbeat --auto`, `review inbox --hook`).

use std::io::{IsTerminal, Read};

/// At most `limit` bytes of standard input, as text; none from a terminal (nobody is typing a hook's input) or when it
/// can't be read.
pub fn read(limit: u64) -> String {
    let stdin = std::io::stdin();
    let mut text = String::new();
    if stdin.is_terminal() || stdin.take(limit).read_to_string(&mut text).is_err() {
        return String::new();
    }
    text
}
