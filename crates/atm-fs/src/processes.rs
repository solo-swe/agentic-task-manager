mod own;
mod start;
mod system;
mod table;
mod whoami;
#[cfg(windows)]
mod windows;

pub use system::SystemProcesses;

#[cfg(test)]
mod integration_tests;
