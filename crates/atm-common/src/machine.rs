//! The machines the app reaches remote projects on (docs/remote-projects-design.md §2.1; `machines.conf` in the state
//! folder, beside the workspaces): what the user typed to reach each one, never a credential or a host key (those stay
//! with `ssh` and corridor's known-hosts file).
//!
//! A machine's `host`, `user` and `port` reach `ssh` as separate arguments, so each is checked where it comes in (the
//! user's entry, the stored file) and held as its type after: none can be read as one of `ssh`'s options or hold a
//! space, a quote or a control character.

use std::fmt;
use std::num::NonZeroU16;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::json_record::{lenient, lenient_elements};
use crate::workspace_ids::text_id;
use crate::{ConfigEntry, ConfigValues, Error, Instant, Result};

/// A machine's ID in atm: letters, digits and `-`, 1 to 32 of them, not starting with `-`. It appears in addresses
/// (`/projects/<id>@<machine>/…`) and in the workspaces' entries, and is never reused while the machine is listed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, specta::Type)]
#[specta(transparent)]
pub struct MachineId(String);

impl MachineId {
    /// The longest an ID may be.
    pub const MAX: usize = 32;

    /// `id` as a machine's ID.
    ///
    /// # Errors
    /// `Invalid`: not 1 to 32 letters, digits and `-`, or starting with `-`.
    pub fn parse(id: &str) -> Result<Self> {
        let characters = id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if (1..=Self::MAX).contains(&id.len()) && characters && !id.starts_with('-') {
            Ok(Self(id.to_string()))
        } else {
            Err(Error::Invalid(format!(
                "{id:?} isn't a machine ID (1 to 32 letters, digits and '-', not starting with '-')"
            )))
        }
    }

    /// The ID made from `host` (its first label's letters and digits, lowercased, the rest `-`; an IP address whole,
    /// as its first label alone names nothing: `192-0-2-1`, ATM-1060), the first of it, `<it>-2`, `<it>-3`, … that
    /// `taken` doesn't refuse: what a machine added without one is known by.
    #[must_use]
    pub fn from_host(host: &MachineHost, taken: impl Fn(&Self) -> bool) -> Self {
        let text = host.as_str();
        let address = text
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<std::net::IpAddr>()
            .is_ok();
        let label = if address {
            text
        } else {
            text.split(['.', ':'])
                .find(|label| !label.is_empty())
                .unwrap_or("machine")
        };
        let mut base: String = label
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        // One `-` for each run (an IPv6 address's `::`)
        base = base
            .split('-')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        if base.is_empty() {
            base = "machine".to_string();
        }
        base.truncate(Self::MAX - 4);
        let base = base.trim_end_matches('-').to_string();
        let mut id = Self(base.clone());
        let mut n = 1;
        while taken(&id) {
            n += 1;
            id = Self(format!("{base}-{n}"));
        }
        id
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The host `ssh` reaches a machine at: a host name, an alias of `~/.ssh/config`, a tailnet's name or an address (IPv4,
/// or IPv6 without brackets). Letters, digits, `.`, `-`, `_` and `:`, 1 to 253 of them, not starting with `-`, so
/// `ssh` never reads it as an option.
#[derive(Debug, Clone, PartialEq, Eq, Hash, specta::Type)]
#[specta(transparent)]
pub struct MachineHost(String);

impl MachineHost {
    /// `host` as a machine's host.
    ///
    /// # Errors
    /// `Invalid`: not 1 to 253 letters, digits, `.`, `-`, `_` and `:`, or starting with `-`.
    pub fn parse(host: &str) -> Result<Self> {
        let characters = host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b':'));
        if (1..=253).contains(&host.len()) && characters && !host.starts_with('-') {
            Ok(Self(host.to_string()))
        } else {
            Err(Error::Invalid(format!(
                "{host:?} isn't a host: a host name, an ssh alias or an address (letters, digits, '.', '-', '_' \
                 and ':'), not starting with '-'"
            )))
        }
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The user `ssh` logs in to a machine as: letters, digits, `.`, `_` and `-`, 1 to 32 of them, not starting with `-`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, specta::Type)]
#[specta(transparent)]
pub struct MachineUser(String);

impl MachineUser {
    /// `user` as the user a machine is reached as.
    ///
    /// # Errors
    /// `Invalid`: not 1 to 32 letters, digits, `.`, `_` and `-`, or starting with `-`.
    pub fn parse(user: &str) -> Result<Self> {
        let characters = user
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        if (1..=32).contains(&user.len()) && characters && !user.starts_with('-') {
            Ok(Self(user.to_string()))
        } else {
            Err(Error::Invalid(format!(
                "{user:?} isn't a user name (1 to 32 letters, digits, '.', '_' and '-', not starting with '-')"
            )))
        }
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

text_id!(MachineId);
text_id!(MachineHost);
text_id!(MachineUser);

/// How a machine is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum MachineRoute {
    /// The system's `ssh`, corridor's only route today; a tailnet's machine is reached by its name like any host.
    Ssh,
}

/// The operating system a machine runs, as its connection last said (corridor's host information, ATM-1092): its
/// header's icon in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum MachineOs {
    Linux,
    Macos,
    Windows,
}

impl MachineOs {
    /// The system Rust names `os` (`linux`, `macos`, `windows`, as `std::env::consts::OS`); none for any other.
    #[must_use]
    pub fn of_rust(os: &str) -> Option<Self> {
        match os {
            "linux" => Some(Self::Linux),
            "macos" => Some(Self::Macos),
            "windows" => Some(Self::Windows),
            _ => None,
        }
    }
}

/// What a machine's name may be: 1 to 64 characters, not only spaces, no control characters.
///
/// # Errors
/// `Invalid`, saying what it may be.
pub fn check_machine_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(Error::Invalid(format!(
            "{name:?} isn't a machine name: 1 to 64 characters, no control characters"
        )));
    }
    Ok(())
}

/// One machine of `machines.conf`. Read only with an `id` and a `host` that are one; the rest read as missing when
/// they aren't what they should be, and are written back as the file had them. Served with what it reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct Machine {
    id: MachineId,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    name: Option<String>,
    host: MachineHost,
    /// None: `ssh`'s own default and `~/.ssh/config` apply.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = MachineUser)]
    user: Option<MachineUser>,
    /// None: `ssh`'s own default and `~/.ssh/config` apply.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = u16)]
    port: Option<NonZeroU16>,
    /// None when the file names no route this atm knows (a newer atm's): this atm can't reach it.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = MachineRoute)]
    route: Option<MachineRoute>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    added_at: Option<Instant>,
    /// None until its connection said, or when it runs a system this atm doesn't name.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = MachineOs)]
    os: Option<MachineOs>,
    /// The keys of its entry it doesn't read, as the file has them: a newer atm's, and values that aren't what they
    /// should be
    #[serde(skip)]
    #[specta(skip)]
    unread: ConfigValues,
}

/// A machine's keys, under its entry.
const NAME: &str = "name";
const HOST: &str = "host";
const USER: &str = "user";
const PORT: &str = "port";
const ROUTE: &str = "route";
const ADDED_AT: &str = "added_at";
const OS: &str = "os";
/// The machines' list in their file.
const MACHINES: &str = "machines";

impl MachineRoute {
    /// Its name in a file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Ssh => "ssh",
        }
    }

    /// The route `name` names: none for one this atm doesn't know.
    #[must_use]
    pub fn of_name(name: &str) -> Option<Self> {
        (name == "ssh").then_some(Self::Ssh)
    }
}

impl MachineOs {
    /// Its name in a file: as Rust names it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Macos => "macos",
            Self::Windows => "windows",
        }
    }
}

impl Machine {
    /// The machine the list entry `entry` is (its value the machine's ID): none without an ID and a host that are one.
    #[must_use]
    pub fn from_config(entry: &ConfigEntry) -> Option<Self> {
        let keys = &entry.keys;
        let id = MachineId::parse(entry.value.as_deref()?).ok()?;
        let host = MachineHost::parse(keys.get(HOST)?).ok()?;
        let user = keys.get(USER).and_then(|v| MachineUser::parse(v).ok());
        let port = keys.get(PORT).and_then(|v| v.parse::<NonZeroU16>().ok());
        let route = keys.get(ROUTE).and_then(MachineRoute::of_name);
        let added_at = keys.get(ADDED_AT).and_then(Instant::parse);
        let os = keys.get(OS).and_then(MachineOs::of_rust);
        let mut unread = ConfigValues::default();
        for key in keys.keys() {
            let read = match key {
                NAME | HOST => true,
                USER => user.is_some(),
                PORT => port.is_some(),
                ROUTE => route.is_some(),
                ADDED_AT => added_at.is_some(),
                OS => os.is_some(),
                _ => false,
            };
            if !read && let Some(value) = keys.get(key) {
                let _ = unread.set(key, value);
            }
        }
        Some(Self {
            id,
            name: keys.get(NAME).map(String::from),
            host,
            user,
            port,
            route,
            added_at,
            os,
            unread,
        })
    }

    /// Its entry in the machines' list.
    #[must_use]
    pub fn to_config(&self) -> ConfigEntry {
        let mut keys = self.unread.clone();
        let fields = [
            (NAME, self.name.clone()),
            (HOST, Some(self.host.to_string())),
            (USER, self.user.as_ref().map(ToString::to_string)),
            (PORT, self.port.map(|p| p.to_string())),
            (ROUTE, self.route.map(|r| r.name().to_string())),
            (ADDED_AT, self.added_at.map(|at| at.to_string())),
            (OS, self.os.map(|os| os.name().to_string())),
        ];
        for (key, value) in fields {
            if let Some(value) = value {
                let _ = keys.set(key, &value);
            }
        }
        ConfigEntry {
            value: Some(self.id.to_string()),
            keys,
        }
    }

    /// The machine `id`, called `name`, reached over `ssh` at `host` (as `user`, on `port`, when given), added `at`.
    #[must_use]
    pub fn new(
        id: MachineId,
        name: &str,
        host: MachineHost,
        user: Option<MachineUser>,
        port: Option<NonZeroU16>,
        at: Instant,
    ) -> Self {
        Self {
            id,
            name: Some(name.to_string()),
            host,
            user,
            port,
            route: Some(MachineRoute::Ssh),
            added_at: Some(at),
            os: None,
            unread: ConfigValues::default(),
        }
    }

    #[must_use]
    pub fn id(&self) -> &MachineId {
        &self.id
    }

    /// What people call it: its ID when the file gives no name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(self.id.as_str())
    }

    #[must_use]
    pub fn host(&self) -> &MachineHost {
        &self.host
    }

    #[must_use]
    pub fn user(&self) -> Option<&MachineUser> {
        self.user.as_ref()
    }

    #[must_use]
    pub fn port(&self) -> Option<NonZeroU16> {
        self.port
    }

    #[must_use]
    pub fn route(&self) -> Option<MachineRoute> {
        self.route
    }

    #[must_use]
    pub fn added_at(&self) -> Option<Instant> {
        self.added_at
    }

    /// It is called `name` now.
    pub fn rename(&mut self, name: &str) {
        self.name = Some(name.to_string());
    }

    #[must_use]
    pub fn os(&self) -> Option<MachineOs> {
        self.os
    }

    /// Its connection said it runs `os`: whether that is new.
    pub fn set_os(&mut self, os: MachineOs) -> bool {
        let new = self.os != Some(os);
        self.os = Some(os);
        new
    }
}

/// `machines.conf` (config): the machines, in the order they were added, `machines.N = <id>` with its keys under it.
/// A machine without an ID or a host that is one is left out, and goes when the list is written; the file's other
/// keys are kept.
///
/// ```text
/// machines.0 = build-box
/// machines.0.host = build-box.lan
/// machines.0.name = Build box
/// machines.0.route = ssh
/// ```
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct MachinesRecord {
    #[serde(default, deserialize_with = "lenient_elements")]
    machines: Vec<Machine>,
    /// The file's other keys, as it has them
    #[serde(skip)]
    unread: ConfigValues,
}

impl MachinesRecord {
    /// The record the config text `text` holds: none listed when there is no text, or it isn't config (read as
    /// missing, replaced by the next change).
    #[must_use]
    pub fn of_text(text: &str) -> Self {
        Self::from_config(&ConfigValues::parse(text).unwrap_or_default())
    }

    /// The record the config `values` hold.
    #[must_use]
    pub fn from_config(values: &ConfigValues) -> Self {
        let mut unread = values.clone();
        unread.clear(MACHINES);
        Self {
            machines: values
                .list(MACHINES)
                .iter()
                .filter_map(Machine::from_config)
                .collect(),
            unread,
        }
    }

    /// What `machines.json`'s text, an earlier atm's, holds as config, to move it: none when it isn't such an object.
    #[must_use]
    pub fn config_of_json(text: &str) -> Option<ConfigValues> {
        serde_json::from_str::<Self>(text)
            .ok()
            .map(|record| record.to_config())
    }

    /// Its config, as its file holds it.
    #[must_use]
    pub fn to_config(&self) -> ConfigValues {
        let mut values = self.unread.clone();
        let entries: Vec<ConfigEntry> = self.machines.iter().map(Machine::to_config).collect();
        let _ = values.set_list(MACHINES, &entries);
        values
    }

    /// Its text, as its file holds it.
    #[must_use]
    pub fn to_text(&self) -> String {
        self.to_config().to_text()
    }

    /// The machines, in the order they were added.
    #[must_use]
    pub fn machines(&self) -> &[Machine] {
        &self.machines
    }

    /// The machine `id`.
    #[must_use]
    pub fn machine(&self, id: &MachineId) -> Option<&Machine> {
        self.machines.iter().find(|m| m.id == *id)
    }

    /// `machine` is its newest.
    ///
    /// # Errors
    /// `Invalid` when its ID is taken.
    pub fn add(&mut self, machine: Machine) -> Result<()> {
        if self.machine(machine.id()).is_some() {
            return Err(Error::Invalid(format!(
                "there is a machine {} already",
                machine.id()
            )));
        }
        self.machines.push(machine);
        Ok(())
    }

    /// The machine `id`, to change in place.
    ///
    /// # Errors
    /// `NotFound` when none is listed by it.
    pub fn machine_mut(&mut self, id: &MachineId) -> Result<&mut Machine> {
        self.machines
            .iter_mut()
            .find(|m| m.id == *id)
            .ok_or_else(|| unknown_machine(id))
    }

    /// The machine `id` leaves it; the others keep their order.
    ///
    /// # Errors
    /// `NotFound` when none is listed by it.
    pub fn remove(&mut self, id: &MachineId) -> Result<Machine> {
        let at = self
            .machines
            .iter()
            .position(|m| m.id == *id)
            .ok_or_else(|| unknown_machine(id))?;
        Ok(self.machines.remove(at))
    }
}

/// The refusal of a machine that isn't listed.
#[must_use]
pub fn unknown_machine(id: &MachineId) -> Error {
    Error::NotFound(format!("no machine {id} (see `atm machine list`)"))
}

#[cfg(test)]
mod tests;
