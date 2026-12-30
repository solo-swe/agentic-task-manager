// @vitest-environment node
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
    const offending = sources.flatMap((file) =>
      read(file)
        .split('\n')
        .map((line, i) => ({ line, at: `${file}:${i + 1}` }))
        .filter(({ line }) => /Command::new\(\s*"(sh|bash|zsh|cmd|cmd\.exe|powershell|pwsh)"/.test(line))
        .map(({ at, line }) => `${at}: ${line.trim()}`),
    );
    expect(offending).toEqual([]);
  });

  // ast-grep-ignore: sidedb-stays-in-its-module-typescript
  it('the sidedb stores write no item text into a commit message: atm gives sidedb none (ATM-1089)', () => {
    const isTest = (file: string) => /(^|\/)(tests|integration_tests)(\.rs|\/)/.test(file.replaceAll('\\', '/'));
    const sources = filesIn('crates', '.rs').filter((file) => !isTest(file) && /SyncOptions/.test(read(file)));
    expect(sources.length, 'the stores that sync').toBeGreaterThan(0);
    expect(sources.filter((file) => /\.message\(/.test(read(file)))).toEqual([]);
  });

  it('I24: it starts only git, itself (the claim’s watcher, the dashboard server) and the browser opener (T-446, T-449)', () => {
    const starts = filesIn('crates', '.rs').flatMap((file) =>
      [...read(file).matchAll(/Command::new\(\s*([^\s,)]+)/g)].map(
        (call) => `${file.replace(/^crates\//, '')}: ${call[1]}`,
      ),
    );
    expect(starts.sort()).toEqual(
      [
        'atm-cli/tests/cli/kit.rs: "git"',
        'atm-cli/tests/cli/kit.rs: ATM',
        'atm-fs/src/git/system.rs: "git"',
        'atm-fs/src/git/integration_tests.rs: "git"',
        'atm-fs/src/lock/integration_tests.rs: own_binary',
        'atm-fs/src/processes/start.rs: &line.program',
      ].sort(),
    );
    const detached = filesIn('crates', '.rs')
      .filter((file) => !/\/tests?(\.rs|\/)/.test(file))
      .flatMap((file) =>
        [...read(file).matchAll(/\.start_detached\(\s*([^,]+),/g)].map(
          (call) => `${file.replace(/^crates\//, '')}: ${call[1].trim()}`,
        ),
      );
    expect(detached.sort()).toEqual(
      [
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
    expect(maintenance).toContain('let line = CommandLine::of(&own_program()?, arguments)');
    expect(maintenance).toMatch(/fn own_program\(\) -> Result<PathBuf> \{\s*std::env::current_exe\(\)/);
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
