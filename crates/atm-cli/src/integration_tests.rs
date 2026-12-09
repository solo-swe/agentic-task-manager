//! The whole command line, run as `atm` runs it: the folder `--dir` names looked at, the output printed.

use super::*;

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

#[test]
fn a_missing_folder_for_dir_is_a_usage_error() {
    assert_eq!(run(&args(&["--dir", "/no/such/folder", "version"])), 2);
    assert_eq!(run(&args(&["--dir", "", "version"])), 2);
}

#[test]
fn an_unknown_command_is_a_usage_error() {
    assert_eq!(run(&args(&["no-such-command"])), 2);
    assert_eq!(run(&args(&["no-such-command", "--json"])), 2);
}

#[test]
fn help_exits_zero() {
    assert_eq!(run(&args(&["--help"])), 0);
}
