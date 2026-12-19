<script lang="ts">
  import { onDestroy, tick, untrack, type Snippet } from 'svelte';
  import type { ReviewSection } from '../address';
  import type { DocumentRef } from '../documents';
  import type { DocumentSource } from '../documents/source';
  import { readStored, writeStored } from '../prefs';
  import Icon from '../ui/Icon.svelte';
  import FindBar from '../ui/FindBar.svelte';
  import { findAll, markMatches, normalized, stepped } from '../find';
  import { clampZoom, storedZoom, storeZoom, zoomIn, zoomKey, zoomOut, ZOOM_MAX, ZOOM_MIN } from '../zoom';
  import { Autosaver, type AutosaveStore } from './autosave';
  import { setDraftActions, unfinishedBoxes, withDrafts, type DraftActions } from './drafts';
  import { diffKey, isFindKey, type DiffKey } from './keys';
  import { setCommentEdits, setDocumentLinks, setFileTexts, setTaskLinks } from './links';
  import type { TaskLinks } from '../compmd';
  import ReviewComments from './ReviewComments.svelte';
  import ReviewFile, { holdNearCards, whenIdle } from './ReviewFile.svelte';
  import ReviewHeader from './ReviewHeader.svelte';
  import ReviewOverview from './ReviewOverview.svelte';
  import ReviewTree from './ReviewTree.svelte';
  import RoundNoteCard from './RoundNoteCard.svelte';
  import { autosaveUnsent, leaveUnsent, openUnsent, resumeUnsent, unsent } from './unsent';
  import { isDiffMode, type DiffMode } from './diff';
  import { seenAtFirst, setUnseenMarks, unseenOf, withSeen, type ReadState } from './unseen';
  import {
    chainsOf,
    driftedOf,
    elsewhereOf,
    filesRoundTrees,
    fileTotals,
    hasOthers,
    isOpen,
    isResolved,
    roundNote,
    scopedFiles,
    treeOrder,
    treeWidth,
    TREE_WIDTH,
    type ChainFilter,
    type FileScope,
  } from './page';
  import type { LineSelection, PlacedChain, ReviewPageData, ViewFile } from './types';

  // A review's page (docs/code-review-design.md §3.11, ATM-574), a page of its own: a top bar (the project's short
  // name, the reference and title, its status, *Submit review*, which is *Approve* once no comment is open) and three
  // tabs. *Overview*: who and what at the top (author, reviewers, branch, tasks, rounds), the description, and the
  // conversation on the review beside it. *Diffs*: the round picker (a round's whole change, or a round against an
  // earlier one), the files as a tree beside the list of their diffs (a splitter between them, its width kept), each
  // file a card that folds once viewed, the previous and next change and comment, the layout (split, unified) and view
  // (source, rendered) for all. *Comments*: every chain, all, open or resolved. Keys on the Diffs tab: n / p the next
  // and previous change, c / C the next and previous comment, ] / [ the next and previous file, v the file at the top
  // viewed. Everything it does is the page's: the handlers. Which round and file are shown is the address's.
  // Its parts own their state (ATM-745): the title row and its forms (ReviewHeader), the Overview (ReviewOverview),
  // the file tree and its folds (ReviewTree), the Comments tab (ReviewComments), which key does what (keys.ts); the
  // page keeps the tab, the diffs' list and its place, and what outlives a tab's pane (the review's comment box open,
  // the Comments tab's filter).
  let {
    page,
    project = null,
    file = null,
    section,
    comment = null,
    onsection,
    side,
    readText,
    imageAt,
    isViewed,
    taskHref,
    tasks,
    backHref,
    backLabel = 'Code Reviews',
    busy = false,
    problem = null,
    docStyle = null,
    onback,
    onfile,
    onround,
    onviewed,
    oncomment,
    onreply,
    onresolve,
    onsubmit,
    onclose,
    onpoke,
    onreopen,
    onskip,
    ondrafts,
    onautosave,
    onedit,
    ondocument,
    appTab,
    titleHost,
  }: {
    page: ReviewPageData;
    /** The project's short name (its key), before the reference */
    project?: string | null;
    /** The file in view (its path): the Diffs tab opens at it */
    file?: string | null;
    /** The sub-tab shown, the address's (ATM-697); none: Diffs with a file, else Overview */
    section?: ReviewSection;
    /** A comment in view (the address's `?comment=`, ATM-697): brought into view on the tab shown, and marked */
    comment?: string | null;
    /** Another sub-tab chosen: a step in the tab's history; without it, the page keeps its sub-tab itself */
    onsection?: (section: ReviewSection) => void;
    /** A side's files: the commit or tree a round's side is read from; `held`, the only files a files round's tree
     * holds (ATM-1105) */
    side: (revision: string, held?: readonly string[]) => DocumentSource;
    /** A file of the project's working copy as text: what the summary or a comment names in its own frontmatter (its
     * data, the documents it imports; ATM-1102). Without it, a text has its own only */
    readText?: (path: string) => Promise<string | null>;
    /** An image's address at a revision (ATM-689): a review's image file shows its sides; without it, listed only */
    imageAt?: (revision: string, path: string) => string;
    isViewed: (file: ViewFile) => boolean;
    /** A task's address, for its link */
    taskHref?: (key: string) => string;
    /** What a task named in the review opens (ATM-593): the Tasks fact's keys, and the keys written in the description
     * and the comments that name a task (`known`); `open`, its details over the review, or `newTab` a tab of its own */
    tasks?: TaskLinks;
    /** Where the back button goes: the page the review was opened from, else the reviews page (ATM-686) */
    backHref?: string;
    /** That place's name, on the button, as its tab names it (ATM-964) */
    backLabel?: string;
    busy?: boolean;
    problem?: string | null;
    /** The document style picked in Settings, for a Markdown file's rendered view */
    docStyle?: string | null;
    onback?: () => void;
    /** The file gone to, and the comment in it gone to (from the Comments tab), for the address */
    onfile: (path: string, comment?: string | null) => void;
    /** `round` null: the latest (a live review's working copy now) */
    onround: (round: number | null, against: number | null) => void;
    onviewed: (file: ViewFile) => void;
    /** A comment made; why it wasn't saved, if it wasn't (its box keeps it) */
    oncomment: (comment: {
      path: string | null;
      picked: LineSelection | null;
      body: string;
    }) => Promise<string | null> | void;
    onreply: (to: string, body: string) => void;
    onresolve: (comment: string, resolved: boolean) => void;
    onsubmit: (decision: 'approve' | 'request_changes' | 'comment', body: string) => void;
    /** The review closed, ended without approval, the summary its reason (ATM-576); with `rejectTasks`, its tasks in
     * review rejected too (ATM-747) */
    onclose?: (reason: string, rejectTasks: boolean) => void;
    /** A poke sent, with its message (ATM-611); why it wasn't, if it wasn't (its box keeps it) */
    onpoke?: (body: string) => Promise<string | null> | void;
    /** An approved or closed review opened again, with why (ATM-1111); why it wasn't, if it wasn't (its box keeps it) */
    onreopen?: (reason: string) => Promise<string | null> | void;
    /** A person's *Skip task* (ATM-1111): its tasks in review skipped, the summary the reason, the review closed with
     * them */
    onskip?: (reason: string) => void;
    /** What writing, changing and removing a draft does (ATM-612): every box that writes a comment or a reply then
     * offers *Add to my review*; without it, they send at once */
    ondrafts?: Omit<DraftActions, 'pending'>;
    /** Keeping what a box holds as it is typed, as an unfinished draft (ATM-883), so leaving the page never loses it;
     * without it, it is kept while the page is shown only */
    onautosave?: AutosaveStore;
    /** One's own comment's text changed (ATM-638); why it wasn't, if it wasn't (its box keeps it) */
    onedit?: (comment: string, body: string) => Promise<string | null>;
    /** A link in the summary or a comment to a document of the project that isn't a file of the round's: the task
     * manager opens its document viewer (ATM-586) */
    ondocument?: (ref: DocumentRef) => void;
    /** The app's tab it is shown on (ATM-700): its Submit review and Poke forms, left open, are kept for that tab
     * across a switch and there again on return; none in the browser */
    appTab?: string;
    /** Draws the title row (given: the title, the status and the decisions) where the host wants it: the app's title
     * bar, tab-focused (ATM-830) */
    titleHost?: Snippet<[Snippet]>;
  } = $props();

  const review = $derived(page.review);
  const view = $derived(page.view);
  // The user's drafts among the chains (ATM-612): placed where the server placed them, marked, counted open (each is an
  // open comment once sent, which an approval leaves open, as a note: ATM-1111)
  const allChains = $derived(withDrafts(page.chains, page.drafts, page.you, view.round));
  // The round shown's own note (ATM-1115); none for "now", a live review's working copy
  const shownNote = $derived(view.now ? null : roundNote(page, view.round));
  // Not the unfinished ones (ATM-883): boxes still being written, never sent with a decision
  const pendingDrafts = $derived(page.drafts?.filter((d) => !d.unfinished).length ?? 0);
  // What was being typed in its boxes when the page was last left (ATM-883): each box opens again with it, and goes on
  // being kept as it is typed; a box kept twice keeps its latest
  openUnsent(untrack(() => page.review.id));
  const autosaver = untrack(() => (onautosave ? new Autosaver(onautosave) : null));
  autosaveUnsent(autosaver);
  if (autosaver) {
    const { open, extra } = untrack(() => unfinishedBoxes(page.drafts));
    for (const box of open) resumeUnsent(box.key, box.id, box.place, box.text);
    for (const id of extra) void untrack(() => onautosave)?.remove(id);
  }
  // Editing one's own comments (ATM-638): each comment says whether it may be (atm's `editable`, ATM-723)
  if (untrack(() => onedit))
    setCommentEdits({
      edit: (comment, body) => onedit?.(comment, body) ?? Promise.resolve('Comments can’t be changed here.'),
    });
  // Set once, for the boxes under the page: each calls the handlers as they are then (a round shown since, say)
  const refusedHere = 'Drafts can’t be kept here.';
  if (untrack(() => ondrafts))
    setDraftActions({
      get pending() {
        return pendingDrafts;
      },
      comment: (path, picked, body) => ondrafts?.comment(path, picked, body) ?? Promise.resolve(refusedHere),
      reply: (to, body) => ondrafts?.reply(to, body) ?? Promise.resolve(refusedHere),
      edit: (id, body) => ondrafts?.edit(id, body) ?? Promise.resolve(refusedHere),
      remove: (id) => ondrafts?.remove(id) ?? Promise.resolve(refusedHere),
    });
  // The layout and view of every diff, and the tree's width: kept in this browser
  const LAYOUT_KEY = 'atm-review-layout';
  const stored = readStored(LAYOUT_KEY);
  let mode = $state<DiffMode>(isDiffMode(stored.mode) ? stored.mode : 'split');
  let rendered = $state<'source' | 'rendered'>(stored.view === 'rendered' ? 'rendered' : 'source');
  let width = $state(typeof stored.tree === 'number' ? stored.tree : TREE_WIDTH.default);
  /** Long lines wrap (ATM-588), in Split too, its two sides kept level (ATM-616) */
  let wrap = $state(stored.wrap === true);
  /** The files listed (ATM-1129): this review's, the default, or everything in the range */
  let scope = $state<FileScope>(stored.scope === 'range' ? 'range' : 'review');
  /** This review's lines colored apart from the range's others (ATM-1129), off by default */
  let color = $state(stored.color === true);
  $effect(() => writeStored(LAYOUT_KEY, { mode, view: rendered, tree: width, wrap, scope, color }));
  // In the tree's order (ATM-596): the diffs, moving between files, the round's select and the Viewed count follow it.
  // Of the scope the files sidebar's toggle says (ATM-1129): this review's own files, or every file of its range
  const files = $derived(treeOrder(scopedFiles(view.files, scope)));
  /** Whether the range holds a file another task changed: the scope's toggle shows only then */
  const others = $derived(hasOthers(view.files));
  /** Whether atm said whose any line is: coloring the review's lines is offered only then */
  const owned = $derived(view.files.some((f) => f.review_lines));
  /** A live review: its working copy followed as it is made (ATM-576); how it is shown, not what may be done */
  const live = $derived(review.status === 'live');
  const rounds = $derived(page.rounds.map((r) => r.number));
  // What came since the page opened (ATM-733): what it showed first is seen; a comment after it is new until it has
  // been in view (ChainBox marks it, through `setUnseenMarks`), a round until the Diffs show it. The page is one
  // review's (ATM-675), so another review starts again
  let seen = $state.raw<ReadState>(
    untrack(() =>
      seenAtFirst(
        page.chains,
        page.rounds.map((r) => r.number),
      ),
    ),
  );
  const unseen = $derived(unseenOf(seen, page.chains, rounds, page.you));
  setUnseenMarks({
    isNew: (id) => unseen.comments.has(id),
    seen: (id) => {
      if (unseen.comments.has(id)) seen = withSeen(seen, [id]);
    },
  });
  $effect(() => {
    const round = unseen.round;
    if (round !== null && tab === 'diffs' && !view.now && view.round === round)
      untrack(() => (seen = { ...seen, round }));
  });
  // A files round's tree holds only its files: a document's other files are the working copy's (ATM-1105)
  const trees = $derived(filesRoundTrees(page));
  const sideOf = (revision: string | null) => (revision ? side(revision, trees.get(revision)) : null);
  const totals = $derived(fileTotals(files));

  // The sub-tab: the address's (ATM-697), followed when it changes (Back, Forward); without one, Diffs when the address
  // names a file, else Overview. Another chosen is the address's to show, through `onsection`
  const sectionOf = (named: ReviewSection | undefined) => named ?? (file ? 'diffs' : 'overview');
  let tab = $state<ReviewSection>(untrack(() => sectionOf(section)));
  $effect.pre(() => {
    const next = sectionOf(section);
    untrack(() => {
      if (next !== tab && next === 'diffs') backToDiffs = true;
      tab = next;
    });
  });
  function chooseTab(next: ReviewSection) {
    if (next === tab) return;
    if (next === 'diffs') backToDiffs = true;
    tab = next;
    onsection?.(next);
  }

  // Each sub-tab keeps its place (ATM-730): a tab's pane is made again when it is shown, so where it was scrolled is
  // kept here as it scrolls, and put back when it comes back (the tab's Back and Forward too). The Overview, the
  // Comments and the tree by their scroll; the diffs by the first card in view and how far up it is scrolled, as
  // their cards are made again at an estimate's height until drawn (the card is held there while they settle, as a
  // file gone to is)
  type Place = { path: string; top: number };
  const places: { overview: number; comments: number; tree: number; diffs: Place | null } = {
    overview: 0,
    comments: 0,
    tree: 0,
    diffs: null,
  };
  /** The diffs come back on their place: unless a file is gone to (`showFile`) or a change or comment (`jump`) */
  let backToDiffs = false;
  /** A pane that keeps its scroll in `places[key]`, put back when the pane is made */
  function keepsPlace(key: 'overview' | 'comments' | 'tree') {
    return (el: HTMLElement) => {
      el.scrollTop = places[key];
      const save = () => (places[key] = el.scrollTop);
      el.addEventListener('scroll', save, { passive: true });
      return () => el.removeEventListener('scroll', save);
    };
  }

  // The comment in view (ATM-697): once its tab has drawn it, scrolled to the middle and marked; each comment once
  let commentShown: string | null = null;
  $effect(() => {
    const id = comment;
    void tab;
    void allChains;
    if (!id || id === commentShown) return;
    untrack(() => void showComment(id));
  });
  async function showComment(id: string) {
    for (let i = 0; i < 120; i++) {
      const el = document.querySelector<HTMLElement>(`#review-page [data-comment="${CSS.escape(id)}"]`);
      if (el) {
        commentShown = id;
        if (pinned) release();
        for (const old of document.querySelectorAll('.review-comment-in-view'))
          old.classList.remove('review-comment-in-view');
        el.classList.add('review-comment-in-view');
        el.scrollIntoView({ block: 'center' });
        return;
      }
      await new Promise((r) => requestAnimationFrame(r));
    }
  }

  const hasMarkdown = $derived(files.some((f) => /\.(md|markdown|mdx)$/i.test(f.path)));

  // Zoom (ATM-978): a level for each view, kept in this browser (lib/zoom.ts). Every diff's code text at it; in the
  // rendered view, a Markdown file's page scaled to it too
  let zooms = $state({ source: storedZoom('diff-source'), rendered: storedZoom('diff-rendered') });
  const zoom = $derived(zooms[rendered]);
  function setZoom(level: number) {
    const next = clampZoom(level);
    zooms = { ...zooms, [rendered]: next };
    storeZoom(rendered === 'source' ? 'diff-source' : 'diff-rendered', next);
  }

  // A file folds once viewed; its fold button opens or folds it again whatever its tick
  let folds = $state<Record<string, boolean>>({});
  const folded = (f: ViewFile) => folds[f.path] ?? isViewed(f);
  function toggleViewed(f: ViewFile) {
    const rest = { ...folds };
    delete rest[f.path];
    folds = rest;
    onviewed(f);
  }
  const viewedCount = $derived(files.filter((f) => isViewed(f)).length);

  // The list of diffs, and the file at its top (the tree marks it; ] [ and v act on it)
  let list = $state<HTMLElement | null>(null);
  let atFile = $state<string | null>(null);
  const cards = () => [...(list?.querySelectorAll<HTMLElement>('.review-file-card') ?? [])];
  /** The file gone to (the tree, ] and [): it stays the one marked while its card is in view, even where the list
   * can't scroll it to the top (the last files) */
  let chosen: string | null = null;
  function findTop() {
    const box = list?.getBoundingClientRect();
    if (!box) return;
    const kept = chosen
      ? cards()
          .find((c) => c.dataset.file === chosen)
          ?.getBoundingClientRect()
      : undefined;
    if (kept && kept.top >= box.top - 4 && kept.top < box.bottom) {
      atFile = chosen;
      return;
    }
    chosen = null;
    const card = cards().find((c) => c.getBoundingClientRect().bottom > box.top + 48);
    atFile = card?.dataset.file ?? null;
  }
  // A live review keeps the place read itself (ATM-687): its files change under the reader, and WebKit's own scroll
  // anchoring, anchored inside a card a live update drew again, moved the pane by the card's height (1,033 px). Its
  // pane has the browser's anchoring off (`.live`), and the first card in view is kept where it is when a card above
  // it changes size (the cards' ResizeObserver, below); a card that grows below the place read moves nothing anyway
  let reading: Place | null = null;
  /** The first card in view, and how far its top is from the pane's */
  function firstInView(): Place | null {
    const el = list;
    if (!el?.isConnected) return null;
    const top = el.getBoundingClientRect().top;
    const card = cards().find((c) => c.getBoundingClientRect().bottom > top + 1);
    return card?.dataset.file ? { path: card.dataset.file, top: card.getBoundingClientRect().top - top } : null;
  }
  /** What a live update keeps in place */
  function remember() {
    reading = firstInView();
  }
  /** That card back where it was, the list scrolled by the difference */
  function keepReading() {
    const el = list;
    const card = reading ? cardOf(reading.path) : null;
    if (!el || !card || !reading) return remember();
    const off = card.getBoundingClientRect().top - el.getBoundingClientRect().top - reading.top;
    if (Math.abs(off) >= 1) el.scrollTop += off;
  }
  let scrolling = 0;
  function onscroll() {
    if (live) remember();
    if (scrolling) return;
    scrolling = requestAnimationFrame(() => {
      scrolling = 0;
      findTop();
      // The diffs' place for the way back to them (a pane already gone keeps the last one)
      const place = firstInView();
      if (place) places.diffs = place;
    });
  }

  let writing: (() => void) | null = null;
  onDestroy(() => writing?.());
  // What was written and not sent is this review's (ATM-732): another review's page starts with none (`openUnsent`);
  // what waits to be kept is kept now (ATM-883)
  onDestroy(() => leaveUnsent(autosaver));
  /** A link in the summary or a comment to a document of the project (ATM-586): a file the round changed opens its diff
   * here, the review being about it; anything else, or a document's heading or text, the document viewer */
  function openLink(ref: DocumentRef) {
    if (!ref.heading && !ref.text && files.some((f) => f.path === ref.path)) void showFile(ref.path);
    else ondocument?.(ref);
  }
  setDocumentLinks(openLink);
  // What its texts' own frontmatter names, from the project's working copy (ATM-1102). Read when a text is drawn
  setFileTexts((path) => readText?.(path) ?? Promise.resolve(null));
  // The keys in its texts: links to their tasks (ATM-593). Read when a text is drawn, so the latest handlers apply
  setTaskLinks({
    known: (key) => tasks?.known(key) ?? false,
    open: (key, newTab) => tasks?.open(key, newTab),
  });

  /** The file just gone to: its card is made at once, the others after it */
  let wanted = $state<string | null>(null);
  const cardOf = (path: string) =>
    list?.querySelector<HTMLElement>(`.review-file-card[data-file="${CSS.escape(path)}"]`) ?? null;
  /** `card` at the list's top (or `at` px below it, a negative `at` scrolled into it), as near as it scrolls: the list
   * scrolled by the difference, and nothing else (ATM-656: `scrollIntoView` also scrolls what holds the list, and in
   * WebKit landed a few px off one time in two) */
  function toTop(card: HTMLElement | null, at = 0) {
    const el = list;
    if (!el || !card) return;
    const off = card.getBoundingClientRect().top - el.getBoundingClientRect().top - at;
    if (Math.abs(off) >= 1) el.scrollTop += off;
  }
  /** Go to file `path` on the Diffs tab; with `address`, the address follows (the sub-tab and file, and the comment gone
   * to from the Comments tab) */
  async function showFile(path: string, address = true, comment: string | null = null) {
    tab = 'diffs';
    backToDiffs = false;
    holdNearCards();
    wanted = path;
    pinOffset = 0;
    await tick();
    toTop(cardOf(path));
    atFile = chosen = pinned = path;
    // The address follows once the page is idle: the file is drawn first (a navigation re-renders the layout)
    writing?.();
    if (address) writing = whenIdle(() => (comment ? onfile(path, comment) : onfile(path)));
  }

  // The file gone to stays at the top while the cards around it are made (each as tall as its diff, not its
  // estimate), until the user scrolls, clicks or presses a key in the list, or another jump
  // While it is held (ATM-693), nothing moves it: the cards above it keep their heights (ReviewFile `frozen`: out of view
  // above it, so not seen), and the browser's scroll anchoring is off in the pane (`.held`). WebKit, anchoring, scrolled
  // the pane a line when the held card's content was drawn again, which changed no card's size, so this observer never
  // put it back (19 px for a few frames, 1 jump in 8); and the observer's own correction, when a card above changed
  // size, came a frame late in WebKit (96 px off for that frame). Once the reader moves, both are back
  let pinned = $state<string | null>(null);
  /** How far below the pane's top the held card stands (negative: scrolled into it, the diffs' place kept, ATM-730) */
  let pinOffset = 0;
  const pinnedAt = $derived(pinned === null ? -1 : files.findIndex((f) => f.path === pinned));
  /** The hold ended: the cards above take their own heights again, in the same update the pane's anchoring comes back,
   * so no anchor has seen them change; the file held stays where it was, the pane scrolled by what they changed */
  function release() {
    const el = list;
    const card = pinned ? cardOf(pinned) : null;
    const before = card ? card.getBoundingClientRect().top : null;
    pinned = null;
    if (!el || !card || before === null) return;
    void tick().then(() => {
      const off = card.getBoundingClientRect().top - before;
      if (Math.abs(off) >= 1) el.scrollTop += off;
    });
  }
  $effect(() => {
    const el = list;
    void files;
    if (!el) return;
    const unpin = () => {
      if (pinned) release();
    };
    const settle = new ResizeObserver(() => {
      if (pinned) toTop(cardOf(pinned), pinOffset);
      else if (live) keepReading();
    });
    for (const card of el.querySelectorAll('.review-file-card')) settle.observe(card);
    const events = ['wheel', 'touchstart', 'mousedown', 'keydown'] as const;
    for (const name of events) el.addEventListener(name, unpin, { passive: true });
    return () => {
      settle.disconnect();
      for (const name of events) el.removeEventListener(name, unpin);
    };
  });
  // The address's file, once the list is there
  let opened = false;
  $effect(() => {
    if (opened || !list || !file || !files.some((f) => f.path === file)) return;
    opened = true;
    void showFile(file, false);
  });
  // Back on the Diffs tab: the list where it was left (ATM-730), its first card in view held at the same height while
  // the cards around it are made; a file the round no longer has leaves the list at its top
  $effect(() => {
    if (!list || !backToDiffs) return;
    backToDiffs = false;
    const place = places.diffs;
    if (!place || !files.some((f) => f.path === place.path)) return;
    untrack(() => void backTo(place));
  });
  async function backTo(place: Place) {
    holdNearCards();
    wanted = place.path;
    await tick();
    const card = cardOf(place.path);
    if (!card) return;
    pinOffset = place.top;
    toTop(card, pinOffset);
    pinned = place.path;
    findTop();
  }

  function stepFile(by: number) {
    const i = files.findIndex((f) => f.path === (atFile ?? files[0]?.path));
    const next = files[i + by];
    if (next) void showFile(next.path);
  }

  // The previous and next change, or comment, across the files: the next one below (or above) the last one gone to,
  // or the top of the list; a file not made yet is made first, and its first (or last) one gone to
  const TARGETS = {
    change: { marks: '[data-change]', pending: '.review-file-card[data-pending]', inside: '[data-change]' },
    comment: {
      marks: '.review-file-card .chain',
      pending: '.review-file-card[data-pending][data-comments]',
      inside: '.chain',
    },
  } as const;
  let at: Element | null = null;
  /** Wait for a card's diff to show what is looked for: its sides load first */
  async function marksOf(card: HTMLElement, selector: string) {
    for (let i = 0; i < 120; i++) {
      const marks = card.querySelectorAll(selector);
      if (marks.length) return [...marks];
      await new Promise((r) => requestAnimationFrame(r));
    }
    return [];
  }
  async function jump(back: boolean, kind: keyof typeof TARGETS = 'change') {
    chooseTab('diffs');
    backToDiffs = false;
    holdNearCards();
    if (pinned) release();
    await tick();
    if (!list) return;
    const target = TARGETS[kind];
    const from = at?.isConnected ? at.getBoundingClientRect().top : list.getBoundingClientRect().top + (back ? 0 : -1);
    // In page order (a rendered split's two sides interleave)
    const marks = [...list.querySelectorAll<HTMLElement>(`${target.marks}, ${target.pending}`)]
      .map((el) => ({ el, top: el.getBoundingClientRect().top }))
      .sort((a, b) => a.top - b.top);
    const above = marks.filter((m) => m.top < from - 2);
    let to: Element | undefined = back ? above.at(-1)?.el : marks.find((m) => m.top > from + 2)?.el;
    if (!to) return;
    if (to.matches('.review-file-card')) {
      wanted = (to as HTMLElement).dataset.file ?? null;
      to.scrollIntoView({ block: 'start' });
      const found = await marksOf(to as HTMLElement, target.inside);
      to = back ? found.at(-1) : found[0];
      if (!to) return;
    }
    for (const old of list.querySelectorAll('.review-current-change')) old.classList.remove('review-current-change');
    to.classList.add('review-current-change');
    to.scrollIntoView({ block: 'center' });
    at = to;
    chosen = null;
    findTop();
  }

  // Find in the diffs (ATM-794): ⌘F (Ctrl+F) on the Diffs tab. The files drawn are searched as they read (lib/find.ts),
  // both sides, their paths and comments too; the files further down, not drawn yet, by their patch, counted apart,
  // and gone to by next once the drawn ones are passed: the page draws only the files near the view
  let finding = $state(false);
  let findQuery = '';
  let found = $state.raw<Range[]>([]);
  let foundAt = $state(-1);
  let foundElsewhere = $state.raw<string[]>([]);
  const isDrawn = (path: string) => !!cardOf(path)?.querySelector('.diff-line, .compmd-page');
  const cardPathOf = (range: Range) =>
    range.startContainer.parentElement?.closest<HTMLElement>('.review-file-card')?.dataset.file ?? null;
  function search(query: string, keepAt: string | null = null) {
    findQuery = query;
    const wantedText = normalized(query);
    const cards = list ? [...list.querySelectorAll<HTMLElement>('.review-file-card')] : [];
    found = wantedText ? cards.flatMap((card) => findAll(card, query)) : [];
    const drawnWith = new Set(found.map(cardPathOf));
    foundElsewhere = wantedText
      ? files
          .filter((f) => !drawnWith.has(f.path) && !isDrawn(f.path) && normalized(f.patch).includes(wantedText))
          .map((f) => f.path)
      : [];
    const first = keepAt === null ? 0 : found.findIndex((r) => cardPathOf(r) === keepAt);
    foundAt = found.length ? Math.max(0, first) : -1;
    showFound();
  }
  function showFound() {
    markMatches(found, foundAt);
    const range = found[foundAt];
    const el = list;
    if (!range || !el) return;
    if (pinned) release();
    const [box, view] = [range.getBoundingClientRect(), el.getBoundingClientRect()];
    if (box.top >= view.top + 48 && box.bottom <= view.bottom - 16) return;
    el.scrollTop += box.top - view.top - view.height / 3;
  }
  /** The next file further down (or back up) with the text, not drawn yet, from the match shown */
  function elsewhereFrom(step: 1 | -1): string | null {
    if (!foundElsewhere.length) return null;
    const at = files.findIndex((f) => f.path === (found[foundAt] ? cardPathOf(found[foundAt]) : atFile));
    const order = files.map((f) => f.path).filter((p) => foundElsewhere.includes(p));
    const index = (p: string) => files.findIndex((f) => f.path === p);
    return step === 1
      ? (order.find((p) => index(p) > at) ?? null)
      : ([...order].reverse().find((p) => index(p) < at) ?? null);
  }
  async function stepFound(step: 1 | -1) {
    if (found.some((r) => !r.startContainer.isConnected))
      search(findQuery, found[foundAt] ? cardPathOf(found[foundAt]) : null);
    const past = step === 1 ? foundAt + 1 >= found.length : foundAt - 1 < 0;
    const there = past ? elsewhereFrom(step) : null;
    if (there) {
      await goToFound(there, step);
      return;
    }
    foundAt = stepped(foundAt, found.length, step);
    showFound();
  }
  /** A file further down with the text: drawn, then its first (or, going back, last) match shown */
  async function goToFound(path: string, step: 1 | -1) {
    await showFile(path, false);
    const frame = () => new Promise((r) => requestAnimationFrame(r));
    for (let i = 0; i < 120 && !isDrawn(path); i++) await frame();
    for (let i = 0; i < 120 && cardOf(path)?.querySelector('.compmd:not([data-compmd="ready"])'); i++) await frame();
    search(findQuery, path);
    if (step === -1) {
      const inIt = found.map((r, i) => (cardPathOf(r) === path ? i : -1)).filter((i) => i >= 0);
      if (inIt.length) foundAt = inIt[inIt.length - 1];
      showFound();
    }
  }
  function closeFind() {
    finding = false;
    found = [];
    foundAt = -1;
    foundElsewhere = [];
    markMatches([], -1);
  }
  $effect(() => {
    if (tab !== 'diffs') untrack(closeFind);
  });
  const elsewhereSaid = $derived(
    foundElsewhere.length ? `in ${foundElsewhere.length} more file${foundElsewhere.length === 1 ? '' : 's'}` : null,
  );

  /** The diffs' find, taken before the page's other keys: never the browser's, nor the menu's Find, which the page
   * runs from its keys on Windows and Linux (ATM-1024). A document open over the review keeps its own. */
  function findKey(e: KeyboardEvent) {
    if (tab !== 'diffs' || document.getElementById('doc-viewer')) return;
    // The diffs' zoom (ATM-978), not the browser's, which would grow the whole dashboard; a box being typed in keeps
    // its keys
    const zoomed = zoomKey(e, zoom);
    if (zoomed !== null && !(e.target as Element | null)?.closest?.('input, textarea, [contenteditable="true"]')) {
      e.preventDefault();
      e.stopImmediatePropagation();
      setZoom(zoomed);
      return;
    }
    if (!isFindKey(e)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (finding) document.querySelector<HTMLInputElement>('#find-input')?.select();
    finding = true;
  }

  function onkeydown(e: KeyboardEvent) {
    if (finding && e.key === 'Escape') {
      closeFind();
      return;
    }
    const key = tab === 'diffs' ? diffKey(e) : null;
    if (!key) return;
    e.preventDefault();
    void keyActions[key]();
  }
  const keyActions: Record<DiffKey, () => unknown> = {
    'next-change': () => jump(false),
    'previous-change': () => jump(true),
    'next-comment': () => jump(false, 'comment'),
    'previous-comment': () => jump(true, 'comment'),
    'next-file': () => stepFile(1),
    'previous-file': () => stepFile(-1),
    viewed: () => {
      const top = files.find((f) => f.path === (atFile ?? files[0]?.path));
      if (top) toggleViewed(top);
    },
  };

  // The splitter: dragged, or moved with the arrow keys
  let split = $state<HTMLElement>();
  /** The width the tree and the diffs share (the window's, before the page is laid out) */
  const pageWidth = () => split?.clientWidth || window.innerWidth;
  function drag(e: PointerEvent) {
    const bar = e.currentTarget as HTMLElement;
    bar.setPointerCapture(e.pointerId);
    const left = split?.getBoundingClientRect().left ?? 0;
    const move = (m: PointerEvent) => (width = treeWidth(m.clientX - left, pageWidth()));
    const up = () => {
      bar.removeEventListener('pointermove', move);
      bar.removeEventListener('pointerup', up);
    };
    bar.addEventListener('pointermove', move);
    bar.addEventListener('pointerup', up);
  }
  function nudge(e: KeyboardEvent) {
    const by = { ArrowLeft: -16, ArrowRight: 16 }[e.key];
    if (!by) return;
    e.preventDefault();
    width = treeWidth(width + by, pageWidth());
  }

  // What outlives the Overview's and the Comments tab's panes, made again each time they are shown: whether the comment
  // box on the review is open (open again with what was being typed when the page was last left, ATM-883), and which
  // chains the Comments tab lists
  let composing = $state(!!unsent('review-comment')?.text);
  let filter = $state<ChainFilter>('all');
  const chainCounts = $derived({
    all: allChains.length,
    open: allChains.filter(isOpen).length,
    resolved: allChains.filter((c) => isResolved(c)).length,
  });
  /** A chain's link on the Comments tab: its file's diff, at it, or the Overview for the review's own */
  function showWhere(chain: PlacedChain) {
    if (chain.anchor.path) void showFile(chain.anchor.path, true, chain.comments[0]?.id ?? null);
    else chooseTab('overview');
  }

  // `fresh`: what came under each since the page opened (ATM-733): the review's own comments (the Overview's
  // conversation), the files' and a new round (the Diffs), all of them (the Comments)
  const tabs = $derived([
    { id: 'overview', label: 'Overview', icon: 'info', count: null, open: 0, fresh: unseen.general, round: false },
    {
      id: 'diffs',
      label: 'Diffs',
      icon: 'file-diff',
      count: files.length,
      open: 0,
      fresh: unseen.onFiles,
      round: unseen.round !== null,
    },
    // The open ones beside the total (ATM-614): *Comments 7 (2 open)*
    {
      id: 'comments',
      label: 'Comments',
      icon: 'message-square',
      count: allChains.length,
      open: chainCounts.open,
      fresh: unseen.general + unseen.onFiles,
      round: false,
    },
  ] as const);
  /** A tab's badge's words: how many new comments, and a new round */
  const freshText = (t: { fresh: number; round: boolean }) =>
    [t.fresh ? `${t.fresh} new` : '', t.round ? `round ${unseen.round}` : ''].filter(Boolean).join(', ');
</script>

<svelte:window {onkeydown} />
<svelte:document onkeydowncapture={findKey} />

<article class="review-page" id="review-page" data-review={review.reference} data-tab={tab} aria-busy={busy}>
  <header class="review-top">
    <ReviewHeader
      {page}
      {project}
      {taskHref}
      {tasks}
      {backHref}
      {backLabel}
      {busy}
      {pendingDrafts}
      {onback}
      {onsubmit}
      {onclose}
      {onpoke}
      {onreopen}
      {onskip}
      {appTab}
      {titleHost}
    />
    <div class="review-top-row review-bar">
      <div class="review-tabs" role="tablist" aria-label="Review">
        {#each tabs as t (t.id)}
          <button
            role="tab"
            id="review-tab-{t.id}"
            aria-selected={tab === t.id}
            onclick={() => chooseTab(t.id)}
            aria-label={t.open ? `${t.label}: ${t.count}, ${t.open} open` : undefined}
            ><Icon name={t.icon} size={15} /><span class="review-tab-label">{t.label}</span>{#if t.count !== null}<span
                class="review-count">{t.count}</span
              >{/if}{#if t.open}<span class="review-count-open">({t.open} open)</span>{/if}{#if t.fresh || t.round}<span
                class="review-new"
                data-new={t.id}
                title="Came while you had the review open">{freshText(t)}</span
              >{/if}</button
          >
        {/each}
      </div>
      {#if tab === 'diffs'}
        <div class="review-tools">
          <label class="review-select">
            <span>Round</span>
            <select
              id="review-round"
              value={view.now ? 'now' : String(view.round)}
              onchange={(e) => {
                const value = e.currentTarget.value;
                onround(value === 'now' ? null : Number(value), null);
              }}
            >
              {#if live}<option value="now">Now, as it is being made</option>{/if}
              <!-- A new round is offered by the button beside it, not by a longer option: the picker keeps its width, so
                   the bar never wraps under the reader (ATM-866) -->
              {#each rounds as n (n)}<option value={String(n)}>{n} of {rounds.length}</option>{/each}
            </select>
          </label>
          {#if unseen.round !== null}<button
              class="review-new review-new-round"
              id="review-new-round"
              title="Show round {unseen.round}, new since you opened the review"
              onclick={() => onround(unseen.round, null)}>Round {unseen.round} new</button
            >{/if}
          <select
            class="review-select-bare"
            id="review-against"
            aria-label="Showing"
            value={view.against ?? ''}
            onchange={(e) => onround(view.round, e.currentTarget.value ? Number(e.currentTarget.value) : null)}
          >
            <!-- ATM-725: a round's whole change (from the review's base), what changed since an earlier round, or the
                 round's own increment (since the round before) -->
            <option value="">Round {view.round} (whole)</option>
            {#each rounds.filter((n) => n < view.round) as n (n)}<option value={n}
                >{n === view.round - 1 ? `Round ${view.round} only` : `Since round ${n}`}</option
              >{/each}
          </select>
          <span class="review-progress" title="{viewedCount} of {files.length} files viewed">
            <span class="review-meter"
              ><span style:width="{files.length ? (viewedCount / files.length) * 100 : 0}%"></span></span
            >
            <span class="review-viewed-count">{viewedCount} of {files.length} viewed</span>
          </span>
          <span class="review-tool-divider" aria-hidden="true"></span>
          <div class="review-icons" role="group" aria-label="Changes">
            <Icon name="file-diff" size={14} />
            <button
              class="review-icon-button"
              id="review-prev-change"
              aria-label="Previous change"
              title="Previous change (p)"
              onclick={() => jump(true)}><Icon name="chevron-up" size={16} /></button
            >
            <button
              class="review-icon-button"
              id="review-next-change"
              aria-label="Next change"
              title="Next change (n)"
              onclick={() => jump(false)}><Icon name="chevron-down" size={16} /></button
            >
          </div>
          <div class="review-icons" role="group" aria-label="Comments">
            <Icon name="message-square" size={14} />
            <button
              class="review-icon-button"
              id="review-prev-comment"
              aria-label="Previous comment"
              title="Previous comment (Shift C)"
              onclick={() => jump(true, 'comment')}><Icon name="chevron-up" size={16} /></button
            >
            <button
              class="review-icon-button"
              id="review-next-comment"
              aria-label="Next comment"
              title="Next comment (c)"
              onclick={() => jump(false, 'comment')}><Icon name="chevron-down" size={16} /></button
            >
          </div>
          <span class="review-tool-divider" aria-hidden="true"></span>
          <div class="review-segmented" role="group" aria-label="Layout">
            <button aria-pressed={mode === 'split'} aria-label="Split" title="Split" onclick={() => (mode = 'split')}
              ><Icon name="columns-2" size={15} /></button
            >
            <button
              aria-pressed={mode === 'unified'}
              aria-label="Unified"
              title="Unified"
              onclick={() => (mode = 'unified')}><Icon name="rows-2" size={15} /></button
            >
            <!-- The file as it is after the change, nothing marked (ATM-731) -->
            <button
              aria-pressed={mode === 'final'}
              aria-label="Final"
              title="Final: the file after the change"
              onclick={() => (mode = 'final')}><Icon name="file-text" size={15} /></button
            >
          </div>
          <div class="review-segmented" role="group" aria-label="Lines">
            <span class="review-wrap-hint">
              <button
                id="review-wrap"
                aria-pressed={wrap}
                aria-label="Wrap"
                title="Wrap long lines"
                onclick={() => (wrap = !wrap)}><Icon name="wrap-text" size={15} /></button
              >
            </span>
            {#if owned}
              <!-- This review's lines and the range's others colored apart (ATM-1129), off by default -->
              <button
                id="review-color"
                aria-pressed={color}
                aria-label="Color this review's lines"
                title="Color this review's lines: other tasks' changes in gray"
                onclick={() => (color = !color)}><Icon name="palette" size={15} /></button
              >
            {/if}
          </div>
          {#if hasMarkdown}
            <div class="review-segmented" role="group" aria-label="View">
              <button
                aria-pressed={rendered === 'source'}
                aria-label="Source"
                title="Source"
                onclick={() => (rendered = 'source')}><Icon name="code" size={15} /></button
              >
              <button
                aria-pressed={rendered === 'rendered'}
                aria-label="Rendered"
                title="Rendered, as the document viewer shows it. Its document style and text size are in Settings (⋯)"
                onclick={() => (rendered = 'rendered')}><Icon name="eye" size={15} /></button
              >
            </div>
          {/if}
          <!-- Zoom (ATM-978): smaller, the level (a click resets it), larger; the view's own level -->
          <div class="review-segmented review-zoom" id="review-zoom" role="group" aria-label="Zoom">
            <button
              id="review-zoom-out"
              aria-label="Zoom out"
              title="Zoom out"
              disabled={zoom <= ZOOM_MIN}
              onclick={() => setZoom(zoomOut(zoom))}><Icon name="minus" size={13} /></button
            >
            <button
              class="review-zoom-level"
              id="review-zoom-level"
              aria-label="Zoom {zoom}%, reset"
              title="Reset the zoom"
              onclick={() => setZoom(100)}>{zoom}%</button
            >
            <button
              id="review-zoom-in"
              aria-label="Zoom in"
              title="Zoom in"
              disabled={zoom >= ZOOM_MAX}
              onclick={() => setZoom(zoomIn(zoom))}><Icon name="plus" size={13} /></button
            >
          </div>
        </div>
      {/if}
    </div>
    {#if tab === 'diffs' && shownNote}
      <!-- The round shown's own note, folded (ATM-1115): what this round changed, beside its diff -->
      <div class="review-top-row review-shown-note">
        <RoundNoteCard
          id="review-round-note"
          note={shownNote}
          label="Round {shownNote.round}'s note"
          onopen={openLink}
          {tasks}
          {readText}
        />
      </div>
    {/if}
  </header>

  {#if problem}<p class="review-problem" role="alert">{problem}</p>{/if}

  {#if tab === 'overview'}
    <ReviewOverview
      {page}
      chains={allChains}
      fileCount={files.length}
      {totals}
      counts={chainCounts}
      {tasks}
      {taskHref}
      {readText}
      {busy}
      {pendingDrafts}
      bind:composing
      keepsPlace={keepsPlace('overview')}
      onopen={openLink}
      onshowround={(round) => {
        onround(round, null);
        tab = 'diffs';
      }}
      {oncomment}
      {ondrafts}
      {onreply}
      {onresolve}
    />
  {:else if tab === 'diffs'}
    <div
      class="review-split"
      role="tabpanel"
      aria-labelledby="review-tab-diffs"
      bind:this={split}
      style:--tree="{width}px"
    >
      <ReviewTree
        reviewId={review.id}
        {files}
        chains={allChains}
        {totals}
        {atFile}
        {isViewed}
        keepsPlace={keepsPlace('tree')}
        {scope}
        {others}
        onscope={(s) => (scope = s)}
        onshow={(path) => void showFile(path)}
        onviewed={toggleViewed}
      />
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (a splitter is
           dragged, and moved with the arrow keys) -->
      <div
        class="review-splitter"
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize the files"
        aria-valuenow={width}
        aria-valuemin={TREE_WIDTH.least}
        tabindex="0"
        onpointerdown={drag}
        onkeydown={nudge}
      ></div>
      <div
        class="review-diffs"
        class:live
        class:held={pinned !== null}
        bind:this={list}
        {onscroll}
        style:--diff-zoom={zoom === 100 ? null : zoom / 100}
      >
        {#if finding}
          <!-- The find bar (ATM-794): at the diffs' top right as they scroll, taking no room -->
          <div class="review-find">
            <FindBar
              count={found.length}
              current={foundAt}
              more={elsewhereSaid}
              onquery={(q) => search(q)}
              onstep={(s) => void stepFound(s)}
              onclose={closeFind}
            />
          </div>
        {/if}
        {#each files as f, i (f.path)}
          <ReviewFile
            file={f}
            {imageAt}
            chains={chainsOf(allChains, f)}
            drifted={driftedOf(allChains, f)}
            elsewhere={elsewhereOf(allChains, f)}
            before={sideOf(f.before)}
            after={sideOf(f.after)}
            viewed={isViewed(f)}
            folded={folded(f)}
            {mode}
            view={rendered}
            {wrap}
            ours={color ? f.review_lines : undefined}
            zoom={rendered === 'rendered' ? zoom : 100}
            {busy}
            {docStyle}
            root={list}
            wanted={f.path === wanted}
            frozen={pinnedAt >= 0 && i < pinnedAt}
            onfold={() => (folds = { ...folds, [f.path]: !folded(f) })}
            onviewed={() => toggleViewed(f)}
            oncomment={(picked, body) => oncomment({ path: f.path, picked, body })}
            {onreply}
            {onresolve}
            onround={(round) => onround(round, null)}
          />
        {/each}
      </div>
    </div>
  {:else}
    <ReviewComments
      chains={allChains}
      counts={chainCounts}
      bind:filter
      keepsPlace={keepsPlace('comments')}
      onwhere={showWhere}
      {onreply}
      {onresolve}
    />
  {/if}
</article>

<style>
  .review-page {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--bg);
    color: var(--text);
    font-size: var(--text-md);
  }
  /* The top bar: the title and the decision, then the tabs and the Diffs tab's tools */
  /* In the page's background, as a project's header: the app's selected tab, in it too, joins it (ATM-608) */
  .review-top {
    flex: none;
    border-bottom: 1px solid var(--border);
    background: var(--bg);
  }
  .review-top-row {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    padding: var(--space-6) var(--space-8) 0;
  }
  .review-bar {
    flex-wrap: wrap;
    padding-top: var(--space-4);
    padding-bottom: 0;
  }
  /* The round shown's note, under the bar (ATM-1115): opened, it scrolls rather than push the diff off the page */
  .review-shown-note {
    padding-top: var(--space-3);
    padding-bottom: var(--space-4);
    border-top: 1px solid var(--border);
    margin-top: var(--space-3);
  }
  .review-shown-note :global(.round-note) {
    flex: 1;
  }
  .review-shown-note :global(.round-note-body) {
    max-height: 30vh;
    overflow: auto;
  }
  /* The tabs */
  .review-tabs {
    display: flex;
    gap: var(--space-2);
  }
  .review-tabs button {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-6) var(--space-5);
    border: none;
    border-bottom: 2px solid transparent;
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-md);
    font-weight: 500;
    cursor: pointer;
  }
  .review-tabs button:hover {
    color: var(--text);
  }
  .review-tabs button[aria-selected='true'] {
    color: var(--text);
    font-weight: 600;
    border-bottom-color: var(--accent);
  }
  .review-count {
    min-width: var(--space-8);
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    background: var(--surface2);
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    text-align: center;
  }
  /* The open comments beside the total, quieter (ATM-614) */
  .review-count-open {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  /* What came while the page was open (ATM-733): on its tab, and the round picker's new round */
  .review-new {
    margin-left: var(--space-2);
    padding: 0 var(--space-3);
    border: none;
    border-radius: var(--radius-pill);
    background: var(--accent);
    color: var(--on-accent);
    font-size: var(--text-xs);
    font-weight: 600;
  }
  /* Over the Round picker's top corner, taking no room in the tools either (ATM-866): an agent's new round never makes
     the bar wrap under the reader */
  .review-new-round {
    position: absolute;
    top: 0;
    left: 0;
    margin: 0;
    transform: translateY(-70%);
    line-height: 1.4;
    white-space: nowrap;
    cursor: pointer;
  }
  /* On a tab, over its top corner, taking no room (ATM-866): appearing while the page is read (an agent's reply), it
     never makes the bar wrap, which moved the document down under the reader */
  .review-tabs button {
    position: relative;
  }
  .review-tabs .review-new {
    position: absolute;
    top: 0;
    right: 0;
    margin: 0;
    transform: translate(25%, -35%);
    line-height: 1.4;
    white-space: nowrap;
    pointer-events: none;
  }
  /* The Diffs tab's tools */
  .review-tools {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-5);
    margin-left: auto;
    padding-bottom: var(--space-4);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .review-select {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .review-tools select {
    height: 28px;
    padding: 0 var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
  }
  .review-progress {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
  .review-meter {
    width: 64px;
    height: var(--space-3);
    border-radius: var(--radius-pill);
    background: var(--surface2);
    overflow: hidden;
  }
  .review-meter span {
    display: block;
    height: 100%;
    background: var(--green);
  }
  .review-tool-divider {
    width: 1px;
    height: var(--space-8);
    background: var(--border);
  }
  .review-icons {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    padding: 0 var(--space-1) 0 var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-muted);
  }
  .review-icon-button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }
  .review-icon-button:hover {
    color: var(--text);
    background: var(--surface2);
  }
  .review-segmented {
    display: flex;
    padding: var(--space-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
  }
  .review-segmented button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    min-width: 28px;
    height: 24px;
    padding: 0 var(--space-3);
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .review-segmented button:hover {
    color: var(--text);
  }
  .review-segmented button[aria-pressed='true'] {
    background: var(--surface2);
    color: var(--text);
    box-shadow: 0 1px 2px color-mix(in srgb, var(--overlay) 25%, transparent);
  }
  .review-problem {
    margin: var(--space-5) var(--space-8) 0;
    padding: var(--space-4) var(--space-6);
    border: 1px solid color-mix(in srgb, var(--red) 40%, transparent);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--red) 10%, transparent);
    color: var(--red);
  }
  /* Diffs: the tree, the splitter, the list */
  .review-split {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: var(--tree) 5px minmax(0, 1fr);
  }
  .review-splitter {
    cursor: col-resize;
    border-left: 1px solid var(--border);
    background: transparent;
    touch-action: none;
    transition: background 0.12s ease;
  }
  .review-splitter:hover,
  .review-splitter:focus-visible {
    background: color-mix(in srgb, var(--accent) 35%, transparent);
    outline: none;
  }
  /* A live review's pane keeps the place read itself (ATM-687, keepReading): the browser's scroll anchoring off */
  .review-diffs.live,
  .review-diffs.held {
    overflow-anchor: none;
  }
  .review-diffs {
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-7);
    padding: var(--space-7) var(--space-8) 50vh;
    background: var(--bg);
  }
  /* The find bar (ATM-794): stuck at the diffs' top right, height 0, its gap taken back, so no card moves */
  .review-find {
    position: sticky;
    top: 0;
    height: 0;
    margin-bottom: calc(-1 * var(--space-7));
    z-index: 6;
  }
  .review-find > :global(*) {
    position: absolute;
    top: calc(-1 * var(--space-4));
    right: calc(-1 * var(--space-4));
  }
  .review-diffs :global(.review-current-change),
  .review-page :global(.review-comment-in-view) {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  @media (max-width: 720px) {
    .review-split {
      grid-template-columns: 1fr;
      grid-template-rows: auto 1fr;
    }
    .review-splitter {
      display: none;
    }
  }
</style>
