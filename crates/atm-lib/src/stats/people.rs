//! Who worked on the project (docs/project-stats-proposal.md §3, T-252): the people, with the tasks they created,
//! started and completed, most active first; and the agents in one summary. Tasks from before atm recorded who started
//! them count as agent work, as on the Agents tab.

use std::collections::{BTreeMap, HashSet};

use atm_common::Kind;
use atm_common::edits::is_agent;
use serde::Serialize;

use super::Item;
use super::time::time_use;

/// A person, with how many tasks they created, started and completed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PersonCounts {
    /// Who, as the tasks record them.
    pub name: String,
    pub created: usize,
    pub started: usize,
    pub completed: usize,
}

/// The agents, together.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct AgentCounts {
    /// How many agent sessions created, started or completed a task.
    pub sessions: usize,
    /// The tasks agents started (those from before atm recorded who started them too).
    pub started: usize,
    /// The tasks agents completed.
    pub completed: usize,
    /// Their work time, parallel agents added up.
    pub agent_ms: i64,
}

/// Who worked on the project: the people, most active first (by name on a tie), and the agents.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Actors {
    pub people: Vec<PersonCounts>,
    pub agents: AgentCounts,
}

pub(super) fn actors(items: &[&Item], now: i64) -> Actors {
    let mut people: BTreeMap<String, PersonCounts> = BTreeMap::new();
    let mut sessions: HashSet<String> = HashSet::new();
    let (mut by_agents, mut completed) = (0usize, 0usize);
    let mut agent_work: Vec<&Item> = Vec::new();
    for item in items {
        let starter = item.started_by().map(String::from);
        let created_by = item.task.created_by().map(String::from);
        let completed_by = item.task.completed_by().map(String::from);
        if let Some(by) = created_by.as_ref().filter(|b| !is_agent(Some(b))) {
            people.entry(by.clone()).or_default().created += 1;
        }
        let agent_started = match &starter {
            Some(by) if !is_agent(Some(by)) => {
                people.entry(by.clone()).or_default().started += 1;
                false
            }
            Some(by) => {
                sessions.insert(by.clone());
                true
            }
            None => super::ms(item.task.started_at()).is_some(),
        };
        if agent_started {
            by_agents += 1;
            agent_work.push(item);
        }
        // Before v4 nobody recorded who completed a task: a finished task an agent started counts as the agent's
        match &completed_by {
            Some(by) if !is_agent(Some(by)) => people.entry(by.clone()).or_default().completed += 1,
            Some(by) => {
                completed += 1;
                sessions.insert(by.clone());
            }
            None if agent_started && item.kind == Some(Kind::Done) => completed += 1,
            None => {}
        }
        if let Some(by) = created_by.filter(|b| is_agent(Some(b))) {
            sessions.insert(by);
        }
    }
    let mut listed: Vec<PersonCounts> = people
        .into_iter()
        .map(|(name, p)| PersonCounts { name, ..p })
        .collect();
    listed.sort_by(|a, b| {
        let total = |p: &PersonCounts| p.created + p.started + p.completed;
        total(b).cmp(&total(a)).then_with(|| a.name.cmp(&b.name))
    });
    Actors {
        people: listed,
        agents: AgentCounts {
            sessions: sessions.len(),
            started: by_agents,
            completed,
            agent_ms: time_use(&agent_work, None, now).map_or(0, |u| u.agent_ms),
        },
    }
}
