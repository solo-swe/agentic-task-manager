// ATM-1089: what an older sidedb wrote, read by the atm of the day. Each bundle in fixtures/ is a project's remote as a
// sidedb version left it (its data ref and main; fixtures/make-sidedb-fixture.mjs made it): a clone of it opens its
// tasks, their fields, the sprint, the notes, the blocked question and the inbox item as they were written. A sidedb
// or Loro upgrade that can't read them fails here before any user's data.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { REPO, git, removeDir, runAtm, tempDir } from './helpers.mjs';

const FIXTURES = path.join(REPO, 'tests/scripts/fixtures');

function atm(root, args) {
  const r = runAtm(args, root);
  assert.equal(r.code, 0, `atm ${args.join(' ')}: ${r.stderr}`);
  return r.stdout;
}

const bundles = fs.readdirSync(FIXTURES).filter((f) => /^sidedb-store-.+\.bundle$/.test(f));

test('there is a sidedb store fixture to read', () => {
  assert.ok(bundles.length > 0);
});

for (const bundle of bundles) {
  test(`a store ${bundle.slice('sidedb-store-'.length, -'.bundle'.length)} wrote reads as it was written`, () => {
    const dir = tempDir('atm-fixture-');
    const root = path.join(dir, 'clone');
    try {
      git(['clone', '-q', path.join(FIXTURES, bundle), root], dir);
      git(['config', 'user.email', 'test@example.com'], root);
      git(['config', 'user.name', 'atm test'], root);
      const tasks = JSON.parse(atm(root, ['task', 'details', 'FIX-1', 'FIX-2', 'FIX-3', '--json']));
      const [one, two, three] = tasks;
      assert.deepEqual(
        tasks.map((t) => [t.key, t.name, t.status, t.type]),
        [
          ['FIX-1', 'Parse the config', 'done', 'feature'],
          ['FIX-2', 'Validate the config', 'blocked', 'test'],
          ['FIX-3', 'Document the config', 'todo', 'docs'],
        ],
      );
      assert.equal(one.priority, 'P1');
      assert.equal(three.priority, 'P3');
      assert.deepEqual(one.labels, ['core', 'config']);
      assert.deepEqual(one.files, ['src/config.rs']);
      assert.equal(one.sprint, 'Fixture sprint');
      assert.equal(
        one.description,
        '## Change\nRead `atm.toml` — the café’s settings, *all* of them.\n\n- one\n- two',
      );
      assert.ok(
        one.notes.some((n) => n.text === 'Kept as an old store wrote it'),
        JSON.stringify(one.notes),
      );
      assert.deepEqual(two.questions, ['Strict or lenient?']);
      assert.equal(two.waiting_on, 'user');
      // The dependencies, by the tasks they name
      const keys = new Map(tasks.map((t) => [t.id, t.key]));
      assert.deepEqual(
        two.dependencies.map((d) => keys.get(d)),
        ['FIX-1'],
      );
      assert.deepEqual(
        three.dependencies.map((d) => keys.get(d)),
        ['FIX-2'],
      );
      const inbox = JSON.parse(atm(root, ['inbox', 'list', '--json']));
      assert.deepEqual(
        inbox.items.map((i) => i.text),
        ['Config reload without a restart'],
      );
    } finally {
      removeDir(dir);
    }
  });
}
