import { describe, expect, it } from 'vitest';
import { SETTINGS_SECTIONS } from '../../src/lib/address';
import { ALL_TAB_FEATURE, FEATURES, PROJECT_TAB_FEATURE } from '../../src/lib/customization';
import {
  FEATURE_GROUPS,
  featureGroupsFor,
  featureIcon,
  SECTION_LABELS,
  sectionsMatching,
} from '../../src/lib/settings-sections';
import { tabEntry } from '../../src/lib/tabs';

describe('sectionsMatching', () => {
  it('every section for no search', () => {
    expect(sectionsMatching('')).toEqual([...SETTINGS_SECTIONS]);
    expect(sectionsMatching('   ')).toEqual([...SETTINGS_SECTIONS]);
  });

  it.each([
    ['look', ['look']],
    ['THEME', ['look']],
    ['dark', ['look']],
    ['text size', ['documents']],
    ['chips', ['look']],
    ['task cards', ['look']],
    ['omniboard', ['tabs']],
    ['dependencies', ['tabs']],
    ['header', ['tabs']],
    ['pills', ['tabs']],
    ['live reviews', ['features']],
    ['stripe', ['sidebar']],
    ['grouped', ['sidebar']],
    ['sidebar', ['sidebar', 'keys']],
    ['shortcuts', ['keys']],
    ['reopen closed tab', ['keys']],
    ['documents', ['documents', 'tabs']],
    ['auto-refresh', ['general']],
    ['icon', ['general']],
    ['notifications', ['general']],
    ['version', ['about']],
    ['nothing like this', []],
  ])('%s finds %j', (query, sections) => {
    expect(sectionsMatching(query)).toEqual(sections);
  });

  it('names every section', () => {
    expect(Object.keys(SECTION_LABELS)).toEqual([...SETTINGS_SECTIONS]);
  });
});

describe('the Features section’s groups', () => {
  it('list every feature once, a group’s own switch at its head', () => {
    const listed = FEATURE_GROUPS.flatMap((g) => [...(g.switch ? [g.switch] : []), ...g.rows.map((r) => r.feature)]);
    expect([...listed].sort()).toEqual([...FEATURES].sort());
    expect(new Set(listed).size).toBe(listed.length);
  });

  it('Sprints, Releases and Forecasts are still to come; Code reviews lists two more', () => {
    const soon = FEATURE_GROUPS.flatMap((g) => g.rows.filter((r) => r.soon).map((r) => r.feature));
    expect(soon).toEqual(['sprints', 'releases', 'forecasts']);
    expect(FEATURE_GROUPS.find((g) => g.id === 'reviews')?.coming?.map((c) => c.label)).toEqual([
      'Review metrics',
      'Agent reviews',
    ]);
  });

  it('a row’s icon is its tab’s, as the tab bars draw it; its own only for a feature without a tab', () => {
    const row = (feature: string) => FEATURE_GROUPS.flatMap((g) => g.rows).find((r) => r.feature === feature)!;
    expect(featureIcon(row('progress'))).toBe(tabEntry('project', 'progress').icon);
    expect(featureIcon(row('live_reviews'))).toBe('radio');
    for (const r of FEATURE_GROUPS.flatMap((g) => g.rows)) {
      expect(featureIcon(r), r.feature).toBeTruthy();
      const hasTab = [...Object.values(PROJECT_TAB_FEATURE), ...Object.values(ALL_TAB_FEATURE)].includes(r.feature);
      if (hasTab) expect(r.icon, r.feature).toBeUndefined();
    }
  });

  it('the app’s zoom shell group, its switch the zoom shell’s, the project switcher under it, in the app only (ATM-1390, ATM-1415)', () => {
    const ids = (app: boolean) => featureGroupsFor(app).map((g) => g.id);
    expect(ids(true)).toEqual(FEATURE_GROUPS.map((g) => g.id));
    expect(ids(true).at(-1)).toBe('app-shell');
    expect(ids(false)).toEqual(FEATURE_GROUPS.map((g) => g.id).filter((id) => id !== 'app-shell'));
    const shell = featureGroupsFor(true).at(-1)!;
    expect(shell.switch).toBe('zoom_shell');
    expect(shell.rows.map((r) => r.feature)).toEqual(['project_switcher']);
  });

  it('a feature without a tab and without an icon is a mistake the page shows at once', () => {
    expect(() => featureIcon({ feature: 'sprints', label: 'Sprints', detail: '' })).toThrow(/no tab/);
  });
});
