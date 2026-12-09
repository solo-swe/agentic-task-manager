//! atm-docs' unit tests, by group: the paths it takes, how a file is rendered, and how one is read, on a fake
//! repository (`fake`). The same reads through git on throwaway repositories are `integration_tests`.

pub(crate) mod fake;
mod paths;
mod reading;
mod rendering;
