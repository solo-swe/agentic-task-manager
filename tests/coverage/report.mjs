// The Rust line coverage's report and gate (ATM-946), from `cargo llvm-cov report --lcov`.
//
//   node tests/coverage/report.mjs unit <report.lcov>      the unit tests' coverage: per crate, the files with lines
//                                                           missed (which), and each crate held at its floor
//   node tests/coverage/report.mjs combined <report.lcov>  the unit and integration tests together: each adapter on
//                                                           the allowlist covered whole
//
// `floors.json` beside it holds each crate's floor (a percentage of its lines, the adapters left out; it only goes up)
// and the allowlist of adapters: the thin code that talks to the operating system (starts a process, watches a folder,
// serves a port) and that no unit test can run without the real thing. An adapter is a file of its own, of at most
// `adapter_max_lines` lines of code, with no rule in it: the rules it would hold are functions elsewhere, unit-tested.
// Both modes check the allowlist and exit 1 on what is wrong, naming it.
//
// A `#[derive(…)]` line is not counted: what a derive generates is the macro's code, not atm's. Derived code mostly
// has no coverage regions at all, but serde's `remote = "Self"` derive (the records of `json_record!`) leaves one on
// the derive line that llvm-cov reports as never run, though every record written runs it (ATM-947). Nor is a
// `#[tauri::command]` line, for the same reason (ATM-955): the attribute generates the command's handler once per
// runtime, the app's IPC test calls every command through the mock runtime's, and llvm-cov counts the real runtime's
// apart, on the attribute's line, which only the real app runs.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..', '..');
const config = JSON.parse(fs.readFileSync(path.join(here, 'floors.json'), 'utf8'));

const [mode, reportPath] = process.argv.slice(2);
if (!['unit', 'combined'].includes(mode) || !reportPath) {
  console.error('usage: report.mjs unit|combined <cargo llvm-cov report --lcov>');
  process.exit(2);
}

const problems = [];

/** A file's lines of code: not blank, not a comment. */
function codeLines(text) {
  return text.split('\n').filter((line) => {
    const t = line.trim();
    return t !== '' && !t.startsWith('//');
  }).length;
}

const adapters = new Map();
for (const entry of config.adapters) {
  if (!entry.file || !entry.why || !entry.tested_by) {
    problems.push(`adapter ${JSON.stringify(entry)}: needs "file", "why" and "tested_by"`);
    continue;
  }
  if (entry.run_by !== undefined && entry.run_by !== 'program') {
    problems.push(`adapter ${entry.file}: "run_by" is "program" or left out`);
  }
  const file = path.join(root, entry.file);
  if (!fs.existsSync(file)) {
    problems.push(`adapter ${entry.file}: no such file`);
    continue;
  }
  const lines = codeLines(fs.readFileSync(file, 'utf8'));
  if (lines > config.adapter_max_lines) {
    problems.push(
      `adapter ${entry.file}: ${lines} lines of code, over ${config.adapter_max_lines}: move its rules out, unit-tested`,
    );
  }
  adapters.set(entry.file, entry);
}

/** Each file's counted lines and those no test ran, from the LCOV report's `SF:` and `DA:` records. */
function readReport(text) {
  const files = [];
  let current = null;
  for (const line of text.split('\n')) {
    if (line.startsWith('SF:')) {
      const absolute = line.slice(3);
      const source = fs.existsSync(absolute) ? fs.readFileSync(absolute, 'utf8').split('\n') : [];
      current = {
        name: path.relative(root, absolute).split(path.sep).join('/'),
        source,
        count: 0,
        missedLines: [],
      };
    } else if (line.startsWith('DA:') && current) {
      const [number, hits] = line.slice(3).split(',').map(Number);
      const source = (current.source[number - 1] ?? '').trim();
      if (source.startsWith('#[derive(') || source.startsWith('#[tauri::command')) continue;
      current.count += 1;
      if (hits === 0) current.missedLines.push(number);
    } else if (line === 'end_of_record' && current) {
      files.push({ name: current.name, count: current.count, missed: current.missedLines.length, lines: current.missedLines });
      current = null;
    }
  }
  return files;
}

/** Line numbers as ranges: `3, 7-9`. */
function ranges(numbers) {
  const out = [];
  for (const n of numbers) {
    const last = out.at(-1);
    if (last && last[1] === n - 1) last[1] = n;
    else out.push([n, n]);
  }
  return out.map(([a, b]) => (a === b ? `${a}` : `${a}-${b}`)).join(', ');
}

const files = readReport(fs.readFileSync(reportPath, 'utf8'));

/** The crate a file is in: its first two folders (`crates/atm-lib`, `app/src-tauri`). */
const crateOf = (name) => name.split('/').slice(0, 2).join('/');
const percent = (missed, count) => (count === 0 ? 100 : 100 - (100 * missed) / count);
// Floors are in hundredths of a percent, cut down: so is what a crate reached
const cut = (p) => Math.floor(p * 100 + 1e-6) / 100;
const shown = (p) => `${p.toFixed(2).padStart(6)}%`;

if (mode === 'unit') {
  const crates = new Map();
  for (const f of files.filter((f) => !adapters.has(f.name))) {
    const c = crates.get(crateOf(f.name)) ?? { count: 0, missed: 0 };
    c.count += f.count;
    c.missed += f.missed;
    crates.set(crateOf(f.name), c);
  }
  const total = [...crates.values()].reduce((a, c) => ({ count: a.count + c.count, missed: a.missed + c.missed }), {
    count: 0,
    missed: 0,
  });
  const missing = files.filter((f) => f.missed > 0 && !adapters.has(f.name)).sort((a, b) => b.missed - a.missed);
  if (missing.length > 0) {
    console.log(`Files with lines no unit test ran (${missing.length}), most first:`);
    for (const f of missing.slice(0, Number(process.env.ATM_COVERAGE_FILES ?? 40))) {
      console.log(`${String(f.missed).padStart(5)} of ${String(f.count).padStart(5)}  ${f.name}: ${ranges(f.lines)}`);
    }
    console.log();
  }

  const raise = [];
  console.log('Unit line coverage by crate (the adapters left out), against its floor:');
  for (const [name, c] of [...crates].sort((a, b) => a[0].localeCompare(b[0]))) {
    const reached = cut(percent(c.missed, c.count));
    const floor = config.floors[name];
    let note = '';
    if (floor === undefined) {
      problems.push(`${name}: no floor in tests/coverage/floors.json (it is at ${reached}%)`);
      note = 'no floor';
    } else if (reached < floor) {
      problems.push(`${name}: ${reached}% of its lines, under its floor of ${floor}%`);
      note = `UNDER ${floor}%`;
    } else {
      note = `floor ${floor}%`;
      if (reached > floor) raise.push(`${name}: ${floor} -> ${reached}`);
    }
    console.log(`${shown(reached)}  ${String(c.missed).padStart(5)} of ${String(c.count).padStart(6)} missed  ${name}  (${note})`);
  }
  console.log(
    `${shown(cut(percent(total.missed, total.count)))}  ${String(total.missed).padStart(5)} of ${String(total.count).padStart(6)} missed  every crate`,
  );
  for (const name of Object.keys(config.floors)) {
    if (!crates.has(name)) problems.push(`${name}: a floor, but no such crate in the report`);
  }
  if (raise.length > 0) {
    console.log('\nAbove their floors: raise them in tests/coverage/floors.json (a floor only goes up):');
    for (const r of raise) console.log(`  ${r}`);
  }
} else {
  console.log('The adapters, by the unit and integration tests together:');
  for (const [name, entry] of adapters) {
    const f = files.find((f) => f.name === name);
    // An adapter built only on one platform (`only_on`, as Node names it: win32) is run by that platform's CI
    if (!f && entry.only_on && entry.only_on !== process.platform) continue;
    // A program's own start (`run_by: "program"`, ATM-955) is run only by the built program, which no test here
    // instruments: atm's by the CLI suite, the app's by its start by hand; listed, with what runs it
    if (entry.run_by === 'program') {
      console.log(`     -   ${name}  (the program: ${entry.tested_by})`);
      continue;
    }
    if (!f) {
      problems.push(`adapter ${name}: not in the report`);
      continue;
    }
    console.log(`${shown(percent(f.missed, f.count))}  ${name}  (${entry.tested_by})`);
    if (f.missed > 0) problems.push(`adapter ${name}: lines ${ranges(f.lines)} no test ran (${entry.tested_by})`);
  }
}

if (problems.length > 0) {
  console.error('\nCoverage:');
  for (const p of problems) console.error(`  ${p}`);
  process.exit(1);
}
