//! How atm prints for people. Everything goes through `output::clean`: no control character of task text reaches the
//! terminal (I30). A line that can name a task is printed by the command's project or folder, which shows each task UUID
//! in it by its key (ATM-557, ATM-991): `say!(project, …)` or `say!(folder, …)` for a line, `esay!` on standard error,
//! `put!` without the line end. The std-named macros only clean: a command prints with them only what can't name a task
//! (`no-unlabeled-prints.test.ts` holds it). They shadow std's in the whole crate (this module comes first in `main.rs`,
//! as macros are scoped by their place); JSON is printed as it is, through `output::out` too, which a unit test reads.

macro_rules! println {
    () => { crate::output::out("\n") };
    ($($arg:tt)*) => { crate::output::out(&(crate::output::clean(&::std::format!($($arg)*)) + "\n")) };
}
macro_rules! print {
    ($($arg:tt)*) => { crate::output::out(&crate::output::clean(&::std::format!($($arg)*))) };
}
macro_rules! eprintln {
    () => { crate::output::err("\n") };
    ($($arg:tt)*) => { crate::output::err(&(crate::output::clean(&::std::format!($($arg)*)) + "\n")) };
}
macro_rules! eprint {
    ($($arg:tt)*) => { crate::output::err(&crate::output::clean(&::std::format!($($arg)*))) };
}

/// A line naming tasks, printed by `$by` (the command's project or folder), its tasks shown by their keys, its styles
/// kept (`output::emit`).
macro_rules! say {
    ($by:expr, $($arg:tt)*) => {
        crate::output::emit(&$by.labeled(&::std::format!($($arg)*)))
    };
}
/// [`say!`] on standard error.
macro_rules! esay {
    ($by:expr, $($arg:tt)*) => {
        crate::output::err(&(crate::output::clean(&$by.labeled(&::std::format!($($arg)*))) + "\n"))
    };
}
/// [`say!`] without the line end.
macro_rules! put {
    ($by:expr, $($arg:tt)*) => {
        crate::output::out(&crate::output::clean(&$by.labeled(&::std::format!($($arg)*))))
    };
}
