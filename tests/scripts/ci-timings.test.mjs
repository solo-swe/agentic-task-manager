// The CI timings script (tests/ci/timings.mjs, ATM-999): reading a run needs `gh` and the network, so it isn't part of
// the suite; what it makes of a run is. The sample is a real green CI run on remote-projects (run 49177208913),
// downloaded from GitHub's REST API (`actions/runs/<id>` without its commit and accounts, and `…/jobs`).
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { describe, test } from 'node:test';
import {
  TARGET_SECONDS,
  againstTarget,
  duration,
  jobTimings,
  options,
  runReport,
  wallSeconds,
} from '../ci/timings.mjs';
import { REPO } from './helpers.mjs';

const SAMPLES = path.join(REPO, 'tests/ci/samples');
const RUN = JSON.parse(fs.readFileSync(path.join(SAMPLES, 'ci-run.json'), 'utf8'));
const { jobs: JOBS } = JSON.parse(fs.readFileSync(path.join(SAMPLES, 'ci-run-jobs.json'), 'utf8'));

const at = (minute, second = 0) =>
  `2026-12-13T10:${String(minute).padStart(2, '0')}:${String(second).padStart(2, '0')}Z`;

describe('duration', () => {
  for (const [seconds, words] of [
    [0, '0s'],
    [45, '45s'],
    [59.6, '1m 00s'],
    [60, '1m 00s'],
    [725, '12m 05s'],
    [3599, '59m 59s'],
    [3600, '1h 00m'],
    [3720, '1h 02m'],
  ]) {
    test(`${seconds} s is ${words}`, () => assert.equal(duration(seconds), words));
  }
});

describe('againstTarget', () => {
  test('the target is 10 minutes', () => assert.equal(TARGET_SECONDS, 600));
  test('under it, and at it, is under', () => {
    assert.equal(againstTarget(599), 'under');
    assert.equal(againstTarget(600), 'under');
  });
  test('past it says by how much', () => {
    assert.equal(againstTarget(604), 'over by 4s');
    assert.equal(againstTarget(852), 'over by 4m 12s');
  });
  test('another target can be given', () => assert.equal(againstTarget(90, 60), 'over by 30s'));
});

describe('jobTimings', () => {
  test('jobs come in the order they started, each step longest first', () => {
    const timings = jobTimings([
      { name: 'late', conclusion: 'success', started_at: at(5), completed_at: at(6), steps: [] },
      {
        name: 'early',
        conclusion: 'success',
        started_at: at(0),
        completed_at: at(3),
        steps: [
          { name: 'short', conclusion: 'success', started_at: at(0), completed_at: at(0, 10) },
          { name: 'long', conclusion: 'success', started_at: at(0, 10), completed_at: at(2) },
        ],
      },
    ]);
    assert.deepEqual(
      timings.map((j) => [j.name, j.seconds, j.steps.map((s) => s.name)]),
      [
        ['early', 180, ['long', 'short']],
        ['late', 60, []],
      ],
    );
  });

  test('a step or job not run, without times, counts as 0 s', () => {
    const [job] = jobTimings([
      {
        name: 'skipped',
        conclusion: 'skipped',
        started_at: at(0),
        completed_at: null,
        steps: [{ name: 'never', conclusion: 'skipped', started_at: null, completed_at: null }],
      },
    ]);
    assert.equal(job.seconds, 0);
    assert.equal(job.steps[0].seconds, 0);
  });

  test('a job without a steps list has no steps', () => {
    const [job] = jobTimings([{ name: 'queued', started_at: at(0), completed_at: at(1) }]);
    assert.deepEqual(job.steps, []);
  });

  test('the sample run: seven jobs, Windows the longest', () => {
    const timings = jobTimings(JOBS);
    assert.equal(timings.length, 7);
    const longest = timings.reduce((a, b) => (b.seconds > a.seconds ? b : a));
    assert.equal(longest.name, 'Rust (Windows)');
    assert.equal(duration(longest.seconds), '14m 12s');
    assert.equal(longest.steps[0].name, 'The suite');
  });
});

describe('wallSeconds', () => {
  test('from the first start to the last end', () => {
    const jobs = [
      { started_at: at(1), completed_at: at(4) },
      { started_at: at(0), completed_at: at(2) },
    ];
    assert.equal(wallSeconds(jobs), 240);
  });
  test('no jobs, or none with times, is 0 s', () => {
    assert.equal(wallSeconds([]), 0);
    assert.equal(wallSeconds([{ started_at: null, completed_at: null }]), 0);
  });
  test('the sample run took 14m 12s', () => assert.equal(duration(wallSeconds(JOBS)), '14m 12s'));
});

describe('runReport', () => {
  const report = runReport(RUN, JOBS);
  const rows = report.split('\n').filter((line) => line.startsWith('| ') && !line.startsWith('| Job'));

  test('it names the run, its branch and its title, and its wall time against the target', () => {
    const lines = report.split('\n');
    assert.equal(lines[0], '### CI remote-projects (run 49177208913)');
    assert.ok(lines.includes('chore: CR-376 opened'));
    assert.ok(lines.includes('Wall time 14m 12s (over by 4m 12s the target)'));
    assert.ok(lines.includes('| Job | Total | Target | Longest steps |'));
  });

  test('a row per job, with its total against the target', () => {
    assert.equal(rows.length, 7);
    const cells = Object.fromEntries(
      rows.map((row) => row.split(' | ')).map(([name, total, target]) => [name.slice(2), [total, target]]),
    );
    assert.deepEqual(cells['Rust (Windows)'], ['14m 12s', 'over by 4m 12s']);
    assert.deepEqual(cells['Rust (macOS)'], ['10m 04s', 'over by 4s']);
    assert.deepEqual(cells['Rust (Linux)'], ['4m 54s', 'under']);
    assert.deepEqual(cells['cargo-deny'], ['23s', 'under']);
  });

  test('each row lists its five longest steps, longest first', () => {
    const windows = rows.find((row) => row.startsWith('| Rust (Windows) |'));
    const steps = windows.split(' | ')[3].replace(/ \|$/, '').split('; ');
    assert.equal(steps.length, 5);
    assert.equal(steps[0], 'The suite 6m 08s');
    assert.equal(steps[1], 'Run cargo nextest run --workspace --locked --no-fail-fast 4m 28s');
  });

  test('top sets how many steps a row lists', () => {
    const windows = runReport(RUN, JOBS, { top: 1 })
      .split('\n')
      .find((row) => row.startsWith('| Rust (Windows) |'));
    assert.equal(windows, '| Rust (Windows) | 14m 12s | over by 4m 12s | The suite 6m 08s |');
  });

  test('a job whose steps took no time shows a dash', () => {
    const lines = runReport({ id: 1, name: 'CI', head_branch: 'b' }, [
      { name: 'empty', started_at: at(0), completed_at: at(0, 5), steps: [] },
    ]).split('\n');
    assert.ok(lines.includes('| empty | 5s | under | — |'));
  });

  test('a run without a title leaves no blank lines doubled', () => {
    const report = runReport({ id: 1, name: 'CI', head_branch: 'b' }, []);
    assert.ok(!report.includes('\n\n\n'));
  });
});

describe('options', () => {
  test('the run IDs, five steps by default', () => assert.deepEqual(options(['1', '2']), { ids: ['1', '2'], top: 5 }));
  test('--top N sets the steps, and N is not a run ID', () =>
    assert.deepEqual(options(['1', '--top', '3', '2']), { ids: ['1', '2'], top: 3 }));
  test('a --top that is not a positive whole number falls back to five', () => {
    assert.equal(options(['1', '--top', 'x']).top, 5);
    assert.equal(options(['1', '--top', '0']).top, 5);
    assert.equal(options(['1', '--top', '2.5']).top, 5);
  });
  test('no run ID gives none', () => assert.deepEqual(options([]).ids, []));
});
