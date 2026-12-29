// The service's routes for a page, on sidedb and on files (ATM-1213 onwards): the same answers from both stores. Its
// own file, apart from serve.test.mjs, so each stays within the suite's watchdog on Windows.
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { makeProject, removeDir } from './helpers.mjs';
import { atmIn, cleanups, home, ports } from './serve-helpers.mjs';

// A project on sidedb and on files, served. The page's long poll (ATM-1213): a wait for the project's changes is
// answered as soon as another process changes it, by sidedb's change feed or the files' watcher, long before the
// server would answer it anyway. The page's search (ATM-1214), below
describe('a wait for changes and a search (ATM-1213, ATM-1214)', () => {
  for (const [store, config] of [
    ['sidedb', 'store = sidedb\nvcs = git\nreviews = folder\n'],
    ['files', 'vcs = git\nreviews = folder\n'],
  ]) {
    test(`on ${store}: answered when another atm adds a task`, async () => {
      const atm = atmIn(home());
      const root = makeProject({
        files: {
          '.agentic-task-manager/config': config,
          'meta.json': { project: 'Live', key: 'LIV', review: 'none' },
        },
        git: true,
      });
      cleanups.push(() => removeDir(root));
      const init = atm(['db', 'init', '--meta-file', 'meta.json'], root);
      assert.equal(init.code, 0, init.stderr);
      const port = ports();
      const started = atm(['service', '--port', String(port)], root);
      assert.equal(started.code, 0, started.stderr);
      try {
        const listed = await (await fetch(`http://localhost:${port}/api/projects`)).json();
        const id = listed.projects[0].id;
        const asked = Date.now();
        const waiting = fetch(`http://localhost:${port}/api/v2/workspaces/default/changes?project=${id}`);
        // The request reaches the server, which subscribes, before the other process writes
        await new Promise((resolve) => setTimeout(resolve, 1000));
        const added = atm(['task', 'add', '--name', 'From elsewhere', '--type', 'feature'], root);
        assert.equal(added.code, 0, added.stderr);
        const answer = await waiting;
        assert.equal(answer.status, 204);
        assert.ok(Date.now() - asked < 20_000, `answered after ${Date.now() - asked} ms`);
        // The page reads again and has it
        const tasks = await (await fetch(`http://localhost:${port}/api/v1/projects/${id}/tasks`)).json();
        assert.deepEqual(
          tasks.tasks.map((view) => view.task.name),
          ['From elsewhere'],
        );
        // A project the workspace doesn't list is refused at once
        const unknown = await fetch(`http://localhost:${port}/api/v2/workspaces/default/changes?project=zzzz9999`);
        assert.equal(unknown.status, 404);
      } finally {
        atm(['service', 'stop'], root);
      }
    });

    // The page's search (ATM-1214): the tasks route's ?search=, from sidedb's full-text index on sidedb and by the same
    // syntax in memory on files, the same tasks found on both; a text that isn't a search is a 400 with its words
    test(`on ${store}: the tasks route answers a search and a page and says whether an archive is kept, the tally route counts them, the task route reads one, the graph route draws them, the work route their agents' work, the history route their times, the clashes route none, the sync route how syncing went`, async () => {
      const atm = atmIn(home());
      const root = makeProject({
        files: {
          '.agentic-task-manager/config': config,
          'meta.json': { project: 'Found', key: 'FND', review: 'none' },
        },
        git: true,
      });
      cleanups.push(() => removeDir(root));
      assert.equal(atm(['db', 'init', '--meta-file', 'meta.json'], root).code, 0);
      for (const [name, description] of [
        ['Parse the config', 'Read it'],
        ['Docs', 'Explain the config file'],
        ['Configure CI', 'Pipelines'],
      ]) {
        const added = atm(['task', 'add', '--name', name, '--type', 'feature', '--description', description], root);
        assert.equal(added.code, 0, added.stderr);
      }
      const linked = atm(['task', 'edit', 'FND-3', '--add-dep', 'FND-1'], root);
      assert.equal(linked.code, 0, linked.stderr);
      const started = atm(['task', 'state', 'FND-2', 'in_progress'], root);
      assert.equal(started.code, 0, started.stderr);
      const port = ports();
      assert.equal(atm(['service', '--port', String(port)], root).code, 0);
      try {
        const listed = await (await fetch(`http://localhost:${port}/api/projects`)).json();
        const url = (search) =>
          `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/tasks?search=${encodeURIComponent(search)}`;
        const found = async (search) => {
          const answer = await fetch(url(search));
          assert.equal(answer.status, 200, search);
          return (await answer.json()).tasks.map((view) => view.task.key);
        };
        assert.deepEqual(await found('config'), ['FND-1', 'FND-2']);
        assert.deepEqual(await found('config*'), ['FND-1', 'FND-2', 'FND-3']);
        assert.deepEqual(await found('config NOT file'), ['FND-1']);
        assert.deepEqual(await found('missing'), []);
        // Whether it keeps an archive, for the page's archive views (ATM-1216): sidedb keeps none
        const all = await (await fetch(url('config'))).json();
        assert.equal(all.archive, store === 'sidedb' ? 'not_needed' : 'kept');
        // How its syncing has gone, for the sync line (ATM-1215): on sidedb a replica with no remote, never synced and
        // never failed; none on files
        const synced = await fetch(`http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/sync`);
        assert.equal(synced.status, 200);
        const { sync } = await synced.json();
        if (store === 'sidedb') assert.deepEqual([sync.state, sync.last_failure], ['never_synced', null]);
        else assert.equal(sync, null);
        // A page of the tasks and their total (ATM-1220): the same on both stores; a page out of range is a 400
        const tasksUrl = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/tasks`;
        const paged = async (query) => {
          const body = await (await fetch(`${tasksUrl}?${query}`)).json();
          return [body.tasks.map((view) => view.task.key), body.total];
        };
        assert.deepEqual(await paged('sort=key&limit=2'), [['FND-1', 'FND-2'], 3]);
        assert.deepEqual(await paged('sort=key&offset=2&limit=2'), [['FND-3'], 3]);
        assert.deepEqual(await paged('search=config&sort=key&limit=1'), [['FND-1'], 2]);
        // A page of none (ATM-1218): the project's facts and the total, no task
        assert.deepEqual(await paged('limit=0'), [[], 3]);
        assert.equal((await fetch(`${tasksUrl}?limit=1001`)).status, 400);
        // The tally (ATM-1221): the same on both stores, of the tasks by default and of the inbox when named
        const tallyUrl = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/tally`;
        const tally = await (await fetch(tallyUrl)).json();
        assert.equal(tally.working.tasks, 3);
        assert.deepEqual(
          tally.working.sprints.map((s) => [s.sprint, s.tasks]),
          [[null, 3]],
        );
        assert.deepEqual(tally.archived.sprints, []);
        assert.equal((await (await fetch(`${tallyUrl}?collection=inbox`)).json()).working.tasks, 0);
        assert.equal((await fetch(`${tallyUrl}?collection=nope`)).status, 400);
        // The page's filters (ATM-1234): the same on both stores, each group any of its values, the groups together;
        // the tally's facets count each group's values among the tasks the other groups keep
        assert.deepEqual(await paged('sort=key&status=todo&status=in_progress'), [['FND-1', 'FND-2', 'FND-3'], 3]);
        assert.deepEqual(await paged('sort=key&type=bug&type=feature&status=todo'), [['FND-1', 'FND-3'], 2]);
        assert.deepEqual(await paged('sort=key&type=bug'), [[], 0]);
        const faceted = (await (await fetch(`${tallyUrl}?status=todo&type=feature`)).json()).working.facets;
        assert.deepEqual(faceted.status, {
          tasks: 3,
          values: [
            { value: 'in_progress', tasks: 1 },
            { value: 'todo', tasks: 2 },
          ],
          none: 0,
        });
        assert.deepEqual(faceted.type, { tasks: 2, values: [{ value: 'feature', tasks: 2 }], none: 0 });
        assert.equal((await fetch(`${tallyUrl}?sprint=Nope`)).status, 400);
        // A list or a board column a page at a time (ATM-1237): the same on both stores, its orders, the tasks with no
        // label, and its kinds before the cut; the tally's matching and each facet's none
        assert.deepEqual(await paged('sort=ready_first&limit=2'), [['FND-1', 'FND-2'], 3]);
        assert.deepEqual(await paged('sort=recently_started&limit=1'), [['FND-2'], 3]);
        assert.deepEqual(await paged('sort=key&label=%3Anone'), [['FND-1', 'FND-2', 'FND-3'], 3]);
        const kinds = (await (await fetch(`${tasksUrl}?limit=1`)).json()).kinds;
        assert.deepEqual([kinds.todo, kinds.active], [2, 1]);
        // The page from sidedb's index on sidedb (ATM-1252), the same as in memory on files: by priority (none is the
        // default, P2), a label or none, a priority, ready and blocked (FND-3 waits on FND-1)
        const edited = atm(['task', 'edit', 'FND-3', '--add-label', 'ui', '--priority', 'P0'], root);
        assert.equal(edited.code, 0, edited.stderr);
        assert.deepEqual(await paged('sort=priority'), [['FND-3', 'FND-1', 'FND-2'], 3]);
        assert.deepEqual(await paged('sort=key&label=ui'), [['FND-3'], 1]);
        assert.deepEqual(await paged('sort=key&label=ui&label=%3Anone'), [['FND-1', 'FND-2', 'FND-3'], 3]);
        assert.deepEqual(await paged('sort=key&priority=P2'), [['FND-1', 'FND-2'], 2]);
        assert.deepEqual(await paged('sort=ready_first&ready=true'), [['FND-1'], 1]);
        assert.deepEqual(await paged('sort=key&blocked=true'), [['FND-3'], 1]);
        assert.deepEqual(await paged('sort=priority&offset=1&limit=1'), [['FND-1'], 3]);
        const counted = (await (await fetch(`${tallyUrl}?status=todo`)).json()).working.facets;
        // FND-3 given a label above: only FND-1 of the two to do has no label
        assert.deepEqual([counted.matching, counted.label.none, counted.sprint.none], [2, 1, 2]);
        // One task's view by its key, with the tasks it links (ATM-1222, ATM-1239): the same on both stores; a key
        // of no task a 404
        const task = async (key) => (await fetch(`${tasksUrl}/${key}`)).json();
        const three = await task('FND-3');
        assert.equal(three.task.name, 'Configure CI');
        assert.deepEqual(
          three.derived.linked.map((l) => [l.key, l.name, l.archived]),
          [['FND-1', 'Parse the config', false]],
        );
        assert.deepEqual(
          (await task('FND-1')).derived.linked.map((l) => l.key),
          ['FND-3'],
        );
        assert.equal((await fetch(`${tasksUrl}/FND-9`)).status, 404);
        // A page's views carry them too (ATM-1239), so a card shows its dependencies with no other task loaded
        const listed3 = (await (await fetch(`${tasksUrl}?sort=key&limit=3`)).json()).tasks;
        assert.deepEqual(
          listed3.map((v) => (v.derived.linked ?? []).map((l) => l.key)),
          [['FND-3'], [], ['FND-1']],
        );
        // The graph (ATM-1224): the same on both stores, each task's node and its edges, nothing of its text
        const graphUrl = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/graph`;
        const graph = await (await fetch(graphUrl)).json();
        const node = (key) => graph.working.find((n) => n.key === key);
        assert.deepEqual(
          graph.working.map((n) => n.key),
          ['FND-1', 'FND-2', 'FND-3'],
        );
        assert.deepEqual(node('FND-3').dependencies, [node('FND-1').id]);
        assert.equal(node('FND-1').description, undefined);
        assert.deepEqual(graph.archived, []);
        // The agents' work (ATM-1231): the same on both stores, only the task started, its node with its work going
        // on now, nothing of its text
        const workUrl = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/work`;
        const work = await (await fetch(workUrl)).json();
        assert.deepEqual(
          work.working.map((n) => [n.key, n.work.live, n.work.spans.length]),
          [['FND-2', true, 1]],
        );
        assert.equal(work.working[0].description, undefined);
        assert.deepEqual(work.archived, []);
        // The clashes (ATM-1219): none on either store (one replica); a settlement without the session token is refused,
        // and with it a clash of no such name is the store's refusal: none kept on files, a name that is none on sidedb
        const origin = `http://localhost:${port}`;
        const id = listed.projects[0].id;
        // The history (ATM-1232): the same on both stores, each task's node with its times, nothing of its text
        const history = await (await fetch(`${origin}/api/v1/projects/${id}/history`)).json();
        assert.deepEqual(
          history.working.map((n) => [n.key, Boolean(n.created_at), Boolean(n.started_at)]),
          [
            ['FND-1', true, false],
            ['FND-2', true, true],
            ['FND-3', true, false],
          ],
        );
        assert.equal(history.working[0].description, undefined);
        assert.deepEqual(history.archived, []);
        const clashes = await (await fetch(`${origin}/api/v1/projects/${id}/clashes`)).json();
        assert.deepEqual(clashes, { clashes: [] });
        const page = await (await fetch(`${origin}/projects/${id}/list`)).text();
        const token = /<meta name="atm-session" content="([0-9a-f]{64})">/.exec(page)?.[1];
        const settle = (session) =>
          fetch(`${origin}/api/v2/workspaces/default/projects/${id}/settlements`, {
            method: 'POST',
            headers: { Origin: origin, 'Content-Type': 'application/json', 'X-Atm-Session': session },
            body: JSON.stringify({ clash: 'nonsense' }),
          });
        assert.equal((await settle('')).status, 403);
        assert.equal((await settle(token)).status, store === 'sidedb' ? 400 : 404);
        const refused = await fetch(url('name:config'));
        assert.equal(refused.status, 400);
        assert.match((await refused.json()).error, /:/);
      } finally {
        atm(['service', 'stop'], root);
      }
    });
  }
});

// A tab's refresh since its page's cursor (ATM-1354): on sidedb only what changed, the columns a changed task is in
// now read again and the others counted; on files, which can't say what changed, the whole page
describe('a tab refreshed since its page (ATM-1354)', () => {
  for (const [store, config] of [
    ['sidedb', 'store = sidedb\nvcs = git\nreviews = folder\n'],
    ['files', 'vcs = git\nreviews = folder\n'],
  ]) {
    test(`on ${store}: a status changed since the Kanban page`, async () => {
      const atm = atmIn(home());
      const root = makeProject({
        files: {
          '.agentic-task-manager/config': config,
          'meta.json': { project: 'Fresh', key: 'FRS', review: 'none' },
        },
        git: true,
      });
      cleanups.push(() => removeDir(root));
      assert.equal(atm(['db', 'init', '--meta-file', 'meta.json'], root).code, 0);
      for (const name of ['One', 'Two', 'Three']) {
        const added = atm(['task', 'add', '--name', name, '--type', 'feature'], root);
        assert.equal(added.code, 0, added.stderr);
      }
      const port = ports();
      assert.equal(atm(['service', '--port', String(port)], root).code, 0);
      try {
        const listed = await (await fetch(`http://localhost:${port}/api/projects`)).json();
        const kanban = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/kanban`;
        const page = await (await fetch(kanban)).json();
        const column = (body, status) => body.columns.find((c) => c.statuses.includes(status));
        const keys = (col) => col.tasks?.map((view) => view.task.key) ?? null;
        assert.deepEqual(keys(column(page, 'todo')).sort(), ['FRS-1', 'FRS-2', 'FRS-3']);
        const nothing = await (await fetch(`${kanban}?since=${encodeURIComponent(page.cursor)}`)).json();
        assert.equal(nothing.answer, 'changes');
        assert.deepEqual([nothing.columns, nothing.heading.changed, nothing.heading.tally], [[], [], null]);
        const two = column(page, 'todo').tasks.find((view) => view.task.key === 'FRS-2').task.id;
        const started = atm(['task', 'state', 'FRS-2', 'in_progress'], root);
        assert.equal(started.code, 0, started.stderr);
        const refresh = await (await fetch(`${kanban}?since=${encodeURIComponent(page.cursor)}`)).json();
        if (store === 'files') {
          assert.equal(refresh.answer, 'page');
          assert.deepEqual(keys(column(refresh, 'in_progress')), ['FRS-2']);
          return;
        }
        assert.equal(refresh.answer, 'changes', JSON.stringify(refresh).slice(0, 300));
        assert.notEqual(refresh.cursor, page.cursor);
        assert.deepEqual(refresh.heading.changed, [two]);
        assert.equal(refresh.heading.tally.working.tasks, 3);
        assert.deepEqual(keys(column(refresh, 'in_progress')), ['FRS-2']);
        assert.deepEqual([keys(column(refresh, 'todo')), column(refresh, 'todo').total], [null, 2]);
        assert.deepEqual(keys(column(refresh, 'done')), null);
        const after = await (await fetch(`${kanban}?since=${encodeURIComponent(refresh.cursor)}`)).json();
        assert.deepEqual([after.answer, after.heading.changed], ['changes', []]);
      } finally {
        atm(['service', 'stop'], root);
      }
    });
  }
});

// A page's views on sidedb, worked out from the page's tasks and those they name alone (ATM-1255), are the files'
// views, worked out from the whole list: readiness, what a task waits for, the tasks pointing at it, those it links,
// its sprint
describe('a page from its tasks alone (ATM-1255)', () => {
  test('the same views on sidedb as on files', async () => {
    const shown = {};
    for (const [store, config] of [
      ['sidedb', 'store = sidedb\nvcs = git\nreviews = folder\n'],
      ['files', 'vcs = git\nreviews = folder\n'],
    ]) {
      const atm = atmIn(home());
      const root = makeProject({
        files: {
          '.agentic-task-manager/config': config,
          'meta.json': { project: 'Page', key: 'PGE', review: 'none', sprints: [{ id: 'S1', state: 'active' }] },
        },
        git: true,
      });
      cleanups.push(() => removeDir(root));
      assert.equal(atm(['db', 'init', '--meta-file', 'meta.json'], root).code, 0);
      for (const name of ['One', 'Two', 'Three', 'Four', 'Five']) {
        const added = atm(['task', 'add', '--name', name, '--type', 'feature', '--sprint', 'S1'], root);
        assert.equal(added.code, 0, added.stderr);
      }
      for (const edit of [
        ['PGE-2', '--add-dep', 'PGE-1'],
        ['PGE-3', '--add-dep', 'PGE-2', '--add-related', 'PGE-1'],
        ['PGE-5', '--add-dep', 'PGE-4'],
      ]) {
        const edited = atm(['task', 'edit', ...edit], root);
        assert.equal(edited.code, 0, edited.stderr);
      }
      assert.equal(atm(['task', 'state', 'PGE-1', 'in_progress'], root).code, 0);
      assert.equal(atm(['task', 'state', 'PGE-4', 'in_progress'], root).code, 0);
      assert.equal(atm(['task', 'state', 'PGE-4', 'done', '--note', 'Done'], root).code, 0);
      const port = ports();
      assert.equal(atm(['service', '--port', String(port)], root).code, 0);
      try {
        const listed = await (await fetch(`http://localhost:${port}/api/projects`)).json();
        const tasksUrl = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/tasks`;
        const views = async (query) => {
          const answer = await fetch(`${tasksUrl}?${query}`);
          const text = await answer.text();
          assert.equal(answer.status, 200, `${store} ${query}: ${text}`);
          const body = JSON.parse(text);
          const all = await (await fetch(`${tasksUrl}?sort=key`)).json();
          const keyOf = new Map(all.tasks.map((v) => [v.task.id, v.task.key]));
          const keys = (ids) => (ids ?? []).map((id) => keyOf.get(id) ?? id);
          return [
            body.total,
            body.tasks.map((v) => ({
              key: v.task.key,
              ready: v.derived.ready,
              waiting_for: keys(v.derived.waiting_for),
              required_by: keys(v.derived.required_by),
              related_by: keys(v.derived.related_by),
              linked: (v.derived.linked ?? []).map((l) => l.key),
              sprint: v.derived.sprint,
            })),
          ];
        };
        // The sprints and releases on routes of their own (ATM-1256), the tasks route without them
        const plan = async (route) => {
          const answer = await fetch(tasksUrl.replace(/tasks$/, route));
          assert.equal(answer.status, 200, route);
          assert.match(answer.headers.get('etag') ?? '', /^"[0-9a-f]{16}"$/, route);
          const { generated_at, ...body } = await answer.json();
          assert.equal(typeof generated_at, 'string');
          return body;
        };
        const page = await (await fetch(`${tasksUrl}?limit=0`)).json();
        shown[store] = {
          key: await views('sort=key&limit=5'),
          board: await views('sort=ready_first&status=todo&limit=2'),
          cut: await views('sort=key&offset=2&limit=2&sprint=S1'),
          sprints: await plan('sprints'),
          releases: await plan('releases'),
          inTasks: ['sprints', 'releases'].filter((part) => part in page),
        };
      } finally {
        atm(['service', 'stop'], root);
      }
    }
    assert.deepEqual(shown.sidedb, shown.files);
    // What the files say, so the comparison compares something
    const [, byKey] = shown.files.key;
    const of = (key) => byKey.find((v) => v.key === key);
    assert.deepEqual(of('PGE-1').required_by, ['PGE-2']);
    assert.deepEqual(of('PGE-1').related_by, ['PGE-3']);
    assert.deepEqual(of('PGE-2').waiting_for, ['PGE-1']);
    assert.deepEqual([of('PGE-5').ready, of('PGE-5').sprint], [true, 'S1']);
    assert.deepEqual(of('PGE-3').linked, ['PGE-2', 'PGE-1']);
    assert.deepEqual(shown.files.board, [3, [{ ...of('PGE-5') }, { ...of('PGE-2') }]]);
    assert.deepEqual(
      shown.files.sprints.sprints.map((s) => [s.id, s.total, s.done]),
      [['S1', 5, 1]],
    );
    assert.deepEqual(shown.files.releases, { releases: [] });
    assert.deepEqual(shown.files.inTasks, []);
  });
});
