//! Who worked on the project (docs/project-stats-proposal.md §3, T-252): the people, with the tasks they created,
//! started and completed, most active first; and the agents in one summary. Tasks from before atm recorded who started
//! them count as agent work, as on the Agents tab.

use std::collections::{BTreeMap, HashSet};

use atm_common::{Actor, Kind};
use serde::Serialize;

use super::Item;
use super::time::time_use;

/// A person, with how many tasks they created, started and completed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct PersonCounts {
    /// Who, as the tasks record them.
    pub name: Actor,
    pub created: usize,
    pub started: usize,
    pub completed: usize,
}

impl PersonCounts {
    fn of(name: &Actor) -> Self {
        Self {
            name: name.clone(),
            created: 0,
            started: 0,
            completed: 0,
        }
    }
}

/// The agents, together.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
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
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct Actors {
    pub people: Vec<PersonCounts>,
    pub agents: AgentCounts,
}

pub(super) fn actors(items: &[&Item], now: i64) -> Actors {
    fn person<'p>(
        people: &'p mut BTreeMap<String, PersonCounts>,
        by: &Actor,
    ) -> &'p mut PersonCounts {
        people
            .entry(by.to_string())
            .or_insert_with(|| PersonCounts::of(by))
    }
    // By name, so they list in its order on a tie
    let mut people: BTreeMap<String, PersonCounts> = BTreeMap::new();
    let mut sessions: HashSet<&Actor> = HashSet::new();
    let (mut by_agents, mut completed) = (0usize, 0usize);
    let mut agent_work: Vec<&Item> = Vec::new();
    for item in items {
        let starter = item.started_by();
        let created_by = item.task.created_by();
        let completed_by = item.task.completed_by();
        if let Some(by) = created_by.filter(|b| !b.is_agent()) {
            person(&mut people, by).created += 1;
        }
        let agent_started = match starter {
            Some(by) if !by.is_agent() => {
                person(&mut people, by).started += 1;
                false
            }
            Some(by) => {
                sessions.insert(by);
                true
            }
            None => super::ms(item.task.started_at()).is_some(),
        };
        if agent_started {
            by_agents += 1;
            agent_work.push(item);
        }
        // Before v4 nobody recorded who completed a task: a finished task an agent started counts as the agent's
        match completed_by {
            Some(by) if !by.is_agent() => person(&mut people, by).completed += 1,
            Some(by) => {
                completed += 1;
                sessions.insert(by);
            }
            None if agent_started && item.kind == Some(Kind::Done) => completed += 1,
            None => {}
        }
        if let Some(by) = created_by.filter(|b| b.is_agent()) {
            sessions.insert(by);
        }
    }
    // In name order already: a stable sort keeps it on a tie
    let mut listed: Vec<PersonCounts> = people.into_values().collect();
    listed.sort_by(|a, b| {
        let total = |p: &PersonCounts| p.created + p.started + p.completed;
        total(b).cmp(&total(a))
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
