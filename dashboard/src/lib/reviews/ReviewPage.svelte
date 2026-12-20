<script lang="ts">
  import { onDestroy, tick, untrack, type Snippet } from 'svelte';
  import type { DocumentRef } from '../documents';
  import type { DocumentSource } from '../documents/source';
  import { readStored, writeStored } from '../prefs';
  import Icon from '../ui/Icon.svelte';
  import FindBar from '../ui/FindBar.svelte';
  import { findAll, markMatches, normalized, stepped } from '../find';
  import { clampZoom, storedZoom, storeZoom, zoomIn, zoomKey, zoomOut, ZOOM_MAX, ZOOM_MIN } from '../zoom';
  import { fileAnnotators, type LineLinks } from './annotations';
  import { Autosaver, type AutosaveStore } from './autosave';
  import { setDraftActions, unfinishedBoxes, withDrafts, type DraftActions } from './drafts';
  import { diffKey, isFindKey, sidebarKey, type DiffKey, type Sidebar } from './keys';
  import { closedSidebars, keepClosedSidebars } from './sidebars';
  import { openTaskLink, setCommentEdits, setDocumentLinks, setFileTexts, setTaskLinks } from './links';
  import type { TaskLinks } from '../compmd';
  import ReviewComments from './ReviewComments.svelte';
  import ReviewFile, { holdNearCards, whenIdle } from './ReviewFile.svelte';
  import ReviewHeader from './ReviewHeader.svelte';
  import ReviewOverview from './ReviewOverview.svelte';
  import ReviewTree from './ReviewTree.svelte';
  import BaselinePicker from './BaselinePicker.svelte';
  import LayoutMenu from './LayoutMenu.svelte';
  import RoundRange from './RoundRange.svelte';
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
    roundNote,
    scopedFiles,
    treeOrder,
    threadsWidth,
    THREADS_WIDTH,
    treeWidth,
    TREE_WIDTH,
    type ChainFilter,
    type FileScope,
  } from './page';
  import { foldsFor } from './thread-folds.svelte';
  import { TOAST_MS, type UpdatesNotice } from './updates';
  import { fly } from 'svelte/transition';
  import ReviewKeys from './ReviewKeys.svelte';
  import type { Chain, LineSelection, PlacedChain, ReviewPageData, ViewFile } from './types';

  // A review's page (docs/review-page-design.md §3, ATM-1136; ATM-574 before it), one page, no tabs: the header's two
  // rows at a fixed height (the title, whose turn it is and the decisions; then the files toggle, the round menu, the
  // tasks, the counts and the threads toggle), and right under it three panes: the files as a tree, the diffs (a bar
  // over them: the previous and next change and comment, the layout, the view, zoom), each file a card that folds once
  // viewed, and the threads (the review's facts, description and the shown round's note, the conversation on the review,
  // every chain). Keys: n / p the next and previous change, c / C the next and previous comment, ] / [ the next and
  // previous file, v the file at the top viewed. Everything it does is the page's: the handlers. Which round and file are
  // shown is the address's.
  // Its parts own their state (ATM-745): the title row and its forms (ReviewHeader), the rounds shown (RoundRange), the
  // review's facts and conversation (ReviewOverview), the file tree and its folds (ReviewTree), the chains
  // (ReviewComments), which key does what (keys.ts); the page keeps the diffs' list and its place.
  let {
    page,
    project = null,
    file = null,
    comment = null,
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
    updates = null,
    onshowupdates,
    ontoast,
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
    onbaseline,
    ondrafts,
    onautosave,
    onedit,
    ondocument,
    appTab,
    titleHost,
    annotations,
  }: {
    /** What is behind a line, read and opened (ATM-1133): the Annotations toggle shows only with it */
    annotations?: LineLinks;
    page: ReviewPageData;
    /** The project's short name (its key), before the reference */
    project?: string | null;
    /** The file in view (its path): the diffs open at it */
    file?: string | null;
    /** A comment in view (the address's `?comment=`, ATM-697): brought into view, and marked */
    comment?: string | null;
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
    /** Others' updates held behind the toast (ATM-1140): nothing on the page moves until the reader's Show */
    updates?: UpdatesNotice | null;
    /** Show: what is held put on the page */
    onshowupdates?: () => void;
    /** The toast closed (its count left on the title row), or opened again from that count */
    ontoast?: (open: boolean) => void;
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
    /** A live review compared with another commit or a branch (ATM-1123); why it wasn't, if it wasn't (its box keeps
     * it) */
    onbaseline?: (revision: string) => Promise<string | null>;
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
  /** The threads sidebar's width (CR-487 c6) */
  let sideWidth = $state(typeof stored.threads === 'number' ? stored.threads : THREADS_WIDTH.default);
  /** Long lines wrap (ATM-588), in Split too, its two sides kept level (ATM-616) */
  let wrap = $state(stored.wrap === true);
  /** The files listed (ATM-1129): this review's, the default, or everything in the range */
  let scope = $state<FileScope>(stored.scope === 'range' ? 'range' : 'review');
  /** This review's lines colored apart from the range's others (ATM-1129), off by default */
  let color = $state(stored.color === true);
  /** What is behind a line shown on the line under the pointer (ATM-1133), off by default */
  let annotating = $state(stored.annotate === true);
  $effect(() =>
    writeStored(LAYOUT_KEY, {
      mode,
      view: rendered,
      tree: width,
      threads: sideWidth,
      wrap,
      scope,
      color,
      annotate: annotating,
    }),
  );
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
  /** A round new since the page opened, or one held behind the toast (ATM-1140): offered, never switched to */
  const newRound = $derived(unseen.round ?? updates?.round ?? null);
  // The toast goes by itself after a few seconds (CR-494 c3); more coming shows it again, from the tab
  $effect(() => {
    if (!updates || updates.closed) return;
    void updates.total;
    const timer = setTimeout(() => ontoast?.(false), TOAST_MS);
    return () => clearTimeout(timer);
  });
  setUnseenMarks({
    isNew: (id) => unseen.comments.has(id),
    seen: (id) => {
      if (unseen.comments.has(id)) seen = withSeen(seen, [id]);
    },
  });
  $effect(() => {
    const round = unseen.round;
    if (round !== null && !view.now && view.round === round) untrack(() => (seen = { ...seen, round }));
  });
  // A files round's tree holds only its files: a document's other files are the working copy's (ATM-1105)
  const trees = $derived(filesRoundTrees(page));
  const sideOf = (revision: string | null) => (revision ? side(revision, trees.get(revision)) : null);
  // What is behind each file's new side's lines (ATM-1133), with Annotations on: one annotator per file, made once per
  // view, at the round's commit (the working copy, a live review's now); none for a side that is no commit
  const roundKind = $derived(page.rounds.find((r) => r.number === view.round)?.kind.kind);
  const annotators = $derived(
    annotations && annotating && rendered === 'source'
      ? fileAnnotators(view.files, !!view.now, roundKind, annotations)
      : null,
  );
  const totals = $derived(fileTotals(files));

  /** The files and the threads shown beside the diffs (§3), each closed by its toggle or its key (ATM-1139), kept per
   * review for the session */
  let closed = $state.raw<ReadonlySet<Sidebar>>(closedSidebars(untrack(() => review.id)));
  let closedFor = untrack(() => review.id);
  $effect.pre(() => {
    const id = review.id;
    if (id === closedFor) return;
    closedFor = id;
    closed = closedSidebars(id);
  });
  const filesOpen = $derived(!closed.has('files'));
  const threadsOpen = $derived(!closed.has('threads'));
  function showSidebar(sidebar: Sidebar, open = closed.has(sidebar)) {
    const rest = [...closed].filter((s) => s !== sidebar);
    const next: ReadonlySet<Sidebar> = new Set(open ? rest : [...rest, sidebar]);
    closed = next;
    keepClosedSidebars(review.id, next);
  }

  /** A card in the diffs, and how far its top is below the pane's */
  type Place = { path: string; top: number };

  // The comment in view (ATM-697): once drawn, scrolled to the middle and marked; each comment once
  let commentShown: string | null = null;
  $effect(() => {
    const id = comment;
    void allChains;
    if (!id || id === commentShown) return;
    untrack(() => void showComment(id));
  });
  async function showComment(id: string) {
    // Its thread opened in the sidebar (ATM-1137), and its mark in the document, when on a file, scrolled to
    const has = (list: Chain['comments']): boolean => list.some((c) => c.id === id || has(c.replies));
    const thread = allChains.find((c) => has(c.comments));
    if (thread) threadFolds.open(thread);
    for (let i = 0; i < 120; i++) {
      const el = document.querySelector<HTMLElement>(`#review-page [data-comment="${CSS.escape(id)}"]`);
      const mark = thread?.anchor.path
        ? document.querySelector<HTMLElement>(`#review-page .thread-mark[data-chain="${CSS.escape(thread.id)}"]`)
        : null;
      if (el && (mark || !thread?.anchor.path)) {
        commentShown = id;
        // The hold ended first: its correction, a tick later, would take back the scroll to the mark
        if (pinned) {
          release();
          await tick();
        }
        for (const old of document.querySelectorAll('.review-comment-in-view'))
          old.classList.remove('review-comment-in-view');
        el.classList.add('review-comment-in-view');
        el.scrollIntoView({ block: 'nearest' });
        mark?.classList.add('review-comment-in-view');
        mark?.scrollIntoView({ block: 'center' });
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
  /** Go to file `path` in the diffs; with `address`, the address follows (the file, and the comment gone to from the
   * threads) */
  async function showFile(path: string, address = true, comment: string | null = null) {
    // Gone to by the page: the address it writes is no file to open
    opened = true;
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
  // The address's file, once the list is there; only when the page went to none itself (a thread's lines clicked
  // writes the address after it: gone to again, its top would be held in view over the comment's lines)
  let opened = false;
  $effect(() => {
    if (opened || !list || !file || !files.some((f) => f.path === file)) return;
    opened = true;
    void showFile(file, false);
  });
  function stepFile(by: number) {
    const i = files.findIndex((f) => f.path === (atFile ?? files[0]?.path));
    const next = files[i + by];
    if (next) void showFile(next.path);
  }

  // The previous and next change, or comment, across the files: the next one below (or above) the last one gone to,
  // or the top of the list; a file not made yet is made first, and its first (or last) one gone to
  const TARGETS = {
    change: { marks: '[data-change]', pending: '.review-file-card[data-pending]', inside: '[data-change]' },
    // A thread's mark in the document (ATM-1137): the thread is in the sidebar
    comment: {
      marks: '.review-file-card .thread-mark',
      pending: '.review-file-card[data-pending][data-comments]',
      inside: '.thread-mark',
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
    // The next or previous thread (§5): opened in the sidebar too, both sides together
    const thread = kind === 'comment' ? allChains.find((c) => c.id === (to as HTMLElement).dataset.chain) : null;
    if (thread) void openThread(thread, false);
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
  const elsewhereSaid = $derived(
    foundElsewhere.length ? `in ${foundElsewhere.length} more file${foundElsewhere.length === 1 ? '' : 's'}` : null,
  );

  /** The diffs' find, taken before the page's other keys: never the browser's, nor the menu's Find, which the page
   * runs from its keys on Windows and Linux (ATM-1024). A document open over the review keeps its own. */
  function findKey(e: KeyboardEvent) {
    if (document.getElementById('doc-viewer')) return;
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
    const sidebar = sidebarKey(e);
    if (sidebar) {
      e.preventDefault();
      showSidebar(sidebar);
      return;
    }
    const key = diffKey(e);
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
    keys: () => (keysOpen = true),
  };
  // `?`: the page's keys listed (ATM-1142), ⌘ on a Mac and Ctrl elsewhere
  let keysOpen = $state(false);
  const mac = /Mac|iPhone|iPad/.test(globalThis.navigator?.userAgent ?? '');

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
  // The threads' splitter (CR-487 c6): the same, measured from the page's right edge
  function dragThreads(e: PointerEvent) {
    const bar = e.currentTarget as HTMLElement;
    bar.setPointerCapture(e.pointerId);
    const right = split?.getBoundingClientRect().right ?? window.innerWidth;
    const move = (m: PointerEvent) => (sideWidth = threadsWidth(right - m.clientX, pageWidth()));
    const up = () => {
      bar.removeEventListener('pointermove', move);
      bar.removeEventListener('pointerup', up);
    };
    bar.addEventListener('pointermove', move);
    bar.addEventListener('pointerup', up);
  }
  function nudgeThreads(e: KeyboardEvent) {
    const by = { ArrowLeft: 16, ArrowRight: -16 }[e.key];
    if (!by) return;
    e.preventDefault();
    sideWidth = threadsWidth(sideWidth + by, pageWidth());
  }

  // Whether the comment box on the review is open (open again with what was being typed when the page was last left,
  // ATM-883), and which chains the threads list
  let composing = $state(!!unsent('review-comment')?.text);
  let filter = $state<ChainFilter>('all');
  const chainCounts = $derived({
    all: allChains.length,
    open: allChains.filter(isOpen).length,
  });
  /** A chain's link in the threads' list (of the chains on files, CR-487 c2): its file's diff, at it */
  async function showWhere(chain: PlacedChain) {
    showSidebar('threads', true);
    const id = chain.comments[0]?.id ?? null;
    if (!chain.anchor.path) return;
    await showFile(chain.anchor.path, true, id);
    // Gone to now, each click: the address may already name it, and then no update would
    if (!id) return;
    commentShown = null;
    void showComment(id);
  }
  /** Which threads the sidebar shows collapsed (ATM-1137): this review's, kept while the page stays open */
  const threadFolds = $derived(foldsFor(review.reference));
  /** A thread's mark in the document clicked (§5): the sidebar opened, the thread listed, opened and scrolled to */
  async function openThread(chain: Chain, focus = true) {
    showSidebar('threads', true);
    if (filter === 'open' && !isOpen(chain)) filter = 'all';
    threadFolds.open(chain);
    await tick();
    const box = document.querySelector<HTMLElement>(`#review-threads .chain[data-chain="${CSS.escape(chain.id)}"]`);
    box?.scrollIntoView({ block: 'nearest' });
    // Clicked, the focus goes to it; gone to by a key, it stays in the document, for the next key
    if (focus) box?.querySelector<HTMLElement>('.chain-gist')?.focus({ preventScroll: true });
  }
  /** The comments that came since the page opened (ATM-733), on the threads' toggle until seen */
  const freshComments = $derived(unseen.general + unseen.onFiles);
</script>

<svelte:window {onkeydown} />
<svelte:document onkeydowncapture={findKey} />

<article class="review-page" id="review-page" data-review={review.reference} aria-busy={busy}>
  <header class="review-top">
    <ReviewHeader
      {page}
      {project}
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
      info={shownInfo}
      updates={heldUpdates}
    />
  </header>

  <!-- The header's second row gone (CR-487 c3, c22): each sidebar's toggle is in its own header while it is open, and at
       the diffs' header's edge while it is closed; what is shown, the tasks and the counts are on the diffs' header -->
  {#snippet filesToggle()}
    <button
      class="review-toggle review-files-toggle"
      class:review-slide={filesOpen}
      id="review-files-toggle"
      aria-pressed={filesOpen}
      aria-label={filesOpen ? 'Hide the files' : 'Files'}
      title={filesOpen ? 'Hide the files' : 'Show the files'}
      onclick={() => showSidebar('files')}
      ><Icon name="panel-left" size={15} />{#if !filesOpen}&nbsp;Files{/if}</button
    >
  {/snippet}
  {#snippet threadsToggle()}
    <button
      class="review-toggle review-threads-toggle"
      class:review-slide={threadsOpen}
      id="review-threads-toggle"
      aria-pressed={threadsOpen}
      aria-label="Threads: {chainCounts.all}, {chainCounts.open} open"
      title={threadsOpen ? 'Hide the threads' : 'Show the threads'}
      onclick={() => showSidebar('threads')}
      ><Icon name="panel-right" size={15} /> Threads<span class="review-count">{chainCounts.all}</span
      >{#if freshComments}<span class="review-new" data-new="comments" title="Came while you had the review open"
          >{freshComments} new</span
        >{/if}</button
    >
  {/snippet}
  <!-- What is shown and its tasks, in the title row before the poke (CR-487 c24) -->
  {#snippet shownInfo()}
    <span class="review-bar">
      <span class="review-round-anchor">
        {#if page.view.now}
          <!-- A live review has no rounds: its one view is the working copy against its baseline (ATM-1123). One opened
               before, with rounds, keeps its round menu -->
          <BaselinePicker baseline={review.baseline} onbaseline={page.can.baseline?.ok ? onbaseline : undefined} />
        {:else}
          <RoundRange {page} {onround} />
        {/if}
        <!-- A new round is offered by the button over the menu, taking no room: the bar never moves under the reader
             (ATM-866) -->
        {#if newRound !== null}<button
            class="review-new review-new-round"
            id="review-new-round"
            title="Show round {newRound}, new since you opened the review"
            onclick={() => onround(newRound, null)}>Round {newRound} new</button
          >{/if}
      </span>
      {#if review.tasks.length}
        <span class="review-bar-tasks"
          >{#each review.tasks as task, i (task)}{#if i > 0},&nbsp;{/if}{#if taskHref}<a
                class="review-title-task"
                href={taskHref(task)}
                data-task={task}
                onclick={(e) => openTaskLink(tasks, e, task)}
                onauxclick={(e) => e.button === 1 && openTaskLink(tasks, e, task)}>{task}</a
              >{:else}{task}{/if}{/each}</span
        >
      {/if}
    </span>
  {/snippet}
  <!-- The diffs' header's left: the files' toggle once they are closed. The threads' counts are the Conversation
       heading's (CR-487 c27), and the Threads toggle's while the threads are closed -->
  {#snippet diffsHead()}
    <div class="review-diffs-head">
      {#if !filesOpen}{@render filesToggle()}{/if}
    </div>
  {/snippet}

  {#if problem}<p class="review-problem" role="alert">{problem}</p>{/if}

  <div
    class="review-split"
    class:no-files={!filesOpen}
    class:no-threads={!threadsOpen}
    bind:this={split}
    style:--tree="{width}px"
    style:--threads="{sideWidth}px"
  >
    <div class="review-pane" hidden={!filesOpen}>
      <ReviewTree
        reviewId={review.id}
        {files}
        chains={allChains}
        {totals}
        {atFile}
        {isViewed}
        {scope}
        {others}
        onscope={(s) => (scope = s)}
        onshow={(path) => void showFile(path)}
        onviewed={toggleViewed}
        toggle={filesOpen ? filesToggle : undefined}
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
    </div>
    <div class="review-middle">
      <div class="review-tools">
        {@render diffsHead()}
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
        <!-- Split, Unified or Final (ATM-731: the file after the change, nothing marked), Wrap, Annotations and which
             lines are colored (ATM-1129, all by default), in one combo (ATM-1138) -->
        <LayoutMenu bind:mode bind:wrap bind:color bind:annotating colorable={owned} annotatable={!!annotations} />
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
        {#if !threadsOpen}{@render threadsToggle()}{/if}
      </div>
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
            annotate={annotators?.get(f.path)}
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
            onthread={(chain) => void openThread(chain)}
            you={page.you}
          />
        {/each}
      </div>
    </div>
    <!-- The threads (§5, rebuilt by ATM-1137): the review's facts, description and the shown round's note, read once;
         the conversation on the review; then every chain -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (a splitter is
         dragged, and moved with the arrow keys) -->
    <div
      class="review-splitter review-threads-splitter"
      id="review-threads-splitter"
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize the threads"
      aria-valuenow={sideWidth}
      aria-valuemin={THREADS_WIDTH.least}
      tabindex="0"
      hidden={!threadsOpen}
      onpointerdown={dragThreads}
      onkeydown={nudgeThreads}
    ></div>
    <aside class="review-threads" id="review-threads" aria-label="Threads" hidden={!threadsOpen}>
      <div class="review-threads-head">
        {#if threadsOpen}{@render threadsToggle()}{/if}
      </div>
      <ReviewOverview
        {page}
        chains={allChains}
        fileCount={files.length}
        {totals}
        {shownNote}
        {tasks}
        {readText}
        {busy}
        {pendingDrafts}
        bind:composing
        bind:filter
        onopen={openLink}
        {oncomment}
        {ondrafts}
        {onreply}
        {onresolve}
        folds={threadFolds}
      >
        {#snippet after()}
          <ReviewComments
            chains={allChains}
            {filter}
            onwhere={showWhere}
            {onreply}
            {onresolve}
            folds={threadFolds}
            you={page.you}
          />
        {/snippet}
      </ReviewOverview>
    </aside>
  </div>
  <ReviewKeys open={keysOpen} {mac} onclose={() => (keysOpen = false)} />

  <!-- Others' updates held (ATM-1140, §7; CR-494 c3): an icon beside the poke, counting them, that shakes as more come
       and shows them when pressed; under it a toast says what came, for a few seconds or until clicked -->
  {#snippet heldUpdates()}
    {#if updates}
      <span class="review-updates-anchor">
        {#key updates.total}
          <button
            class="review-button review-updates"
            id="review-updates"
            data-updates={updates.total}
            aria-label="Show {updates.total} {updates.total === 1 ? 'update' : 'updates'}: {updates.words}"
            title="Show what came: {updates.words}"
            onclick={() => onshowupdates?.()}
            ><Icon name="message-square" size={15} /><span class="review-updates-count">{updates.total}</span></button
          >
        {/key}
        {#if !updates.closed}
          <div class="review-toast" role="status" aria-live="polite" transition:fly={{ y: -8, duration: 180 }}>
            <!-- One press, anywhere on it, shows them (CR-494 c7) -->
            <button class="review-toast-button" onclick={() => onshowupdates?.()}>
              <span class="review-toast-title"
                >There are new comments or updates on this review. Click to show them.</span
              >
              <span class="review-toast-words">{updates.words}</span>
            </button>
          </div>
        {/if}
      </span>
    {/if}
  {/snippet}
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
  /* The header: the title and the decisions, then the second row (§3), at a fixed height on every review */
  /* In the page's background, as a project's header: the app's selected tab, in it too, joins it (ATM-608) */
  .review-top {
    flex: none;
    border-bottom: 1px solid var(--border);
    background: var(--bg);
  }
  /* What is shown and its tasks, in the title row before the poke (CR-487 c24): one line */
  .review-bar {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-5);
    color: var(--text-muted);
    font-size: var(--text-sm);
    white-space: nowrap;
  }
  /* The diffs' header's left (CR-487 c3): the files' toggle once closed, the counts; the document's tools on the right */
  .review-diffs-head {
    display: flex;
    flex: 1 1 auto;
    align-items: center;
    gap: var(--space-5);
    min-width: 0;
    margin-right: auto;
    color: var(--text-muted);
    white-space: nowrap;
  }
  /* A sidebar's toggle in its own header, while it is open: a slide toggle, its icon only */
  .review-toggle.review-slide {
    padding: var(--space-1) var(--space-2);
    border-color: transparent;
    background: none;
  }
  .review-toggle.review-slide:hover {
    background: var(--surface2);
  }
  .review-threads-head {
    display: flex;
    justify-content: flex-end;
    padding: var(--space-3) var(--space-6) 0;
  }
  .review-toggle {
    position: relative;
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-muted);
    font: inherit;
    cursor: pointer;
  }
  .review-toggle:hover {
    color: var(--text);
  }
  .review-toggle[aria-pressed='true'] {
    background: var(--surface2);
    color: var(--text);
  }
  .review-round-anchor {
    position: relative;
    flex: none;
  }
  .review-bar-tasks {
    overflow: hidden;
    font-family: 'SF Mono', Menlo, Consolas, monospace;
    text-overflow: ellipsis;
  }
  .review-title-task {
    color: var(--accent);
    text-decoration: none;
  }
  .review-title-task:hover {
    text-decoration: underline;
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
  /* What came while the page was open (ATM-733): on the threads' toggle, and the round menu's new round */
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
  /* Over the round menu's top corner, taking no room (ATM-866): an agent's new round never moves the bar under the
     reader */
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
  /* On the threads' toggle, over its top corner, taking no room (ATM-866): appearing while the page is read (an agent's
     reply), it never moves the bar */
  .review-toggle .review-new {
    position: absolute;
    top: 0;
    right: 0;
    margin: 0;
    transform: translate(25%, -35%);
    line-height: 1.4;
    white-space: nowrap;
    pointer-events: none;
  }
  /* The diffs' tools, over them (the document bar's, ATM-1138) */
  .review-tools {
    position: relative;
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-5);
    padding: var(--space-3) var(--space-8);
    border-bottom: 1px solid var(--border);
    font-size: var(--text-sm);
    color: var(--text-muted);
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
  /* Over the page, bottom left, as the toast is bottom right (ATM-1140): saying so moves nothing under the reader */
  .review-problem {
    position: fixed;
    left: var(--space-8);
    bottom: calc(var(--space-10) + var(--space-8));
    /* Over the footer (sticky, 40) */
    z-index: 50;
    max-width: min(560px, calc(100vw - 2 * var(--space-8)));
    margin: 0;
    padding: var(--space-4) var(--space-6);
    border: 1px solid color-mix(in srgb, var(--red) 40%, transparent);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--red) 10%, var(--surface));
    color: var(--red);
    box-shadow: 0 4px 16px color-mix(in srgb, var(--overlay) 30%, transparent);
  }
  /* Others' updates held (ATM-1140, CR-494 c3): the icon beside the poke, its count, a shake as more come */
  .review-updates-anchor {
    position: relative;
    display: inline-flex;
  }
  .review-updates {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
    animation: review-updates-shake 0.6s ease-in-out 2;
  }
  .review-updates-count {
    font-size: var(--text-xs);
    font-weight: 600;
  }
  @keyframes review-updates-shake {
    0%,
    100% {
      transform: rotate(0);
    }
    20%,
    60% {
      transform: rotate(-10deg);
    }
    40%,
    80% {
      transform: rotate(10deg);
    }
  }
  /* What came, under the icon (CR-494 c7): a solid gray panel with a shadowed border, its text a dark gray (the
     theme's panel gray and a softened ink: light themes light gray on dark gray, dark themes the reverse), at the page's
     small size; a press anywhere on it shows what came */
  .review-toast {
    position: absolute;
    top: calc(100% + var(--space-3));
    right: 0;
    z-index: 60;
    width: max-content;
    max-width: 340px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface2);
    box-shadow: 0 6px 20px color-mix(in srgb, var(--overlay) 45%, transparent);
  }
  .review-toast-button {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    width: 100%;
    padding: var(--space-5) var(--space-6);
    border: none;
    border-radius: inherit;
    background: none;
    color: color-mix(in srgb, var(--text) 80%, var(--surface2));
    font: inherit;
    font-size: var(--text-sm);
    line-height: 1.4;
    text-align: left;
    cursor: pointer;
  }
  .review-toast-button:hover {
    background: color-mix(in srgb, var(--text) 6%, transparent);
  }
  .review-toast-words {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  @media (prefers-reduced-motion: reduce) {
    .review-updates {
      animation: none;
    }
  }
  /* The three panes, right under the header (§1): the tree and its splitter, the diffs, the threads; a pane closed takes
     no room */
  .review-split {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: var(--tree) 5px minmax(0, 1fr) 5px var(--threads, 340px);
  }
  .review-split.no-files {
    grid-template-columns: minmax(0, 1fr) 5px var(--threads, 340px);
  }
  .review-split.no-threads {
    grid-template-columns: var(--tree) 5px minmax(0, 1fr);
  }
  .review-split.no-files.no-threads {
    grid-template-columns: minmax(0, 1fr);
  }
  /* The tree and its splitter, grid items of the split; hidden with the Files toggle, kept as they were */
  .review-pane {
    display: contents;
  }
  .review-pane[hidden] {
    display: none;
  }
  .review-middle {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .review-threads {
    min-height: 0;
    overflow: auto;
    background: var(--bg);
  }
  .review-threads[hidden],
  .review-threads-splitter[hidden] {
    display: none;
  }
  /* Both splitters alike (CR-487 c10): one hairline in the middle of the strip, the panes' backgrounds either side of
     it, widening to an accent bar where the pointer or the keyboard is on it, or while it is dragged */
  .review-splitter {
    position: relative;
    cursor: col-resize;
    background: var(--bg);
    touch-action: none;
  }
  .review-splitter::before {
    content: '';
    position: absolute;
    inset: 0 auto;
    left: 50%;
    width: 1px;
    transform: translateX(-50%);
    background: var(--border);
    transition:
      width 0.12s ease,
      background 0.12s ease;
  }
  .review-splitter:hover::before,
  .review-splitter:focus-visible::before,
  .review-splitter:active::before {
    width: 3px;
    border-radius: var(--radius-sm);
    background: var(--accent);
  }
  .review-splitter:focus-visible {
    outline: none;
  }
  /* A live review's pane keeps the place read itself (ATM-687, keepReading): the browser's scroll anchoring off */
  .review-diffs.live,
  .review-diffs.held {
    overflow-anchor: none;
  }
  .review-diffs {
    flex: 1;
    min-height: 0;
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
    .review-split,
    .review-split.no-files,
    .review-split.no-threads {
      grid-template-columns: 1fr;
      grid-template-rows: auto 1fr auto;
    }
    .review-splitter {
      display: none;
    }
  }
</style>
