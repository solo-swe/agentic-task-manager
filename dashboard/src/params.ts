// The route parameters with a fixed set of values (T-429): a project's tab (/projects/<id>/[tab=view]) and the All
// projects page's paths but the project cards, which are /projects ([tab=overview]: /board, /progress, /agents,
// /timeline, /reviews, /list).
// SvelteKit takes each as a Standard Schema of the parameter's text. SvelteKit's build loads this module on its own,
// so it imports nothing: the lists are lib/tabs.ts VIEWS and lib/address.ts OVERVIEW_PATHS, which
// tests/unit/address.test.ts checks them against.
import type { ParamMatcher } from '@sveltejs/kit/params';

export const PROJECT_TABS = [
  'project',
  'inbox',
  'kanban',
  'list',
  'graph',
  'reviews',
  'documents',
  'progress',
  'agents',
  'timeline',
];
export const OVERVIEW_PATHS = ['board', 'list', 'progress', 'agents', 'timeline', 'reviews'];
/** A review page's sub-tabs after its path (ATM-697: /projects/<id>/reviews/<CR>/[section=section]); the Overview is
 * the review's own path (lib/address.ts REVIEW_SECTIONS) */
export const REVIEW_SECTION_PATHS = ['diffs', 'comments'];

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
};
