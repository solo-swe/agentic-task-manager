<script lang="ts">
  import { untrack, type Snippet } from 'svelte';
  import type { Attachment } from 'svelte/attachments';
  import Icon from '../ui/Icon.svelte';
  import {
    chainsOf,
    fileTree,
    filesIn,
    lineCounts,
    openedTo,
    shownRows,
    treeFolders,
    type FileScope,
    type FileTotals,
  } from './page';
  import type { PlacedChain, ViewFile } from './types';

  // The Diffs tab's files as a tree (ATM-596, ATM-745: from ReviewPage), each with its Viewed tick, its status and its
  // lines added and removed; the file at the diffs' top marked. Its folders fold (ATM-595): what is folded is kept per
  // review for the session (a reload keeps it, nothing else does), and the file shown has the folders on its way open,
  // so it is always in the tree
  let {
    reviewId,
    files,
    chains,
    totals,
    atFile = null,
    isViewed,
    keepsPlace,
    scope = 'review',
    others = false,
    onscope,
    onshow,
    onviewed,
    toggle,
  }: {
    /** The page's toggle that hides the files (CR-487 c3), at the right of the header */
    toggle?: Snippet;
    /** Which files are listed (ATM-1129): the review's own, or every file of its range */
    scope?: FileScope;
    /** Whether the range holds a file another task changed: the toggle between the two shows only then */
    others?: boolean;
    /** The toggle moved */
    onscope?: (scope: FileScope) => void;
    /** The review's id: what is folded is kept for it */
    reviewId: string;
    /** In the tree's order (`treeOrder`) */
    files: ViewFile[];
    /** The review's chains, drafts among them: a folded folder counts its files with comments */
    chains: PlacedChain[];
    totals: FileTotals;
    /** The file at the diffs' top: marked, and its folders opened */
    atFile?: string | null;
    isViewed: (file: ViewFile) => boolean;
    /** Keeps the tree's scroll while the Diffs tab is away (ATM-730) */
    keepsPlace?: Attachment<HTMLElement>;
    /** A file's name clicked: its diff gone to */
    onshow: (path: string) => void;
    /** A file's Viewed tick changed */
    onviewed: (file: ViewFile) => void;
  } = $props();

  const statusLetter = { added: 'A', modified: 'M', deleted: 'D', renamed: 'R' } as const;
  const tree = $derived(fileTree(files));
  const viewedCount = $derived(files.filter((f) => isViewed(f)).length);

  const TREE_KEY = 'atm-review-tree:';
  let collapsed = $state.raw<ReadonlySet<string>>(new Set());
  let collapsedFor = '';
  $effect.pre(() => {
    const id = reviewId;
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
      sessionStorage.setItem(TREE_KEY + reviewId, JSON.stringify([...next]));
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
    const commented = inIt.filter((f) => chainsOf(chains, f).length).length;
    const unviewed = inIt.filter((f) => !isViewed(f)).length;
    return [
      `${inIt.length} ${inIt.length === 1 ? 'file' : 'files'}`,
      ...(commented ? [`${commented} with comments`] : []),
      ...(unviewed && unviewed < inIt.length ? [`${unviewed} not viewed`] : []),
      ...(unviewed && unviewed === inIt.length && viewedCount ? ['none viewed'] : []),
    ].join(' · ');
  }
  const noPlace: Attachment<HTMLElement> = () => {};
</script>

<nav class="review-files" aria-label="Files" {@attach keepsPlace ?? noPlace}>
  <div class="review-files-head">
    <span>Files</span>
    {#if files.length}
      <!-- How many of the files listed are viewed (the review page design §3, ATM-1138) -->
      <span
        class="review-viewed-count"
        class:all={viewedCount === files.length}
        title="{viewedCount} of {files.length} files viewed">{viewedCount} of {files.length} viewed</span
      >
    {/if}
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
    {#if toggle}<span class="review-files-toggle-place">{@render toggle()}</span>{/if}
  </div>
  {#if others && onscope}
    <!-- This review's files, or the range's every file, other tasks' too (ATM-1129) -->
    <div class="review-files-scope" role="radiogroup" aria-label="Which files">
      <button
        role="radio"
        id="review-scope-review"
        aria-checked={scope === 'review'}
        title="The files this review's tasks changed"
        onclick={() => onscope('review')}>This review</button
      >
      <button
        role="radio"
        id="review-scope-range"
        aria-checked={scope === 'range'}
        title="Every file the range changes, other tasks' too"
        onclick={() => onscope('range')}>Everything in the range</button
      >
    </div>
  {/if}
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
            onchange={() => onviewed(row.file)}
          />
          <button class="review-file-name" data-file={row.file.path} onclick={() => onshow(row.file.path)}>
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

<style>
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
    align-items: center;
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
  .review-files-toggle-place {
    display: inline-flex;
    margin: calc(-1 * var(--space-2)) 0;
    letter-spacing: 0;
    text-transform: none;
  }
  .review-files-scope {
    display: flex;
    gap: var(--space-1);
    margin: var(--space-3) var(--space-3) 0;
    padding: var(--space-1);
    border-radius: var(--radius-md);
    background: var(--surface2);
  }
  .review-files-scope button {
    flex: 1;
    padding: var(--space-2) var(--space-3);
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .review-files-scope button[aria-checked='true'] {
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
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
  .review-viewed-count {
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    background: var(--surface2);
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 500;
    letter-spacing: normal;
    text-transform: none;
    white-space: nowrap;
  }
  .review-viewed-count.all {
    background: color-mix(in srgb, var(--green) 18%, transparent);
    color: var(--green);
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
  .review-empty {
    margin: 0;
    color: var(--text-muted);
  }
  @media (max-width: 720px) {
    .review-files {
      max-height: 30vh;
    }
  }
</style>
