// ATM-1166: `--search` takes one syntax (FTS5's) on both stores, over names and descriptions (and labels and notes'
// texts, ATM-1229): sidedb answers from its
// index, the JSON store matches in memory, and both find the same tasks and items and refuse the same texts. Run as
// users do, each command a process of its own.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { makeProject, removeDir, runAtm } from './helpers.mjs';

const AGENT = { ATM_AGENT: 'claude:search01' };

function atm(root, args) {
  const r = runAtm(args, root, AGENT);
  assert.equal(r.code, 0, `atm ${args.join(' ')}: ${r.stderr}`);
  return r.stdout;
}

const json = (root, args) => JSON.parse(atm(root, [...args, '--json']));

for (const [store, config] of [
  ['sidedb', 'store = sidedb\nvcs = git\nreviews = folder\n'],
  ['the JSON store', 'vcs = git\nreviews = folder\n'],
]) {
  test(`a search on ${store}: words, prefixes, NOT, the inbox, and a text that isn't a search refused`, () => {
    const root = makeProject({
      files: {
        '.agentic-task-manager/config': config,
        'meta.json': { project: 'Demo', key: 'DEM', review: 'none' },
      },
      git: true,
    });
    try {
      atm(root, ['db', 'init', '--meta-file', 'meta.json']);
      atm(root, ['task', 'add', '--name', 'Parse the config', '--type', 'feature', '--description', 'Read it']);
      atm(root, ['task', 'add', '--name', 'Docs', '--type', 'docs', '--description', 'Explain the config file']);
      atm(root, ['task', 'add', '--name', 'Configure CI', '--type', 'feature', '--label', 'pipelines']);
      atm(root, ['task', 'note', 'DEM-3', 'Waits on the runner image']);
      // The inbox is a person's to add to
      for (const text of ['A config idea', 'Something else']) {
        const added = runAtm(['inbox', 'add', text], root, {});
        assert.equal(added.code, 0, added.stderr);
      }
      const found = (text) => json(root, ['task', 'list', '--search', text]).map((t) => t.key);
      assert.deepEqual(found('config'), ['DEM-1', 'DEM-2'], 'whole words');
      // A label and a note's text (ATM-1229), never the note's author
      assert.deepEqual(found('pipelines'), ['DEM-3']);
      assert.deepEqual(found('"runner image"'), ['DEM-3']);
      assert.deepEqual(found('search01'), []);
      assert.deepEqual(found('config*'), ['DEM-1', 'DEM-2', 'DEM-3']);
      assert.deepEqual(found('config NOT file'), ['DEM-1']);
      assert.deepEqual(found('"the config file"'), ['DEM-2']);
      assert.deepEqual(found('missing'), []);
      const items = json(root, ['inbox', 'list', '--search', 'config']);
      assert.deepEqual(
        items.items.map((i) => i.key),
        ['DEM-IN-1'],
        JSON.stringify(items),
      );
      assert.match(atm(root, ['inbox', 'list', '--search', 'config']), /1 item in the inbox matching "config"/);
      const refused = runAtm(['task', 'list', '--search', 'DEM-1'], root, AGENT);
      assert.equal(refused.code, 2, refused.stdout);
      assert.match(refused.stderr, /search syntax only in double quotes/);
    } finally {
      removeDir(root);
    }
  });
}
