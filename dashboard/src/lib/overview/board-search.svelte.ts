import { boardOf, BOARD_COLUMNS, type BoardMatch } from '../allboard';
import { inApp } from '../api/http';
import { searchProjects, type ProjectEntry } from '../load';
import { remoteWorkspaces, searchWorkspace } from '../remote-views';
import { dashboard } from '../state.svelte';

export const SEARCH_PAUSE_MS = 300;

/** The search's matches for the cards of `projects()`, kept current while the calling component lives: null while
 * nothing is searched */
export function boardSearch(projects: () => readonly ProjectEntry[]): { readonly match: BoardMatch } {
  let match = $state<BoardMatch>(null);
  const cards = $derived(
    projects()
      .flatMap((p) =>
        BOARD_COLUMNS.flatMap(
          ({ id }) => boardOf(p, dashboard.boardScope)?.[id].cards.map((card) => `${p.id}/${card.id}`) ?? [],
        ),
      )
      .join(' '),
  );
  $effect(() => {
    const query = dashboard.boardQuery.trim();
    void cards;
    if (!query) {
      match = null;
      return;
    }
    let current = true;
    const timer = setTimeout(
      () =>
        (inApp ? searchWorkspace(query, remoteWorkspaces(projects())) : searchProjects(query))
          .then((found) => current && (match = found))
          .catch((e) => console.error('Searching the projects failed:', e)),
      SEARCH_PAUSE_MS,
    );
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });
  return {
    get match() {
      return match;
    },
  };
}
