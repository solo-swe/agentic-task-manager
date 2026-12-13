//! The machine's own clock and environment, for real (ATM-987): the adapters a real runtime is built on, which no unit
//! test touches.

use std::path::PathBuf;
use std::time::Duration;

use atm_common::{Clock, Environment, Instant, SystemClock, SystemEnvironment, WakeUp};

#[test]
fn the_system_clock_is_atms_now() {
    let before = Instant::now();
    let read = SystemClock.now();
    assert!(read >= before && read <= Instant::now());
}

/// Without waiting: a change told before the wait, and no time to wait
#[test]
fn the_system_clocks_wait_ends_on_a_change_told_or_its_time() {
    let (sent, told) = std::sync::mpsc::channel();
    sent.send(()).unwrap();
    assert!(matches!(
        SystemClock.wait(&told, Duration::from_secs(60)),
        WakeUp::Told { .. }
    ));
    assert_eq!(SystemClock.wait(&told, Duration::ZERO), WakeUp::TimeUp);
    SystemClock.pause(Duration::ZERO);
}

#[test]
fn the_system_environment_is_the_processs() {
    assert_eq!(SystemEnvironment.config_folder(), dirs::config_dir());
    assert_eq!(SystemEnvironment.data_folder(), dirs::data_dir());
    assert_eq!(
        SystemEnvironment.platform_home_folder(),
        std::env::home_dir()
    );
    assert_eq!(SystemEnvironment.var("ATM_NO_SUCH_VARIABLE_918"), None);
    assert_eq!(
        SystemEnvironment.var("PATH"),
        std::env::var("PATH").ok().filter(|v| !v.is_empty())
    );
    let home = std::env::var("HOME")
        .ok()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(std::env::home_dir);
    assert_eq!(SystemEnvironment.home_folder(), home);
}
