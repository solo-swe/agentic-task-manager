use std::time::{Duration, Instant};

use atm_lib::sync::SyncStep;

use super::{STILL_GOING_EVERY, StepTimes};

fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

mod a_sync_running_its_steps {
    use super::*;

    #[test]
    fn each_step_should_be_told_as_it_starts() {
        let start = Instant::now();
        let mut times = StepTimes::default();
        assert_eq!(
            [
                times.start(SyncStep::Upstream, start),
                times.start(SyncStep::Tasks, after(start, 10)),
                times.start(SyncStep::Reviews, after(start, 20)),
            ],
            [
                "Checking whether the project moved upstream...",
                "Syncing the tasks with the remote...",
                "Syncing the reviews with the remote...",
            ]
        );
    }

    #[test]
    fn the_summary_should_say_how_long_each_step_took_in_order() {
        let start = Instant::now();
        let mut times = StepTimes::default();
        times.start(SyncStep::Upstream, start);
        times.finish(SyncStep::Upstream, after(start, 60));
        times.start(SyncStep::Tasks, after(start, 60));
        times.finish(SyncStep::Tasks, after(start, 2_360));
        times.start(SyncStep::Reviews, after(start, 2_360));
        times.finish(SyncStep::Reviews, after(start, 2_760));
        assert_eq!(
            times.summary().as_deref(),
            Some("Took: the upstream 0.1 s, the tasks 2.3 s, the reviews 0.4 s.")
        );
    }

    #[test]
    fn a_step_never_started_should_leave_nothing_to_say() {
        let mut times = StepTimes::default();
        times.finish(SyncStep::Tasks, Instant::now());
        assert_eq!(times.summary(), None);
        assert_eq!(times.still_going(Instant::now()), None);
    }

    #[test]
    fn the_end_of_a_step_not_running_should_record_nothing() {
        let start = Instant::now();
        let mut times = StepTimes::default();
        times.start(SyncStep::Tasks, start);
        times.finish(SyncStep::Reviews, after(start, 100));
        assert_eq!(times.summary(), None);
        times.finish(SyncStep::Tasks, after(start, 200));
        assert_eq!(times.summary().as_deref(), Some("Took: the tasks 0.2 s."));
    }
}

mod a_step_that_takes_long {
    use super::*;

    #[test]
    fn nothing_should_be_told_before_the_interval() {
        let start = Instant::now();
        let mut times = StepTimes::default();
        times.start(SyncStep::Tasks, start);
        assert_eq!(times.still_going(after(start, 4_999)), None);
    }

    #[test]
    fn it_should_be_told_still_going_once_each_interval_with_how_long_so_far() {
        let start = Instant::now();
        let mut times = StepTimes::default();
        times.start(SyncStep::Tasks, start);
        assert_eq!(
            times.still_going(start + STILL_GOING_EVERY).as_deref(),
            Some("Syncing the tasks with the remote, still going: 5.0 s so far...")
        );
        assert_eq!(times.still_going(after(start, 6_000)), None);
        assert_eq!(
            times.still_going(after(start, 10_400)).as_deref(),
            Some("Syncing the tasks with the remote, still going: 10.4 s so far...")
        );
    }

    #[test]
    fn once_it_ends_nothing_more_should_be_told() {
        let start = Instant::now();
        let mut times = StepTimes::default();
        times.start(SyncStep::Reviews, start);
        times.finish(SyncStep::Reviews, after(start, 1_000));
        assert_eq!(times.still_going(after(start, 20_000)), None);
    }

    #[test]
    fn the_next_step_should_count_its_own_time() {
        let start = Instant::now();
        let mut times = StepTimes::default();
        times.start(SyncStep::Tasks, start);
        times.finish(SyncStep::Tasks, after(start, 8_000));
        times.start(SyncStep::Reviews, after(start, 8_000));
        assert_eq!(times.still_going(after(start, 12_000)), None);
        assert_eq!(
            times.still_going(after(start, 13_000)).as_deref(),
            Some("Syncing the reviews with the remote, still going: 5.0 s so far...")
        );
    }
}
