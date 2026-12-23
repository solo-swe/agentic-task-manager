//! A person as version control knows them (ATM-900): the user a working copy commits as, recorded on a task at its
//! start and its done beside the agent session ([`crate::Actor`]). The dashboard shows the name; the email is what
//! identities match on later (ADR-012 §4), and is personal data in the repository (docs/security-architecture.md).

use serde::{Deserialize, Serialize};

/// A person's name, never empty, and their email when version control has one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Person {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    email: Option<String>,
}

impl Person {
    /// The person named `name`, with `email` when it says one; none for an empty or blank name. Each is trimmed.
    #[must_use]
    pub fn of(name: &str, email: Option<&str>) -> Option<Self> {
        let name = name.trim();
        (!name.is_empty()).then(|| Self {
            name: name.to_owned(),
            email: email
                .map(str::trim)
                .filter(|email| !email.is_empty())
                .map(str::to_owned),
        })
    }

    /// The name, as the dashboard shows it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The email, when there is one.
    #[must_use]
    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }
}

impl std::fmt::Display for Person {
    /// `Name <email>`, as git writes an author; the name alone without one.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.email {
            Some(email) => write!(f, "{} <{email}>", self.name),
            None => f.write_str(&self.name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_needs_a_name_and_keeps_an_email_given() {
        let ana = Person::of(" Ana Lima ", Some(" ana@example.com ")).unwrap();
        assert_eq!(ana.name(), "Ana Lima");
        assert_eq!(ana.email(), Some("ana@example.com"));
        assert_eq!(ana.to_string(), "Ana Lima <ana@example.com>");
        let nameless_email = Person::of("Ana", Some("  ")).unwrap();
        assert_eq!(nameless_email.email(), None);
        assert_eq!(nameless_email.to_string(), "Ana");
        assert_eq!(Person::of("Ana", None).unwrap().email(), None);
        assert_eq!(Person::of("", Some("ana@example.com")), None);
        assert_eq!(Person::of("   ", None), None);
    }

    #[test]
    fn a_person_is_written_as_name_and_email() {
        let ana = Person::of("Ana", Some("ana@example.com")).unwrap();
        let json = serde_json::to_string(&ana).unwrap();
        assert_eq!(json, r#"{"name":"Ana","email":"ana@example.com"}"#);
        assert_eq!(serde_json::from_str::<Person>(&json).unwrap(), ana);
        let no_email = Person::of("Ana", None).unwrap();
        assert_eq!(
            serde_json::to_string(&no_email).unwrap(),
            r#"{"name":"Ana"}"#
        );
    }
}
