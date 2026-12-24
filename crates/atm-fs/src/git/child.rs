//! A started git, fed and read at once and stopped when it doesn't end in time: the adapter's waiting on the process
//! (on the coverage allowlist, ATM-1259), run by the integration tests. The time limit and the answer of a git it
//! stopped are git.rs's, unit-tested.

use std::io::{Read, Write as _};
use std::process::Child;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::GitAnswer;

/// What `child`, running `args`, answered. `input` is written to its stdin from a thread of its own while its output
/// and its errors are read on two others: git writes as it reads (`patch-id`), so writing all of it first would fill
/// git's output pipe and leave both waiting for good. Still running after `limit`, it is killed and answers as
/// stopped. None when it can't be waited on.
pub(super) fn answer(
    mut child: Child,
    args: &[&str],
    input: Option<&[u8]>,
    limit: Duration,
) -> Option<GitAnswer> {
    if let Some(input) = input
        && let Some(mut pipe) = child.stdin.take()
    {
        let input = input.to_vec();
        // A write that fails is git's to tell: one that stops reading early says why in its answer
        thread::spawn(move || pipe.write_all(&input));
    }
    let stdout = child.stdout.take().map(read_all);
    let stderr = child.stderr.take().map(read_all);
    let started = Instant::now();
    let mut pause = Duration::from_micros(250);
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if started.elapsed() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            return Some(GitAnswer::stopped(args, limit));
        }
        thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(50));
    };
    Some(GitAnswer {
        code: status.code(),
        stdout: joined(stdout),
        stderr: joined(stderr),
    })
}

/// Everything `from` gives until it ends, read on a thread of its own.
fn read_all(mut from: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = from.read_to_end(&mut bytes);
        bytes
    })
}

fn joined(reader: Option<JoinHandle<Vec<u8>>>) -> Vec<u8> {
    reader.and_then(|r| r.join().ok()).unwrap_or_default()
}
