//! The inbox as its file keeps it (`{version, next, items}`, docs/inbox-design.md §2): the items in their order and
//! the next free number. An [`Inbox`] is one that passed the inbox's checks, so every item of it has an ID and a known
//! state; it owns what the file holds, and what this atm doesn't know is written back as it was. The archive of an
//! inbox is one too.

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

use super::{INBOX_VERSION, InboxItem, InboxState, item_number};
use crate::{Error, Result};

const ITEMS: &str = "items";

/// A project's inbox, or the archive of one.
#[derive(Debug, Clone, PartialEq)]
pub struct Inbox {
    /// The stored fields in their order; `items` keeps its place here and the items are held apart.
    fields: Map<String, Value>,
    items: Vec<InboxItem>,
}

impl Default for Inbox {
    fn default() -> Self {
        Self::empty()
    }
}

impl Inbox {
    /// An inbox with nothing in it, as a file that isn't there reads.
    #[must_use]
    pub fn empty() -> Self {
        let mut fields = Map::new();
        fields.insert("version".into(), json!(INBOX_VERSION));
        fields.insert("next".into(), json!(1));
        fields.insert(ITEMS.into(), Value::Null);
        Self {
            fields,
            items: Vec::new(),
        }
    }

    /// The inbox `value` is, or why not: an object with an `items` list, each item an object with an `IN-<n>` `id`
    /// and a known `state`, no ID twice, and a `version` atm knows (or none, the first).
    ///
    /// # Errors
    /// `Invalid`, naming what is wrong.
    pub fn from_value(value: Value) -> Result<Self> {
        let bad = |what: &str| Error::Invalid(format!("the inbox: {what}"));
        let Value::Object(mut fields) = value else {
            return Err(bad("not an object"));
        };
        if let Some(version) = fields.get("version")
            && version.as_u64() != Some(INBOX_VERSION)
        {
            return Err(bad(&format!(
                "version {version}, which this atm doesn't know"
            )));
        }
        let Some(Value::Array(entries)) = fields.get_mut(ITEMS).map(Value::take) else {
            return Err(bad("no list of items"));
        };
        let mut seen = std::collections::HashSet::new();
        let mut items = Vec::with_capacity(entries.len());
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
            if let Value::Object(item) = entry {
                items.push(InboxItem::checked(item));
            }
        }
        Ok(Self { fields, items })
    }

    /// The inbox as the value its file stores.
    ///
    /// # Panics
    /// Never: an inbox holds JSON values only, which always serialize.
    #[must_use]
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("an inbox of JSON values serializes")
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
        let stored = self.fields.get("next").and_then(Value::as_u64).unwrap_or(1);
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
        self.fields.insert("next".into(), json!(next));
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
        self.fields.insert("version".into(), json!(INBOX_VERSION));
    }
}

impl Serialize for Inbox {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.fields.len()))?;
        for (name, value) in &self.fields {
            if name == ITEMS {
                map.serialize_entry(name, &self.items)?;
            } else {
                map.serialize_entry(name, value)?;
            }
        }
        map.end()
    }
}

#[cfg(test)]
mod tests;
