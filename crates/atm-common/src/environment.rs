//! The process's environment variables, as the code that reads them is given them (ATM-918): the process's own in
//! atm, a map in the unit tests, so a rule that turns on a variable (which harness atm runs in, who acts, a test seed)
//! is tested with the variables it is about rather than with whatever the test runner has set.

use std::collections::HashMap;

/// Where environment variables come from.
pub trait Environment: Send + Sync {
    /// Variable `name`'s value; none when it isn't set, isn't Unicode or is empty (atm treats an empty variable as
    /// unset everywhere).
    fn var(&self, name: &str) -> Option<String>;
}

/// The process's environment.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemEnvironment;

impl Environment for SystemEnvironment {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    }
}

/// An environment holding only the variables it was given: the unit tests' environment.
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fake_environment_has_only_its_variables_and_an_empty_one_is_unset() {
        let env = FakeEnvironment::of(&[("ATM_AGENT", "claude:x"), ("EMPTY", "")]);
        assert_eq!(env.var("ATM_AGENT").as_deref(), Some("claude:x"));
        assert_eq!(env.var("EMPTY"), None);
        assert_eq!(env.var("PATH"), None);
    }

    #[test]
    fn the_system_environment_is_the_processs() {
        assert_eq!(SystemEnvironment.var("ATM_NO_SUCH_VARIABLE_918"), None);
        assert_eq!(
            SystemEnvironment.var("PATH"),
            std::env::var("PATH").ok().filter(|v| !v.is_empty())
        );
    }
}
