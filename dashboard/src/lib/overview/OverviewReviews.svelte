<script lang="ts">
  import { page as router } from '$app/state';
  import { onDestroy, untrack } from 'svelte';
  import { addressOf, reviewPageOf, reviewProjectsOf, withReviewProjects } from '../address';
  import { inApp } from '../api/http';
  import type { ProjectEntry } from '../load';
  import { currentAddress, navigate } from '../navigation';
  import { loadReviews } from '../review-data';
  import { latest } from '../latest';
  import { keepFilter, keptFilter } from '../review-filter';
  import { learnReviews } from '../reviews/known.svelte';
  import { mergeProjectReviews } from '../reviews/page';
  import ReviewList from '../reviews/ReviewList.svelte';
  import ReviewProjects from './ReviewProjects.svelte';
  import type { ListQuery, ReviewEntry } from '../reviews/types';
  import { tabActions } from '../tab-actions';
  import { dashboard } from '../state.svelte';

  let { projects }: { projects: ProjectEntry[] } = $props();

  const present = $derived(projects.filter((p) => !p.missing));
  const chosen = $derived(
    reviewProjectsOf(
      addressOf(router.url),
      present.map((p) => p.id),
    ),
  );
  const listed = $derived(chosen.length ? present.filter((p) => chosen.includes(p.id)) : present);
  const choose = (ids: string[]) => navigate(withReviewProjects(currentAddress(), ids));

  const KEPT = '__overview';
  let query = $state<ListQuery>(keptFilter(KEPT));
  function chooseQuery(next: ListQuery) {
    query = next;
    keepFilter(KEPT, next);
  }

  let entries = $state.raw<ReviewEntry[]>([]);
  let loading = $state(false);
  let problem = $state<string | null>(null);
  let shownText = '';
  const loads = latest();

  async function load() {
    const ask = loads.ask();
    const from = listed;
    loading = !entries.length;
    const answers = await Promise.all(
      from.map((p) =>
        loadReviews(p.id, query).then(
          (list) => ({ project: { id: p.id, name: p.name }, entries: list.reviews }),
          () => null,
        ),
      ),
    );
    ask.done();
    for (const a of answers)
      if (a)
        learnReviews(
          a.project.id,
          a.entries.map((e) => e.review),
        );
    if (!ask.current()) return;
    loading = false;
    const failed = from.filter((_, i) => !answers[i]).map((p) => p.name);
    problem = failed.length ? `Couldn't read the reviews of ${failed.join(', ')}.` : null;
    const merged = mergeProjectReviews(answers.filter((a) => a !== null));
    const text = JSON.stringify(merged);
    if (text !== shownText) {
      shownText = text;
      entries = merged;
    }
  }

  const asking = $derived(JSON.stringify([query, listed.map((p) => p.id)]));
  $effect(() => {
    void asking;
    untrack(() => void load());
  });
  const timer = setInterval(() => {
    if (document.visibilityState === 'visible') void load();
  }, 10_000);
  onDestroy(() => clearInterval(timer));

  const pageOf = (entry: ReviewEntry | undefined, reference: string) =>
    reviewPageOf(currentAddress(), entry?.project?.id ?? '', reference);

  function open(reference: string, newTab: boolean, entry?: ReviewEntry) {
    if (!entry?.project) return;
    const address = pageOf(entry, reference);
    if (newTab && inApp) tabActions().open(address);
    else if (newTab) window.open(address, '_blank', 'noopener');
    else navigate(address);
  }
</script>

<!-- The project filter, beside the search in the title bar (docs/sidebar-overhaul-design.md §2.5, §6) -->
{#snippet projectsFilter()}
  <ReviewProjects projects={present} {chosen} onchoose={choose} />
{/snippet}

<div class="overview-reviews" id="overview-reviews">
  <!-- A project that couldn't answer is named here, above the others' reviews (ReviewList's own problem shows instead of
       its rows) -->
  {#if problem}<p class="overview-reviews-problem" role="alert">{problem}</p>{/if}
  <ReviewList
    {entries}
    {query}
    {loading}
    href={(reference, entry) => pageOf(entry, reference)}
    onquery={chooseQuery}
    onopen={open}
    searchAside={present.length > 1 ? projectsFilter : undefined}
    ownSearch={dashboard.zoomShell}
  />
</div>

<style>
  .overview-reviews {
    display: flex;
    flex-direction: column;
  }
  .overview-reviews-problem {
    margin: var(--space-6) var(--space-6) 0;
    color: var(--text-muted);
  }
</style>
