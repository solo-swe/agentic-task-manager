use std::io::{Read, Write as _};
use std::process::Child;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::GitAnswer;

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
