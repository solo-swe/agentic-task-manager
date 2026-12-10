//! The inbox as its file keeps it (`{version, next, items}`, docs/inbox-design.md §2): the items in their order and
//! the next free number. An [`Inbox`] is one that passed the inbox's checks, so every item of it has an ID and a known
//! state; it owns what the file holds, and what this atm doesn't know is written back as it was. The archive of an
//! inbox is one too.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{INBOX_VERSION, InboxItem, InboxState, item_number};
use crate::stored::{StoredLayout, lenient, stored_record};
use crate::{Error, Result};

const ITEMS: &str = "items";

/// A project's inbox, or the archive of one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Inbox {
    /// The file format's version: none in a file from before versions.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    version: Option<u64>,
    /// The next free number, as stored; none when the file gives none that is one.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    next: Option<u64>,
    items: Vec<InboxItem>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(Inbox, Serialize);

impl Default for Inbox {
    fn default() -> Self {
        Self::empty()
    }
}

impl Inbox {
    /// An inbox with nothing in it, as a file that isn't there reads.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            version: Some(INBOX_VERSION),
            next: Some(1),
            items: Vec::new(),
            layout: StoredLayout::default(),
        }
    }

    /// The inbox `value` is, or why not: an object with an `items` list, each item an object with an `IN-<n>` `id`
    /// and a known `state`, no ID twice, and a `version` atm knows (or none, the first).
    ///
    /// # Errors
    /// `Invalid`, naming what is wrong.
    pub fn from_value(value: Value) -> Result<Self> {
        let bad = |what: &str| Error::Invalid(format!("the inbox: {what}"));
        let Value::Object(fields) = value else {
            return Err(bad("not an object"));
        };
        if let Some(version) = fields.get("version")
            && version.as_u64() != Some(INBOX_VERSION)
        {
            return Err(bad(&format!(
                "version {version}, which this atm doesn't know"
            )));
        }
        let Some(Value::Array(entries)) = fields.get(ITEMS) else {
            return Err(bad("no list of items"));
        };
        let mut seen = std::collections::HashSet::new();
        for entry in entries {
            let Some(id) = entry.get("id").and_then(Value::as_str) else {
                return Err(bad("an item without an ID"));
            };
            if item_number(id).is_none() {
                return Err(bad(&format!("{id:?} is no item ID (IN-<n>)")));
            }
            if !seen.insert(id.to_ascii_uppercase()) {
                return Err(bad(&format!("{id} twice")));
            }
            let known = entry
                .get("state")
                .and_then(Value::as_str)
                .and_then(InboxState::parse)
                .is_some();
            if !known {
                return Err(bad(&format!(
                    "{id}'s state isn't created, discarded or injected"
                )));
            }
        }
        Self::of_stored(fields).map_err(|e| bad(&e.to_string()))
    }

    /// The inbox as the value its file stores.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(self.to_stored())
    }

    /// Its items, in the file's order.
    #[must_use]
    pub fn items(&self) -> &[InboxItem] {
        &self.items
    }

    /// The item numbered `number`, to change in place.
    pub fn item_mut(&mut self, number: u64) -> Option<&mut InboxItem> {
        self.items.iter_mut().find(|i| i.number() == number)
    }

    /// The next free number: the file's `next`, or past every item's (an inbox merged or edited by hand).
    #[must_use]
    pub fn next_number(&self) -> u64 {
        let stored = self.next.unwrap_or(1);
        let past = self
            .items
            .iter()
            .map(InboxItem::number)
            .max()
            .map_or(1, |n| n + 1);
        stored.max(past).max(1)
    }

    /// The next new item gets the number `next`.
    pub fn set_next_number(&mut self, next: u64) {
        self.next = Some(next);
    }

    /// `item` is its newest: after the others, the next number one past its own, in a file of the version this atm
    /// writes.
    pub fn add(&mut self, item: InboxItem) {
        self.mark_version();
        self.set_next_number(item.number() + 1);
        self.items.push(item);
    }

    /// The items `leaving` picks leave it, in their order; the others stay in theirs.
    pub fn take(&mut self, leaving: impl Fn(&InboxItem) -> bool) -> Vec<InboxItem> {
        let (gone, kept) = std::mem::take(&mut self.items)
            .into_iter()
            .partition(|item| leaving(item));
        self.items = kept;
        gone
    }

    /// `items` join it after the ones it has, as they are (items moved in from the inbox or back from its archive).
    /// The next number is left as it is: [`Inbox::set_next_number`] moves it.
    pub fn take_in(&mut self, items: Vec<InboxItem>) {
        self.items.extend(items);
    }

    /// The file is of the version this atm writes.
    pub fn mark_version(&mut self) {
        self.version = Some(INBOX_VERSION);
    }
}

#[cfg(test)]
mod tests;
