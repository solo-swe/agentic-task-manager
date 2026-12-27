use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, Mutex, PoisonError};

use atm_common::Result;

type AnswerSlot<V> = Arc<Mutex<Option<Result<V>>>>;

/// The answers being worked out now, by what was asked: a request asking what another is working out waits for that
/// answer instead of working it out too. An answer is kept only while it is worked out: one asked after is worked out
/// again.
pub struct InFlight<K, V> {
    asked: Mutex<HashMap<K, AnswerSlot<V>>>,
}

impl<K, V> Default for InFlight<K, V> {
    fn default() -> Self {
        Self {
            asked: Mutex::new(HashMap::new()),
        }
    }
}

impl<K: Eq + Hash + Clone, V: Clone> InFlight<K, V> {
    /// The answer to `key`: the one being worked out for it now, or else `work`'s.
    ///
    /// # Errors
    /// What `work` refuses, for every request that waited for it.
    pub fn answer(&self, key: &K, work: impl FnOnce() -> Result<V>) -> Result<V> {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(slot) = asked.get(key).cloned() {
            drop(asked);
            let held = slot.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(answer) = held.as_ref() {
                return answer.clone();
            }
            drop(held);
            return work();
        }
        let slot = AnswerSlot::default();
        asked.insert(key.clone(), Arc::clone(&slot));
        let mut held = slot.lock().unwrap_or_else(PoisonError::into_inner);
        drop(asked);
        let answer = work();
        *held = Some(answer.clone());
        drop(held);
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
        answer
    }
}

#[cfg(test)]
mod tests;
