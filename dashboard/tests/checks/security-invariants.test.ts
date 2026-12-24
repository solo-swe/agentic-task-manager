// @vitest-environment node
// Static checks for invariants of docs/security-architecture.md that no behavior test can show (T-234), and a check
// that every test the document names exists, so the table can't drift from the suites.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const REPO = fileURLToPath(new URL('../../../', import.meta.url));
const filesIn = (dir: string, ext: string): string[] =>
  readdirSync(join(REPO, dir), { withFileTypes: true }).flatMap((d) =>
    d.isDirectory() ? filesIn(join(dir, d.name), ext) : d.name.endsWith(ext) ? [join(dir, d.name)] : [],
  );
const read = (file: string) => readFileSync(join(REPO, file), 'utf8');

describe('security invariants (docs/security-architecture.md)', () => {
  it('I5: atm never runs a shell', () => {
    const sources = filesIn('crates', '.rs');
    expect(sources.length).toBeGreaterThan(10);
    // A shell by name anywhere a process is started or given its arguments
    const offending = sources.flatMap((file) =>
      read(file)
        .split('\n')
        .map((line, i) => ({ line, at: `${file}:${i + 1}` }))
        .filter(({ line }) => /Command::new\(\s*"(sh|bash|zsh|cmd|cmd\.exe|powershell|pwsh)"/.test(line))
        .map(({ at, line }) => `${at}: ${line.trim()}`),
    );
    expect(offending).toEqual([]);
  });

  it('the sidedb stores write no item text into a commit message: atm gives sidedb none (ATM-1089)', () => {
    // A sync's commit message is sidedb's own unless atm sets one (`SyncOptions::message`); atm never does, so no task
    // or review text reaches the data ref's commits
    const isTest = (file: string) => /(^|\/)(tests|integration_tests)(\.rs|\/)/.test(file.replaceAll('\\', '/'));
    const sources = filesIn('crates', '.rs').filter((file) => !isTest(file) && /SyncOptions/.test(read(file)));
    expect(sources.length, 'the stores that sync').toBeGreaterThan(0);
    expect(sources.filter((file) => /\.message\(/.test(read(file)))).toEqual([]);
  });

  it('I24: it starts only git, itself (the claim’s watcher, the dashboard server) and the browser opener (T-446, T-449)', () => {
    // Every place that starts a process, and the program it starts; the shell's start time comes from sysinfo, not ps
    const starts = filesIn('crates', '.rs').flatMap((file) =>
      [...read(file).matchAll(/Command::new\(\s*([^\s,)]+)/g)].map(
        (call) => `${file.replace(/^crates\//, '')}: ${call[1]}`,
      ),
    );
    expect(starts.sort()).toEqual(
      [
        // The one git runner (ATM-949): atm-db's and the review store's questions (ATM-563) and atm-vcs's commands
        // (ATM-711), a code review's diffs on a temporary index too (ATM-564)
        'atm-fs/src/git/system.rs: "git"',
        // Its integration test's git left waiting, to be stopped past its time limit (ATM-1259)
        'atm-fs/src/git/integration_tests.rs: "git"',
        // Its integration test's lock holder, stopped with SIGTERM: the test binary itself (ATM-949)
        'atm-fs/src/lock/integration_tests.rs: own_binary',
        // The one detached start (ATM-954), of the line the runtime's processes are given: the callers below
        'atm-fs/src/processes/start.rs: &line.program',
      ].sort(),
    );
    // Every line started detached, and the program it names: the watcher and the server with atm's own path, never one
    // from the command line or a task; the browser opener `open`, `explorer.exe` (Windows, ATM-673) or `xdg-open`, with
    // the URL atm made; the integration tests' process to stop, the test binary itself
    const detached = filesIn('crates', '.rs')
      .filter((file) => !/\/tests?(\.rs|\/)/.test(file))
      .flatMap((file) =>
        [...read(file).matchAll(/\.start_detached\(\s*([^,]+),/g)].map(
          (call) => `${file.replace(/^crates\//, '')}: ${call[1].trim()}`,
        ),
      );
    expect(detached.sort()).toEqual(
      [
        // Up to its first comma: atm's own path, then the watcher's arguments
        'atm-cli/src/commands/claim.rs: &CommandLine::of(&own_binary',
        'atm-cli/src/commands/maintenance.rs: &line',
        'atm-cli/src/commands/maintenance.rs: &browser_opener(url)',
        'atm-fs/src/processes/integration_tests.rs: &sleeper_line()',
        'atm-fs/src/processes/integration_tests.rs: &sleeper_line()',
        'atm-fs/src/processes/integration_tests.rs: &missing',
        'atm-fs/src/processes/integration_tests.rs: &sleeper_line()',
      ].sort(),
    );
    const maintenance = read('crates/atm-cli/src/commands/maintenance.rs');
    expect(read('crates/atm-cli/src/commands/claim.rs')).toContain('let own_binary = std::env::current_exe()');
    expect(maintenance).toContain('let line = CommandLine::of(&own_program()?, arguments);');
    expect(maintenance).toMatch(/fn own_program\(\) -> Result<PathBuf> \{\s*std::env::current_exe\(\)/);
    // The opener is one of three fixed programs, by the system atm was built for (ATM-956: a function of the system's
    // name, unit-tested), given the URL atm made
    expect(maintenance).toContain('CommandLine::of(Path::new(opener_on(std::env::consts::OS)), [url])');
    expect(maintenance).toMatch(
      /fn opener_on\(os: &str\) -> &'static str \{\s*match os \{\s*"macos" => "open",\s*"windows" => "explorer\.exe",\s*_ => "xdg-open",\s*\}\s*\}/,
    );
    expect(read('crates/atm-fs/src/processes/integration_tests.rs')).toMatch(
      /fn sleeper_line\(\) -> CommandLine \{\s*let own = std::env::current_exe\(\)/,
    );
  });

  it('I15: {@html} only in the bundled logo, never on data (the icons are components since T-432)', () => {
    const using = filesIn('dashboard/src', '.svelte').filter((file) => read(file).includes('{@html'));
    expect(using.sort()).toEqual(['dashboard/src/lib/ui/Logo.svelte']);
  });

  it('every test file the invariants table names exists', () => {
    const doc = read('docs/security-architecture.md');
    const rows = doc.split('\n').filter((line) => /^\| I\d+ \|/.test(line));
    expect(rows.length).toBeGreaterThanOrEqual(21);
    // Test files by name, and scenario files by path (a bare `tasks.json` in a row is data, not a test)
    const named = rows.flatMap((row) =>
      [...row.matchAll(/`([\w./-]+\.(?:test|spec)\.(?:ts|mjs)|[\w.-]+\/[\w./-]+\.json)`/g)].map((m) => m[1]),
    );
    expect(named.length).toBeGreaterThan(5);
    const known = [...filesIn('dashboard/tests', ''), ...filesIn('tests/scripts', '')];
    const missing = named.filter(
      (name) => !existsSync(join(REPO, name)) && !known.some((f) => f.endsWith(`/${name}`) || f.endsWith(name)),
    );
    expect(missing).toEqual([]);
  });
});
