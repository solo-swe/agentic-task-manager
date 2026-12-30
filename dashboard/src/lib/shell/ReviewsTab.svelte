<script lang="ts">
  import { page as router } from '$app/state';
  import { onDestroy, untrack, type Snippet } from 'svelte';
  import InTitleBar from './InTitleBar.svelte';
  import {
    UNSAVED_LIVE,
    addressOf,
    reviewListOf,
    reviewOf,
    taskPageAddress,
    withReview,
    withReviewList,
  } from '../address';
  import { followReview, watchWorkingCopy } from '../api/changes';
  import { inApp, v1FileUrl } from '../api/http';
  import { setWindowTitle } from '../api/shell';
  import { featureOn, shownProjectTabs } from '../customization';
  import { customization } from '../customization.svelte';
  import { reviewsHome } from '../tabs';
  import {
    addComment,
    addDraft,
    closeReview,
    editComment,
    pokeReview,
    removeDraft,
    reopenReview,
    openReview,
    replyTo,
    resolveComment,
    setReviewBaseline,
    skipReviewTasks,
    submitDecision,
    updateDraft,
    type ChangeResult,
  } from '../api/review-changes';
  import type { NewComment } from '$generated/api';
  import { ownKey } from '../keys';
  import { latest } from '../latest';
  import { backEntry, currentAddress, goBack, navigate } from '../navigation';
  import { placeName } from '../places';
  import { projectText } from '../project-documents';
  import {
    LIVE_MS,
    isViewed,
    loadLineAnnotations,
    loadReview,
    loadReviewFiles,
    loadReviews,
    loadUnsavedLive,
    revisionDocuments,
    toggleViewed,
    viewedKeys,
    withPatches,
  } from '../review-data';
  import { isEmptyQuery, keepFilter, keptFilter, queryFrom } from '../review-filter';
  import type { TaskLinks } from '../compmd';
  import type { LineLinks } from '../reviews/annotations';
  import { learnReviews, learnUnreadable } from '../reviews/known.svelte';
  import ReviewList from '../reviews/ReviewList.svelte';
  import ReviewPage from '../reviews/ReviewPage.svelte';
  import { optimistic, reviewChangeOf, reviewTitle, withChange, withResolved } from '../reviews/page';
  import type { ReviewPage as ReviewPageAnswer, UnreadableReview, ViewFile } from '$generated/api';
  import { NO_QUERY, type ListQuery, type ReviewEntry } from '../reviews/types';
  import { anyHeld, heldTotal, heldWords, holdRead, type HeldRead } from '../reviews/updates';
  import { reviewWindow } from '../reviews/window.svelte';
  import { withTask } from '../routes';
  import { tabActions } from '../tab-actions';
  import { appTabs } from '../app-tabs.svelte';
  import { withView } from '../tabs';
  import { dashboard } from '../state.svelte';

  const project = $derived(dashboard.projectId);
  const at = $derived(reviewOf(addressOf(router.url)));
  const unsaved = $derived(at.review === UNSAVED_LIVE);

  let query = $state<ListQuery>({ ...NO_QUERY });
  const listNamed = $derived(at.review ? null : reviewListOf(addressOf(router.url)));
  $effect.pre(() => {
    const id = project;
    const named = listNamed;
    const reviewing = !!at.review;
    untrack(() => {
      if (!id || reviewing) return;
      const next = named ? queryFrom(named) : keptFilter(id);
      if (JSON.stringify(next) !== JSON.stringify(query)) query = next;
      if (!named && !isEmptyQuery(next)) navigate(withReviewList(currentAddress(), next), { replace: true });
    });
  });
  function chooseQuery(next: ListQuery) {
    const typed = !!query.q && !!next.q && JSON.stringify({ ...next, q: '' }) === JSON.stringify({ ...query, q: '' });
    query = next;
    if (project) keepFilter(project, next);
    navigate(withReviewList(currentAddress(), next), { replace: typed });
  }
  let entries = $state.raw<ReviewEntry[]>([]);
  let unreadable = $state.raw<UnreadableReview[]>([]);
  let shown = $state.raw<ReviewPageAnswer | null>(null);
  const tab = $derived(inApp ? appTabs.active : undefined);
  let loading = $state(false);
  let busy = $state(false);
  let problem = $state<string | null>(null);
  let viewed = $state.raw<string[]>(viewedKeys());
  let choices = $state.raw<ReviewEntry[]>([]);

  let shownText = '';
  let held = $state.raw<HeldRead | null>(null);
  let toastClosed = $state(false);
  let entriesText = '';

  const SAY_WAITING_AFTER = 2;
  let waited = $state(0);
  const waiting = $derived(!!at.review && !shown && !problem);
  const waitedNote = $derived(` still reading it, ${waited} s`);
  $effect(() => {
    waited = 0;
    if (!waiting) return;
    const tick = setInterval(() => waited++, 1000);
    return () => clearInterval(tick);
  });

  const loads = latest();
  async function load(now = false) {
    const id = project;
    if (!id) return;
    const ask = loads.ask();
    if (!at.review) loading = !entries.length;
    try {
      if (at.review) {
        const page = unsaved
          ? await loadUnsavedLive(id, at.base)
          : await loadReview(id, at.review, at.round, at.against);
        if (!unsaved) learnReviews(id, [page.review]);
        const text = JSON.stringify(page);
        if (ask.current() && text !== shownText) {
          shownText = text;
          const kept = !now && shown ? holdRead(shown, page) : null;
          if (kept && anyHeld(kept.counts)) {
            if (heldTotal(kept.counts) !== (held ? heldTotal(held.counts) : 0)) toastClosed = false;
            [shown, held] = [kept.shown, kept];
          } else [shown, held] = [page, null];
          choices = [];
        }
      } else {
        const listed = await loadReviews(id, query);
        learnReviews(
          id,
          listed.reviews.map((e) => e.review),
        );
        learnUnreadable(id, listed.unreadable ?? []);
        const text = JSON.stringify([listed.reviews, listed.unreadable]);
        if (ask.current() && text !== entriesText) {
          entriesText = text;
          [entries, unreadable] = [listed.reviews, listed.unreadable ?? []];
        }
      }
      if (ask.current()) problem = null;
    } catch (e) {
      if (!ask.current()) return;
      problem = (e as Error).message;
      const review = at.review;
      if (review && !shown) {
        const listed = await loadReviews(id, NO_QUERY).catch(() => null);
        if (ask.current()) choices = (listed?.reviews ?? []).filter((r) => r.review.reference.startsWith(`${review}.`));
      }
    } finally {
      if (ask.current()) loading = false;
      ask.done();
    }
  }

  const asking = $derived(JSON.stringify([project, at.review, at.round, at.against, at.base, query]));
  $effect(() => {
    void asking;
    untrack(() => {
      if (!at.review) {
        shown = null;
        shownText = '';
      }
      held = null;
      void load(true);
    });
  });

  const followingLive = $derived(!!at.review && shown?.review.status === 'live');
  $effect(() => {
    const id = project;
    if (!inApp || !followingLive || !id) return;
    return watchWorkingCopy(dashboard.workspace, id, () => void load());
  });
  const followed = $derived(!inApp && !!at.review && !unsaved && !!shown?.version ? at.review : null);
  $effect(() => {
    const id = project;
    const review = followed;
    if (!id || !review) return;
    reviewWindow.following = true;
    const stop = followReview(id, review, () => shown?.version ?? null, load);
    return () => {
      stop();
      reviewWindow.following = false;
    };
  });
  let ticks = 0;
  const timer = setInterval(() => {
    if (document.visibilityState !== 'visible') return;
    ticks += 1;
    if ((followingLive && !inApp) || (!followed && ticks % (10_000 / LIVE_MS) === 0)) void load();
  }, LIVE_MS);
  onDestroy(() => clearInterval(timer));

  const shortName = $derived(
    typeof dashboard.meta?.key === 'string' && dashboard.meta.key ? dashboard.meta.key : dashboard.projectName,
  );
  $effect(() => {
    if (!at.review) return;
    const title = reviewTitle(shortName, shown?.review.reference ?? at.review, shown?.review.title ?? '');
    reviewWindow.title = title;
    if (shown && project)
      reviewWindow.names[`${project}:${at.review}`] = reviewTitle(null, shown.review.reference, shown.review.title);
    if (inApp) return;
    document.title = title;
  });
  onDestroy(() => (reviewWindow.title = ''));
  $effect(() => {
    if (inApp && at.review && reviewWindow.title) void setWindowTitle(reviewWindow.title);
  });

  const go = (address: string, replace = false) => navigate(address, { replace });

  function open(reference: string, newTab = false) {
    const address = withReview(currentAddress(), { review: reference });
    if (newTab && inApp) tabActions().open(address);
    else if (newTab) window.open(address, '_blank', 'noopener');
    else go(address);
  }

  async function change(made: Promise<ChangeResult>, inItsBox = false): Promise<string | null> {
    busy = true;
    const result = await made;
    busy = false;
    if (!result.ok) {
      if (!inItsBox) problem = result.message;
      return result.message;
    }
    problem = null;
    if (!applied(result.body)) await load(true);
    return null;
  }

  let fetched = $state.raw<ViewFile[]>([]);
  let fetchedFor = '';
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- what was asked, never read by a render
  const asked = new Set<string>();
  let pending: ViewFile[] = [];
  const viewOf = (page: ReviewPageAnswer) => `${page.review.id}:${page.view.round}:${page.view.against ?? ''}`;
  const askedKey = (file: ViewFile) => `${file.path}:${file.change}`;
  function want(page: ReviewPageAnswer, files: ViewFile[]) {
    const key = viewOf(page);
    if (key !== fetchedFor) {
      [fetchedFor, fetched, pending] = [key, [], []];
      asked.clear();
    }
    const fresh = files.filter((f) => !asked.has(askedKey(f)));
    if (!fresh.length) return;
    for (const f of fresh) asked.add(askedKey(f));
    const first = !pending.length;
    pending.push(...fresh);
    if (first) queueMicrotask(() => void fetchPending(page, key));
  }
  async function fetchPending(page: ReviewPageAnswer, key: string) {
    const files = pending;
    pending = [];
    const id = project;
    if (!id || !files.length) return;
    try {
      const got = await loadReviewFiles(id, page.review.reference, page.view.round, page.view.against, files);
      if (key === fetchedFor) fetched = [...fetched, ...got];
    } catch (e) {
      for (const f of files) asked.delete(askedKey(f));
      console.error('Loading the files’ diffs failed:', e);
    }
  }

  function showHeld() {
    if (!held) return;
    shownText = JSON.stringify(held.held);
    [shown, held, toastClosed] = [held.held, null, false];
  }

  function applied(body: Record<string, unknown>): boolean {
    const made = reviewChangeOf(body);
    const next = made && shown && shown.review.id === made.review.id ? withChange(shown, made) : null;
    if (!next || !project) return false;
    loads.ask().done();
    learnReviews(project, [next.review]);
    shownText = JSON.stringify(next);
    shown = next;
    return true;
  }

  async function decide(made: Promise<ChangeResult>): Promise<string | null> {
    const refused = await change(made);
    if (refused) {
      await load(true);
      problem = refused;
    } else void load(true);
    return refused;
  }

  async function resolve(comment: string, resolved: boolean): Promise<string | null> {
    const id = project;
    if (!id || !shown) return null;
    const result = await optimistic(
      { get: () => shown, set: (next) => (shown = next) },
      (page) => (page ? withResolved(page, comment, resolved) : page),
      () => resolveComment(id, review, comment, resolved),
    );
    if (!result.ok) {
      problem = result.message;
      return result.message;
    }
    problem = null;
    if (!applied(result.body)) await load(true);
    return null;
  }

  function startLive() {
    go(withReview(currentAddress(), { review: UNSAVED_LIVE }));
  }

  async function moveUnsavedBase(revision: string): Promise<string | null> {
    go(withReview(currentAddress(), { ...at, base: revision }), true);
    return null;
  }

  async function saveLive(title: string, comment: NewComment): Promise<string | null> {
    if (!project) return 'No project is open.';
    busy = true;
    const opened = await openReview(project, { title, start: 'live', change: at.base ? { base: at.base } : {} });
    const reference = opened.ok ? opened.body.reference : null;
    if (typeof reference !== 'string') {
      busy = false;
      return opened.ok ? 'The live review was saved, but atm didn’t say which it is: reload the page.' : opened.message;
    }
    const added = await addComment(project, reference, comment);
    busy = false;
    go(withReview(currentAddress(), { ...at, review: reference, base: null }), true);
    if (!added.ok) return added.message;
    problem = null;
    return null;
  }

  const shownSection = $derived(at.section === 'overview' && at.file ? 'diffs' : at.section);
  const review = $derived(shown?.review.reference ?? at.review ?? '');
  const listAddress = $derived(withReview(currentAddress(), { review: null }));
  const homeAddress = $derived(reviewsHome(currentAddress(), shownProjectTabs(customization.value)));
  const cameFrom = $derived.by(() => {
    void router.url;
    return backEntry()?.address ?? null;
  });

  const own = (key: string) => ownKey(key, dashboard.meta);
  const foreign = (key: string) => (own(key) ? null : (dashboard.refOf(key).address ?? null));
  function taskPage(key: string): string {
    return foreign(key) ?? ownPage(key) ?? withTask(withView(listAddress, 'list'), key);
  }
  const ownPage = (key: string) =>
    dashboard.withSidebar && project ? taskPageAddress(currentAddress(), project, key) : null;
  const taskLinks: TaskLinks = {
    known: (key) => own(key) || !!foreign(key),
    open(key, newTab) {
      const elsewhere = foreign(key);
      if (newTab || (elsewhere && inApp)) {
        const address = taskPage(key);
        if (inApp) tabActions().open(address);
        else window.open(address, '_blank', 'noopener');
      } else if (elsewhere) go(elsewhere);
      else go(ownPage(key) ?? withTask(currentAddress(), key));
    },
  };

  function inNewTab(address: string) {
    if (inApp) tabActions().open(address);
    else window.open(address, '_blank', 'noopener');
  }
  const lineLinks: LineLinks = {
    load: (path, at, line) => (project ? loadLineAnnotations(project, path, at, line) : Promise.resolve(null)),
    open(target) {
      if (target.kind === 'task') taskLinks.open(target.key, true);
      else if (target.kind === 'review')
        inNewTab(withReview(currentAddress(), { review: target.review, section: 'diffs', round: target.round }));
      else inNewTab(withReview(currentAddress(), { review: target.review, comment: target.chain }));
    },
  };
</script>

<svelte:window onfocus={() => void load()} />

<!-- A review's title row up in the app's title bar, in the tab title's place, tab-focused (ATM-830) -->
{#snippet inTitleBar(row: Snippet)}<InTitleBar replacesTitle>{@render row()}</InTitleBar>{/snippet}

<div class="reviews-tab" class:reviewing={!!at.review} id="reviews-tab">
  {#if at.review}
    {#if shown && project}
      {@const page = withPatches(shown, fetched)}
      <!-- Another review is another page (ATM-675, audit D2): nothing typed on one, no file it was at, stays for the next;
           and in the app another tab is another page too, its questions left open kept for it (ATM-700) -->
      {#key `${tab ?? ''}:${page.review.id}`}
        <ReviewPage
          {page}
          onwant={(files) => want(page, files)}
          appTab={tab}
          titleHost={dashboard.zoomShell ? undefined : inTitleBar}
          project={shortName}
          file={at.file}
          comment={at.comment}
          side={(revision, held) => revisionDocuments(project, revision, undefined, held)}
          readText={(path) => projectText(project, path)}
          imageAt={(revision, path) => v1FileUrl(project, path, revision)}
          isViewed={(file: ViewFile) => isViewed(viewed, page.review.id, page.view.round, page.view.against, file)}
          taskHref={taskPage}
          tasks={taskLinks}
          annotations={lineLinks}
          backHref={inApp || dashboard.zoomShell ? undefined : (cameFrom ?? homeAddress)}
          backLabel={placeName(cameFrom ?? homeAddress)}
          onback={inApp || dashboard.zoomShell ? undefined : () => (cameFrom ? goBack() : go(homeAddress, true))}
          {busy}
          {problem}
          updates={held
            ? {
                words: heldWords(held.counts),
                total: heldTotal(held.counts),
                closed: toastClosed,
                round: held.counts.round,
              }
            : null}
          onshowupdates={showHeld}
          ontoast={(open) => (toastClosed = !open)}
          docStyle={dashboard.docStyle === 'auto' ? null : dashboard.docStyle}
          onfile={(path, comment) =>
            go(
              withReview(currentAddress(), { ...at, section: 'diffs', file: path, comment: comment ?? null }),
              // Another file on the Diffs tab, in place; from another tab, or to a comment, a step
              shownSection === 'diffs' && !comment,
            )}
          onround={(round, against) =>
            go(withReview(currentAddress(), { ...at, section: 'diffs', round, against, comment: null }))}
          onviewed={(file) => (viewed = toggleViewed(page.review.id, page.view.round, page.view.against, file))}
          oncomment={({ path, picked, body }) =>
            unsaved
              ? saveLive(page.review.title, {
                  path,
                  lines: picked?.lines ?? null,
                  side: picked?.side ?? 'new',
                  quote: picked?.quote ?? null,
                  body,
                })
              : change(
                  addComment(project, review, {
                    path,
                    lines: picked?.lines ?? null,
                    side: picked?.side ?? 'new',
                    quote: picked?.quote ?? null,
                    round: path ? page.view.round : null,
                    body,
                  }),
                  true,
                )}
          onreply={(to, body) => change(replyTo(project, review, to, body), true)}
          onresolve={(comment, resolved) => resolve(comment, resolved)}
          onedit={(comment, body) => change(editComment(project, review, comment, body), true)}
          onsubmit={(decision, body) =>
            decide(submitDecision(project, review, body ? { decision, body } : { decision }))}
          onclose={(reason, rejectTasks) =>
            unsaved ? go(listAddress) : change(closeReview(project, review, reason, rejectTasks))}
          onskip={(reason) => change(skipReviewTasks(project, review, reason))}
          onpoke={(body) => change(pokeReview(project, review, body), true)}
          onreopen={(reason) => change(reopenReview(project, review, reason), true)}
          onbaseline={(revision) =>
            unsaved ? moveUnsavedBase(revision) : change(setReviewBaseline(project, review, revision), true)}
          ondrafts={unsaved
            ? undefined
            : {
                comment: (path, picked, body) =>
                  change(
                    addDraft(project, review, {
                      path,
                      lines: picked?.lines ?? null,
                      side: picked?.side ?? 'new',
                      quote: picked?.quote ?? null,
                      round: path ? page.view.round : null,
                      body,
                    }),
                    true,
                  ),
                reply: (to, body) => change(addDraft(project, review, { reply_to: to, body }), true),
                edit: (id, body) => change(updateDraft(project, review, id, body), true),
                remove: (id) => change(removeDraft(project, review, id)),
              }}
          ondocument={(ref) => dashboard.openDocument(ref)}
        />
      {/key}
    {:else if problem}
      <p class="reviews-problem" role="alert">{problem}</p>
      {#if choices.length}
        <ul class="reviews-choices" aria-label="The reviews {at.review} names">
          {#each choices as choice (choice.review.id)}
            <li>
              <a
                href={withReview(currentAddress(), { review: choice.review.reference })}
                onclick={(e) => {
                  e.preventDefault();
                  go(withReview(currentAddress(), { review: choice.review.reference }));
                }}>{choice.review.reference}</a
              >
              {choice.review.title}
            </li>
          {/each}
        </ul>
      {/if}
      <button class="reviews-back" onclick={() => go(listAddress)}>All reviews</button>
    {:else}
      <p class="reviews-loading" role="status">
        Loading {at.review}…{#if waited >= SAY_WAITING_AFTER}<span class="reviews-loading-waited">{waitedNote}</span
          >{/if}
      </p>
    {/if}
  {:else}
    <ReviewList
      {entries}
      {unreadable}
      {query}
      {loading}
      {problem}
      href={(reference) => withReview(currentAddress(), { review: reference })}
      onquery={chooseQuery}
      onopen={(reference, newTab) => open(reference, newTab)}
      onpoke={project ? (entry) => change(pokeReview(project, entry.review.reference)) : undefined}
      onlive={featureOn(customization.value, 'live_reviews') ? startLive : undefined}
      taskHref={taskPage}
      {taskLinks}
      ownSearch={dashboard.zoomShell}
    />
  {/if}
</div>

<style>
  .reviews-tab {
    min-height: 100%;
  }
  .reviews-tab.reviewing {
    height: 100%;
  }
  .reviews-problem,
  .reviews-loading {
    padding: var(--space-6);
    color: var(--text-muted);
  }
  .reviews-loading-waited {
    margin-left: var(--space-2);
    font-size: var(--text-sm);
  }
  .reviews-back {
    margin-left: var(--space-6);
  }
  .reviews-choices {
    margin: 0 var(--space-6) var(--space-6);
    padding-left: var(--space-8);
  }
</style>
