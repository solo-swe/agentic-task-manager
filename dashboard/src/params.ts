import type { ParamMatcher } from '@sveltejs/kit/params';

export const PROJECT_TABS = [
  'project',
  'inbox',
  'kanban',
  'list',
  'graph',
  'timeline',
  'reviews',
  'documents',
  'progress',
  'agents',
];
export const OVERVIEW_PATHS = ['board', 'list', 'progress', 'agents', 'timeline', 'reviews'];
/** A review page's sub-tabs after its path (ATM-697: /projects/<id>/reviews/<CR>/[section=section]); the Overview is
 * the review's own path (lib/address.ts REVIEW_SECTIONS) */
export const REVIEW_SECTION_PATHS = ['diffs', 'comments'];
/** The Settings page's sections (docs/settings-page-design.md §3), in the order its list has them */
export const SETTINGS_SECTIONS = [
  'look',
  'documents',
  'tabs',
  'sidebar',
  'features',
  'keys',
  'general',
  'about',
] as const;

function oneOf(name: string, values: readonly string[]): ParamMatcher<string> {
  return {
    '~standard': {
      version: 1,
      vendor: 'atm',
      validate: (value) =>
        typeof value === 'string' && values.includes(value) ? { value } : { issues: [{ message: `not a ${name}` }] },
    },
  };
}

export const params = {
  view: oneOf('project tab', PROJECT_TABS),
  overview: oneOf('overview tab', OVERVIEW_PATHS),
  section: oneOf('review sub-tab', REVIEW_SECTION_PATHS),
  settings: oneOf('settings section', SETTINGS_SECTIONS),
};
