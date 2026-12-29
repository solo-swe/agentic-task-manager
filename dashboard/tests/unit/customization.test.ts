import { describe, expect, it } from 'vitest';
import {
  addTab,
  CARD_CHIPS,
  chipRows,
  defaultCustomization,
  everything,
  isLastShown,
  keysOn,
  move,
  PILL_STYLES,
  readCustomization,
  rowOf,
  setShown,
  shownChips,
  shownOr,
  shownTabs,
  toggle,
  viewFor,
  withChipRows,
  withLook,
  withView,
  availableChips,
  alwaysShown,
  availableView,
  FEATURES,
  featureOn,
  firstProjectTab,
  newProjectReview,
  resetView,
  shownProjectTabs,
  switchOn,
  tabFeature,
  withDefaultTabsAndPills,
  withEveryTab,
  withFeature,
  withFeatureSwitched,
  withTabKept,
  type CardChip,
  type Customization,
  type Feature,
  type ViewTab,
} from '../../src/lib/customization';
import { ALL_TABS, PROJECT_TABS } from '../../src/lib/tabs';

const view = <T extends string>(entries: [T, boolean][]): ViewTab<T>[] =>
  entries.map(([tab, shown]) => ({ tab, shown }));
const tabs = (v: readonly ViewTab[]) => v.map((t) => t.tab);
const showing = (chips: readonly CardChip[]) => shownChips(chips).map((c) => `${c.chip}:${c.look}`);

describe('the defaults and Show everything', () => {
  it('a new user’s: Kanban only, Overview only, no strip, every tab listed in its order', () => {
    const c = defaultCustomization();
    expect(shownTabs(c.project_view)).toEqual(['kanban']);
    expect(shownTabs(c.all_projects_view)).toEqual(['projects']);
    expect(tabs(c.project_view)).toEqual(PROJECT_TABS);
    expect(tabs(c.all_projects_view)).toEqual(ALL_TABS);
    expect(c.timeline_strip).toBe(false);
    expect(showing(c.card_chips)).toEqual(['priority:text']);
    expect(c.card_chips.map((x) => x.chip)).toEqual(CARD_CHIPS);
    expect(c.pills).toBe('basic');
  });

  it('everything: every tab of both views, the strip, every chip as text in the order cards had them', () => {
    const c = everything();
    expect(shownTabs(c.project_view)).toEqual(PROJECT_TABS);
    expect(shownTabs(c.all_projects_view)).toEqual(ALL_TABS);
    expect(c.timeline_strip).toBe(true);
    expect(showing(c.card_chips)).toEqual(['kind:text', 'priority:text', 'components:text', 'labels:text']);
    expect(c.pills).toBe('advanced');
  });
});

describe('the features', () => {
  const only = (...on: Feature[]): Customization => ({
    ...defaultCustomization(),
    features: FEATURES.map((feature) => ({ feature, on: on.includes(feature) })),
  });
  const onNames = (c: Customization) => c.features.filter((f) => f.on).map((f) => f.feature);

  const allButZoom = FEATURES.filter((f) => f !== 'zoom_shell');

  it('a new user’s are all off but the project switcher, everything’s all on but the zoom shell, both every feature in Settings’ order', () => {
    expect(defaultCustomization().features.map((f) => f.feature)).toEqual(FEATURES);
    expect(onNames(defaultCustomization())).toEqual(['project_switcher']);
    expect(onNames(everything())).toEqual(allButZoom);
  });

  it('the zoom shell only once turned on, and kept on (ATM-1390)', () => {
    expect(featureOn(readCustomization({ pills: 'hidden' }), 'zoom_shell')).toBe(false);
    const turned = readCustomization({ features: [{ feature: 'zoom_shell', on: true }] });
    expect(onNames(turned)).toEqual(['reviews', 'zoom_shell', 'project_switcher']);
  });

  it('the project switcher (ATM-1415): on until turned off, and shown only under the zoom shell', () => {
    for (const kept of [{}, { pills: 'hidden' }, { features: [{ feature: 'inbox', on: true }] }])
      expect(switchOn(readCustomization(kept), 'project_switcher')).toBe(true);
    const off = readCustomization({ features: [{ feature: 'project_switcher', on: false }] });
    expect(switchOn(off, 'project_switcher')).toBe(false);
    expect(featureOn(defaultCustomization(), 'project_switcher')).toBe(false);
    expect(featureOn(withFeature(defaultCustomization(), 'zoom_shell', true), 'project_switcher')).toBe(true);
    expect(featureOn(withFeature(off, 'zoom_shell', true), 'project_switcher')).toBe(false);
  });

  it('read by name, the first entry for a feature; one unknown left out; missing ones off; none kept, on with anything else kept', () => {
    const read = readCustomization({
      features: [
        { feature: 'inbox', on: true },
        { feature: 'inbox', on: false },
        { feature: 'roadmap', on: true },
        { feature: 'dependencies', on: true },
        { feature: 'activity', on: 'yes' },
        'progress',
      ],
    });
    expect(onNames(read)).toEqual(['reviews', 'inbox', 'project_switcher']);
    expect(read.features.map((f) => f.feature)).toEqual(FEATURES);
    expect(onNames(readCustomization({ pills: 'hidden' }))).toEqual(allButZoom);
    expect(onNames(readCustomization({}))).toEqual(['project_switcher']);
    expect(onNames(readCustomization({ features: [{ feature: 'reviews', on: false }] }))).toEqual(['project_switcher']);
  });

  it('new projects’ review mode: read by name, else none; the chosen one only while Review is on', () => {
    expect(defaultCustomization().new_project_review).toBe('async');
    expect(newProjectReview(defaultCustomization())).toBe('none');
    for (const mode of ['none', 'async', 'blocker', 'batch'] as const)
      expect(readCustomization({ new_project_review: mode }).new_project_review).toBe(mode);
    expect(readCustomization({ new_project_review: 'weekly' }).new_project_review).toBe('async');
    expect(newProjectReview(readCustomization({ features: [] }))).toBe('async');
    const chosen = { ...everything(), new_project_review: 'blocker' as const };
    expect(newProjectReview(chosen)).toBe('blocker');
    expect(newProjectReview(withFeature(chosen, 'reviews', false))).toBe('none');
    expect(resetView(chosen, defaultCustomization()).new_project_review).toBe('blocker');
  });

  it('Live reviews is under Review: shown only with both on', () => {
    expect(featureOn(only('live_reviews'), 'live_reviews')).toBe(false);
    expect(featureOn(only('live_reviews', 'reviews'), 'live_reviews')).toBe(true);
  });

  it('a feature shows with its switch on and its group’s; what is always on has none', () => {
    expect(featureOn(only('activity'), 'activity')).toBe(false);
    expect(featureOn(only('activity', 'analysis'), 'activity')).toBe(true);
    expect(featureOn(only('analysis'), 'activity')).toBe(false);
    expect(featureOn(only('inbox'), 'inbox')).toBe(true);
    expect(featureOn(only(), null)).toBe(true);
    expect(switchOn(only('activity'), 'activity')).toBe(true);
  });

  it.each([
    ['project', 'kanban', null],
    ['project', 'list', null],
    ['project', 'graph', null],
    ['project', 'project', null],
    ['project', 'reviews', null],
    ['project', 'documents', null],
    ['project', 'agents', null],
    ['project', 'timeline', 'timeline'],
    ['project', 'inbox', 'inbox'],
    ['project', 'progress', 'progress'],
    ['all', 'projects', null],
    ['all', 'board', null],
    ['all', 'list', null],
    ['all', 'reviews', null],
    ['all', 'agents', null],
    ['all', 'timeline', 'timeline'],
    ['all', 'progress', 'progress'],
    ['project', 'roadmap', null],
  ] as const)('%s’s %s tab is %s’s', (page, tab, feature) => {
    expect(tabFeature(page, tab)).toBe(feature);
  });

  it('a view as shown leaves out the tabs of features off, and shows the always-shown tab, even one saved hidden', () => {
    const c = {
      ...only(),
      project_view: view([
        ['kanban', false],
        ['list', true],
        ['inbox', true],
      ]),
    };
    expect(availableView(c, 'project', c.project_view)).toEqual(
      view([
        ['kanban', true],
        ['list', true],
      ]),
    );
    expect(availableView(only('inbox'), 'project', c.project_view)).toEqual(
      view([
        ['kanban', true],
        ['list', true],
        ['inbox', true],
      ]),
    );
    const all = view<string>([
      ['timeline', true],
      ['projects', false],
    ]);
    expect(availableView(only(), 'all', all)).toEqual(view([['projects', true]]));
    const moved = view<string>([
      ['list', true],
      ['kanban', true],
    ]);
    expect(availableView(only(), 'project', moved)).toEqual(moved);
  });

  it('a project’s Kanban and All Projects’ Overview are always shown, and nothing else', () => {
    expect([alwaysShown('project', 'kanban'), alwaysShown('all', 'projects')]).toEqual([true, true]);
    expect([alwaysShown('project', 'list'), alwaysShown('all', 'board'), alwaysShown('project', 'projects')]).toEqual([
      false,
      false,
      false,
    ]);
  });

  it('switched on, its tabs, and its group’s whose switches are on, are ticked in View; off, nothing else changes', () => {
    const c = only('progress');
    const on = withFeatureSwitched(c, 'analysis', true);
    expect(onNames(on)).toEqual(['analysis', 'progress']);
    expect(shownTabs(on.project_view)).toEqual(['kanban', 'progress']);
    expect(shownTabs(on.all_projects_view)).toEqual(['projects', 'progress']);
    const inbox = withFeatureSwitched(only(), 'inbox', true);
    expect(shownTabs(inbox.project_view)).toEqual(['kanban', 'inbox']);
    const off = withFeatureSwitched(on, 'analysis', false);
    expect(onNames(off)).toEqual(['progress']);
    expect(off.project_view).toEqual(on.project_view);
    expect(withFeature(c, 'progress', false).project_view).toBe(c.project_view);
  });

  it('a visited tab kept turns its feature and its group on; a tab that is only a tab, none', () => {
    const kept = withTabKept(only(), 'project', 'progress');
    expect(onNames(kept)).toEqual(['analysis', 'progress']);
    expect(shownTabs(kept.project_view)).toEqual(['kanban', 'progress']);
    const graph = withTabKept(only(), 'project', 'graph');
    expect(onNames(graph)).toEqual([]);
    expect(shownTabs(graph.project_view)).toEqual(['kanban', 'graph']);
    expect(onNames(withTabKept(only(), 'all', 'projects'))).toEqual([]);
  });

  it('the Components chip only with Components on', () => {
    const c = { ...everything() };
    expect(availableChips(withFeature(c, 'components', false)).map((x) => x.chip)).not.toContain('components');
    expect(availableChips(c).map((x) => x.chip)).toContain('components');
  });

  it('View’s resets take the views, chips and pills, never the features', () => {
    expect(resetView(only('inbox'), everything())).toEqual({ ...everything(), features: only('inbox').features });
  });

  it('Header and tabs’ Show all shows every tab, and nothing else', () => {
    const c = { ...only('inbox'), pills: 'hidden' as const };
    const all = everything();
    expect(withEveryTab(c)).toEqual({ ...c, project_view: all.project_view, all_projects_view: all.all_projects_view });
  });

  it('its Reset takes the tabs and the pills back to a new user’s, and nothing else', () => {
    const c = everything();
    const to = defaultCustomization();
    expect(withDefaultTabsAndPills(c)).toEqual({
      ...c,
      project_view: to.project_view,
      all_projects_view: to.all_projects_view,
      pills: to.pills,
    });
  });
});

describe('readCustomization', () => {
  it('what isn’t a customization is the defaults', () => {
    for (const value of [null, undefined, 'x', 3, [], {}])
      expect(readCustomization(value)).toEqual(defaultCustomization());
  });

  it('a saved one as it was; a field it doesn’t have (an earlier build’s project views) left out', () => {
    const saved: Customization = { ...everything(), timeline_strip: false };
    expect(readCustomization(JSON.parse(JSON.stringify(saved)))).toEqual(saved);
    expect(readCustomization({ ...saved, project_views: { default: {} } })).toEqual(saved);
  });

  it('an unknown tab (a newer atm’s, or one gone) left out, one missing added hidden at the end, a repeat ignored', () => {
    const read = readCustomization({
      project_view: [
        { tab: 'list', shown: true },
        { tab: 'roadmap', shown: true },
        { tab: 'list', shown: false },
        { tab: 'kanban', shown: false },
        { tab: 'graph' },
        'inbox',
      ],
    });
    expect(read.project_view.slice(0, 2)).toEqual(
      view([
        ['list', true],
        ['kanban', false],
      ]),
    );
    expect(tabs(read.project_view)).toEqual([
      'list',
      'kanban',
      ...PROJECT_TABS.filter((t) => t !== 'list' && t !== 'kanban'),
    ]);
    expect(shownTabs(read.project_view)).toEqual(['list']);
  });

  it('the chips: a newer atm’s left out, a repeat ignored, an entry without a look it knows left out, one missing added hidden as text', () => {
    const read = readCustomization({
      card_chips: [
        { chip: 'estimate', shown: true, look: 'text' },
        { chip: 'labels', shown: true, look: 'color' },
        { chip: 'labels', shown: false, look: 'text' },
        { chip: 'kind', shown: true, look: 'icon' },
        { chip: 'priority', shown: true },
        'components',
      ],
    });
    expect(read.card_chips).toEqual([
      { chip: 'labels', shown: true, look: 'color' },
      { chip: 'priority', shown: false, look: 'text' },
      { chip: 'kind', shown: false, look: 'text' },
      { chip: 'components', shown: false, look: 'text' },
    ]);
  });

  it('chips showing none are a choice, kept; chips that aren’t a list are the defaults’', () => {
    const none = CARD_CHIPS.map((chip) => ({ chip, shown: false, look: 'color' }));
    expect(readCustomization({ card_chips: none }).card_chips).toEqual(none);
    expect(readCustomization({ card_chips: { priority: 'text' } }).card_chips).toEqual(
      defaultCustomization().card_chips,
    );
  });

  it('the pills by name; a name this build doesn’t have, or not a name, basic', () => {
    for (const pills of PILL_STYLES) expect(readCustomization({ pills }).pills).toBe(pills);
    for (const pills of ['floating', true, null, { style: 'hidden' }])
      expect(readCustomization({ pills }).pills).toBe('basic');
  });

  it('a view showing nothing, or not a view, is its default; a strip that isn’t a boolean is off', () => {
    const read = readCustomization({
      project_view: [{ tab: 'kanban', shown: false }],
      all_projects_view: 'all',
      timeline_strip: 'yes',
    });
    expect(read).toEqual({ ...defaultCustomization(), features: everything().features });
  });

  it('the keys the user changed, each once per family; an entry that isn’t one left out (ATM-1324)', () => {
    const read = readCustomization({
      keys: [
        { action: 'close_tab', platform: 'mac', key: 'CmdOrCtrl+E' },
        { action: 'reload', platform: 'others', key: null },
        { action: 'close_tab', platform: 'mac', key: 'CmdOrCtrl+X' },
        { action: 'find', platform: 'windows', key: 'Ctrl+G' },
        { action: 3, platform: 'mac', key: 'Q' },
        { action: 'help', platform: 'mac', key: 7 },
        { action: 'help', platform: 'mac' },
        'close_tab',
      ],
    }).keys;
    expect(read).toEqual([
      { action: 'close_tab', platform: 'mac', key: 'CmdOrCtrl+E' },
      { action: 'reload', platform: 'others', key: null },
    ]);
    expect(readCustomization({ keys: 'close_tab' }).keys).toEqual([]);
    expect(readCustomization({}).keys).toEqual([]);
  });

  it('this machine’s keys: a Mac’s, or those of Windows and Linux', () => {
    const c = readCustomization({
      keys: [
        { action: 'close_tab', platform: 'mac', key: 'CmdOrCtrl+E' },
        { action: 'reload', platform: 'others', key: null },
      ],
    });
    expect(keysOn(c, true)).toEqual([{ action: 'close_tab', platform: 'mac', key: 'CmdOrCtrl+E' }]);
    expect(keysOn(c, false)).toEqual([{ action: 'reload', platform: 'others', key: null }]);
  });
});

describe('a page’s view', () => {
  it('viewFor and withView name each page’s', () => {
    const c = defaultCustomization();
    const next = view([['list', true]]);
    expect(viewFor(c, 'project')).toBe(c.project_view);
    expect(viewFor(c, 'all')).toBe(c.all_projects_view);
    expect(withView(c, 'project', next).project_view).toBe(next);
    expect(withView(c, 'all', next).all_projects_view).toBe(next);
  });
});

describe('a view’s changes', () => {
  const v = view([
    ['a', true],
    ['b', false],
    ['c', true],
  ]);

  it('toggle shows or hides a tab, but never the last one shown', () => {
    expect(toggle(v, 'b', true)).toEqual(
      view([
        ['a', true],
        ['b', true],
        ['c', true],
      ]),
    );
    expect(toggle(v, 'a', false)).toEqual(
      view([
        ['a', false],
        ['b', false],
        ['c', true],
      ]),
    );
    const one = view([
      ['a', false],
      ['b', true],
    ]);
    expect(toggle(one, 'b', false)).toEqual(one);
    expect(isLastShown(one, 'b')).toBe(true);
    expect(isLastShown(one, 'a')).toBe(false);
    expect(isLastShown(v, 'a')).toBe(false);
  });

  it('setShown shows or hides a tab whatever the others are: the cards’ chips may show none', () => {
    const one = view([
      ['a', false],
      ['b', true],
    ]);
    expect(setShown(one, 'b', false)).toEqual(
      view([
        ['a', false],
        ['b', false],
      ]),
    );
    expect(setShown(one, 'a', true)).toEqual(
      view([
        ['a', true],
        ['b', true],
      ]),
    );
  });

  it('move by a step, kept within the view; an unknown tab moves nothing', () => {
    expect(tabs(move(v, 'b', -1))).toEqual(['b', 'a', 'c']);
    expect(tabs(move(v, 'b', 1))).toEqual(['a', 'c', 'b']);
    expect(tabs(move(v, 'a', -1))).toEqual(['a', 'b', 'c']);
    expect(tabs(move(v, 'c', 5))).toEqual(['a', 'b', 'c']);
    expect(tabs(move(v, 'x' as never, 1))).toEqual(['a', 'b', 'c']);
  });

  it('firstProjectTab: the first tab the project view shows, a feature turned off left out (ATM-1122)', () => {
    const c = readCustomization({
      project_view: [
        { tab: 'inbox', shown: false },
        { tab: 'timeline', shown: true },
        { tab: 'list', shown: true },
      ],
    });
    expect(firstProjectTab(c)).toBe('timeline');
    expect(firstProjectTab(everything())).toBe(PROJECT_TABS[0]);
    expect(firstProjectTab(withFeature(c, tabFeature('project', 'timeline')!, false))).toBe('list');
  });

  it('shownProjectTabs: the tabs the project view shows, a feature turned off left out (ATM-1074)', () => {
    const c = readCustomization({
      project_view: [
        { tab: 'inbox', shown: false },
        { tab: 'timeline', shown: true },
        { tab: 'list', shown: true },
      ],
    });
    expect(shownProjectTabs(c)).toContain('timeline');
    expect(shownProjectTabs(c)).toContain('list');
    expect(shownProjectTabs(c)).not.toContain('inbox');
    expect(shownProjectTabs(withFeature(c, tabFeature('project', 'timeline')!, false))).not.toContain('timeline');
    expect(shownProjectTabs(everything())).toEqual([...PROJECT_TABS]);
  });

  it('shownOr: the tab when shown, else the first shown', () => {
    expect(shownOr(v, 'c')).toBe('c');
    expect(shownOr(v, 'b')).toBe('a');
    expect(shownOr(v, null)).toBe('a');
    expect(shownOr(view([['a', false]]), null)).toBe('a');
  });

  it('a page’s row: the tabs shown, then the current one when hidden, visiting', () => {
    expect(rowOf(v, 'c')).toEqual({ tabs: ['a', 'c'], visiting: null });
    expect(rowOf(v, 'b')).toEqual({ tabs: ['a', 'c', 'b'], visiting: 'b' });
  });
});

describe('Add to my tabs', () => {
  it('shows the tab after the tabs shown, in the project view or All Projects’', () => {
    const c = defaultCustomization();
    const next = addTab(c, 'project', 'inbox');
    expect(shownTabs(next.project_view)).toEqual(['kanban', 'inbox']);
    expect(tabs(next.project_view)).toHaveLength(PROJECT_TABS.length);
    expect(next.all_projects_view).toBe(c.all_projects_view);
    expect(shownTabs(addTab(c, 'all', 'board').all_projects_view)).toEqual(['projects', 'board']);
  });

  it('after the last tab shown, wherever it is', () => {
    const c = {
      ...defaultCustomization(),
      all_projects_view: view([
        ['board', false],
        ['projects', false],
        ['list', true],
      ]),
    };
    expect(tabs(addTab(c as Customization, 'all', 'board').all_projects_view)).toEqual(['projects', 'list', 'board']);
  });
});

describe('the cards’ chips’ changes', () => {
  const chips: CardChip[] = [
    { chip: 'priority', shown: true, look: 'text' },
    { chip: 'kind', shown: false, look: 'color' },
    { chip: 'labels', shown: true, look: 'color' },
    { chip: 'components', shown: false, look: 'text' },
  ];

  it('as a list’s rows and back: moved and shown as the rows say, each keeping its look', () => {
    const rows = chipRows(chips);
    expect(rows).toEqual(
      view([
        ['priority', true],
        ['kind', false],
        ['labels', true],
        ['components', false],
      ]),
    );
    const next = withChipRows(chips, setShown(move(rows, 'kind', -1), 'kind', true));
    expect(next).toEqual([
      { chip: 'kind', shown: true, look: 'color' },
      { chip: 'priority', shown: true, look: 'text' },
      { chip: 'labels', shown: true, look: 'color' },
      { chip: 'components', shown: false, look: 'text' },
    ]);
    expect(withChipRows(chips, [{ tab: 'estimate' as never, shown: true }])).toEqual([]);
  });

  it('withLook: one chip as text or color, the others as they were', () => {
    expect(showing(withLook(chips, 'priority', 'color'))).toEqual(['priority:color', 'labels:color']);
    expect(showing(withLook(chips, 'labels', 'text'))).toEqual(['priority:text', 'labels:text']);
    expect(withLook(chips, 'kind', 'text')[1]).toEqual({ chip: 'kind', shown: false, look: 'text' });
  });
});
