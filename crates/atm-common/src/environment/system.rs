use std::path::PathBuf;

use super::Environment;

/// The process's environment.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemEnvironment;

impl Environment for SystemEnvironment {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    }

    fn config_folder(&self) -> Option<PathBuf> {
        dirs::config_dir()
    }

    fn data_folder(&self) -> Option<PathBuf> {
        dirs::data_dir()
    }

    fn platform_home_folder(&self) -> Option<PathBuf> {
        std::env::home_dir()
    }
}
