//! A vocabulary entry renamed (T-500): a status, type or priority gets a new ID or label, and every task using it
//! follows, in both files.

use atm_common::project_info::TermEntry;
use atm_common::{Error, Result, StatusId, Task};
use atm_db::working::ChangeData;

pub use atm_common::project_record::VocabList;

use crate::project::Project;

/// What renaming a vocabulary entry changed: its ID and label after, and how many tasks follow it.
#[derive(Debug, Clone, PartialEq)]
pub struct RenamedTerm {
    /// Its ID before.
    pub from: String,
    /// Its ID now (the same when only its label changed).
    pub to: String,
    /// Its label now.
    pub label: String,
    /// The tasks in tasks.json that use it.
    pub tasks: usize,
    /// The archived tasks that use it.
    pub archived: usize,
}

/// The tasks in `list` whose `field` is `from` get `to`; how many.
fn rename_field(list: &mut [Task], field: VocabList, from: &str, to: &str) -> usize {
    use atm_common::task::TextField;
    list.iter_mut()
        .filter_map(|task| {
            match field {
                // A new ID that is no status ID renames nothing: the vocabulary's check refuses the change after
                VocabList::Status => {
                    StatusId::parse(to).is_ok_and(|to| task.rename_status(from, &to))
                }
                VocabList::Type => task.rename(TextField::Type, from, to),
                VocabList::Priority => task.rename(TextField::Priority, from, to),
            }
            .then_some(())
        })
        .count()
}

/// The list `list` as it is in effect, each entry its `id`, `label` and a status's `kind`: `meta`'s, else the
/// defaults.
fn entries_in_effect(vocab: &atm_common::Vocabulary, list: VocabList) -> Vec<TermEntry> {
    match list {
        VocabList::Status => vocab
            .statuses
            .iter()
            .map(|s| TermEntry::new(s.id.as_str(), &s.label, Some(s.kind)))
            .collect(),
        VocabList::Type => vocab
            .types
            .iter()
            .map(|t| TermEntry::new(&t.id, &t.label, None))
            .collect(),
        VocabList::Priority => vocab
            .priorities
            .iter()
            .map(|t| TermEntry::new(&t.id, &t.label, None))
            .collect(),
    }
}

/// `atm project vocab rename` (T-500): an entry of the statuses, types or priorities gets the ID `new` (and, given, the
/// label `label`); every task using it follows, in tasks.json and the archive, and `meta.default_priority`. A project on
/// the defaults gets the list written into `meta`, the entry renamed in it. A task's `updated_at` stays.
///
/// # Errors
/// An unknown entry, an ID another entry has, nothing to change, a list the vocabulary check refuses.
pub fn rename_term(
    project: &mut Project,
    list: VocabList,
    from: &str,
    new: Option<&str>,
    label: Option<&str>,
) -> Result<RenamedTerm> {
    let to = new.map_or(from, atm_common::py::strip).to_string();
    if to.is_empty() {
        return Err(Error::Invalid("the new ID is empty".into()));
    }
    if to == from && label.is_none() {
        return Err(Error::Invalid(format!(
            "nothing to change: give a new ID or --label for {from}"
        )));
    }
    project.change(|work: &mut ChangeData| {
        let vocab = atm_common::Vocabulary::of_record(&work.record)?;
        let mut entries = entries_in_effect(&vocab, list);
        let ids: Vec<&str> = entries.iter().filter_map(TermEntry::id).collect();
        let Some(at) = ids.iter().position(|id| *id == from) else {
            return Err(Error::Invalid(format!(
                "no {} {from}; the {}: {}",
                list.task_field(),
                list.meta_key(),
                ids.join(", ")
            )));
        };
        if to != from && ids.contains(&to.as_str()) {
            return Err(Error::Invalid(format!(
                "there is already a {} {to}",
                list.task_field()
            )));
        }
        entries[at].set_id(&to);
        if let Some(label) = label {
            entries[at].set_label(label);
        }
        let renamed_label = entries[at].label().unwrap_or_default().to_string();
        // A project on the defaults gets the list as it is in effect, the entry renamed in it
        if !work.record.rename_term(list, from, &to, label) {
            work.record.set_terms(list, entries);
        }
        if list == VocabList::Priority && vocab.default_priority == from {
            work.record.set_default_priority(&to);
        }
        let (tasks, archived) =
            crate::lookup::in_both(work, |tasks| rename_field(tasks, list, from, &to))?;
        atm_common::Vocabulary::of_record(&work.record)?;
        Ok(RenamedTerm {
            from: from.to_string(),
            to: to.clone(),
            label: renamed_label,
            tasks,
            archived,
        })
    })
}

#[cfg(test)]
mod tests;
