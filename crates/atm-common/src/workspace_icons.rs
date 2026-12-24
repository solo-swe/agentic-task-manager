use std::sync::LazyLock;

const WORKSPACE_ICONS_JSON: &str = include_str!("../schema/workspace-icons.json");

#[derive(serde::Deserialize)]
struct WorkspaceIconList {
    icons: Vec<String>,
}

static ICONS: LazyLock<Vec<String>> = LazyLock::new(|| {
    serde_json::from_str::<WorkspaceIconList>(WORKSPACE_ICONS_JSON)
        .expect("workspace-icons.json lists the icons' names")
        .icons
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
    fn the_list_has_about_a_hundred_lucide_names_each_once() {
        let icons = workspace_icons();
        assert_eq!(icons.len(), 106);
        let mut sorted: Vec<&String> = icons.iter().collect();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), icons.len(), "a name twice");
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
        for machine in [
            "apple",
            "grid-2x2",
            "square-terminal",
            "server",
            "laptop",
            "laptop-minimal",
            "monitor",
            "computer",
        ] {
            assert!(is_workspace_icon(machine), "{machine}");
        }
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
