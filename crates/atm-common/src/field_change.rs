//! What an edit does to one field of a record (a sprint's goal, a release's target): keep it, set it, or remove it. A
//! command builds it from its option: none given keeps the field, an empty one removes it, any other is parsed into
//! the value set.

/// What an edit does to one field.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldChange<T> {
    /// The field stays as it is.
    #[default]
    Keep,
    /// The field becomes the value.
    Set(T),
    /// The field goes.
    Remove,
}

impl<T> FieldChange<T> {
    /// What an option `given` asks for: none keeps the field, an empty text removes it, any other is `parse`d.
    ///
    /// # Errors
    /// What `parse` refuses.
    pub fn of_option<E>(
        given: Option<&str>,
        parse: impl FnOnce(&str) -> Result<T, E>,
    ) -> Result<Self, E> {
        Ok(match given {
            None => Self::Keep,
            Some("") => Self::Remove,
            Some(text) => Self::Set(parse(text)?),
        })
    }

    /// The value it sets, when it sets one.
    #[must_use]
    pub fn set_value(&self) -> Option<&T> {
        match self {
            Self::Set(value) => Some(value),
            Self::Keep | Self::Remove => None,
        }
    }

    /// The change made through `setter` (which takes the field's new value, none to remove it, and says whether that
    /// changed it); a field kept isn't touched. Whether the field changed.
    pub fn apply(self, setter: impl FnOnce(Option<T>) -> bool) -> bool {
        match self {
            Self::Keep => false,
            Self::Set(value) => setter(Some(value)),
            Self::Remove => setter(None),
        }
    }
}

impl FieldChange<String> {
    /// What an option of plain text `given` asks for: none keeps the field, an empty text removes it, any other sets it.
    #[must_use]
    pub fn of_text(given: Option<String>) -> Self {
        match given {
            None => Self::Keep,
            Some(text) if text.is_empty() => Self::Remove,
            Some(text) => Self::Set(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FieldChange;

    fn parsed(given: Option<&str>) -> Result<FieldChange<u32>, String> {
        FieldChange::of_option(given, |text| text.parse::<u32>().map_err(|e| e.to_string()))
    }

    #[test]
    fn an_option_keeps_removes_or_sets_the_field() {
        assert_eq!(parsed(None), Ok(FieldChange::Keep));
        assert_eq!(parsed(Some("")), Ok(FieldChange::Remove));
        assert_eq!(parsed(Some("7")), Ok(FieldChange::Set(7)));
        assert!(parsed(Some("x")).is_err());
        assert_eq!(FieldChange::<u32>::default(), FieldChange::Keep);
    }

    #[test]
    fn a_text_option_keeps_removes_or_sets_the_field_as_it_is() {
        assert_eq!(FieldChange::of_text(None), FieldChange::Keep);
        assert_eq!(
            FieldChange::of_text(Some(String::new())),
            FieldChange::Remove
        );
        assert_eq!(
            FieldChange::of_text(Some(" Ship ".into())),
            FieldChange::Set(" Ship ".to_string()),
            "not trimmed"
        );
    }

    #[test]
    fn a_change_is_applied_through_the_fields_setter_and_a_kept_field_isnt_touched() {
        let mut field = Some(1);
        let mut set = |value: Option<u32>| {
            let changed = field != value;
            field = value;
            changed
        };
        assert!(!FieldChange::Keep.apply(&mut set));
        assert!(FieldChange::Set(2).apply(&mut set));
        assert!(!FieldChange::Set(2).apply(&mut set));
        assert!(FieldChange::Remove.apply(&mut set));
        assert_eq!(field, None);
        assert_eq!(FieldChange::Set(3).set_value(), Some(&3));
        assert_eq!(FieldChange::<u32>::Remove.set_value(), None);
    }
}
