//! The process's environment variables and the user's folders, as the code that reads them is given them (ATM-918):
//! the process's own in atm, a map in the unit tests, so a rule that turns on a variable or a folder (which harness atm
//! runs in, who acts, where atm keeps its state, `~` in a path) is tested with the values it is about rather than with
//! whatever the test runner has set, and never reads or writes the user's (ATM-987).

use std::collections::HashMap;
use std::path::PathBuf;

mod system;

pub use system::SystemEnvironment;

/// Where environment variables come from, and the user's folders the platform names from them.
pub trait Environment: Send + Sync {
    /// Variable `name`'s value; none when it isn't set, isn't Unicode or is empty (atm treats an empty variable as
    /// unset everywhere).
    fn var(&self, name: &str) -> Option<String>;

    /// The platform's folder for the user's configuration (`$XDG_CONFIG_HOME` or `~/.config` on Linux,
    /// `~/Library/Application Support` on macOS, `%APPDATA%` on Windows), if it has one.
    fn config_folder(&self) -> Option<PathBuf>;

    /// The platform's folder for the user's application data (`$XDG_DATA_HOME` or `~/.local/share` on Linux,
    /// `~/Library/Application Support` on macOS, `%APPDATA%` on Windows), if it has one.
    fn data_folder(&self) -> Option<PathBuf>;

    /// The home folder the platform names when `HOME` doesn't (Windows' `USERPROFILE`), if it names one.
    fn platform_home_folder(&self) -> Option<PathBuf>;

    /// The user's home folder: `HOME`, else the platform's own, or none. `HOME` comes first on Windows too, where
    /// Rust's own reads only `USERPROFILE` (Git for Windows sets `HOME` to the same folder).
    fn home_folder(&self) -> Option<PathBuf> {
        self.var("HOME")
            .map(PathBuf::from)
            .or_else(|| self.platform_home_folder())
    }
}

/// An environment holding only the variables it was given, and no folder of the user's but the home folder its `HOME`
/// names: the unit tests' environment, so a test never reads the user's configuration or state.
#[derive(Debug, Default, Clone)]
pub struct FakeEnvironment(HashMap<String, String>);

impl FakeEnvironment {
    /// An environment with these variables set.
    #[must_use]
    pub fn of(vars: &[(&str, &str)]) -> Self {
        Self(
            vars.iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        )
    }
}

impl Environment for FakeEnvironment {
    fn var(&self, name: &str) -> Option<String> {
        self.0.get(name).filter(|v| !v.is_empty()).cloned()
    }

    fn config_folder(&self) -> Option<PathBuf> {
        None
    }

    fn data_folder(&self) -> Option<PathBuf> {
        None
    }

    fn platform_home_folder(&self) -> Option<PathBuf> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A platform naming a home folder of its own, and nothing else
    struct Platform;

    impl Environment for Platform {
        fn var(&self, _: &str) -> Option<String> {
            None
        }
        fn config_folder(&self) -> Option<PathBuf> {
            None
        }
        fn data_folder(&self) -> Option<PathBuf> {
            None
        }
        fn platform_home_folder(&self) -> Option<PathBuf> {
            Some(PathBuf::from("C:/Users/ana"))
        }
    }

    #[test]
    fn a_fake_environment_has_only_its_variables_and_an_empty_one_is_unset() {
        let env = FakeEnvironment::of(&[("ATM_AGENT", "claude:x"), ("EMPTY", "")]);
        assert_eq!(env.var("ATM_AGENT").as_deref(), Some("claude:x"));
        assert_eq!(env.var("EMPTY"), None);
        assert_eq!(env.var("PATH"), None);
        assert_eq!(env.config_folder(), None, "never the user's");
        assert_eq!(env.data_folder(), None, "never the user's");
    }

    /// `HOME` first, else the platform's, else none
    #[test]
    fn the_home_folder_is_homes_else_the_platforms() {
        assert_eq!(
            FakeEnvironment::of(&[("HOME", "/home/ana")]).home_folder(),
            Some(PathBuf::from("/home/ana"))
        );
        assert_eq!(FakeEnvironment::of(&[("HOME", "")]).home_folder(), None);
        assert_eq!(FakeEnvironment::default().home_folder(), None);
        assert_eq!(Platform.home_folder(), Some(PathBuf::from("C:/Users/ana")));
        assert_eq!(Platform.var("HOME"), None);
        assert_eq!(Platform.config_folder(), None);
        assert_eq!(Platform.data_folder(), None);
    }
}
