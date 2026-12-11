import { describe, expect, it } from 'vitest';
import {
  addTab,
  CARD_CHIPS,
  chipRows,
  defaultCustomization,
  everything,
  isLastShown,
  move,
  moveBefore,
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
  type CardChip,
  type Customization,
  type ViewTab,
} from '../../src/lib/customization';
import { ALL_TABS, PROJECT_TABS } from '../../src/lib/tabs';

// The user's customization (lib/customization.ts, ATM-903, ATM-905): read as atm reads it, and the changes Settings
// makes

const view = <T extends string>(entries: [T, boolean][]): ViewTab<T>[] =>
  entries.map(([tab, shown]) => ({ tab, shown }));
const tabs = (v: readonly ViewTab[]) => v.map((t) => t.tab);
/** The chips as `name:look`, those shown only */
const showing = (chips: readonly CardChip[]) => shownChips(chips).map((c) => `${c.chip}:${c.look}`);

describe('the defaults and Show everything', () => {
  it('a new user’s: Kanban only, Overview only, no strip, every tab listed in its order', () => {
    const c = defaultCustomization();
    expect(shownTabs(c.project_view)).toEqual(['kanban']);
    expect(shownTabs(c.all_projects_view)).toEqual(['projects']);
    expect(tabs(c.project_view)).toEqual(PROJECT_TABS);
    expect(tabs(c.all_projects_view)).toEqual(ALL_TABS);
    expect(c.timeline_strip).toBe(false);
    // Cards: the priority only, as text; every chip listed in its order
    expect(showing(c.card_chips)).toEqual(['priority:text']);
    expect(c.card_chips.map((x) => x.chip)).toEqual(CARD_CHIPS);
    // The pills plain information, not buttons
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
    expect(read).toEqual(defaultCustomization());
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

  it('moveBefore another tab, or to the end; onto itself or unknown, nothing moves', () => {
    expect(tabs(moveBefore(v, 'c', 'a'))).toEqual(['c', 'a', 'b']);
    expect(tabs(moveBefore(v, 'a', 'c'))).toEqual(['b', 'a', 'c']);
    expect(tabs(moveBefore(v, 'a', null))).toEqual(['b', 'c', 'a']);
    expect(tabs(moveBefore(v, 'a', 'x' as never))).toEqual(['b', 'c', 'a']);
    expect(tabs(moveBefore(v, 'b', 'b'))).toEqual(['a', 'b', 'c']);
    expect(tabs(moveBefore(v, 'x' as never, 'a'))).toEqual(['a', 'b', 'c']);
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
    const next = withChipRows(chips, setShown(moveBefore(rows, 'kind', 'priority'), 'kind', true));
    expect(next).toEqual([
      { chip: 'kind', shown: true, look: 'color' },
      { chip: 'priority', shown: true, look: 'text' },
      { chip: 'labels', shown: true, look: 'color' },
      { chip: 'components', shown: false, look: 'text' },
    ]);
    // A row naming no chip adds none
    expect(withChipRows(chips, [{ tab: 'estimate' as never, shown: true }])).toEqual([]);
  });

  it('withLook: one chip as text or color, the others as they were', () => {
    expect(showing(withLook(chips, 'priority', 'color'))).toEqual(['priority:color', 'labels:color']);
    expect(showing(withLook(chips, 'labels', 'text'))).toEqual(['priority:text', 'labels:text']);
    expect(withLook(chips, 'kind', 'text')[1]).toEqual({ chip: 'kind', shown: false, look: 'text' });
  });
});
