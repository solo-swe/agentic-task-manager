/// What a store's own check of its data found, in `atm doctor`'s words: errors, which make the data wrong or unwritable,
/// and warnings, to know of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoreFindings {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}
