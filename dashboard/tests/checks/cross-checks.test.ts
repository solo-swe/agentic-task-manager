// What the dashboard's code assumes about the rest of the repository, read and checked there (ATM-918): atm's own
// lists in its Rust crates, the skills' rules, the workspace's Cargo.toml and changelog and the built page (the packs
// the build ships: pack-pins.test.ts). Each is the repository read, so it is a check, not a unit test of the module
// that assumes it.
import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { buildId } from '../../build/build-id';
import { readPluginInfo } from '../../build/plugin-info.ts';
import { CARGO_TOML, CHANGELOG, readVersion } from '../../build/workspace.ts';
import { AGENT_PREFIXES } from '../../src/lib/actors';

describe('atm’s own lists', () => {
  it('the agent prefixes are atm-common’s AGENT_PREFIXES', () => {
    const rust = readFileSync(new URL('../../../crates/atm-common/src/actor.rs', import.meta.url), 'utf8');
    const listed = /pub const AGENT_PREFIXES: \[&str; \d+\] = \[([^\]]*)\]/.exec(rust)![1];
    expect([...listed.matchAll(/"([^"]+)"/g)].map((m) => m[1])).toEqual([...AGENT_PREFIXES]);
  });

  it('Next up is the rule atm-loop-tasks uses: the skill takes its tasks from `atm loop next` (T-321)', () => {
    // The rule lives in atm only (atm-lib's loop_rules.rs loop_order): atm loop next hands out the first task, atm
    // serve's summary lists them as next, and the board marks that one. If this fails, the skill stopped using atm
    // loop next.
    const skill = readFileSync(new URL('../../../skills/atm-loop-tasks/SKILL.md', import.meta.url), 'utf8');
    expect(skill).toContain('`atm loop next --claim --json [selection] [--type T]`');
    expect(skill).toContain('to do, all dependencies done, not claimed');
    expect(skill).toContain('then the most urgent priority, then lowest task ID');
  });
});

describe('the workspace’s Cargo.toml and changelog', () => {
  const info = () => readPluginInfo(readFileSync(CARGO_TOML, 'utf8'), readFileSync(CHANGELOG, 'utf8'));

  it('give the About dialog atm’s version, author, repository and year', () => {
    expect(info().version).toBe(readVersion());
    expect(info().author).toBe('Hakan Serce');
    expect(info().repository).toBe('https://github.com/solo-swe/agentic-task-manager');
    expect(info().year).toMatch(/^\d{4}$/);
  });

  it('atm is under the Apache License 2.0 (ATM-834)', () => {
    expect(info().license).toBe('Apache-2.0');
  });
});

describe('what the build made', () => {
  // Only once the page is built: CI's lint job runs the checks before its build (finish-page.test.ts checks the
  // stamping itself either way)
  const built = new URL('../../dist/tasks-dashboard.html', import.meta.url);
  it.skipIf(!existsSync(built))('the built dashboard carries its own build ID', () => {
    const html = readFileSync(built, 'utf8');
    const id = /<meta name="atm-dashboard-build" content="([0-9a-f]{12})"/.exec(html)?.[1];
    expect(id).toBe(buildId(html));
  });
});
