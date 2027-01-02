<script lang="ts">
  import { onDestroy, tick, untrack, type Snippet } from 'svelte';
  import type { DocumentRef } from '../documents';
  import type { DocumentSource } from '../documents/source';
  import { readStored, writeStored } from '../prefs';
  import { park, unpark, THE_BROWSER_PAGE } from '../tab-parked';
  import { holdScrolled } from '../scroll';
  import Icon from '../ui/Icon.svelte';
  import FindBar from '../ui/FindBar.svelte';
  import { findAll, markMatches, normalized, stepped } from '../find';
  import { clampZoom, storedZoom, storeZoom, zoomIn, zoomKey, zoomOut, ZOOM_MAX, ZOOM_MIN } from '../zoom';
  import { annotationReach, fileAnnotators, isMarkdownPath, type LineLinks } from './annotations';
  import { setDraftActions, withDrafts, type DraftActions } from './drafts';
  import { diffKey, isFindKey, sidebarKey, type DiffKey, type Sidebar } from './keys';
  import { keymap } from '../keymap.svelte';
  import { closedSidebars, keepClosedSidebars } from './sidebars';
  import { openTaskLink, setCommentEdits, setDocumentLinks, setFileTexts, setTaskLinks } from './links';
  import type { TaskLinks } from '../compmd';
  import ReviewComments from './ReviewComments.svelte';
  import ReviewFile, { holdNearCards, whenIdle } from './ReviewFile.svelte';
  import ReviewHeader from './ReviewHeader.svelte';
  import NewThread from './NewThread.svelte';
  import CanvasPane from './canvas/CanvasPane.svelte';
  import type { PaneReading } from './canvas/pane-viewport';
  import ThreadLink from './ThreadLink.svelte';
  import ReviewAbout from './ReviewAbout.svelte';
  import { aboutSeen, opensAbout } from './about-seen';
  import ReviewOverview from './ReviewOverview.svelte';
  import ReviewTree from './ReviewTree.svelte';
  import BaselinePicker from './BaselinePicker.svelte';
  import LayoutMenu from './LayoutMenu.svelte';
  import RoundRange from './RoundRange.svelte';
  import { forgetUnsent, NEW_THREAD, openUnsent, unsent } from './unsent';
  import { isDiffMode, type DiffMode } from './diff';
  import { seenAtFirst, setUnseenMarks, unseenOf, withSeen, type ReadState } from './unseen';
  import {
    chainsOf,
    driftedOf,
    elsewhereOf,
    filesRoundTrees,
    fileTotals,
    filterChains,
    hasOthers,
    inDocumentOrder,
    isOpen,
    reviewChains,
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
  import { lineAtTop, PaneAnchor, providePaneAnchor } from './pane-anchor';
  import { reviewFiles } from './shown-files.svelte';
  import { TOAST_MS, type UpdatesNotice } from './updates';
  import { fly } from 'svelte/transition';
  import type { ReviewPage, ViewFile } from '$generated/api';
  import type { Chain, LineSelection, PlacedChain, ReviewComment } from './types';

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
    onedit,
    ondocument,
    appTab,
    titleHost,
    annotations,
    onwant,
  }: {
    onwant?: (files: ViewFile[]) => void;
    annotations?: LineLinks;
    page: ReviewPage;
    project?: string | null;
    file?: string | null;
    comment?: string | null;
    side: (revision: string, held?: readonly string[]) => DocumentSource;
    readText?: (path: string) => Promise<string | null>;
    imageAt?: (revision: string, path: string) => string;
    isViewed: (file: ViewFile) => boolean;
    taskHref?: (key: string) => string;
    tasks?: TaskLinks;
    backHref?: string;
    backLabel?: string;
    busy?: boolean;
    problem?: string | null;
    updates?: UpdatesNotice | null;
    onshowupdates?: () => void;
    ontoast?: (open: boolean) => void;
    docStyle?: string | null;
    onback?: () => void;
    onfile: (path: string, comment?: string | null) => void;
    onround: (round: number | null, against: number | null) => void;
    onviewed: (file: ViewFile) => void;
    oncomment: (comment: {
      path: string | null;
      picked: LineSelection | null;
      body: string;
    }) => Promise<string | null> | void;
    onreply: (to: string, body: string) => void;
    onresolve: (comment: string, resolved: boolean) => void;
    onsubmit: (decision: 'approve' | 'request_changes' | 'comment', body: string) => void;
    onclose?: (reason: string, rejectTasks: boolean) => void;
    onpoke?: (body: string) => Promise<string | null> | void;
    onreopen?: (reason: string) => Promise<string | null> | void;
    onskip?: (reason: string) => void;
    onbaseline?: (revision: string) => Promise<string | null>;
    ondrafts?: Omit<DraftActions, 'pending'>;
    onedit?: (comment: string, body: string) => Promise<string | null>;
    ondocument?: (ref: DocumentRef) => void;
    appTab?: string;
    titleHost?: Snippet<[Snippet]>;
  } = $props();

  const review = $derived(page.review);
  const view = $derived(page.view);
  const allChains = $derived(withDrafts(page.chains, page.drafts, page.you, view.round));
  const shownNote = $derived(view.now ? null : roundNote(page, view.round));
  const pendingDrafts = $derived(page.drafts?.length ?? 0);
  openUnsent(untrack(() => page.review.id));
  if (untrack(() => onedit))
    setCommentEdits({
      edit: (comment, body) => onedit?.(comment, body) ?? Promise.resolve('Comments can’t be changed here.'),
    });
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
  const LAYOUT_KEY = 'atm-review-layout';
  const SETTLING_FRAMES_MAX = 120;
  const STILL_FRAMES = 3;
  const stored = readStored(LAYOUT_KEY);
  let mode = $state<DiffMode>(isDiffMode(stored.mode) ? stored.mode : 'split');
  let rendered = $state<'source' | 'rendered'>(stored.view === 'rendered' ? 'rendered' : 'source');
  let width = $state(typeof stored.tree === 'number' ? stored.tree : TREE_WIDTH.default);
  let sideWidth = $state(typeof stored.threads === 'number' ? stored.threads : THREADS_WIDTH.default);
  let wrap = $state(stored.wrap === true);
  let scope = $state<FileScope>(stored.scope === 'range' ? 'range' : 'review');
  let color = $state(stored.color === true);
  let annotating = $state(stored.annotate === true);
  let canvasPane = $state(stored.canvas === true);
  let paneShown = untrack(() => canvasPane);
  $effect(() => {
    const now = canvasPane;
    if (now === paneShown) return;
    paneShown = now;
    const reading = untrack(() => atFile);
    if (reading) void tick().then(() => showFile(reading, false));
  });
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
      canvas: canvasPane,
    }),
  );
  const files = $derived(treeOrder(scopedFiles(view.files, scope)));
  const hasMarkdown = $derived(files.some((f) => isMarkdownPath(f.path)));
  const others = $derived(hasOthers(view.files));
  const owned = $derived(view.files.some((f) => f.review_lines));
  const rounds = $derived(page.rounds.map((r) => r.number));
  let seen = $state.raw<ReadState>(
    untrack(() =>
      seenAtFirst(
        page.chains,
        page.rounds.map((r) => r.number),
      ),
    ),
  );
  const unseen = $derived(unseenOf(seen, page.chains, rounds, page.you));
  const newRound = $derived(unseen.round ?? updates?.round ?? null);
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
  const trees = $derived(filesRoundTrees(page));
  const sideOf = (revision: string | null) => (revision ? side(revision, trees.get(revision)) : null);
  const annotators = $derived(
    annotations && annotating
      ? fileAnnotators(view.files, !!view.now, annotations, hasMarkdown && rendered === 'rendered')
      : null,
  );
  const reach = $derived(annotationReach(view.files, !!view.now, hasMarkdown && rendered === 'rendered'));
  const totals = $derived(fileTotals(files));

  let closed = $state.raw<ReadonlySet<Sidebar>>(closedSidebars(untrack(() => review.id)));
  let closedFor = untrack(() => review.id);
  $effect.pre(() => {
    const id = review.id;
    if (id === closedFor) return;
    closedFor = id;
    closed = closedSidebars(id);
  });
  let aboutOpen = $state(false);
  let aboutFor: string | null = null;
  $effect(() => {
    const id = review.id;
    if (id === aboutFor) return;
    aboutFor = id;
    if (untrack(() => opensAbout(id))) showAbout(true);
  });
  function showAbout(open: boolean) {
    aboutOpen = open;
    if (open) aboutSeen(review.id);
  }
  const filesOpen = $derived(!closed.has('files'));
  const threadsOpen = $derived(!closed.has('threads'));
  function showSidebar(sidebar: Sidebar, open = closed.has(sidebar)) {
    const rest = [...closed].filter((s) => s !== sidebar);
    const next: ReadonlySet<Sidebar> = new Set(open ? rest : [...rest, sidebar]);
    closed = next;
    keepClosedSidebars(review.id, next);
  }

  type Place = { path: string; top: number };
  type FoundPlace = { path: string; index: number };

  type PageLeft = {
    file: string | null;
    comment: string | null;
    diffs: Place | null;
    canvas: PaneReading | null;
    tree: number;
    threads: number;
    filter: ChainFilter;
    folds: Record<string, boolean>;
    shownRuns: Record<string, ReadonlySet<number>>;
    finding: { query: string; at: FoundPlace | null } | null;
    linked: string | null;
    starting: { path: string; at: LineSelection | null } | null;
    about: boolean;
  };
  const placeKey = untrack(() => `review-place:${review.id}`);
  const shownOn = untrack(() => appTab ?? THE_BROWSER_PAGE);
  const kept = unpark<PageLeft>(shownOn, placeKey);
  if (kept?.about) aboutOpen = true;
  const leftAt = untrack(() => (kept && kept.file === file && kept.comment === comment ? kept : undefined));
  let readAt: Place | null = leftAt?.diffs ?? null;
  let treeTop = leftAt?.tree ?? 0;
  let threadsTop = leftAt?.threads ?? 0;
  let pageRoot = $state<HTMLElement | null>(null);
  let threadsPane = $state<HTMLElement | null>(null);
  let threadsHeadHeight = $state(0);
  onDestroy(() =>
    park(shownOn, placeKey, {
      file,
      comment,
      diffs: readAt,
      canvas: canvasView?.reading() ?? leftAt?.canvas ?? null,
      tree: treeTop,
      threads: threadsTop,
      filter,
      folds,
      shownRuns,
      finding: finding ? { query: findQuery, at: keptFound ?? placeLeft } : null,
      linked,
      starting,
      about: aboutOpen,
    } satisfies PageLeft),
  );
  $effect(() => {
    const tree = pageRoot?.querySelector<HTMLElement>('.review-files') ?? null;
    const threads = threadsPane;
    const watched: [HTMLElement, (top: number) => void][] = [];
    if (tree) watched.push([tree, (top) => (treeTop = top)]);
    if (threads) watched.push([threads, (top) => (threadsTop = top)]);
    const offs = watched.map(([el, keep]) => {
      const onScroll = () => keep(el.scrollTop);
      el.addEventListener('scroll', onScroll, { passive: true });
      return () => el.removeEventListener('scroll', onScroll);
    });
    return () => offs.forEach((off) => off());
  });
  let treeRestored = false;
  let threadsRestored = false;
  $effect(() => {
    const tree = pageRoot?.querySelector<HTMLElement>('.review-files') ?? null;
    if (!leftAt) return;
    if (tree && !treeRestored) {
      treeRestored = true;
      holdScrolled(tree, leftAt.tree);
    }
    if (threadsPane && !threadsRestored) {
      threadsRestored = true;
      holdScrolled(threadsPane, leftAt.threads);
    }
  });

  let commentShown: string | null = leftAt ? untrack(() => comment) : null;
  $effect(() => {
    const id = comment;
    void allChains;
    if (!id || id === commentShown) return;
    untrack(() => void showComment(id));
  });
  const commentIds = (c: ReviewComment): string[] => [c.id, ...c.replies.flatMap(commentIds)];
  const threadOf = (id: string) => allChains.find((c) => c.comments.flatMap(commentIds).includes(id));
  const inThreadsOrder = $derived([
    ...reviewChains(allChains),
    ...inDocumentOrder(
      allChains.filter((c) => !!c.anchor.path),
      files.map((f) => f.path),
    ),
  ]);
  async function showNextNew() {
    const next = inThreadsOrder
      .flatMap((chain) => chain.comments.flatMap(commentIds).map((id) => ({ id, chain })))
      .find(({ id }) => unseen.comments.has(id));
    if (!next) return;
    await openThread(next.chain, false);
    await scrollToStartOnceDrawn(`#review-threads [data-comment="${CSS.escape(next.id)}"] > .chain-meta`);
    seen = withSeen(seen, [next.id]);
  }
  function toBelowStickyHeads(head: HTMLElement | null) {
    const pane = threadsPane;
    if (!pane || !head) return;
    const covered =
      (pane.querySelector<HTMLElement>('.review-threads-head')?.offsetHeight ?? 0) +
      (pane.querySelector<HTMLElement>('#review-threads-heading')?.offsetHeight ?? 0);
    const off = head.getBoundingClientRect().top - pane.getBoundingClientRect().top - covered;
    if (Math.abs(off) >= 1) pane.scrollTop += off;
  }
  async function scrollToStartOnceDrawn(selector: string) {
    let readerScrolled = false;
    const stop = () => (readerScrolled = true);
    const pane = threadsPane;
    const readerMoves = ['wheel', 'touchstart'] as const;
    for (const move of readerMoves) pane?.addEventListener(move, stop, { passive: true });
    window.addEventListener('keydown', stop);
    let still = 0;
    let height = -1;
    for (let frame = 0; frame < SETTLING_FRAMES_MAX && still < STILL_FRAMES && !readerScrolled; frame++) {
      const head = document.querySelector<HTMLElement>(selector);
      toBelowStickyHeads(head);
      const now = pane?.scrollHeight ?? 0;
      const drawing = !!head?.closest('.chain')?.querySelector('.compmd-waiting');
      still = now === height && !drawing ? still + 1 : 0;
      height = now;
      await new Promise((r) => requestAnimationFrame(r));
    }
    for (const move of readerMoves) pane?.removeEventListener(move, stop);
    window.removeEventListener('keydown', stop);
    if (!readerScrolled) toBelowStickyHeads(document.querySelector<HTMLElement>(selector));
  }

  async function showComment(id: string) {
    const thread = threadOf(id);
    if (thread && filterChains([thread], filter).length === 0) filter = 'all';
    if (thread) threadFolds.open(thread);
    for (let i = 0; i < 120; i++) {
      const el = document.querySelector<HTMLElement>(`#review-page [data-comment="${CSS.escape(id)}"]`);
      const mark = thread?.anchor.path
        ? document.querySelector<HTMLElement>(`#review-page .thread-mark[data-chain="${CSS.escape(thread.id)}"]`)
        : null;
      if (el && (mark || !thread?.anchor.path)) {
        commentShown = id;
        for (const old of document.querySelectorAll('.review-comment-in-view'))
          old.classList.remove('review-comment-in-view');
        el.classList.add('review-comment-in-view');
        el.scrollIntoView({ block: 'nearest' });
        mark?.classList.add('review-comment-in-view');
        mark?.scrollIntoView({ block: 'center' });
        if (mark) anchor.current?.hold(() => (mark.isConnected ? mark : null));
        return;
      }
      await new Promise((r) => requestAnimationFrame(r));
    }
  }

  let zooms = $state({ source: storedZoom('diff-source'), rendered: storedZoom('diff-rendered') });
  const zoom = $derived(zooms[rendered]);
  function setZoom(level: number) {
    const next = clampZoom(level);
    zooms = { ...zooms, [rendered]: next };
    storeZoom(rendered === 'source' ? 'diff-source' : 'diff-rendered', next);
  }

  let folds = $state<Record<string, boolean>>(kept?.folds ?? {});
  let shownRuns = $state.raw<Record<string, ReadonlySet<number>>>(kept?.shownRuns ?? {});
  const NO_RUNS: ReadonlySet<number> = new Set();
  const folded = (f: ViewFile) => folds[f.path] ?? isViewed(f);
  function toggleViewed(f: ViewFile) {
    const rest = { ...folds };
    delete rest[f.path];
    folds = rest;
    onviewed(f);
  }
  const viewedCount = $derived(files.filter((f) => isViewed(f)).length);

  let list = $state<HTMLElement | null>(null);
  let atFile = $state<string | null>(null);
  const cards = () => [...(list?.querySelectorAll<HTMLElement>('.review-file-card') ?? [])];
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
  function firstInView(): Place | null {
    const el = list;
    if (!el?.isConnected) return null;
    const top = el.getBoundingClientRect().top;
    const card = cards().find((c) => c.getBoundingClientRect().bottom > top + 1);
    return card?.dataset.file ? { path: card.dataset.file, top: card.getBoundingClientRect().top - top } : null;
  }
  let scrolling = 0;
  function onscroll() {
    if (scrolling) return;
    scrolling = requestAnimationFrame(() => {
      scrolling = 0;
      findTop();
      readAt = firstInView();
    });
  }

  let writing: (() => void) | null = null;
  onDestroy(() => writing?.());
  function openLink(ref: DocumentRef) {
    if (!ref.heading && !ref.text && files.some((f) => f.path === ref.path)) void showFile(ref.path);
    else ondocument?.(ref);
  }
  setDocumentLinks(openLink);
  setFileTexts((path) => readText?.(path) ?? Promise.resolve(null));
  setTaskLinks({
    known: (key) => tasks?.known(key) ?? false,
    open: (key, newTab) => tasks?.open(key, newTab),
  });

  let wanted = $state<string | null>(null);
  const cardOf = (path: string) =>
    list?.querySelector<HTMLElement>(`.review-file-card[data-file="${CSS.escape(path)}"]`) ?? null;
  function toTop(card: HTMLElement | null, at = 0) {
    const el = list;
    if (!el || !card) return;
    const off = card.getBoundingClientRect().top - el.getBoundingClientRect().top - at;
    if (Math.abs(off) >= 1) el.scrollTop += off;
  }
  let canvasView = $state<ReturnType<typeof CanvasPane>>();
  async function showFile(path: string, address = true, comment: string | null = null, at = 0) {
    opened = true;
    if (canvasPane) {
      canvasView?.showFile(path, at);
      atFile = chosen = path;
      writing?.();
      if (address) writing = whenIdle(() => (comment ? onfile(path, comment) : onfile(path)));
      return;
    }
    holdNearCards();
    wanted = path;
    await tick();
    toTop(cardOf(path), at);
    anchor.current?.hold(() => cardOf(path));
    atFile = chosen = path;
    writing?.();
    if (address) writing = whenIdle(() => (comment ? onfile(path, comment) : onfile(path)));
  }

  $effect(() => reviewFiles.hold(review.reference, { files, atFile, show: (path) => void showFile(path) }));
  onDestroy(() => reviewFiles.release(untrack(() => review.reference)));

  const anchor = providePaneAnchor();
  $effect(() => {
    const el = list;
    if (!el) return;
    const kept = new PaneAnchor(el, lineAtTop);
    anchor.current = kept;
    kept.repick();
    return () => {
      kept.destroy();
      anchor.current = null;
    };
  });
  $effect(() => {
    const el = list;
    void files;
    if (!el) return;
    anchor.current?.watch([el, ...el.querySelectorAll('.review-file-card')], el);
  });
  let opened = false;
  $effect(() => {
    if (opened || !(canvasPane ? canvasView : list)) return;
    if (canvasPane && leftAt?.canvas) {
      opened = true;
      return;
    }
    const diffs = leftAt?.diffs;
    if (diffs && files.some((f) => f.path === diffs.path)) {
      opened = true;
      void showFile(diffs.path, false, null, diffs.top);
      return;
    }
    if (!file || !files.some((f) => f.path === file)) return;
    opened = true;
    void showFile(file, false);
  });
  function stepFile(by: number) {
    const i = files.findIndex((f) => f.path === (atFile ?? files[0]?.path));
    const next = files[i + by];
    if (next) void showFile(next.path);
  }

  const TARGETS = {
    change: { marks: '[data-change]', pending: '.review-file-card[data-pending]', inside: '[data-change]' },
    comment: {
      marks: '.review-file-card .thread-mark',
      pending: '.review-file-card[data-pending][data-comments]',
      inside: '.thread-mark',
    },
  } as const;
  let at: Element | null = null;
  async function marksOf(card: HTMLElement, selector: string) {
    for (let i = 0; i < 120; i++) {
      const marks = card.querySelectorAll(selector);
      if (marks.length) return [...marks];
      await new Promise((r) => requestAnimationFrame(r));
    }
    return [];
  }
  async function jump(back: boolean, kind: keyof typeof TARGETS = 'change') {
    if (canvasPane) return canvasView?.jump(back, kind);
    holdNearCards();
    await tick();
    if (!list) return;
    const target = TARGETS[kind];
    const from = at?.isConnected ? at.getBoundingClientRect().top : list.getBoundingClientRect().top + (back ? 0 : -1);
    const marks = [...list.querySelectorAll<HTMLElement>(`${target.marks}, ${target.pending}`)]
      .map((el) => ({ el, top: el.getBoundingClientRect().top }))
      .sort((a, b) => a.top - b.top);
    const above = marks.filter((m) => m.top < from - 2);
    let to: Element | undefined = back ? above.at(-1)?.el : marks.find((m) => m.top > from + 2)?.el;
    if (!to) return;
    if (to.matches('.review-file-card')) {
      wanted = (to as HTMLElement).dataset.file ?? null;
      to.scrollIntoView({ block: 'start' });
      const card = to;
      anchor.current?.hold(() => (card.isConnected ? card : null));
      const found = await marksOf(to as HTMLElement, target.inside);
      to = back ? found.at(-1) : found[0];
      if (!to) return;
    }
    for (const old of list.querySelectorAll('.review-current-change')) old.classList.remove('review-current-change');
    to.classList.add('review-current-change');
    to.scrollIntoView({ block: 'center' });
    const landed = to;
    anchor.current?.hold(() => (landed.isConnected ? landed : null));
    at = to;
    chosen = null;
    findTop();
    const thread = kind === 'comment' ? allChains.find((c) => c.id === (to as HTMLElement).dataset.chain) : null;
    if (thread) void openThread(thread, false);
  }

  let finding = $state(!!kept?.finding);
  let findFocused = $state(!kept?.finding);
  let findQuery = $state(kept?.finding?.query ?? '');
  let found = $state.raw<Range[]>([]);
  let foundAt = $state(-1);
  let foundElsewhere = $state.raw<string[]>([]);
  const isDrawn = (path: string) => !!cardOf(path)?.querySelector('.diff-line, .compmd-page');
  const cardPathOf = (range: Range) =>
    range.startContainer.parentElement?.closest<HTMLElement>('.review-file-card')?.dataset.file ?? null;
  let foundIn: (string | null)[] = [];
  let placeLeft: FoundPlace | null = null;
  const currentFound = (): FoundPlace | null => {
    const path = foundIn[foundAt];
    if (!path) return null;
    return { path, index: foundIn.slice(0, foundAt).filter((p) => p === path).length };
  };
  let canvasFound = $state({ count: 0, at: -1 });
  function search(query: string, keep: FoundPlace | null = null, scroll = true) {
    findQuery = query;
    if (canvasPane) {
      if (scroll || !canvasFound.count) canvasView?.find(query);
      return;
    }
    const wantedText = normalized(query);
    const cards = list ? [...list.querySelectorAll<HTMLElement>('.review-file-card')] : [];
    found = wantedText ? cards.flatMap((card) => findAll(card, query)) : [];
    foundIn = found.map(cardPathOf);
    const drawnWith = new Set(foundIn);
    const unloaded = files.filter((f) => f.patch === null && !f.binary);
    if (wantedText && unloaded.length) onwant?.(unloaded);
    foundElsewhere = wantedText
      ? files
          .filter((f) => !drawnWith.has(f.path) && !isDrawn(f.path) && normalized(f.patch ?? '').includes(wantedText))
          .map((f) => f.path)
      : [];
    const inKept = keep ? foundIn.map((p, i) => (p === keep.path ? i : -1)).filter((i) => i >= 0) : [];
    const first = inKept.length ? inKept[Math.min(keep!.index, inKept.length - 1)] : 0;
    foundAt = found.length ? first : -1;
    placeLeft = currentFound() ?? placeLeft;
    if (scroll) showFound();
    else markMatches(found, foundAt);
  }
  let keptFound = $state.raw(kept?.finding?.at ?? null);
  const placeFound = () => keptFound ?? currentFound();
  $effect(() => {
    const el = list;
    if (!el || !finding || !findQuery || !keptFound) return;
    let later: (() => void) | null = null;
    const findAgain = () => {
      later = null;
      search(findQuery, placeFound(), false);
    };
    const drawn = new MutationObserver(() => (later ??= whenIdle(findAgain)));
    drawn.observe(el, { childList: true, subtree: true });
    later = whenIdle(findAgain);
    return () => {
      drawn.disconnect();
      later?.();
    };
  });
  const loadedPatches = $derived(files.filter((f) => f.patch !== null).length);
  $effect(() => {
    void loadedPatches;
    untrack(() => {
      if (finding && findQuery) search(findQuery, placeFound(), !keptFound);
    });
  });
  function showFound() {
    placeLeft = currentFound() ?? placeLeft;
    markMatches(found, foundAt);
    const range = found[foundAt];
    const el = list;
    if (!range || !el) return;
    const [box, view] = [range.getBoundingClientRect(), el.getBoundingClientRect()];
    if (box.top >= view.top + 48 && box.bottom <= view.bottom - 16) return;
    el.scrollTop += box.top - view.top - view.height / 3;
    anchor.current?.hold(() => (range.startContainer.isConnected ? range : null));
  }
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
    if (canvasPane) return canvasView?.step(step);
    if (found.some((r) => !r.startContainer.isConnected)) search(findQuery, placeFound());
    keptFound = null;
    const past = step === 1 ? foundAt + 1 >= found.length : foundAt - 1 < 0;
    const there = past ? elsewhereFrom(step) : null;
    if (there) {
      await goToFound(there, step);
      return;
    }
    foundAt = stepped(foundAt, found.length, step);
    showFound();
  }
  async function goToFound(path: string, step: 1 | -1) {
    await showFile(path, false);
    const frame = () => new Promise((r) => requestAnimationFrame(r));
    for (let i = 0; i < 120 && !isDrawn(path); i++) await frame();
    for (let i = 0; i < 120 && cardOf(path)?.querySelector('.compmd:not([data-compmd="ready"])'); i++) await frame();
    search(findQuery, { path, index: 0 });
    if (step === -1) {
      const inIt = found.map((r, i) => (cardPathOf(r) === path ? i : -1)).filter((i) => i >= 0);
      if (inIt.length) foundAt = inIt[inIt.length - 1];
      showFound();
    }
  }
  function closeFind() {
    canvasView?.endFind();
    finding = false;
    keptFound = null;
    found = [];
    foundIn = [];
    placeLeft = null;
    foundAt = -1;
    foundElsewhere = [];
    markMatches([], -1);
  }
  const elsewhereSaid = $derived(
    foundElsewhere.length ? `in ${foundElsewhere.length} more file${foundElsewhere.length === 1 ? '' : 's'}` : null,
  );

  function findKey(e: KeyboardEvent) {
    if (document.getElementById('doc-viewer')) return;
    const zoomed = zoomKey(e, zoom);
    if (zoomed !== null && !(e.target as Element | null)?.closest?.('input, textarea, [contenteditable="true"]')) {
      e.preventDefault();
      e.stopImmediatePropagation();
      setZoom(zoomed);
      return;
    }
    if (!isFindKey(e, keymap.value)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (finding) document.querySelector<HTMLInputElement>('#find-input')?.select();
    findFocused = true;
    finding = true;
  }

  function onkeydown(e: KeyboardEvent) {
    if (finding && e.key === 'Escape') {
      closeFind();
      return;
    }
    const sidebar = sidebarKey(e, keymap.value);
    if (sidebar) {
      e.preventDefault();
      showSidebar(sidebar);
      return;
    }
    const key = diffKey(e, keymap.value);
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

  let split = $state<HTMLElement>();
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

  let composing = $state(!!unsent('review-comment')?.text);
  let filter = $state<ChainFilter>(kept?.filter ?? 'all');
  const chainCounts = $derived({
    all: allChains.length,
    open: allChains.filter(isOpen).length,
  });
  let linked = $state<string | null>(kept?.linked ?? null);
  function linkFromThreads(e: MouseEvent) {
    const thread = (e.target as Element | null)?.closest<HTMLElement>('.chain[data-chain]');
    if (thread?.dataset.chain) linked = thread.dataset.chain;
  }
  async function showWhere(chain: PlacedChain) {
    linked = chain.id;
    showSidebar('threads', true);
    const id = chain.comments[0]?.id ?? null;
    if (!chain.anchor.path) return;
    await showFile(chain.anchor.path, true, id);
    if (!id) return;
    commentShown = null;
    void showComment(id);
  }
  let starting = $state<{ path: string; at: LineSelection | null } | null>(kept?.starting ?? null);
  async function startThread(path: string, at: LineSelection | null) {
    const was = starting;
    const typed = unsent(NEW_THREAD)?.text.trim();
    if (was && typed && ondrafts) {
      forgetUnsent(NEW_THREAD);
      starting = null;
      await tick();
      void ondrafts.comment(was.path, was.at, typed);
    }
    starting = { path, at };
    showSidebar('threads', true);
    await tick();
    document.querySelector('#review-threads .new-thread')?.scrollIntoView({ block: 'nearest' });
  }
  function showStarting() {
    const s = starting;
    if (!s) return;
    const picked = cardOf(s.path)?.querySelector('.diff-tint.picked, .diff-picked');
    if (picked) picked.scrollIntoView({ block: 'center' });
    else void showFile(s.path);
  }
  const threadFolds = $derived(foldsFor(review.reference));
  async function openThread(chain: Chain, focus = true) {
    linked = chain.id;
    showSidebar('threads', true);
    if (filterChains([chain], filter).length === 0) filter = 'all';
    threadFolds.open(chain);
    await tick();
    const box = document.querySelector<HTMLElement>(`#review-threads .chain[data-chain="${CSS.escape(chain.id)}"]`);
    box?.scrollIntoView({ block: 'nearest' });
    if (focus) box?.querySelector<HTMLElement>('.chain-gist')?.focus({ preventScroll: true });
  }
  const freshComments = $derived(unseen.general + unseen.onFiles);
</script>

<svelte:window {onkeydown} />
<svelte:document onkeydowncapture={findKey} />

<article class="review-page" id="review-page" data-review={review.reference} aria-busy={busy} bind:this={pageRoot}>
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
      onabout={() => showAbout(true)}
    />
  </header>
  <ReviewAbout
    open={aboutOpen}
    onclose={() => showAbout(false)}
    {page}
    fileCount={files.length}
    {totals}
    {shownNote}
    {tasks}
    {readText}
    onopen={(ref) => {
      showAbout(false);
      openLink(ref);
    }}
  />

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
    <span class="review-threads-anchor">
      <button
        class="review-toggle review-threads-toggle"
        class:review-slide={threadsOpen}
        id="review-threads-toggle"
        aria-pressed={threadsOpen}
        aria-label="Threads: {chainCounts.all}, {chainCounts.open} open"
        title={threadsOpen ? 'Hide the threads' : 'Show the threads'}
        onclick={() => showSidebar('threads')}
        ><Icon name="panel-right" size={15} /> Threads<span class="review-count">{chainCounts.all}</span></button
      >{#if freshComments}<button
          class="review-new review-new-comments"
          id="review-next-new"
          data-new="comments"
          title="{freshComments === 1
            ? '1 comment'
            : `${freshComments} comments`} came while you had the review open: show the next"
          onclick={showNextNew}>{freshComments} new</button
        >{/if}
    </span>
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
        <LayoutMenu
          bind:mode
          bind:wrap
          bind:color
          bind:annotating
          bind:canvas={canvasPane}
          colorable={owned}
          annotatable={!!annotations}
          annotationReach={reach}
        />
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
      {#snippet findBar()}
        {#if finding}
          <!-- The find bar (ATM-794): at the diffs' top right as they scroll, taking no room -->
          <div class="review-find">
            <FindBar
              initial={findQuery}
              focused={findFocused}
              count={canvasPane ? canvasFound.count : found.length}
              current={canvasPane ? canvasFound.at : foundAt}
              more={canvasPane ? null : elsewhereSaid}
              onquery={(q) => {
                keptFound = null;
                search(q);
              }}
              onstep={(s) => void stepFound(s)}
              onclose={closeFind}
            />
          </div>
        {/if}
      {/snippet}
      {#if canvasPane}
        <div class="review-canvas">
          {@render findBar()}
          <CanvasPane
            bind:this={canvasView}
            startAt={leftAt?.canvas ?? null}
            {files}
            {sideOf}
            {mode}
            {wrap}
            view={rendered}
            {onwant}
            onstart={(path, at) => void startThread(path, at)}
            onat={(path) => (atFile = path)}
            onfound={(count, at) => (canvasFound = { count, at })}
            chainsOf={(f) => chainsOf(allChains, f)}
            you={page.you}
            onthread={(chain) => void openThread(chain)}
            {annotators}
            {zoom}
            {imageAt}
            {docStyle}
          />
        </div>
      {:else}
        <div class="review-diffs" bind:this={list} {onscroll} style:--diff-zoom={zoom === 100 ? null : zoom / 100}>
          {@render findBar()}
          {#each files as f (f.path)}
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
              bind:shownRuns={
                () => shownRuns[f.path] ?? NO_RUNS, (runs) => (shownRuns = { ...shownRuns, [f.path]: runs ?? NO_RUNS })
              }
              onfold={() => (folds = { ...folds, [f.path]: !folded(f) })}
              onviewed={() => toggleViewed(f)}
              oncomment={(picked, body) => oncomment({ path: f.path, picked, body })}
              {onreply}
              {onresolve}
              onround={(round) => onround(round, null)}
              onthread={(chain) => void openThread(chain)}
              onstart={(at) => void startThread(f.path, at)}
              starting={starting?.path === f.path ? starting.at : null}
              you={page.you}
              onwant={onwant ? () => onwant([f]) : undefined}
            />
          {/each}
        </div>
      {/if}
    </div>
    <!-- The threads (§5, rebuilt by ATM-1137; the facts and description moved to About by ATM-1456): the
         conversation on the review, then every chain -->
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
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (a click in a
         thread links it to its lines; the keyboard reaches its heading and buttons) -->
    <aside
      class="review-threads"
      id="review-threads"
      aria-label="Threads"
      hidden={!threadsOpen}
      bind:this={threadsPane}
      onclick={linkFromThreads}
      style:--threads-head-height="{threadsHeadHeight}px"
    >
      <div class="review-threads-head" bind:clientHeight={threadsHeadHeight}>
        {#if threadsOpen}{@render threadsToggle()}{/if}
      </div>
      <ReviewOverview
        {page}
        chains={allChains}
        {busy}
        {pendingDrafts}
        bind:composing
        bind:filter
        {oncomment}
        {ondrafts}
        {onreply}
        {onresolve}
        folds={threadFolds}
      >
        {#snippet after()}
          <ReviewComments
            chains={allChains}
            files={files.map((f) => f.path)}
            startingAt={starting ? { path: starting.path, line: starting.at?.lines[0] ?? null } : null}
            {newThread}
            {filter}
            onwhere={showWhere}
            onround={(round) => onround(round, null)}
            {onreply}
            {onresolve}
            folds={threadFolds}
            you={page.you}
          />
        {/snippet}
      </ReviewOverview>
    </aside>
    <ThreadLink root={split ?? null} chain={linked} />
  </div>

  {#snippet newThread()}
    {#if starting}
      {@const s = starting}
      <NewThread
        path={s.path}
        at={s.at}
        {busy}
        oncomment={(body) => oncomment({ path: s.path, picked: s.at, body })}
        onwhere={showStarting}
        ondone={() => (starting = null)}
      />
    {/if}
  {/snippet}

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
    position: sticky;
    top: 0;
    z-index: 3;
    display: flex;
    justify-content: flex-end;
    padding: var(--space-6) var(--space-6) 0;
    background: var(--bg);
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
    font-family: var(--font-mono);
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
  /* Over the threads' toggle's top corner, taking no room (ATM-866): appearing while the page is read (an agent's
     reply), it never moves the bar; a click shows the next new comment (ATM-1477) */
  .review-threads-anchor {
    position: relative;
    display: inline-flex;
  }
  .review-new-comments {
    position: absolute;
    top: 0;
    right: 0;
    margin: 0;
    transform: translate(25%, -70%);
    line-height: 1.4;
    white-space: nowrap;
    cursor: pointer;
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
    position: relative;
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
  /* The pane keeps its place itself, one anchor held (ATM-1490, pane-anchor.ts): the browser's scroll anchoring off */
  .review-diffs {
    overflow-anchor: none;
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
  .review-canvas {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .review-canvas > .review-find {
    position: absolute;
    top: var(--space-5);
    right: var(--space-6);
    margin: 0;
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
