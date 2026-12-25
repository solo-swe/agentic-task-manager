use std::fmt;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

const SHORTCUTS_JSON: &str = include_str!("../schema/shortcuts.json");

const MODIFIERS: [&str; 5] = ["CmdOrCtrl", "Ctrl", "Alt", "Shift", "Super"];

const NAMED_KEYS: [&str; 25] = [
    "Comma",
    "Period",
    "Slash",
    "Backslash",
    "Semicolon",
    "Quote",
    "BracketLeft",
    "BracketRight",
    "Minus",
    "Equal",
    "Backquote",
    "ArrowLeft",
    "ArrowRight",
    "ArrowUp",
    "ArrowDown",
    "Tab",
    "Enter",
    "Escape",
    "Space",
    "Backspace",
    "Delete",
    "Home",
    "End",
    "PageUp",
    "PageDown",
];

/// An action a key runs (docs/keyboard-shortcuts-design.md §3.8): a menu item's (`close_tab`), the numbers'
/// (`sidebar_entries`), or a page's own (`review_next_change`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(try_from = "String", into = "String")]
#[specta(transparent)]
pub struct ShortcutAction(String);

impl ShortcutAction {
    /// `action` as an action's name.
    ///
    /// # Errors
    /// `Invalid`: not 1 to 40 lowercase letters, digits and `_`, starting with a letter.
    pub fn parse(action: &str) -> Result<Self> {
        let mut chars = action.chars();
        let named = chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            && action.len() <= 40;
        if named {
            Ok(Self(action.to_string()))
        } else {
            Err(Error::Invalid(format!(
                "{action:?} isn't an action's name (lowercase letters, digits and '_')"
            )))
        }
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ShortcutAction {
    type Error = Error;

    fn try_from(action: String) -> Result<Self> {
        Self::parse(&action)
    }
}

impl From<ShortcutAction> for String {
    fn from(action: ShortcutAction) -> Self {
        action.0
    }
}

impl fmt::Display for ShortcutAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

/// A key and its modifiers as an accelerator names them (`Shift+CmdOrCtrl+O`), each modifier once, the key last: a
/// letter, a digit (`Digit1`), `F1` to `F24` or a named key (`Comma`, `ArrowLeft`, …). The numbers' keys are their
/// modifiers alone (`Alt+CmdOrCtrl`), a digit added to each.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(try_from = "String", into = "String")]
#[specta(transparent)]
pub struct KeyCombo(String);

fn is_key(part: &str) -> bool {
    let letter = part.len() == 1 && part.chars().all(|c| c.is_ascii_uppercase());
    let digit = part
        .strip_prefix("Digit")
        .is_some_and(|d| d.len() == 1 && d.chars().all(|c| c.is_ascii_digit()));
    let function = part
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n) && !part.starts_with("F0"));
    letter || digit || function || NAMED_KEYS.contains(&part)
}

impl KeyCombo {
    /// `combo` as a key and its modifiers.
    ///
    /// # Errors
    /// `Invalid`: empty, a part neither a modifier nor a key, a modifier twice, or a key before the end.
    pub fn parse(combo: &str) -> Result<Self> {
        let parts: Vec<&str> = combo.split('+').collect();
        let (last, modifiers) = parts.split_last().unwrap_or((&"", &[]));
        let modifiers_once = modifiers
            .iter()
            .enumerate()
            .all(|(at, m)| MODIFIERS.contains(m) && !modifiers[..at].contains(m));
        let ends_well = is_key(last) || (MODIFIERS.contains(last) && !modifiers.contains(last));
        if modifiers_once && ends_well {
            Ok(Self(combo.to_string()))
        } else {
            Err(Error::Invalid(format!(
                "{combo:?} isn't a key: modifiers ({}) each once, then a key",
                MODIFIERS.join(", ")
            )))
        }
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether it is modifiers alone, as the numbers' are.
    #[must_use]
    pub fn is_modifiers(&self) -> bool {
        self.0.split('+').all(|part| MODIFIERS.contains(&part))
    }
}

impl TryFrom<String> for KeyCombo {
    type Error = Error;

    fn try_from(combo: String) -> Result<Self> {
        Self::parse(&combo)
    }
}

impl From<KeyCombo> for String {
    fn from(combo: KeyCombo) -> Self {
        combo.0
    }
}

impl fmt::Display for KeyCombo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

/// The platforms that share a key (§3.8): ⌘ and Ctrl aren't the same key, so a Mac's keys are kept apart from those
/// of Windows and Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum PlatformFamily {
    Mac,
    Others,
}

impl PlatformFamily {
    /// Its name, as kept.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Mac => "mac",
            Self::Others => "others",
        }
    }

    /// The family named `name`.
    #[must_use]
    pub fn of_name(name: &str) -> Option<Self> {
        [Self::Mac, Self::Others]
            .into_iter()
            .find(|family| family.name() == name)
    }
}

/// Where a key acts: a menu's item, the numbers (modifiers a digit is added to), or a page's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutScope {
    Menu,
    Numbers,
    Page,
}

/// An action that has a key, and its default on each platform family.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DefaultShortcut {
    pub action: ShortcutAction,
    pub scope: ShortcutScope,
    pub mac: Option<KeyCombo>,
    pub others: Option<KeyCombo>,
}

impl DefaultShortcut {
    /// Its default key on `family`.
    #[must_use]
    pub fn key(&self, family: PlatformFamily) -> Option<&KeyCombo> {
        match family {
            PlatformFamily::Mac => self.mac.as_ref(),
            PlatformFamily::Others => self.others.as_ref(),
        }
    }
}

#[derive(Deserialize)]
struct ShortcutList {
    shortcuts: Vec<DefaultShortcut>,
}

static DEFAULTS: LazyLock<Vec<DefaultShortcut>> = LazyLock::new(|| {
    serde_json::from_str::<ShortcutList>(SHORTCUTS_JSON)
        .expect("shortcuts.json lists the actions that have a key")
        .shortcuts
});

/// Every action that has a key, with its defaults, in the order Settings lists them.
#[must_use]
pub fn default_shortcuts() -> &'static [DefaultShortcut] {
    &DEFAULTS
}

/// `action`'s defaults; none for an action without a key.
#[must_use]
pub fn default_shortcut(action: &str) -> Option<&'static DefaultShortcut> {
    DEFAULTS.iter().find(|d| d.action.as_str() == action)
}

/// A key the user changed: on one platform family, `action` runs on `key`, or on none when they took its key away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ShortcutChoice {
    pub action: ShortcutAction,
    pub platform: PlatformFamily,
    pub key: Option<KeyCombo>,
}

/// Whether `choices` may be kept: each an action that has a key, once per platform family, the numbers' modifiers
/// alone and the others' ending with a key.
///
/// # Errors
/// `Invalid`, naming the action and what is wrong.
pub fn check_shortcuts(choices: &[ShortcutChoice]) -> Result<()> {
    for (at, choice) in choices.iter().enumerate() {
        let Some(default) = default_shortcut(choice.action.as_str()) else {
            return Err(Error::Invalid(format!(
                "{} isn't an action that has a key",
                choice.action
            )));
        };
        if choices[..at]
            .iter()
            .any(|c| c.action == choice.action && c.platform == choice.platform)
        {
            return Err(Error::Invalid(format!(
                "the keys have {} twice for {}",
                choice.action,
                choice.platform.name()
            )));
        }
        if let Some(key) = &choice.key {
            let numbers = default.scope == ShortcutScope::Numbers;
            if numbers != key.is_modifiers() {
                return Err(Error::Invalid(format!(
                    "{}'s key {key} is {}: {}",
                    choice.action,
                    if numbers {
                        "not modifiers alone"
                    } else {
                        "modifiers alone"
                    },
                    if numbers {
                        "the numbers' keys are modifiers, a digit added to each"
                    } else {
                        "a key ends with one that isn't a modifier"
                    }
                )));
            }
        }
    }
    Ok(())
}

/// `entries` read leniently: each kept that [`check_shortcuts`] keeps with those before it, the rest left out.
#[must_use]
pub fn kept_shortcuts(entries: &[ShortcutChoice]) -> Vec<ShortcutChoice> {
    let mut kept: Vec<ShortcutChoice> = Vec::new();
    for entry in entries {
        kept.push(entry.clone());
        if check_shortcuts(&kept).is_err() {
            kept.pop();
        }
    }
    kept
}

/// The key in force for `action` on `family`: the user's choice, else the default; none when taken away or it has no
/// key.
#[must_use]
pub fn shortcut_in_force<'a>(
    choices: &'a [ShortcutChoice],
    action: &str,
    family: PlatformFamily,
) -> Option<&'a KeyCombo> {
    choices
        .iter()
        .find(|c| c.action.as_str() == action && c.platform == family)
        .map_or_else(
            || default_shortcut(action).and_then(|d| d.key(family)),
            |c| c.key.as_ref(),
        )
}

#[cfg(test)]
mod tests;
