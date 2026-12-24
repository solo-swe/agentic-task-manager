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

macro_rules! say {
    ($by:expr, $($arg:tt)*) => {
        crate::output::emit(&$by.labeled(&::std::format!($($arg)*)))
    };
}
macro_rules! esay {
    ($by:expr, $($arg:tt)*) => {
        crate::output::err(&(crate::output::clean(&$by.labeled(&::std::format!($($arg)*))) + "\n"))
    };
}
macro_rules! put {
    ($by:expr, $($arg:tt)*) => {
        crate::output::out(&crate::output::clean(&$by.labeled(&::std::format!($($arg)*))))
    };
}
