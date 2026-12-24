use super::super::Command;
use atm_common::vocabulary::Kind;

const STATES: &str = include_str!("../../../../../docs/agent/states.md");

fn kind_named(name: &str) -> Kind {
    Kind::parse(name).unwrap_or_else(|| panic!("the docs name a kind atm hasn't: {name}"))
}

fn documented() -> Vec<(String, Vec<Kind>, Kind)> {
    let section = STATES
        .split("## The table")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("atm docs states has its table of moves");
    section
        .lines()
        .filter(|l| l.starts_with('|'))
        .filter_map(|line| {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            let [name, from, to] = cells[..] else {
                panic!("a row of three cells: {line}");
            };
            (name != "Move" && !name.starts_with("---")).then(|| {
                let from = from.split(',').map(|k| kind_named(k.trim())).collect();
                (name.to_string(), from, kind_named(to))
            })
        })
        .collect()
}

#[test]
fn what_atm_docs_states_says_of_a_tasks_moves_is_the_tables() {
    let documented = documented();
    for command in Command::ALL {
        let row = documented
            .iter()
            .find(|(name, _, _)| name == command.name())
            .unwrap_or_else(|| panic!("atm docs states has no row for {}", command.name()));
        assert_eq!(
            row.1,
            command.sources(),
            "{}: the kinds it moves from",
            command.name()
        );
        assert_eq!(
            row.2,
            command.destination(),
            "{}: the kind it leaves",
            command.name()
        );
    }
    for (name, _, _) in &documented {
        assert!(
            Command::ALL.iter().any(|c| c.name() == name),
            "atm docs states names a move atm hasn't: {name}"
        );
    }
}
