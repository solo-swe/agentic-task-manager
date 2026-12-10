//! The inbox as its file keeps it (`{version, next, items}`, docs/inbox-design.md §2): the items in their order and
//! the next free number. An [`Inbox`] is one that passed the inbox's checks, so every item of it has an ID and a known
//! state; it owns what the file holds, and what this atm doesn't know is written back as it was. The archive of an
//! inbox is one too.

use serde::{Deserialize, Deserializer, Serialize};

use super::{INBOX_VERSION, InboxItem, item_number};
use crate::json_record::{Layout, json_record, lenient, lenient_list};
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
    /// Its items, those that are objects; one in a checked inbox.
    #[serde(default, deserialize_with = "lenient_list")]
    items: Option<Vec<InboxItem>>,
    #[serde(skip)]
    layout: Layout,
}

// Read from any object; `Inbox::read` checks it
json_record!(Inbox, Serialize);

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
            items: Some(Vec::new()),
            layout: Layout::default(),
        }
    }

    /// The inbox its file's JSON is, or why it is none: an object with an `items` list, each item an object with an
    /// `IN-<n>` `id` and a known `state`, no ID twice, and a `version` atm knows (or none, the first).
    ///
    /// # Errors
    /// `Invalid`, naming what is wrong.
    pub fn read<'de, D: Deserializer<'de>>(stored: D) -> Result<Self> {
        let inbox = <Self as Deserialize>::deserialize(stored)
            .map_err(|_| Self::refusal("not an object"))?;
        inbox.check()?;
        Ok(inbox)
    }

    fn refusal(what: &str) -> Error {
        Error::Invalid(format!("the inbox: {what}"))
    }

    /// What its reading refused, first found first.
    fn check(&self) -> Result<()> {
        let version = match (self.version, self.layout.refused("version")) {
            (Some(version), _) => Some(version.to_string()),
            (None, refused) => refused.map(ToString::to_string),
        };
        if let Some(version) = version.filter(|v| *v != INBOX_VERSION.to_string()) {
            return Err(Self::refusal(&format!(
                "version {version}, which this atm doesn't know"
            )));
        }
        let Some(items) = &self.items else {
            return Err(Self::refusal("no list of items"));
        };
        let mut seen = std::collections::HashSet::new();
        for item in items {
            let Some(id) = item.given_id() else {
                return Err(Self::refusal("an item without an ID"));
            };
            if item_number(id).is_none() {
                return Err(Self::refusal(&format!("{id:?} is no item ID (IN-<n>)")));
            }
            if !seen.insert(id.to_ascii_uppercase()) {
                return Err(Self::refusal(&format!("{id} twice")));
            }
            if item.given_state().is_none() {
                return Err(Self::refusal(&format!(
                    "{id}'s state isn't created, discarded or injected"
                )));
            }
        }
        // A list it read fewer items of than it holds: one of them isn't an object
        if self.layout.refused(ITEMS).is_some() {
            return Err(Self::refusal("an item without an ID"));
        }
        Ok(())
    }

    /// Its items, in the file's order.
    #[must_use]
    pub fn items(&self) -> &[InboxItem] {
        self.items.as_deref().unwrap_or_default()
    }

    fn items_mut(&mut self) -> &mut Vec<InboxItem> {
        self.items.get_or_insert_with(Vec::new)
    }

    /// The item numbered `number`, to change in place.
    pub fn item_mut(&mut self, number: u64) -> Option<&mut InboxItem> {
        self.items_mut().iter_mut().find(|i| i.number() == number)
    }

    /// The next free number: the file's `next`, or past every item's (an inbox merged or edited by hand).
    #[must_use]
    pub fn next_number(&self) -> u64 {
        let stored = self.next.unwrap_or(1);
        let past = self
            .items()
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
        self.items_mut().push(item);
    }

    /// The items `leaving` picks leave it, in their order; the others stay in theirs.
    pub fn take(&mut self, leaving: impl Fn(&InboxItem) -> bool) -> Vec<InboxItem> {
        let (gone, kept) = std::mem::take(self.items_mut())
            .into_iter()
            .partition(|item| leaving(item));
        *self.items_mut() = kept;
        gone
    }

    /// `items` join it after the ones it has, as they are (items moved in from the inbox or back from its archive).
    /// The next number is left as it is: [`Inbox::set_next_number`] moves it.
    pub fn take_in(&mut self, items: Vec<InboxItem>) {
        self.items_mut().extend(items);
    }

    /// The file is of the version this atm writes.
    pub fn mark_version(&mut self) {
        self.version = Some(INBOX_VERSION);
    }
}

#[cfg(test)]
mod tests;
