//! An actor read from its name and written back as it, a user or an agent of each harness.

use serde_json::json;

use super::*;

fn agent(harness: Harness, session: &str) -> Actor {
    Actor::Agent(AgentId {
        harness,
        session: session.into(),
    })
}

#[test]
fn a_name_with_an_agents_prefix_is_that_harnesss_agent_and_any_other_a_users() {
    for (name, actor) in [
        ("claude:0f56a916", agent(Harness::Claude, "0f56a916")),
        ("codex:abc@feature", agent(Harness::Codex, "abc@feature")),
        ("gemini:session", agent(Harness::Gemini, "session")),
        ("opencode:x", agent(Harness::OpenCode, "x")),
        ("agent:aider", agent(Harness::Other, "aider")),
        // A prefix with nothing after it is still the harness's
        ("claude:", agent(Harness::Claude, "")),
        ("Hakan Serce", Actor::User("Hakan Serce".into())),
        ("ana@mac", Actor::User("ana@mac".into())),
        ("", Actor::User(String::new())),
        // A prefix only as it is written, with its colon
        ("Claude:1", Actor::User("Claude:1".into())),
        ("claude", Actor::User("claude".into())),
        ("agentsmith", Actor::User("agentsmith".into())),
        ("someone claude:1", Actor::User("someone claude:1".into())),
    ] {
        let read = Actor::named(name);
        assert_eq!(read, actor, "{name}");
        assert_eq!(read.to_string(), name, "written back as it was");
        assert_eq!(read.is_agent(), matches!(actor, Actor::Agent(_)), "{name}");
        assert_eq!(read, name, "{name}");
    }
}

#[test]
fn an_actor_is_stored_and_served_as_its_name() {
    let actors = vec![agent(Harness::Claude, "1"), Actor::User("Ana".into())];
    let stored = json!(actors);
    assert_eq!(stored, json!(["claude:1", "Ana"]));
    assert_eq!(
        serde_json::from_value::<Vec<Actor>>(stored).unwrap(),
        actors
    );
    // Not a name: refused
    assert!(serde_json::from_value::<Actor>(json!(7)).is_err());
}

#[test]
fn is_agent_takes_a_name_or_none() {
    assert!(is_agent(Some("claude:1")));
    assert!(!is_agent(Some("alice")));
    assert!(!is_agent(None));
}

#[test]
fn a_name_is_compared_with_an_actor_as_written() {
    let claude = agent(Harness::Claude, "1");
    assert_eq!(claude, "claude:1");
    assert_ne!(claude, "claude:2");
    assert_ne!(claude, "codex:1");
    assert_ne!(claude, "claude1");
    assert_ne!(Actor::User("Ana".into()), "ana");
}

#[test]
fn actors_sort_by_name() {
    let mut actors = [
        Actor::named("claude:b"),
        Actor::named("Bo"),
        Actor::named("agent:x"),
    ];
    actors.sort();
    let names: Vec<String> = actors.iter().map(ToString::to_string).collect();
    assert_eq!(names, ["Bo", "agent:x", "claude:b"]);
}

#[test]
fn each_harness_has_its_prefix_in_agent_prefixes_order() {
    let prefixes: Vec<String> = Harness::ALL
        .iter()
        .map(|h| format!("{}:", h.prefix()))
        .collect();
    assert_eq!(prefixes, AGENT_PREFIXES);
}
