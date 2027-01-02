use std::sync::Mutex;
use std::time::{Duration, Instant};

use atm_lib::sync::{SyncProgress, SyncStep};

pub(super) const STILL_GOING_EVERY: Duration = Duration::from_secs(5);

/// When each step of a sync started and how long those done took, and when the one running was last told.
#[derive(Debug, Default)]
pub(super) struct StepTimes {
    running: Option<RunningStep>,
    took: Vec<(SyncStep, Duration)>,
}

#[derive(Debug, Clone, Copy)]
struct RunningStep {
    step: SyncStep,
    since: Instant,
    told: Instant,
}

impl StepTimes {
    pub(super) fn start(&mut self, step: SyncStep, at: Instant) -> String {
        self.running = Some(RunningStep {
            step,
            since: at,
            told: at,
        });
        format!("{}...", doing(step))
    }

    pub(super) fn finish(&mut self, step: SyncStep, at: Instant) {
        if let Some(running) = self.running.take_if(|running| running.step == step) {
            self.took
                .push((step, at.saturating_duration_since(running.since)));
        }
    }

    pub(super) fn still_going(&mut self, at: Instant) -> Option<String> {
        let running = self.running.as_mut()?;
        if at.saturating_duration_since(running.told) < STILL_GOING_EVERY {
            return None;
        }
        running.told = at;
        Some(format!(
            "{}, still going: {} so far...",
            doing(running.step),
            seconds(at.saturating_duration_since(running.since))
        ))
    }

    pub(super) fn summary(&self) -> Option<String> {
        if self.took.is_empty() {
            return None;
        }
        let steps: Vec<String> = self
            .took
            .iter()
            .map(|(step, took)| format!("{} {}", named(*step), seconds(*took)))
            .collect();
        Some(format!("Took: {}.", steps.join(", ")))
    }
}

fn doing(step: SyncStep) -> &'static str {
    match step {
        SyncStep::Upstream => "Checking whether the project moved upstream",
        SyncStep::Tasks => "Syncing the tasks with the remote",
        SyncStep::Reviews => "Syncing the reviews with the remote",
    }
}

fn named(step: SyncStep) -> &'static str {
    match step {
        SyncStep::Upstream => "the upstream",
        SyncStep::Tasks => "the tasks",
        SyncStep::Reviews => "the reviews",
    }
}

fn seconds(took: Duration) -> String {
    format!("{:.1} s", took.as_secs_f64())
}

/// A sync's progress on standard error ([`crate::output::progress`]): each step as it starts, a step still going
/// every [`STILL_GOING_EVERY`] ([`Self::tick`]), and at the end how long each took ([`Self::end`]).
#[derive(Debug, Default)]
pub(super) struct SyncProgressLine {
    times: Mutex<StepTimes>,
}

impl SyncProgressLine {
    fn times(&self) -> std::sync::MutexGuard<'_, StepTimes> {
        self.times
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn tick(&self) {
        if let Some(line) = self.times().still_going(Instant::now()) {
            crate::output::progress(&line, false);
        }
    }

    pub(super) fn end(&self) {
        if let Some(line) = self.times().summary() {
            crate::output::progress(&line, true);
        }
    }
}

impl SyncProgress for SyncProgressLine {
    fn started(&self, step: SyncStep) {
        let line = self.times().start(step, Instant::now());
        crate::output::progress(&line, false);
    }

    fn finished(&self, step: SyncStep) {
        self.times().finish(step, Instant::now());
    }
}

#[cfg(test)]
mod tests;
