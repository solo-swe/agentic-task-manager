//! The command line read before clap and by it: `--dir` before the command, `--json` anywhere, global options
//! anywhere.

use super::*;

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

#[test]
fn dir_is_read_only_before_the_command() {
    let line = args(&["--dir", "x", "task", "details"]);
    let (dir, rest) = leading_dir(&line);
    assert_eq!(dir, Some(OsString::from("x")));
    assert_eq!(rest, &args(&["task", "details"])[..]);
    let line = args(&["--dir=y", "version"]);
    assert_eq!(leading_dir(&line).0, Some(OsString::from("y")));
    let line = args(&["--dir"]);
    assert_eq!(leading_dir(&line), (Some(OsString::new()), &[][..]));
    let line = args(&["service", "--dir", "x"]);
    assert_eq!(leading_dir(&line).0, None);
}

#[test]
fn json_is_wanted_anywhere_before_a_double_dash() {
    assert!(wants_json(&args(&["task", "details", "T-1", "-j"])));
    assert!(!wants_json(&args(&["x", "--", "--json"])));
}

#[test]
fn global_options_go_anywhere_on_the_line() {
    let cli = Cli::try_parse_from(["atm", "task", "details", "T-1", "--json", "-n"]).unwrap();
    assert!(cli.json && cli.dry_run);
    let cli = Cli::try_parse_from(["atm", "-j", "version"]).unwrap();
    assert!(cli.json);
}
