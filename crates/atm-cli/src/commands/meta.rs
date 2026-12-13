//! `atm version` and `atm docs` (and, with its slice, `atm help`): the commands about atm itself.

use atm_common::{Error, Result};
use serde::Serialize;

use super::{Context, print_json};

include!(concat!(env!("OUT_DIR"), "/agent_docs.rs"));

/// `atm version`: atm's version, as text or `{"version": …}`.
pub fn version(ctx: Context) {
    if ctx.json {
        print_json(&VersionAnswer {
            version: atm_common::VERSION,
        });
    } else {
        println!("{}", atm_common::VERSION);
    }
}

/// A topic's text, ending in one newline.
fn text_of(raw: &str) -> String {
    format!("{}\n", raw.trim_end_matches('\n'))
}

/// `atm docs [topic]`: the reference for agents that matches this version of atm; without a topic, the topics.
///
/// # Errors
/// `Invalid` for a topic atm doesn't have.
pub fn docs(topic: Option<&str>, ctx: Context) -> Result<()> {
    let Some(topic) = topic else {
        if ctx.json {
            let topics: Vec<DocTopic> = AGENT_DOCS
                .iter()
                .map(|(name, summary, _)| DocTopic {
                    topic: name,
                    summary,
                    text: None,
                })
                .collect();
            print_json(&topics);
        } else {
            let width = AGENT_DOCS
                .iter()
                .map(|(name, _, _)| name.len())
                .max()
                .unwrap_or(0);
            let lines: Vec<String> = AGENT_DOCS
                .iter()
                .map(|(name, summary, _)| format!("{name:<width$}  {summary}"))
                .collect();
            println!("{}", lines.join("\n"));
        }
        return Ok(());
    };
    let Some((name, summary, raw)) = AGENT_DOCS.iter().find(|(name, _, _)| *name == topic) else {
        let names: Vec<&str> = AGENT_DOCS.iter().map(|(name, _, _)| *name).collect();
        return Err(Error::Invalid(format!(
            "no topic '{topic}' (atm docs lists them: {})",
            names.join(", ")
        )));
    };
    let text = text_of(raw);
    if ctx.json {
        print_json(&DocTopic {
            topic: name,
            summary,
            text: Some(&text),
        });
    } else {
        println!("{}", text.trim_end_matches('\n'));
    }
    Ok(())
}

/// `atm version --json`.
#[derive(Serialize)]
struct VersionAnswer {
    version: &'static str,
}

/// A topic of `atm docs`: its name and summary, and its text when it is the one asked for.
#[derive(Serialize)]
struct DocTopic<'a> {
    topic: &'a str,
    summary: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'a str>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_topics_are_built_in_sorted_with_compmd() {
        let names: Vec<&str> = AGENT_DOCS.iter().map(|(n, _, _)| *n).collect();
        assert!(names.windows(2).all(|w| w[0] < w[1]), "{names:?}");
        assert!(names.contains(&"compmd") && names.contains(&"rules"));
        assert!(
            AGENT_DOCS
                .iter()
                .all(|(_, summary, text)| !summary.is_empty() && !text.is_empty())
        );
    }

    #[test]
    fn a_topic_ends_in_one_newline() {
        assert_eq!(text_of("a\n\n\n"), "a\n");
        assert_eq!(text_of("a"), "a\n");
    }

    use crate::commands::test_project::{JSON, TEXT, printed, printed_json};

    #[test]
    fn the_version_is_atms_as_text_or_json() {
        version(TEXT);
        assert_eq!(printed(), format!("{}\n", atm_common::VERSION));
        version(JSON);
        assert_eq!(
            printed_json(),
            serde_json::json!({"version": atm_common::VERSION})
        );
    }

    /// Without a topic, each topic and its summary, a line each, the summaries lined up; as JSON without their texts
    #[test]
    fn the_topics_are_listed_with_their_summaries() {
        docs(None, TEXT).unwrap();
        let out = printed();
        assert_eq!(out.lines().count(), AGENT_DOCS.len());
        // Each summary two spaces after the longest name
        let width = AGENT_DOCS.iter().map(|(n, _, _)| n.len()).max().unwrap();
        for (line, (name, summary, _)) in out.lines().zip(AGENT_DOCS) {
            assert_eq!(line, format!("{name:<width$}  {summary}"));
        }
        let (name, summary, _) = AGENT_DOCS[0];
        docs(None, JSON).unwrap();
        let topics = printed_json();
        assert_eq!(topics.as_array().unwrap().len(), AGENT_DOCS.len());
        assert_eq!(
            topics[0],
            serde_json::json!({"topic": name, "summary": summary})
        );
    }

    /// A topic's text, as text or with its name and summary
    #[test]
    fn a_topic_is_its_text() {
        let (name, summary, raw) = AGENT_DOCS[0];
        docs(Some(name), TEXT).unwrap();
        assert_eq!(printed(), text_of(raw));
        docs(Some(name), JSON).unwrap();
        assert_eq!(
            printed_json(),
            serde_json::json!({"topic": name, "summary": summary, "text": text_of(raw)})
        );
    }

    #[test]
    fn an_unknown_topic_lists_the_topics() {
        let error = docs(
            Some("nope"),
            Context {
                json: false,
                dry_run: false,
            },
        )
        .unwrap_err();
        assert_eq!(error.code(), 2);
        assert!(
            error
                .to_string()
                .starts_with("no topic 'nope' (atm docs lists them: ")
        );
    }
}
