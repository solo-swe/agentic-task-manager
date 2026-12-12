//! The real runtime, where atm's process starts (ATM-987): atm's configuration loaded in the process's environment, on
//! the machine's clock, processes and git. Only the process's own start names it (`test-runtime.test.ts`): unit tests
//! run on the test runtime. The adapter the CLI suite runs.

use std::path::Path;
use std::sync::Arc;

use crate::commands::WorkingFolder;

/// The folder at `path`, its runtime the real one, loaded when first asked for.
pub fn folder(path: &Path) -> WorkingFolder<'_> {
    WorkingFolder::loading(path, load)
}

/// atm's runtime as its configuration has it in the process's environment.
fn load() -> atm_common::Result<atm_lib::AtmRuntime> {
    let environment = Arc::new(atm_common::SystemEnvironment);
    atm_lib::AtmRuntime::load_in(environment, &atm_common::ConfigValues::default())
}
