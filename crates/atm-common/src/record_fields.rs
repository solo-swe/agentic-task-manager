use crate::RecordVersion;

/// A record whose fields are compared and set one by one: what a write of some of its fields sets
/// (docs/store-writes-design.md §4).
pub trait RecordFields: Clone {
    /// What names one of its fields.
    type Field: Copy + Eq + std::fmt::Debug + 'static;

    /// Its fields, in the order the record declares them.
    const FIELDS: &'static [Self::Field];

    /// The fields every write sets afresh (when, and by whom), which two writes never clash on.
    const STAMPS: &'static [Self::Field];

    /// The state of the record its store gave when it was read.
    fn version(&self) -> Option<&RecordVersion>;

    /// Whether `field` holds the same in `other`.
    fn same_field(&self, other: &Self, field: Self::Field) -> bool;

    /// `field` set to what `from` holds.
    fn take_field(&mut self, from: &Self, field: Self::Field);

    /// `field`'s name, as its clock names it.
    fn field_name(field: Self::Field) -> &'static str;

    /// `field`'s key in the record's JSON.
    fn written_name(field: Self::Field) -> &'static str;

    /// What `field` holds, as canonical JSON: `null` when it holds nothing.
    fn field_text(&self, field: Self::Field) -> String;
}

macro_rules! written_name {
    ($name:ident) => {
        stringify!($name)
    };
    ($name:ident, $written:literal) => {
        $written
    };
}

pub(crate) use written_name;

macro_rules! record_fields {
    (
        $record:ident, $field:ident {
            $($variant:ident => $name:ident $(as $written:literal)?),* $(,)?
        }
        stamps [$($stamp:ident),* $(,)?]
    ) => {
        #[doc = concat!("A field of a [`", stringify!($record), "`], as a write of some of its fields names it.")]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $field {
            $($variant),*
        }

        impl $crate::record_fields::RecordFields for $record {
            type Field = $field;
            const FIELDS: &'static [$field] = &[$($field::$variant),*];
            const STAMPS: &'static [$field] = &[$($field::$stamp),*];

            fn version(&self) -> Option<&$crate::RecordVersion> {
                $record::version(self)
            }

            fn same_field(&self, other: &Self, field: $field) -> bool {
                match field {
                    $($field::$variant => self.$name == other.$name),*
                }
            }

            fn take_field(&mut self, from: &Self, field: $field) {
                match field {
                    $($field::$variant => self.$name.clone_from(&from.$name)),*
                }
            }

            fn field_name(field: $field) -> &'static str {
                match field {
                    $($field::$variant => stringify!($name)),*
                }
            }

            fn written_name(field: $field) -> &'static str {
                match field {
                    $($field::$variant => $crate::record_fields::written_name!($name $(, $written)?)),*
                }
            }

            fn field_text(&self, field: $field) -> String {
                match field {
                    $($field::$variant => serde_json::to_string(&self.$name)),*
                }
                .unwrap_or_default()
            }
        }

        const _: fn(&$record) = |record| {
            let $record { $($name: _,)* version: _ } = record;
        };
    };
}

pub(crate) use record_fields;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::RecordFields;
    use crate::{Project, Release, Sprint, Task};

    fn names<T: RecordFields>() -> Vec<&'static str> {
        T::FIELDS.iter().map(|f| T::field_name(*f)).collect()
    }

    #[test]
    fn a_field_is_compared_and_taken_on_its_own() {
        let one: Sprint = serde_json::from_value(json!({"id": "A", "goal": "One"})).unwrap();
        let two: Sprint =
            serde_json::from_value(json!({"id": "A", "goal": "Two", "due": "2026-12-31"})).unwrap();
        let differing: Vec<&str> = Sprint::FIELDS
            .iter()
            .filter(|f| !one.same_field(&two, **f))
            .map(|f| Sprint::field_name(*f))
            .collect();
        assert_eq!(differing, ["goal", "due"]);
        let mut taken = one.clone();
        taken.take_field(&two, Sprint::FIELDS[2]);
        assert_eq!(
            serde_json::to_value(&taken).unwrap(),
            json!({"id": "A", "goal": "Two"})
        );
    }

    #[test]
    fn a_fields_written_name_should_be_its_key_in_the_records_json() {
        let renamed: Vec<&str> = Task::FIELDS
            .iter()
            .map(|f| Task::written_name(*f))
            .filter(|name| !Task::FIELDS.iter().any(|f| Task::field_name(*f) == *name))
            .collect();
        assert_eq!(renamed, ["type", "reviews", "review", "from"]);
        let sprint: Sprint = serde_json::from_value(
            json!({"id": "A", "start": "2026-12-30T10:00:00Z", "end": "2026-12-31T10:00:00Z"}),
        )
        .unwrap();
        let keys: Vec<&str> = Sprint::FIELDS
            .iter()
            .filter(|f| sprint.field_text(**f) != "null")
            .map(|f| Sprint::written_name(*f))
            .collect();
        assert_eq!(keys, ["id", "start", "end"]);
    }

    #[test]
    fn each_record_lists_its_fields_once_with_when_by_whom_and_its_clocks_as_a_tasks_stamps() {
        for listed in [
            names::<Task>(),
            names::<Project>(),
            names::<Sprint>(),
            names::<Release>(),
        ] {
            let mut once = listed.clone();
            once.sort_unstable();
            once.dedup();
            assert_eq!(once.len(), listed.len(), "{listed:?}");
        }
        let stamps: Vec<&str> = Task::STAMPS.iter().map(|f| Task::field_name(*f)).collect();
        assert_eq!(stamps, ["updated_at", "updated_by", "clocks"]);
        assert_eq!(Sprint::STAMPS, []);
        assert_eq!(
            (
                names::<Sprint>().len(),
                names::<Release>().len(),
                names::<Project>().len()
            ),
            (9, 7, 28)
        );
    }
}
