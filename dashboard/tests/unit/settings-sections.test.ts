import { describe, expect, it } from 'vitest';
import { SETTINGS_SECTIONS } from '../../src/lib/address';
import { ALL_TAB_FEATURE, FEATURES, PROJECT_TAB_FEATURE } from '../../src/lib/customization';
import { FEATURE_GROUPS, featureIcon, SECTION_LABELS, sectionsMatching } from '../../src/lib/settings-sections';
import { tabEntry } from '../../src/lib/tabs';

// The Settings page's sections and its search (lib/settings-sections.ts, ATM-964)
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
    // A tab is shown or hidden in Tabs, by the name its tab bar gives it
    ['omniboard', ['tabs']],
    ['dependencies', ['tabs']],
    // The header's pills are a part of the same section
    ['header', ['tabs']],
    ['pills', ['tabs']],
    ['live reviews', ['features']],
    // What the sidebar shows (ATM-1091)
    ['stripe', ['sidebar']],
    ['grouped', ['sidebar']],
    ['sidebar', ['sidebar']],
    // A row's name in two sections finds both, in their order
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
    // Every row drawn; one with a tab never has an icon of its own, which would drift from the tab's
    for (const r of FEATURE_GROUPS.flatMap((g) => g.rows)) {
      expect(featureIcon(r), r.feature).toBeTruthy();
      const hasTab = [...Object.values(PROJECT_TAB_FEATURE), ...Object.values(ALL_TAB_FEATURE)].includes(r.feature);
      if (hasTab) expect(r.icon, r.feature).toBeUndefined();
    }
  });

  it('a feature without a tab and without an icon is a mistake the page shows at once', () => {
    expect(() => featureIcon({ feature: 'sprints', label: 'Sprints', detail: '' })).toThrow(/no tab/);
  });
});
