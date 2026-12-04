//! The icons a workspace can have (ATM-885): about a hundred of Lucide's line icons, by name, from
//! `crates/atm-common/schema/workspace-icons.json`, the one list atm checks against and the dashboard draws.

use std::sync::LazyLock;

/// The list's one source, shared with the dashboard.
const WORKSPACE_ICONS_JSON: &str = include_str!("../schema/workspace-icons.json");

static ICONS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let list: serde_json::Value =
        serde_json::from_str(WORKSPACE_ICONS_JSON).expect("workspace-icons.json is JSON");
    list["icons"]
        .as_array()
        .expect("workspace-icons.json has its icons")
        .iter()
        .map(|v| v.as_str().expect("an icon's name").to_string())
        .collect()
});

/// The icons' names, in the picker's order.
#[must_use]
pub fn workspace_icons() -> &'static [String] {
    &ICONS
}

/// Whether `name` is one of them.
#[must_use]
pub fn is_workspace_icon(name: &str) -> bool {
    ICONS.iter().any(|i| i == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_has_a_hundred_lucide_names_each_once() {
        let icons = workspace_icons();
        assert_eq!(icons.len(), 100);
        let mut sorted: Vec<&String> = icons.iter().collect();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), icons.len(), "a name twice");
        // Lucide's names: lowercase letters, digits and `-`
        for icon in icons {
            assert!(
                !icon.is_empty()
                    && icon
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{icon}"
            );
        }
    }

    #[test]
    fn a_name_on_the_list_is_one_anything_else_isnt() {
        assert!(is_workspace_icon("briefcase"));
        assert!(is_workspace_icon("building-2"));
        for not in [
            "",
            "Briefcase",
            "brief case",
            "💼",
            "alarm-clock-off",
            "briefcase ",
        ] {
            assert!(!is_workspace_icon(not), "{not:?}");
        }
    }
}
