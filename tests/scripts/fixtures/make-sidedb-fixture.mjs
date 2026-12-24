// How tests/scripts/fixtures/sidedb-store-<sidedb version>.bundle was made (ATM-1089): a project on sidedb, written by
// this checkout's atm, synced to a bare remote by sidedb's own schedule, and that remote kept as one git bundle, its
// data ref (refs/sidedb/db/atm) and main. sidedb-fixture.test.mjs reads it with the atm of the day, so a sidedb or Loro
// upgrade that can't read data an older one wrote fails a test first. Made once per sidedb version that changes how
// it writes; an old bundle is never made again, only a new one added beside it.
//
//   cargo build && node tests/scripts/fixtures/make-sidedb-fixture.mjs <sidedb version>
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { REPO, git, makeProject, removeDir, runAtm, tempDir } from '../helpers.mjs';

const version = process.argv[2];
assert.ok(version, 'give the sidedb version the bundle is written by, e.g. 0.7.0');
const AGENT = { ATM_AGENT: 'claude:fixture1' };

function atm(root, args, env = AGENT) {
  const r = runAtm(args, root, env);
  assert.equal(r.code, 0, `atm ${args.join(' ')}: ${r.stderr}`);
  return r.stdout;
}

const remote = tempDir('atm-fixture-remote-');
git(['init', '-q', '--bare', '-b', 'main', remote], remote);
const root = makeProject({
  files: {
    '.agentic-task-manager/config': 'store = sidedb\nvcs = git\nreviews = folder\n',
    'meta.json': { project: 'Fixture', key: 'FIX', review: 'none' },
    'tasks.json': [
      {
        id: 'new-1',
        name: 'Parse the config',
        type: 'feature',
        priority: 'P1',
        labels: ['core', 'config'],
        description: '## Change\nRead `atm.toml` — the café’s settings, *all* of them.\n\n- one\n- two',
        files: ['src/config.rs'],
      },
      { id: 'new-2', name: 'Validate the config', type: 'test', dependencies: ['new-1'], labels: ['core'] },
      { id: 'new-3', name: 'Document the config', type: 'docs', priority: 'P3', dependencies: ['new-2'] },
    ],
  },
  git: true,
});
try {
  git(['remote', 'add', 'origin', remote], root);
  atm(root, ['db', 'init', '--meta-file', 'meta.json']);
  atm(root, ['sprint', 'add', 'Fixture sprint', '--goal', 'What an old store holds']);
  atm(root, ['task', 'add', '--json-file', 'tasks.json']);
  atm(root, ['task', 'edit', 'FIX-1', '--sprint', 'Fixture sprint']);
  atm(root, ['task', 'state', 'FIX-1', 'in_progress']);
  atm(root, ['task', 'note', 'FIX-1', 'Kept as an old store wrote it']);
  atm(root, ['task', 'state', 'FIX-1', 'done', '--note', 'Parsed']);
  atm(root, ['task', 'state', 'FIX-2', 'in_progress']);
  atm(root, ['task', 'state', 'FIX-2', 'blocked', '--on', 'user', '--question', 'Strict or lenient?']);
  // A person adds the inbox item: atm refuses an agent
  atm(root, ['inbox', 'add', 'Config reload without a restart'], {});
  fs.rmSync(path.join(root, 'meta.json'));
  fs.rmSync(path.join(root, 'tasks.json'));
  git(['add', '-A'], root);
  git(['commit', '-q', '-m', 'fixture'], root);
  git(['push', '-q', 'origin', 'main'], root);
  // sidedb syncs a few seconds after a write, inside the next call that finds it due
  for (let i = 0; i < 30 && !git(['ls-remote', remote], root).includes('refs/sidedb/'); i++) {
    await new Promise((resolve) => setTimeout(resolve, 1000));
    atm(root, ['task', 'list']);
  }
  assert.match(git(['ls-remote', remote], root), /refs\/sidedb\/db\/atm/, 'sidedb pushed its data ref');
  const out = path.join(REPO, 'tests/scripts/fixtures', `sidedb-store-${version}.bundle`);
  git(['bundle', 'create', out, '--all'], remote);
  console.log(`wrote ${out}`);
  console.log(atm(root, ['task', 'list', '--json']));
} finally {
  removeDir(root);
  removeDir(remote);
}
