//! Everything atm prints for people goes through `output::for_people`: no control character of task text reaches the
//! terminal (`clean`, I30), and a task named by its UUID shows by its key (ATM-557). These shadow std's macros in the
//! whole crate (this module comes first in `main.rs`, as macros are scoped by their place); JSON is printed as it is,
//! through `output::out` too, which a unit test reads.

macro_rules! println {
    () => { crate::output::out("\n") };
    ($($arg:tt)*) => { crate::output::out(&(crate::output::for_people(&::std::format!($($arg)*)) + "\n")) };
}
macro_rules! print {
    ($($arg:tt)*) => { crate::output::out(&crate::output::for_people(&::std::format!($($arg)*))) };
}
macro_rules! eprintln {
    () => { crate::output::err("\n") };
    ($($arg:tt)*) => { crate::output::err(&(crate::output::for_people(&::std::format!($($arg)*)) + "\n")) };
}
macro_rules! eprint {
    ($($arg:tt)*) => { crate::output::err(&crate::output::for_people(&::std::format!($($arg)*))) };
}
