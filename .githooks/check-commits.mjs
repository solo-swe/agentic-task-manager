#!/usr/bin/env node
// CI's commit check (ATM-1018): every commit in the range given (`origin/main..HEAD`, the commits a push or pull
// request adds) is checked as the commit-msg hook checks a message (./attribution.mjs). Exit code 1, naming each commit
// and line, when any carries AI attribution.
import { spawnSync } from 'node:child_process';
import { attributionProblems } from './attribution.mjs';

const range = process.argv[2];
if (!range || range.startsWith('-')) {
  process.stderr.write('usage: check-commits.mjs <revision range>\n');
  process.exit(2);
}
// Each commit's hash, then its whole message, NUL-separated; the range is git's argument, never a shell's
const log = spawnSync('git', ['log', '--format=%H%n%B%x00', range, '--'], { encoding: 'utf8' });
if (log.status !== 0) {
  process.stderr.write(log.stderr);
  process.exit(2);
}
let bad = 0;
let checked = 0;
for (const entry of log.stdout.split('\0')) {
  const text = entry.replace(/^\n/, '');
  if (!text.trim()) continue;
  const [hash, ...lines] = text.split('\n');
  checked += 1;
  const problems = attributionProblems(lines.join('\n'));
  if (problems.length > 0) {
    bad += 1;
    process.stdout.write(`${hash.slice(0, 10)}:\n${problems.map((p) => `  ${p}\n`).join('')}`);
  }
}
if (bad > 0) {
  process.stdout.write(
    `${bad} of ${checked} commits carry AI attribution (AGENTS.md, docs/security-architecture.md I36): reword them.\n`,
  );
  process.exit(1);
}
process.stdout.write(`${checked} commits checked: no AI attribution.\n`);
