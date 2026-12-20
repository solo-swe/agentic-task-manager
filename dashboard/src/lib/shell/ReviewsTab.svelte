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
  import { watchWorkingCopy } from '../api/changes';
  import { inApp, v1FileUrl } from '../api/http';
  import { setWindowTitle } from '../api/shell';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import {
    addComment,
    addDraft,
    closeReview,
    editComment,
    pokeReview,
    removeDraft,
    reopenReview,
    replyTo,
    resolveComment,
    saveLiveReview,
    setReviewBaseline,
    skipReviewTasks,
    submitDecision,
    updateDraft,
    type ChangeResult,
    type FirstLiveComment,
  } from '../api/review-changes';
  import { latest } from '../latest';
  import { backEntry, currentAddress, goBack, navigate } from '../navigation';
  import { placeName } from '../places';
  import { projectText } from '../project-documents';
  import {
    LIVE_MS,
    isViewed,
    loadLineAnnotations,
    loadReview,
    loadReviews,
    loadUnsavedLive,
    revisionDocuments,
    toggleViewed,
    viewedKeys,
  } from '../review-data';
  import { isEmptyQuery, keepFilter, keptFilter, queryFrom } from '../review-filter';
  import type { TaskLinks } from '../compmd';
  import type { LineLinks } from '../reviews/annotations';
  import { learnReviews, learnUnreadable } from '../reviews/known.svelte';
  import ReviewList from '../reviews/ReviewList.svelte';
  import ReviewPage from '../reviews/ReviewPage.svelte';
  import { optimistic, reviewChangeOf, reviewTitle, withChange, withResolved } from '../reviews/page';
  import {
    NO_QUERY,
    type ListQuery,
    type ReviewEntry,
    type ReviewPageData,
    type UnreadableReview,
    type ViewFile,
  } from '../reviews/types';
  import { anyHeld, heldTotal, heldWords, holdRead, type HeldRead } from '../reviews/updates';
  import { reviewWindow } from '../reviews/window.svelte';
  import { withTask } from '../routes';
  import { tabActions } from '../tab-actions';
  import { appTabs } from '../app-tabs.svelte';
  import { withView } from '../tabs';
  import { dashboard } from '../state.svelte';

  // A project's reviews (docs/code-review-design.md §3.11, ATM-574): the reviews page, on the project's Reviews tab, or
  // a review's page when the address names one (/projects/<id>/reviews/CR-7?round=&against=&file=), which the layout
  // shows over the whole window, titled by the project's short name, the reference and the title. The review tool's
  // components take their data and handlers from here: the task manager's side (its project, its address, its client
  // layer).
  const project = $derived(dashboard.projectId);
  const at = $derived(reviewOf(addressOf(router.url)));
  // An unsaved live view (ATM-628): the working copy, nothing stored until its first comment saves it
  const unsaved = $derived(at.review === UNSAVED_LIVE);

  // The list, by the filter and search its address names (ATM-697: Back, Forward, a reload and a link bring it back);
  // an address naming none opens it with the project's last filter, kept in this browser (ATM-604), written into the
  // address in place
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
  /** Another filter or search: kept, and in the address; another filter, or a search begun or cleared, a step in the
   * tab's history; more words typed in a search, in place */
  function chooseQuery(next: ListQuery) {
    const typed = !!query.q && !!next.q && JSON.stringify({ ...next, q: '' }) === JSON.stringify({ ...query, q: '' });
    query = next;
    if (project) keepFilter(project, next);
    navigate(withReviewList(currentAddress(), next), { replace: typed });
  }
  let entries = $state.raw<ReviewEntry[]>([]);
  // The reviews atm can't read (ATM-617), listed after them
  let unreadable = $state.raw<UnreadableReview[]>([]);
  // The review shown
  let shown = $state.raw<ReviewPageData | null>(null);
  /** The app's tab it is shown on (ATM-700); none in the browser */
  const tab = $derived(inApp ? appTabs.active : undefined);
  let loading = $state(false);
  let busy = $state(false);
  let problem = $state<string | null>(null);
  let viewed = $state.raw<string[]>(viewedKeys());
  // A reference two reviews share (CR-8, when two clones took the number: CR-8.1 and CR-8.2), to choose from
  let choices = $state.raw<ReviewEntry[]>([]);

  // What was last shown, as text: a refresh that changed nothing changes nothing on the page
  let shownText = '';
  // Others' updates held behind the toast (ATM-1140): the last read that brought them, and whether the toast was
  // closed (its count left on the header)
  let held = $state.raw<HeldRead | null>(null);
  let toastClosed = $state(false);
  let entriesText = '';

  // A review being read for long says so, counting the seconds, rather than a bare "Loading…" (ATM-1134)
  const SAY_WAITING_AFTER = 2;
  let waited = $state(0);
  const waiting = $derived(!!at.review && !shown && !problem);
  // After "Loading CR-7…", its space its own: a value, as the template trims a space at a tag's start
  const waitedNote = $derived(` still reading it, ${waited} s`);
  $effect(() => {
    waited = 0;
    if (!waiting) return;
    const tick = setInterval(() => waited++, 1000);
    return () => clearInterval(tick);
  });

  // Only the latest ask's answer is shown (ATM-675)
  const loads = latest();
  /** Read the page again. `now`: shown as it comes (the reader's own change, another view they chose); otherwise a
   * read that would move the page is held behind the toast (ATM-1140), the page taking only what moves nothing */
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

  // Another project, review, round or query: ask again (another file in the address is the page's to go to: nothing
  // to ask)
  const asking = $derived(JSON.stringify([project, at.review, at.round, at.against, at.base, query]));
  $effect(() => {
    void asking;
    untrack(() => {
      if (!at.review) {
        shown = null;
        shownText = '';
      }
      // Another review, round or what it is against: the reader's choice, shown as it comes, nothing held from before
      held = null;
      void load(true);
    });
  });

  // The server pushes nothing about reviews yet: ask again now and then while the tab is in view, and on coming back.
  // A live review follows its working copy (ATM-576): in the app, asked again when the app says a file of the work
  // changed (ATM-607); in the browser, every LIVE_MS while it is shown, a 304 while nothing changed. The rest every 10 s
  const followingLive = $derived(!!at.review && shown?.review.status === 'live');
  $effect(() => {
    const id = project;
    if (!inApp || !followingLive || !id) return;
    return watchWorkingCopy(dashboard.workspace, id, () => void load());
  });
  let ticks = 0;
  const timer = setInterval(() => {
    if (document.visibilityState !== 'visible') return;
    ticks += 1;
    if ((followingLive && !inApp) || ticks % (10_000 / LIVE_MS) === 0) void load();
  }, LIVE_MS);
  onDestroy(() => clearInterval(timer));

  // The window's title: the project's short name, the review's reference and title
  const shortName = $derived(
    typeof dashboard.meta?.key === 'string' && dashboard.meta.key ? dashboard.meta.key : dashboard.projectName,
  );
  $effect(() => {
    if (!at.review) return;
    const title = reviewTitle(shortName, shown?.review.reference ?? at.review, shown?.review.title ?? '');
    reviewWindow.title = title;
    if (shown && project)
      reviewWindow.names[`${project}:${at.review}`] = reviewTitle(null, shown.review.reference, shown.review.title);
    if (inApp) return; // the app's title bar sets it
    document.title = title;
  });
  onDestroy(() => (reviewWindow.title = ''));
  $effect(() => {
    if (inApp && at.review && reviewWindow.title) void setWindowTitle(reviewWindow.title);
  });

  const go = (address: string, replace = false) => navigate(address, { replace });

  /** A review opened from the list: in place (its page's back button comes back here, ATM-686), or with ⌘ or Ctrl in
   * a tab of its own, the app's or the browser's */
  function open(reference: string, newTab = false) {
    const address = withReview(currentAddress(), { review: reference });
    if (newTab && inApp) tabActions().open(address);
    else if (newTab) window.open(address, '_blank', 'noopener');
    else go(address);
  }

  /** A change made: the page as it is now; or why it was refused, given back (a comment's box keeps it), and shown
   * above the page unless `inItsBox`: a box that says it under what was typed (a comment, a reply, an edit, a poke),
   * where the page's line would only say it again (ATM-1049's F8) */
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

  /** Show (ATM-1140): what was held put on the page, by the reader's hand */
  function showHeld() {
    if (!held) return;
    shownText = JSON.stringify(held.held);
    [shown, held, toastClosed] = [held.held, null, false];
  }

  /** The change atm answered with shown on the page (ATM-982): a comment, a reply, a resolve or an edit, without
   * reading the review again (its round's diff is what takes time, and they don't change it); any read still on its
   * way is dropped, its answer older than this. False when there is none to apply (`withChange`): read the page */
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

  /** A decision sent with the drafts (ATM-612). Refused, it may still have sent some of them (ATM-1127: a draft atm
   * refuses is kept with its reason, the rest sent): the page is read again, so the sent ones show as comments and the
   * kept one with its reason, and then it says why */
  async function decide(made: Promise<ChangeResult>): Promise<string | null> {
    const refused = await change(made);
    if (refused) {
      await load(true);
      problem = refused;
    }
    return refused;
  }

  /** A comment resolved or reopened (ATM-787): shown so at once, then atm asked and the page reloaded; refused, put
   * back as it was, saying why. Not `busy`: nothing waits on it */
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

  /** A live view opened from the list (ATM-576, ATM-628): the working copy against `HEAD`, shown at once and stored
   * only by its first comment */
  function startLive() {
    go(withReview(currentAddress(), { review: UNSAVED_LIVE }));
  }

  /** An unsaved live view's base moved (ATM-628): its own address, nothing stored */
  async function moveUnsavedBase(revision: string): Promise<string | null> {
    go(withReview(currentAddress(), { ...at, base: revision }), true);
    return null;
  }

  /** An unsaved live view's first comment (ATM-628): saved as a live review, whose own address then replaces the
   * view's; or why it was refused, the view as it was */
  async function saveLive(first: FirstLiveComment): Promise<string | null> {
    if (!project) return 'No project is open.';
    busy = true;
    const result = await saveLiveReview(project, first);
    busy = false;
    if (!result.ok) return result.message;
    problem = null;
    const reference = result.body.review;
    if (typeof reference === 'string') go(withReview(currentAddress(), { ...at, review: reference, base: null }), true);
    return null;
  }

  /** The review's sub-tab shown (ATM-697): the address's; on its Overview's path with a file (a link from before the
   * sub-tabs had addresses), Diffs */
  const shownSection = $derived(at.section === 'overview' && at.file ? 'diffs' : at.section);
  const review = $derived(shown?.review.reference ?? at.review ?? '');
  const listAddress = $derived(withReview(currentAddress(), { review: null }));
  /** Where the review was opened from in this tab (ATM-686): its back button goes Back there, saying where (in the
   * browser only: the app's title bar has the tab's Back and Forward, so the page has no button of its own); a review
   * opened on its own (a new tab, a link from elsewhere) goes up to its reviews list, in its place (ATM-696: no way
   * back to a review left that way). Another place over the review
   * (a task's details) or another file or round is the same page: its way back is the review's (navigation.ts) */
  const cameFrom = $derived.by(() => {
    void router.url;
    return backEntry()?.address ?? null;
  });

  // A task named in a review (ATM-593): this project's opens its details over the review (the review's own address,
  // with `?task=`), closed back to the review as it was; another project's opens at its project's page. ⌘, Ctrl or a
  // middle click: a tab of its own, at its project's page with its details. A key naming no task the page knows
  // isn't a link
  const foreign = (key: string) => (dashboard.findTask(key) ? null : (dashboard.refOf(key).address ?? null));
  /** A task's own page: its project's list with its details, for a link's address and a tab of its own */
  function taskPage(key: string): string {
    return foreign(key) ?? ownPage(key) ?? withTask(withView(listAddress, 'list'), key);
  }
  /** Tab-focused (ATM-809): this project's task opens its own page in the tab, not its details over the review */
  const ownPage = (key: string) =>
    dashboard.withSidebar && project ? taskPageAddress(currentAddress(), project, key) : null;
  const taskLinks: TaskLinks = {
    known: (key) => !!dashboard.findTask(key) || !!foreign(key),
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

  /** An address in a tab of its own: the app's, else the browser's */
  function inNewTab(address: string) {
    if (inApp) tabActions().open(address);
    else window.open(address, '_blank', 'noopener');
  }
  // What is behind a line (ATM-1133): read from atm; each item opens in a tab of its own, a review at its round, a
  // comment in its review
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
      {@const page = shown}
      <!-- Another review is another page (ATM-675, audit D2): nothing typed on one, no file it was at, stays for the next;
           and in the app another tab is another page too, its questions left open kept for it (ATM-700) -->
      {#key `${tab ?? ''}:${page.review.id}`}
        <ReviewPage
          {page}
          appTab={tab}
          titleHost={inTitleBar}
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
          backHref={inApp ? undefined : (cameFrom ?? listAddress)}
          backLabel={placeName(cameFrom ?? listAddress)}
          onback={inApp ? undefined : () => (cameFrom ? goBack() : go(listAddress, true))}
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
              ? saveLive({
                  base: at.base,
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
          onautosave={unsaved
            ? undefined
            : {
                // Quietly, as it is typed (ATM-883): nothing busy, no reload
                add: async (place, body) => {
                  const result = await addDraft(
                    project,
                    review,
                    place.kind === 'reply'
                      ? { reply_to: place.to, body, unfinished: true }
                      : {
                          path: place.path,
                          lines: place.picked?.lines ?? null,
                          side: place.picked?.side ?? 'new',
                          quote: place.picked?.quote ?? null,
                          round: place.path ? page.view.round : null,
                          body,
                          unfinished: true,
                        },
                  );
                  return result.ok && typeof result.body.id === 'string' ? result.body.id : null;
                },
                update: async (id, body) => (await updateDraft(project, review, id, body)).ok,
                remove: async (id) => {
                  await removeDraft(project, review, id);
                },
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
