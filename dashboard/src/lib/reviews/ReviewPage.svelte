<script lang="ts">
  import { Popover } from 'bits-ui';
  import { onDestroy, tick, untrack, type Snippet } from 'svelte';
  import type { ReviewSection } from '../address';
  import CompMd from '../documents/CompMd.svelte';
  import type { DocumentRef } from '../documents';
  import type { DocumentSource } from '../documents/source';
  import { formatWhen } from '../format';
  import { readStored, writeStored } from '../prefs';
  import Icon from '../ui/Icon.svelte';
  import FindBar from '../ui/FindBar.svelte';
  import { findAll, markMatches, normalized, stepped } from '../find';
  import { park, unpark } from '../tab-parked';
  import ChainBox from './ChainBox.svelte';
  import ComposerActions from './ComposerActions.svelte';
  import { Autosaver, type AutosaveStore } from './autosave';
  import { setDraftActions, unfinishedBoxes, withDrafts, type DraftActions } from './drafts';
  import { focusOnShow } from './focus';
  import { setCommentEdits, setDocumentLinks, setFileTexts, setTaskLinks } from './links';
  import type { TaskLinks } from '../compmd';
  import ReviewFile, { holdNearCards, whenIdle } from './ReviewFile.svelte';
  import { autosaveUnsent, forgetUnsent, keepsUnsent, leaveUnsent, openUnsent, resumeUnsent, unsent } from './unsent';
  import { isDiffMode, type DiffMode } from './diff';
  import { seenAtFirst, setUnseenMarks, unseenOf, withSeen, type ReadState } from './unseen';
  import {
    chainsOf,
    driftedOf,
    elsewhereOf,
    fileTree,
    filesIn,
    filterChains,
    isOpen,
    isResolved,
    lineCounts,
    openedTo,
    reviewChains,
    shownRows,
    treeFolders,
    treeOrder,
    treeWidth,
    TREE_WIDTH,
    type ChainFilter,
  } from './page';
  import {
    DECISIONS,
    STATUS_LABELS,
    type PlacedChain,
    type LineSelection,
    type ReviewPageData,
    type ViewFile,
  } from './types';

  // A review's page (docs/code-review-design.md §3.11, ATM-574), a page of its own: a top bar (the project's short
  // name, the reference and title, its status, *Submit review*, which is *Approve* once no comment is open) and three
  // tabs. *Overview*: who and what at the top (author, reviewers, branch, tasks, rounds), the description, and the
  // conversation on the review beside it. *Diffs*: the round picker (a round's whole change, or a round against an
  // earlier one), the files as a tree beside the list of their diffs (a splitter between them, its width kept), each
  // file a card that folds once viewed, the previous and next change and comment, the layout (split, unified) and view
  // (source, rendered) for all. *Comments*: every chain, all, open or resolved. Keys on the Diffs tab: n / p the next
  // and previous change, c / C the next and previous comment, ] / [ the next and previous file, v the file at the top
  // viewed. Everything it does is the page's: the handlers. Which round and file are shown is the address's.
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
    /** A side's files: the commit or tree a round's side is read from */
    side: (revision: string) => DocumentSource;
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
    /** The review closed, ended without approval, the summary its reason (ATM-576: how a live review ends unapproved) */
    onclose?: (reason: string) => void;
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
  // In the tree's order (ATM-596): the diffs, moving between files, the round's select and the Viewed count follow it
  const files = $derived(treeOrder(view.files));
  const tree = $derived(fileTree(files));
  /** A decision this reader may make on it (atm's `can`, ATM-723): the decisions' menu shows only then */
  const actionable = $derived(DECISIONS.some((action) => page.can[action]?.ok));
  /** An ended review this reader may open again (ATM-1111): its Reopen shows then, and the poke goes on */
  const reopenable = $derived(!!page.can.reopen?.ok && !!onreopen);
  /** A live review: its working copy followed as it is made (ATM-576); how it is shown, not what may be done */
  const live = $derived(review.status === 'live');
  /** Sent back to its author: more words are *Publish comments* (ATM-597, CR-2), the button's name only */
  const sentBack = $derived(review.status === 'changes_requested');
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
  const sideOf = (revision: string | null) => (revision ? side(revision) : null);
  const statusLetter = { added: 'A', modified: 'M', deleted: 'D', renamed: 'R' } as const;
  const totals = $derived(
    files.reduce(
      (sum, f) => {
        const c = lineCounts(f.patch);
        return { added: sum.added + c.added, removed: sum.removed + c.removed };
      },
      { added: 0, removed: 0 },
    ),
  );
  const when = (at: string) => {
    const ts = Date.parse(at);
    return Number.isNaN(ts) ? at : formatWhen(ts, Date.now());
  };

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

  // The layout and view of every diff, and the tree's width: kept in this browser
  const LAYOUT_KEY = 'atm-review-layout';
  const stored = readStored(LAYOUT_KEY);
  let mode = $state<DiffMode>(isDiffMode(stored.mode) ? stored.mode : 'split');
  let rendered = $state<'source' | 'rendered'>(stored.view === 'rendered' ? 'rendered' : 'source');
  let width = $state(typeof stored.tree === 'number' ? stored.tree : TREE_WIDTH.default);
  /** Long lines wrap (ATM-588), in Split too, its two sides kept level (ATM-616) */
  let wrap = $state(stored.wrap === true);
  $effect(() => writeStored(LAYOUT_KEY, { mode, view: rendered, tree: width, wrap }));
  const hasMarkdown = $derived(files.some((f) => /\.(md|markdown|mdx)$/i.test(f.path)));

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

  // The tree's folders fold (ATM-595): what is folded is kept per review for the session (a reload keeps it, nothing
  // else does), and going to a file opens the folders on its way, so the file shown is always in the tree
  const TREE_KEY = 'atm-review-tree:';
  let collapsed = $state.raw<ReadonlySet<string>>(new Set());
  let collapsedFor = '';
  $effect.pre(() => {
    const id = review.id;
    if (id === collapsedFor) return;
    collapsedFor = id;
    let kept: unknown = null;
    try {
      kept = JSON.parse(sessionStorage.getItem(TREE_KEY + id) ?? 'null');
    } catch {
      // no storage (a private window), or not ours: nothing folded
    }
    collapsed = new Set(Array.isArray(kept) ? kept.filter((p): p is string => typeof p === 'string') : []);
  });
  function fold(next: ReadonlySet<string>) {
    collapsed = next;
    try {
      sessionStorage.setItem(TREE_KEY + review.id, JSON.stringify([...next]));
    } catch {
      // kept for the page only
    }
  }
  function toggleFolder(path: string, open = collapsed.has(path)) {
    const rest = [...collapsed].filter((p) => p !== path);
    fold(new Set(open ? rest : [...rest, path]));
  }
  function folderKeys(e: KeyboardEvent, path: string) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    toggleFolder(path, e.key === 'ArrowRight');
  }
  const shownTree = $derived(shownRows(tree, collapsed));
  $effect(() => {
    const path = atFile;
    if (!path) return;
    untrack(() => {
      const next = openedTo(collapsed, path);
      if (next !== collapsed) fold(next);
    });
  });
  /** A folded folder's sum: its files, those with comments, those not viewed yet */
  function folderSum(path: string) {
    const inIt = filesIn(tree, path);
    const commented = inIt.filter((f) => chainsOf(allChains, f).length).length;
    const unviewed = inIt.filter((f) => !isViewed(f)).length;
    return [
      `${inIt.length} ${inIt.length === 1 ? 'file' : 'files'}`,
      ...(commented ? [`${commented} with comments`] : []),
      ...(unviewed && unviewed < inIt.length ? [`${unviewed} not viewed`] : []),
      ...(unviewed && unviewed === inIt.length && viewedCount ? ['none viewed'] : []),
    ].join(' · ');
  }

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
  /** A task's key clicked (the Tasks fact): its details over the review, or with ⌘, Ctrl or a middle click a tab of
   * its own; without `tasks`, the link's own address */
  function openTask(e: MouseEvent, key: string) {
    if (!tasks) return;
    e.preventDefault();
    tasks.open(key, e.metaKey || e.ctrlKey || e.button === 1);
  }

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
    if (tab !== 'diffs' || !(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'f') return;
    if (document.getElementById('doc-viewer')) return;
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
    if (tab !== 'diffs' || e.metaKey || e.ctrlKey || e.altKey) return;
    const target = e.target instanceof Element ? e.target : null;
    if (target?.closest('input, textarea, select, [contenteditable="true"]')) return;
    const top = files.find((f) => f.path === (atFile ?? files[0]?.path));
    const act = {
      n: () => jump(false),
      p: () => jump(true),
      c: () => jump(false, 'comment'),
      C: () => jump(true, 'comment'),
      ']': () => stepFile(1),
      '[': () => stepFile(-1),
      v: () => top && toggleViewed(top),
    }[e.key];
    if (!act) return;
    e.preventDefault();
    void act();
  }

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

  // A chain on the review as a whole: kept, with what was written, until the page says it is saved; open again with
  // what was being typed when the page was last left (ATM-883)
  const typed = unsent('review-comment')?.text ?? '';
  let composing = $state(!!typed);
  let draft = $state(typed);
  let refused = $state<string | null>(null);
  const onTheReview = () => ({ kind: 'comment' as const, path: null, picked: null });
  function closeComment() {
    forgetUnsent('review-comment');
    composing = false;
    draft = '';
  }
  /** Sent at once, or kept as a draft (`asDraft`, ATM-612) */
  async function saveComment(asDraft = false) {
    const body = draft.trim();
    if (!body) return;
    refused = null;
    const problem =
      asDraft && ondrafts
        ? await ondrafts.comment(null, null, body)
        : await oncomment({ path: null, picked: null, body });
    if (typeof problem === 'string') {
      refused = problem;
      return;
    }
    closeComment();
  }

  // Poke (ATM-611): a nudge with an optional message; the box closes once it is sent, and keeps it with why if not
  let poking = $state(false);
  let pokeText = $state('');
  let pokeRefused = $state<string | null>(null);
  async function poke() {
    pokeRefused = (await onpoke?.(pokeText.trim())) ?? null;
    if (!pokeRefused) {
      poking = false;
      pokeText = '';
    }
  }

  // Reopen (ATM-1111): an ended review opened again, with why; the box closes once it is reopened, and keeps it with why
  // if not
  let reopening = $state(false);
  let reopenText = $state('');
  let reopenRefused = $state<string | null>(null);
  async function reopen() {
    if (!reopenText.trim()) return;
    reopenRefused = (await onreopen?.(reopenText.trim())) ?? null;
    if (!reopenRefused) {
      reopening = false;
      reopenText = '';
    }
  }

  // Submit: a summary and a decision
  let submitting = $state(false);
  let summary = $state('');
  /** A decision of the user's sent and not yet seen back: only then does the summary box start empty */
  let decided = false;
  function submit(decision: 'approve' | 'request_changes' | 'comment') {
    if (decision === 'approve' && approveBlocked) return;
    decided = true;
    onsubmit(decision, summary.trim());
    submitting = false;
  }
  // A question left open belongs to its tab (ATM-700, lib/tab-parked.ts): a switch of tab takes the page away, so the
  // forms are parked for the tab as they are, and taken back when it is shown again
  interface ParkedForms {
    submitting: boolean;
    summary: string;
    poking: boolean;
    pokeText: string;
  }
  const parkedAs = untrack(() => `review-forms:${review.id}`);
  const shownOn = untrack(() => appTab);
  const kept = unpark<ParkedForms>(shownOn, parkedAs);
  if (kept) {
    submitting = kept.submitting;
    summary = kept.summary;
    poking = kept.poking;
    pokeText = kept.pokeText;
  }
  onDestroy(() => {
    if (submitting || poking || summary || pokeText) park(shownOn, parkedAs, { submitting, summary, poking, pokeText });
  });

  // The user's decision made (sent, then the review's `updated` moves): the summary box starts empty. Anything else that
  // moves it (an agent's reply, a new round) keeps what is being written (ATM-863)
  let updatedAt = untrack(() => review.updated);
  $effect(() => {
    if (review.updated === updatedAt) return;
    updatedAt = review.updated;
    if (!decided) return;
    decided = false;
    summary = '';
  });

  // The Comments tab
  let filter = $state<ChainFilter>('all');
  const chainCounts = $derived({
    all: allChains.length,
    open: allChains.filter(isOpen).length,
    resolved: allChains.filter((c) => isResolved(c)).length,
  });
  /** Why Approve can't be pressed now, in the review's rules' own words (ATM-601, ATM-633); null when it can */
  const approveBlocked = $derived(page.can.approve.ok ? null : (page.can.approve.why ?? 'not allowed now'));
  /** What a decision sends with it (ATM-612): the user's drafts */
  const pendingLabel = $derived(
    pendingDrafts ? `${pendingDrafts} ${pendingDrafts === 1 ? 'draft' : 'drafts'} will be sent with it` : null,
  );
  const listed = $derived(filterChains(allChains, filter));
  /** A chain as the Comments tab shows it: where it was made (a drifted one at its own lines) */
  const asMade = (c: PlacedChain) => ({
    ...c,
    anchor: { ...c.anchor, lines: c.placed ?? c.drifted?.lines ?? c.anchor.lines },
  });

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
    <!-- Its title and actions, where the host wants them: up in the app's title bar, tab-focused (ATM-830) -->
    {#if titleHost}{@render titleHost(titleRow)}{:else}{@render titleRow()}{/if}
    {#snippet titleRow()}
      <div class="review-top-row review-title-row">
        {#if backHref || onback}
          <a
            class="review-back"
            href={backHref ?? '#'}
            title="Back to {backLabel}"
            onclick={(e) => {
              if (!onback) return;
              e.preventDefault();
              onback();
            }}><Icon name="arrow-left" size={15} /><span>{backLabel}</span></a
          >
          <span class="review-divider" aria-hidden="true"></span>
        {/if}
        <h1 class="review-title">
          <!-- Its tasks first, each a link, as `[ATM-1] CR-15 Title`: a task's key names the project, so the project's
             isn't said again; a review of no task names its project -->
          {#if review.tasks.length}<span class="review-title-tasks"
              >[{#each review.tasks as task, i (task)}{#if i > 0},&nbsp;{/if}{#if taskHref}<a
                    class="review-title-task"
                    href={taskHref(task)}
                    data-task={task}
                    onclick={(e) => openTask(e, task)}
                    onauxclick={(e) => e.button === 1 && openTask(e, task)}>{task}</a
                  >{:else}{task}{/if}{/each}]</span
            >{:else if project}<span class="review-project">{project}</span>{/if}
          <span class="review-ref">{review.reference}</span>
          <span class="review-name">{review.title}</span>
        </h1>
        <span class="review-status status-{review.status}" data-status={review.status}
          >{STATUS_LABELS[review.status]}</span
        >
        {#if page.needs_you}<span class="review-needs">Needs you</span>{/if}
        {#if live && view.now}<span
            class="review-following"
            id="review-following"
            title="The change as it is being made; a comment keeps what you saw as a checkpoint"
            >Following the working copy</span
          >{/if}
        {#if (actionable || reopenable) && onpoke}
          <!-- A poke (ATM-611): a nudge its agent hears and answers, saying where the review stands -->
          <div class="review-submit-anchor">
            <Popover.Root bind:open={poking}>
              <Popover.Trigger>
                {#snippet child({ props })}
                  <button
                    {...props}
                    class="review-button"
                    id="review-poke"
                    title="Nudge its agent: it answers, saying where the review stands"
                    ><Icon name="bell" size={15} /> Poke</button
                  >
                {/snippet}
              </Popover.Trigger>
              {@render floatingForm(pokeForm)}
            </Popover.Root>
          </div>
        {/if}
        {#if reopenable}
          <!-- Reopen (ATM-1111), where the decision is on a review still open: an approved or closed review waits on
               its reviewers again, its tasks back in review -->
          <div class="review-submit-anchor">
            <Popover.Root bind:open={reopening}>
              <Popover.Trigger>
                {#snippet child({ props })}
                  <button
                    {...props}
                    class="review-button"
                    id="review-reopen"
                    title="Open it again: it waits on its reviewers, its tasks back in review"
                    ><Icon name="rotate-ccw" size={15} /> Reopen</button
                  >
                {/snippet}
              </Popover.Trigger>
              {@render floatingForm(reopenForm)}
            </Popover.Root>
          </div>
        {/if}
        {#if actionable}
          <div class="review-submit-anchor">
            <!-- Its button is Approve's ▾ while Approve may be pressed, else Submit review: a new popover for each
                 (ATM-886). Bits UI's keeps the button it was given and draws its form against it: once a draft blocked
                 Approve, the form opened against the ▾ that was gone, unseen -->
            {#key !!approveBlocked}
              <Popover.Root bind:open={submitting}>
                {#if !approveBlocked}
                  <div class="review-split-button">
                    <button
                      class="review-button primary approve"
                      id="review-approve"
                      disabled={busy}
                      title="Approve it; comments still open stay open, as notes"
                      onclick={() => submit('approve')}
                      ><Icon name="check" size={15} /> Approve{#if pendingDrafts}<span
                          class="review-pending"
                          id="review-pending"
                          title="Your drafts, sent with your review">{pendingDrafts}</span
                        >{/if}</button
                    >
                    <Popover.Trigger>
                      {#snippet child({ props })}
                        <button {...props} class="review-button primary approve more" aria-label="Other decisions"
                          ><Icon name="chevron-down" size={15} /></button
                        >
                      {/snippet}
                    </Popover.Trigger>
                  </div>
                {:else}
                  <Popover.Trigger>
                    {#snippet child({ props })}
                      <button {...props} class="review-button primary review-submit-toggle"
                        >{sentBack && pendingDrafts ? 'Publish comments' : 'Submit review'}{#if pendingDrafts}<span
                            class="review-pending"
                            id="review-pending"
                            title="Your drafts, sent with your review">{pendingDrafts}</span
                          >{/if}
                        <Icon name="chevron-down" size={15} /></button
                      >
                    {/snippet}
                  </Popover.Trigger>
                {/if}
                {@render floatingForm(submitForm)}
              </Popover.Root>
            {/key}
          </div>
        {/if}
        {#snippet submitForm(props: Record<string, unknown>)}
          <section {...props} class="review-submit floating" aria-label="Submit">
            <h2 class="review-submit-title">Finish your review</h2>
            {#if pendingLabel}<p class="review-pending-note" id="review-pending-note">
                <Icon name="pencil" size={13} />
                {pendingLabel}
              </p>{/if}
            <textarea
              id="review-summary-body"
              bind:value={summary}
              rows="4"
              placeholder={pendingDrafts
                ? 'A summary of your review (optional)'
                : 'A summary of your review (needed to comment)'}
              aria-label="Summary"
              {@attach focusOnShow}></textarea>
            <div class="review-actions">
              <!-- Each decision as atm's rules allow it (ATM-723): a live review isn't sent back, nor one sent back
                     already (CR-2: more words are published as comments) -->
              {#if page.can.comment.ok}
                <button
                  class="review-button"
                  data-decision="comment"
                  disabled={busy || (!summary.trim() && !pendingDrafts)}
                  onclick={() => submit('comment')}>{sentBack ? 'Publish comments' : 'Comment'}</button
                >
              {/if}
              {#if page.can.request_changes.ok}
                <button
                  class="review-button danger"
                  data-decision="request_changes"
                  disabled={busy}
                  onclick={() => submit('request_changes')}>Request changes</button
                >
              {:else if live && page.can.close.ok && onclose}
                <!-- A live review's reviewer ends it unapproved by closing it; its author ends it with a round -->
                <button
                  class="review-button danger"
                  data-decision="close"
                  disabled={busy || !summary.trim()}
                  title="End it without approval; the summary says why"
                  onclick={() => {
                    onclose(summary.trim());
                    submitting = false;
                  }}>Close review</button
                >
              {/if}
              {#if page.can.skip?.ok && onskip}
                <!-- Skip task (ATM-1111): a person's decision on the task, in one step; the review closes with it -->
                <button
                  class="review-button danger"
                  data-decision="skip"
                  disabled={busy || !summary.trim()}
                  title="Skip it: not to be done. The summary says why, and the review closes with it"
                  onclick={() => {
                    onskip(summary.trim());
                    submitting = false;
                  }}>{page.review.tasks.length > 1 ? 'Skip tasks' : 'Skip task'}</button
                >
              {/if}
              <!-- Disabled, saying why, while the rules would refuse it (ATM-601): the reason on the wrapper, as a
                     disabled button shows no tooltip in every engine, and as its description for screen readers -->
              <span class="review-approve-wrap" title={approveBlocked ?? undefined}>
                <button
                  class="review-button primary"
                  data-decision="approve"
                  disabled={busy || !!approveBlocked}
                  aria-describedby={approveBlocked ? 'review-approve-why' : undefined}
                  onclick={() => submit('approve')}><Icon name="check" size={14} /> Approve</button
                >
              </span>
            </div>
            {#if approveBlocked}
              <p class="review-approve-why" id="review-approve-why">
                <Icon name="info" size={13} />
                {approveBlocked}
              </p>
            {/if}
          </section>
        {/snippet}
        {#snippet pokeForm(props: Record<string, unknown>)}
          <form
            {...props}
            class="review-submit review-poke floating"
            aria-label="Poke"
            onsubmit={(e) => {
              e.preventDefault();
              void poke();
            }}
          >
            <textarea
              id="review-poke-body"
              bind:value={pokeText}
              rows="2"
              placeholder="A message (optional)"
              aria-label="Poke message"
              {@attach focusOnShow}></textarea>
            {#if pokeRefused}<p class="review-poke-problem" role="alert">{pokeRefused}</p>{/if}
            <div class="review-actions">
              <button type="button" class="review-button" onclick={() => (poking = false)}>Cancel</button>
              <button type="submit" class="review-button primary" disabled={busy}>Poke</button>
            </div>
          </form>
        {/snippet}
        {#snippet reopenForm(props: Record<string, unknown>)}
          <form
            {...props}
            class="review-submit review-reopen floating"
            aria-label="Reopen"
            onsubmit={(e) => {
              e.preventDefault();
              void reopen();
            }}
          >
            <textarea
              id="review-reopen-body"
              bind:value={reopenText}
              rows="2"
              placeholder="Why it needs another look (needed)"
              aria-label="Why reopen"
              {@attach focusOnShow}></textarea>
            {#if reopenRefused}<p class="review-poke-problem" role="alert">{reopenRefused}</p>{/if}
            <div class="review-actions">
              <button type="button" class="review-button" onclick={() => (reopening = false)}>Cancel</button>
              <button type="submit" class="review-button primary" disabled={busy || !reopenText.trim()}>Reopen</button>
            </div>
          </form>
        {/snippet}
        <!-- A decision's form, or a poke's (ATM-863): Bits UI's popover, drawn at the page's top level under its button,
             not inside the bar that holds the button. Tab-focused, that bar is the app's title bar, where the app drew
             none of it though its button said open. It stays until it is used, canceled, or closed with Escape or a
             click outside it -->
        {#snippet floatingForm(form: Snippet<[Record<string, unknown>]>)}
          <Popover.Portal>
            <Popover.Content
              side="bottom"
              align="end"
              sideOffset={6}
              preventScroll={false}
              trapFocus={false}
              onOpenAutoFocus={(e) => e.preventDefault()}
            >
              {#snippet child({ props, wrapperProps })}
                <div {...wrapperProps}>{@render form(props)}</div>
              {/snippet}
            </Popover.Content>
          </Popover.Portal>
        {/snippet}
      </div>
    {/snippet}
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
        </div>
      {/if}
    </div>
  </header>

  {#if problem}<p class="review-problem" role="alert">{problem}</p>{/if}

  {#if tab === 'overview'}
    <div class="review-overview" role="tabpanel" aria-labelledby="review-tab-overview" {@attach keepsPlace('overview')}>
      <dl class="review-facts">
        <div class="review-fact">
          <dt><Icon name="user" size={13} /> Author</dt>
          <dd>{review.author ?? 'nobody yet'}</dd>
        </div>
        <div class="review-fact">
          <dt><Icon name="circle-check" size={13} /> Decided by</dt>
          <dd>{review.reviewers.length ? review.reviewers.join(', ') : 'anyone but its author'}</dd>
        </div>
        {#if page.branch}
          <div class="review-fact">
            <dt><Icon name="git-branch" size={13} /> Branch</dt>
            <dd class="review-branch">{page.branch}</dd>
          </div>
        {/if}
        {#if review.tasks.length}
          <div class="review-fact">
            <dt><Icon name="list-todo" size={13} /> Tasks</dt>
            <dd>
              {#each review.tasks as task (task)}
                {#if taskHref}<a
                    class="review-task"
                    href={taskHref(task)}
                    data-task={task}
                    onclick={(e) => openTask(e, task)}
                    onauxclick={(e) => e.button === 1 && openTask(e, task)}>{task}</a
                  >{:else}<span class="review-task">{task}</span>{/if}
              {/each}
            </dd>
          </div>
        {/if}
        <div class="review-fact">
          <dt><Icon name="file-diff" size={13} /> Changes</dt>
          <dd>
            {files.length}
            {files.length === 1 ? 'file' : 'files'}
            <span class="added">+{totals.added}</span>
            <span class="removed">−{totals.removed}</span>
          </dd>
        </div>
        <div class="review-fact">
          <dt><Icon name="message-square" size={13} /> Comments</dt>
          <dd>{chainCounts.open} open · {chainCounts.resolved} resolved</dd>
        </div>
      </dl>

      <div class="review-overview-body">
        <div class="review-main">
          <section class="review-card review-summary" aria-label="Description">
            <h2 class="review-card-title">Description</h2>
            {#if page.summary.trim()}<CompMd text={page.summary} onopen={openLink} {tasks} {readText} />{:else}<p
                class="review-empty"
              >
                No description.
              </p>{/if}
          </section>
          <section class="review-card" aria-label="Rounds">
            <h2 class="review-card-title">Rounds</h2>
            <ol class="review-round-list">
              {#each [...page.rounds].reverse() as r (r.number)}
                <li>
                  <button
                    class="review-link"
                    onclick={() => {
                      onround(r.number, null);
                      tab = 'diffs';
                    }}>Round {r.number}</button
                  >
                  <span class="review-round-facts"
                    >{r.files.length}
                    {r.files.length === 1 ? 'file' : 'files'}{r.submodule ? ` in the submodule ${r.submodule}` : ''} · {r.by}{r.at
                      ? ` · ${when(r.at)}`
                      : ''}</span
                  >
                  {#if r.number === view.round}<span class="review-round-shown">shown</span>{/if}
                </li>
              {/each}
            </ol>
          </section>
        </div>

        <aside class="review-conversation" aria-label="Comments on the review">
          <h2 class="review-card-title">Conversation</h2>
          {#each reviewChains(allChains) as chain (chain.id)}<ChainBox {chain} {onreply} {onresolve} />{/each}
          {#if !reviewChains(allChains).length && !composing}
            <p class="review-empty">No comments on the review as a whole yet.</p>
          {/if}
          {#if composing}
            <form
              class="review-composer"
              onsubmit={(e) => {
                e.preventDefault();
                void saveComment(!!ondrafts && pendingDrafts > 0);
              }}
            >
              <textarea
                id="review-comment-body"
                bind:value={draft}
                rows="4"
                aria-label="Comment"
                placeholder="Leave a comment on the review…"
                {@attach keepsUnsent('review-comment', focusOnShow, onTheReview)}></textarea>
              {#if refused}<p class="review-refused" role="alert">Not saved: {refused}</p>{/if}
              <div class="review-actions">
                <ComposerActions
                  buttonClass="review-button"
                  ready={!!draft.trim() && !busy}
                  drafting={!!ondrafts && pendingDrafts > 0}
                  now={() => void saveComment(false)}
                  oncancel={closeComment}
                  ondraft={ondrafts ? () => void saveComment(true) : undefined}
                />
              </div>
            </form>
          {:else}
            <button class="review-button review-add-comment" onclick={() => (composing = true)}
              ><Icon name="message-square" size={14} /> Comment on the review</button
            >
          {/if}
        </aside>
      </div>
    </div>
  {:else if tab === 'diffs'}
    <div
      class="review-split"
      role="tabpanel"
      aria-labelledby="review-tab-diffs"
      bind:this={split}
      style:--tree="{width}px"
    >
      <nav class="review-files" aria-label="Files" {@attach keepsPlace('tree')}>
        <div class="review-files-head">
          <span>Files</span>
          <span class="review-files-total"
            ><span class="added">+{totals.added}</span> <span class="removed">−{totals.removed}</span></span
          >
          {#if treeFolders(tree).length}
            <span class="review-files-folds">
              <button
                class="review-files-fold"
                id="review-collapse-all"
                title="Collapse all folders"
                aria-label="Collapse all folders"
                onclick={() => fold(new Set(treeFolders(tree)))}><Icon name="chevrons-down-up" size={13} /></button
              >
              <button
                class="review-files-fold"
                id="review-expand-all"
                title="Expand all folders"
                aria-label="Expand all folders"
                onclick={() => fold(new Set())}><Icon name="chevrons-up-down" size={13} /></button
              >
            </span>
          {/if}
        </div>
        {#if !files.length}<p class="review-empty">No files changed here.</p>{/if}
        <ul role="tree" aria-label="Files changed">
          {#each shownTree as row (row.kind === 'folder' ? `d:${row.path}` : `f:${row.file.path}`)}
            {#if row.kind === 'folder'}
              {@const shut = collapsed.has(row.path)}
              <li
                class="review-folder"
                role="treeitem"
                aria-expanded={!shut}
                aria-selected="false"
                aria-level={row.depth + 1}
                data-folder={row.path}
                style:--depth={row.depth}
              >
                <button
                  class="review-folder-toggle"
                  aria-label="{shut ? 'Expand' : 'Collapse'} {row.path}"
                  onclick={() => toggleFolder(row.path)}
                  onkeydown={(e) => folderKeys(e, row.path)}
                  ><Icon name={shut ? 'chevron-right' : 'chevron-down'} size={13} /><Icon
                    name="folder"
                    size={13}
                  />{row.name}</button
                >
                {#if shut}<span class="review-folder-sum">{folderSum(row.path)}</span>{/if}
              </li>
            {:else}
              {@const counts = lineCounts(row.file.patch)}
              <li
                class="review-file"
                role="treeitem"
                aria-selected={row.file.path === atFile}
                aria-level={row.depth + 1}
                class:current={row.file.path === atFile}
                class:viewed={isViewed(row.file)}
                style:--depth={row.depth}
              >
                <input
                  type="checkbox"
                  aria-label="Viewed {row.file.path}"
                  checked={isViewed(row.file)}
                  onchange={() => toggleViewed(row.file)}
                />
                <button class="review-file-name" data-file={row.file.path} onclick={() => showFile(row.file.path)}>
                  <span class="review-file-status status-{row.file.status}">{statusLetter[row.file.status]}</span>
                  {row.name}
                </button>
                <span class="review-file-counts">
                  {#if row.file.binary}bin{:else}<span class="added">+{counts.added}</span>
                    <span class="removed">−{counts.removed}</span>{/if}
                </span>
              </li>
            {/if}
          {/each}
        </ul>
      </nav>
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
      <div class="review-diffs" class:live class:held={pinned !== null} bind:this={list} {onscroll}>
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
    <div class="review-comments" role="tabpanel" aria-labelledby="review-tab-comments" {@attach keepsPlace('comments')}>
      <div class="review-segmented review-filter" role="group" aria-label="Show">
        {#each [['all', 'All'], ['open', 'Open'], ['resolved', 'Resolved']] as const as [id, label] (id)}
          <button aria-pressed={filter === id} data-filter={id} onclick={() => (filter = id)}
            >{label} <span class="review-count">{chainCounts[id]}</span></button
          >
        {/each}
      </div>
      {#if !listed.length}
        <p class="review-empty">
          {filter === 'all' ? 'No comments yet.' : filter === 'open' ? 'Nothing open.' : 'Nothing resolved yet.'}
        </p>
      {/if}
      {#each listed as chain (chain.id)}
        <ChainBox
          chain={asMade(chain)}
          detailed
          {onreply}
          {onresolve}
          onwhere={chain.anchor.path
            ? () => showFile(chain.anchor.path!, true, chain.comments[0]?.id ?? null)
            : () => chooseTab('overview')}
        />
      {/each}
    </div>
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
  /* In the app's title bar (ATM-830): on its 40px line, the title cut short with … before the actions give way */
  :global(#app-titlebar-page) .review-title-row {
    flex: 1 1 auto;
    min-width: 0;
    padding: 0 0 0 var(--space-3);
    gap: var(--space-4);
  }
  :global(#app-titlebar-page) .review-title {
    font-size: var(--text-md);
    overflow: hidden;
    white-space: nowrap;
  }
  :global(#app-titlebar-page) .review-title :global(.review-title-tasks),
  :global(#app-titlebar-page) .review-title :global(.review-ref) {
    font-size: var(--text-sm);
  }
  :global(#app-titlebar-page) .review-name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  :global(#app-titlebar-page) .review-divider {
    height: var(--space-6);
  }
  /* The decisions on the bar's 40px line: a little smaller, whole */
  :global(#app-titlebar-page) .review-title-row :global(.review-button) {
    padding: var(--space-1) var(--space-5);
    font-size: var(--text-sm);
  }
  :global(#app-titlebar-page) .review-split-button .more {
    padding-left: var(--space-2);
    padding-right: var(--space-2);
  }
  .review-bar {
    flex-wrap: wrap;
    padding-top: var(--space-4);
    padding-bottom: 0;
  }
  .review-back {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
    border-radius: var(--radius-md);
    color: var(--text-muted);
    font-size: var(--text-sm);
    text-decoration: none;
    white-space: nowrap;
  }
  .review-back:hover {
    color: var(--text);
    background: var(--surface2);
  }
  .review-divider {
    width: 1px;
    height: var(--space-8);
    background: var(--border);
  }
  .review-title {
    display: flex;
    align-items: baseline;
    gap: var(--space-4);
    min-width: 0;
    margin: 0;
    font-size: var(--text-2xl);
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .review-title-task {
    color: var(--accent);
    text-decoration: none;
  }
  .review-title-task:hover {
    text-decoration: underline;
  }
  .review-title-tasks,
  .review-project,
  .review-ref {
    font-family: 'SF Mono', Menlo, Consolas, monospace;
    font-size: var(--text-lg);
    font-weight: 500;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .review-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .review-status,
  .review-needs {
    padding: var(--space-1) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    font-size: var(--text-xs);
    font-weight: 600;
    white-space: nowrap;
    color: var(--text-muted);
  }
  .review-status.status-approved {
    color: var(--green);
    border-color: color-mix(in srgb, var(--green) 50%, transparent);
    background: color-mix(in srgb, var(--green) 10%, transparent);
  }
  .review-status.status-changes_requested {
    color: var(--red);
    border-color: color-mix(in srgb, var(--red) 50%, transparent);
    background: color-mix(in srgb, var(--red) 10%, transparent);
  }
  .review-status.status-waiting,
  .review-status.status-live {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .review-needs {
    color: var(--purple);
    border-color: color-mix(in srgb, var(--purple) 50%, transparent);
    background: color-mix(in srgb, var(--purple) 10%, transparent);
  }
  .review-following {
    font-size: var(--text-xs);
    color: var(--text-muted);
    white-space: nowrap;
  }
  /* Buttons, as the dashboard's dialogs draw theirs; a comment box's are ComposerActions' (ATM-612), which these reach.
     The title row's too, which tab-focused is up in the app's title bar, out of the page (ATM-830), and the Submit and
     Poke popups', which Bits UI draws at the document's top level, out of both (ATM-863; their buttons lost these
     styles until ATM-1022) */
  :is(.review-page, .review-title-row, .review-submit) :global(.review-button) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-6);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface2);
    color: var(--text);
    font: inherit;
    font-size: var(--text-md);
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
  }
  :is(.review-page, .review-title-row, .review-submit) :global(.review-button:hover:not(:disabled)) {
    border-color: color-mix(in srgb, var(--text-muted) 60%, var(--border));
  }
  :is(.review-page, .review-title-row, .review-submit) :global(.review-button.primary) {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .review-button.primary.approve {
    background: var(--green);
    border-color: var(--green);
  }
  .review-button.danger {
    color: var(--red);
  }
  :is(.review-page, .review-title-row, .review-submit) :global(.review-button:disabled) {
    opacity: 0.5;
    cursor: default;
  }
  /* The drafts a decision sends (ATM-612): counted on the button, said in its box */
  .review-pending {
    min-width: var(--space-8);
    padding: 0 var(--space-2);
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--on-accent) 25%, transparent);
    font-size: var(--text-xs);
    font-weight: 700;
  }
  .review-pending-note {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .review-submit-anchor {
    position: relative;
    margin-left: auto;
  }
  /* In the app's title bar (ATM-830): the decisions whole at the row's right end, Poke just left of Approve (only the
     first takes the room before them) */
  :global(#app-titlebar-page) .review-submit-anchor {
    flex: none;
  }
  :global(#app-titlebar-page) .review-submit-anchor + .review-submit-anchor {
    margin-left: 0;
  }
  .review-split-button {
    display: flex;
  }
  .review-split-button .review-button:first-child {
    border-radius: var(--radius-md) 0 0 var(--radius-md);
  }
  .review-split-button .more {
    padding-left: var(--space-3);
    padding-right: var(--space-3);
    border-left: 1px solid color-mix(in srgb, var(--on-accent) 25%, transparent);
    border-radius: 0 var(--radius-md) var(--radius-md) 0;
  }
  .review-submit {
    position: absolute;
    right: 0;
    top: calc(100% + var(--space-3));
    z-index: 10;
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    width: min(28rem, 90vw);
    padding: var(--space-7);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: 0 12px 36px color-mix(in srgb, var(--overlay) 45%, transparent);
  }
  /* Placed by Bits UI's wrapper under its button, over the app's title bar (z-index 50), which the wrapper takes from
     it (ATM-863) */
  .review-submit.floating {
    position: relative;
    top: auto;
    right: auto;
    z-index: 60;
  }
  .review-submit-title,
  .review-card-title {
    margin: 0;
    font-size: var(--text-xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-muted);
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
  /* Overview: the facts across the top, the description and rounds, the conversation beside them */
  .review-overview,
  .review-comments {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: var(--space-8);
  }
  .review-facts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    margin: 0 0 var(--space-8);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    overflow: hidden;
  }
  .review-fact {
    padding: var(--space-5) var(--space-7);
  }
  .review-fact + .review-fact {
    border-left: 1px solid var(--border);
  }
  .review-fact dt {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-bottom: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    letter-spacing: 0.03em;
    text-transform: uppercase;
  }
  .review-fact dd {
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-4);
    font-size: var(--text-lg);
  }
  .review-branch {
    font-family: 'SF Mono', Menlo, Consolas, monospace;
    font-size: var(--text-md) !important;
  }
  .review-task {
    padding: 0 var(--space-4);
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    color: var(--accent);
    font-family: 'SF Mono', Menlo, Consolas, monospace;
    font-size: var(--text-sm);
    text-decoration: none;
  }
  .review-overview-body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(300px, 420px);
    gap: var(--space-8);
    align-items: start;
  }
  .review-main {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    min-width: 0;
  }
  .review-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    padding: var(--space-7) var(--space-8);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }
  .review-summary :global(.compmd) {
    font-size: var(--text-lg);
    line-height: 1.6;
  }
  .review-round-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .review-round-list li {
    display: flex;
    align-items: baseline;
    gap: var(--space-5);
  }
  .review-round-facts {
    color: var(--text-muted);
  }
  .review-round-shown {
    padding: 0 var(--space-4);
    border-radius: var(--radius-pill);
    background: var(--surface2);
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .review-conversation {
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    min-width: 0;
  }
  .review-conversation :global(.chain),
  .review-comments :global(.chain) {
    margin-left: 0;
    margin-right: 0;
  }
  .review-link {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .review-link:hover {
    text-decoration: underline;
  }
  .review-add-comment {
    align-self: flex-start;
  }
  .review-composer {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
  .review-refused {
    margin: 0;
    color: var(--red);
    font-size: var(--text-sm);
  }
  /* Diffs: the tree, the splitter, the list */
  .review-split {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: var(--tree) 5px minmax(0, 1fr);
  }
  .review-files {
    overflow: auto;
    padding: 0 0 var(--space-6);
    font-size: var(--text-sm);
    background: var(--surface);
  }
  .review-files-head {
    position: sticky;
    top: 0;
    display: flex;
    justify-content: space-between;
    padding: var(--space-5) var(--space-6);
    border-bottom: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  .review-files-total {
    letter-spacing: 0;
    text-transform: none;
  }
  .review-files ul {
    list-style: none;
    margin: var(--space-3) 0 0;
    padding: 0;
  }
  .review-folder,
  .review-file {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: 0 var(--space-3);
    padding: var(--space-2) var(--space-4) var(--space-2) calc(var(--space-4) + var(--depth) * var(--space-7));
    border-radius: var(--radius-md);
  }
  .review-folder {
    color: var(--text-muted);
    flex-wrap: wrap;
  }
  .review-folder-toggle {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .review-folder-toggle:hover {
    color: var(--text);
  }
  .review-folder-sum {
    font-size: var(--text-xs);
  }
  .review-files-folds {
    display: inline-flex;
    gap: var(--space-1);
    margin-left: var(--space-4);
  }
  .review-files-fold {
    display: inline-flex;
    padding: var(--space-1);
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }
  .review-files-fold:hover {
    background: var(--surface2);
    color: var(--text);
  }
  .review-file:hover {
    background: var(--surface2);
  }
  .review-file.current {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }
  .review-file.viewed .review-file-name {
    color: var(--text-muted);
  }
  .review-file input {
    margin: 0;
    accent-color: var(--green);
  }
  .review-file-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 0;
    border: none;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .review-file-status {
    display: inline-block;
    width: 1.2em;
    font-family: 'SF Mono', Menlo, Consolas, monospace;
    font-weight: 700;
    color: var(--yellow);
  }
  .review-file-status.status-added {
    color: var(--green);
  }
  .review-file-status.status-deleted {
    color: var(--red);
  }
  .review-file-status.status-renamed {
    color: var(--accent);
  }
  .review-file-counts {
    font-family: 'SF Mono', Menlo, Consolas, monospace;
    font-size: var(--text-2xs);
    color: var(--text-muted);
    white-space: nowrap;
  }
  .added {
    color: var(--green);
  }
  .removed {
    color: var(--red);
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
  /* Comments */
  .review-comments {
    max-width: 960px;
    width: 100%;
    margin: 0 auto;
    box-sizing: border-box;
  }
  .review-filter {
    align-self: flex-start;
    display: inline-flex;
    margin-bottom: var(--space-7);
  }
  .review-filter button {
    height: 26px;
    padding: 0 var(--space-5);
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    resize: vertical;
  }
  textarea:focus {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 20%, transparent);
  }
  .review-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-4);
  }
  .review-approve-wrap {
    display: inline-flex;
  }
  .review-approve-wrap:has(button:disabled) {
    cursor: not-allowed;
  }
  .review-approve-why {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
    margin: var(--space-3) 0 0;
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  .review-empty {
    margin: 0;
    color: var(--text-muted);
  }
  @media (max-width: 960px) {
    .review-overview-body {
      grid-template-columns: 1fr;
    }
    .review-conversation {
      position: static;
    }
  }
  @media (max-width: 720px) {
    .review-split {
      grid-template-columns: 1fr;
      grid-template-rows: auto 1fr;
    }
    .review-splitter {
      display: none;
    }
    .review-files {
      max-height: 30vh;
    }
  }
</style>
