#!/usr/bin/env node
// Where a GitHub Actions run spends its time (ATM-999, docs/ci-timings.md): each job's steps with their
// durations, longest first, and the job's total, against the 10-minute targets (every CI job under 10 minutes, a pushed
// tag to a drafted release under 10 minutes). Read from the REST API (`gh api …/actions/runs/<id>/jobs`), whose steps
// carry their start and end; `gh run view --json jobs` gives none.
//
//   node tests/ci/timings.mjs <run id>... [--top N]
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

/** The target, in seconds: every CI job, and a release from its tag to its draft */
export const TARGET_SECONDS = 10 * 60;

const seconds = (from, to) => (from && to ? Math.max(0, (Date.parse(to) - Date.parse(from)) / 1000) : 0);

/** A run's jobs (the REST answer's `jobs`) as their timings: each job's total and its steps, longest first. A job or
 * step not run (skipped, no times) counts as 0 s; jobs are in the order they started */
export function jobTimings(jobs) {
  return [...jobs]
    .sort((a, b) => Date.parse(a.started_at ?? 0) - Date.parse(b.started_at ?? 0))
    .map((job) => ({
      name: job.name,
      conclusion: job.conclusion,
      seconds: seconds(job.started_at, job.completed_at),
      steps: (job.steps ?? [])
        .map((step) => ({ name: step.name, conclusion: step.conclusion, seconds: seconds(step.started_at, step.completed_at) }))
        .sort((a, b) => b.seconds - a.seconds),
    }));
}

/** From the first job's start to the last job's end: how long the run took, waiting for runners included */
export function wallSeconds(jobs) {
  const starts = jobs.map((j) => Date.parse(j.started_at)).filter(Number.isFinite);
  const ends = jobs.map((j) => Date.parse(j.completed_at)).filter(Number.isFinite);
  return starts.length && ends.length ? Math.max(0, (Math.max(...ends) - Math.min(...starts)) / 1000) : 0;
}

/** `1h 02m`, `12m 05s`, `45s` */
export function duration(total) {
  const s = Math.round(total);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const rest = s % 60;
  if (h) return `${h}h ${String(m).padStart(2, '0')}m`;
  if (m) return `${m}m ${String(rest).padStart(2, '0')}s`;
  return `${rest}s`;
}

/** Over the target by how much, or under it */
export function againstTarget(total, target = TARGET_SECONDS) {
  return total > target ? `over by ${duration(total - target)}` : 'under';
}

/** A run's table, in Markdown: the run's wall time, then each job's total and its `top` longest steps */
export function runReport(run, jobs, { top = 5, target = TARGET_SECONDS } = {}) {
  const timings = jobTimings(jobs);
  const wall = wallSeconds(jobs);
  const lines = [
    `### ${run.name} ${run.head_branch} (run ${run.id})`,
    '',
    `${run.display_title ?? ''}`.trim(),
    '',
    `Wall time ${duration(wall)} (${againstTarget(wall, target)} the target)`,
    '',
    '| Job | Total | Target | Longest steps |',
    '|---|---|---|---|',
  ];
  for (const job of timings) {
    const steps = job.steps
      .filter((s) => s.seconds > 0)
      .slice(0, top)
      .map((s) => `${s.name} ${duration(s.seconds)}`)
      .join('; ');
    lines.push(`| ${job.name} | ${duration(job.seconds)} | ${againstTarget(job.seconds, target)} | ${steps || '—'} |`);
  }
  return lines.filter((line, i) => line !== '' || lines[i - 1] !== '').join('\n');
}

function gh(path) {
  return JSON.parse(execFileSync('gh', ['api', path], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 }));
}

/** The command line: the run IDs, and `--top N` (5 unless given) */
export function options(args) {
  const topAt = args.indexOf('--top');
  const top = topAt >= 0 ? Number(args[topAt + 1]) : 5;
  const ids = args.filter((a, i) => /^\d+$/.test(a) && (topAt < 0 || i !== topAt + 1));
  return { ids, top: Number.isInteger(top) && top > 0 ? top : 5 };
}

function main(args) {
  const { ids, top } = options(args);
  if (!ids.length) {
    console.error('usage: node tests/ci/timings.mjs <run id>... [--top N]');
    process.exit(2);
  }
  for (const id of ids) {
    const run = gh(`repos/{owner}/{repo}/actions/runs/${id}`);
    const { jobs } = gh(`repos/{owner}/{repo}/actions/runs/${id}/jobs?per_page=100`);
    console.log(runReport(run, jobs, { top }));
    console.log();
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
