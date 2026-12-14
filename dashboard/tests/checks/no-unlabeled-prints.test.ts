// @vitest-environment node
// atm shows a task by its key wherever it names one (ATM-557). A line printed for people is labeled by the command's
// own project or folder, `say!(by, …)`, `esay!` or `put!` (ATM-991): the project the command runs in, never a value
// kept for the whole process. The std-named print macros only clean what they print (`crates/atm-cli/src/macros.rs`),
// so a command printing a line that can name a task with them would show its UUID. This check holds every file of the
// CLI to the labeled macros, but those listed below, which print nothing that names a task.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const root = fileURLToPath(new URL('../../..', import.meta.url));
const CLI = 'crates/atm-cli/src';

/** The files that print with the plain macros, and why nothing they print names a task */
const PLAIN_PRINTS: Record<string, string> = {
  'crates/atm-cli/src/macros.rs': 'the macros themselves',
  'crates/atm-cli/src/output.rs': 'the printing, which the macros call',
  'crates/atm-cli/src/commands.rs':
    'Context::dry prints the caller’s words, labeled by a caller whose words come from the store; WorkingFolder::say labels',
  'crates/atm-cli/src/cli.rs': 'help, clap’s errors, and a command’s error once labeled by its folder',
  'crates/atm-cli/src/commands/agents.rs': 'the harnesses’ files atm installs',
  'crates/atm-cli/src/commands/meta.rs': 'atm’s version and its documentation',
  'crates/atm-cli/src/commands/workspace.rs': 'workspaces and the projects they list',
  'crates/atm-cli/src/commands/machine.rs': 'machines, their connections’ states and their projects',
  'crates/atm-cli/src/terminal_question.rs': 'a yes-or-no question (a machine’s host key)',
  'crates/atm-cli/src/commands/project/settings.rs': 'the project’s configuration, workflow and logo',
  'crates/atm-cli/src/commands/maintenance.rs': 'the dashboard server (atm doctor’s lines are labeled)',
  'crates/atm-cli/src/commands/tests.rs': 'the test that the plain macros only clean',
};

/** A plain print with something to print (`println!()` alone prints a line end), or a line emitted unlabeled */
const PLAIN_PRINT = /\b(e?print(ln)?!\(\s*[^)\s]|output::emit\()/;

/** A unit test's own file, which prints only what it asserts */
function isTest(path: string): boolean {
  return /(^|\/)(tests|test_project)\.rs$/.test(path) || /\/tests\//.test(path);
}

function rustFiles(folder: string): string[] {
  return readdirSync(join(root, folder), { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.rs'))
    .map((entry) => relative(root, join(entry.parentPath, entry.name)).replaceAll('\\', '/'));
}

const text = (path: string): string => readFileSync(join(root, path), 'utf8');

describe('every line atm prints for people names tasks by their keys', () => {
  it('plain prints are only where nothing printed names a task', () => {
    const plain = rustFiles(CLI)
      .filter((path) => !isTest(path) || path in PLAIN_PRINTS)
      .filter((path) => PLAIN_PRINT.test(text(path)))
      .sort();
    expect(plain).toEqual(Object.keys(PLAIN_PRINTS).sort());
  });

  it('a plain print is one with something to print, or an unlabeled emit', () => {
    expect('println!("{line}");').toMatch(PLAIN_PRINT);
    expect('eprintln!(\n    "atm: {line}",\n);').toMatch(PLAIN_PRINT);
    expect('print!("{patch}");').toMatch(PLAIN_PRINT);
    expect('crate::output::emit(&line);').toMatch(PLAIN_PRINT);
    expect('println!();').not.toMatch(PLAIN_PRINT);
    expect('say!(project, "{line}");').not.toMatch(PLAIN_PRINT);
    expect('esay!(folder, "atm: {line}");').not.toMatch(PLAIN_PRINT);
    expect('put!(project, "{patch}");').not.toMatch(PLAIN_PRINT);
  });
});
