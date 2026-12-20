import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ReviewTree from '../../src/lib/reviews/ReviewTree.svelte';
import { treeOrder } from '../../src/lib/reviews/page';
import type { ViewFile } from '../../src/lib/reviews/types';
import { chain, file } from './review-components.helpers';

// The Diffs tab's file tree (lib/reviews/ReviewTree.svelte, ATM-745): its rows, the file marked, its Viewed ticks, and
// the folders it folds, kept per review for the session

const FILES = treeOrder([
  file('src/a.rs'),
  file('src/b.rs', { status: 'added' }),
  file('docs/x.md', { binary: true, patch: '' }),
]);

function show(more: Record<string, unknown> = {}) {
  const onshow = vi.fn();
  const onviewed = vi.fn();
  const result = render(ReviewTree, {
    reviewId: 'r1',
    files: FILES,
    chains: [chain('t1', 'src/a.rs')],
    totals: { added: 2, removed: 2 },
    isViewed: (f: ViewFile) => f.path === 'src/b.rs',
    onshow,
    onviewed,
    ...more,
  });
  return { ...result, onshow, onviewed };
}

const rows = (container: HTMLElement) =>
  [...container.querySelectorAll('[role="treeitem"]')].map((li) => li.textContent?.replace(/\s+/g, ' ').trim());

beforeEach(() => sessionStorage.clear());
afterEach(() => vi.restoreAllMocks());

describe('ReviewTree', () => {
  it('lists the folders and their files, each with its status and lines, a binary file as bin', () => {
    const { container } = show();
    expect(rows(container)).toEqual(['docs', 'M x.md bin', 'src', 'M a.rs +1 −1', 'A b.rs +1 −1']);
    expect(container.querySelector('.review-files-total')?.textContent?.replace(/\s+/g, ' ').trim()).toBe('+2 −2');
  });

  it('marks the file at the diffs’ top, and its Viewed ticks are the page’s', async () => {
    const { container, onviewed } = show({ atFile: 'src/a.rs' });
    expect(container.querySelector('.review-file.current [data-file]')).toHaveAttribute('data-file', 'src/a.rs');
    expect(screen.getByLabelText('Viewed src/b.rs')).toBeChecked();
    await fireEvent.click(screen.getByLabelText('Viewed src/a.rs'));
    expect(onviewed).toHaveBeenCalledWith(expect.objectContaining({ path: 'src/a.rs' }));
  });

  // ATM-1138: the header counts the files viewed, marked once all are; none with no files
  it('its header counts the files viewed of those listed, marked when every one is', () => {
    const count = (container: HTMLElement) => container.querySelector('.review-viewed-count');
    const some = show();
    expect(count(some.container)?.textContent).toBe('1 of 3 viewed');
    expect(count(some.container)).not.toHaveClass('all');
    some.unmount();
    const all = show({ isViewed: () => true });
    expect(count(all.container)?.textContent).toBe('3 of 3 viewed');
    expect(count(all.container)).toHaveClass('all');
    all.unmount();
    expect(count(show({ files: [] }).container)).toBeNull();
  });

  it('a file’s name goes to its diff', async () => {
    const { container, onshow } = show();
    await fireEvent.click(container.querySelector('[data-file="src/b.rs"]')!);
    expect(onshow).toHaveBeenCalledWith('src/b.rs');
  });

  it('a folded folder sums what is in it; the arrow keys fold and open it', async () => {
    const { container } = show();
    await fireEvent.click(screen.getByRole('button', { name: 'Collapse src' }));
    expect(rows(container)).toEqual(['docs', 'M x.md bin', 'src 2 files · 1 with comments · 1 not viewed']);
    await fireEvent.keyDown(screen.getByRole('button', { name: 'Expand src' }), { key: 'ArrowRight' });
    expect(rows(container)).toHaveLength(5);
    await fireEvent.keyDown(screen.getByRole('button', { name: 'Collapse src' }), { key: 'ArrowLeft' });
    expect(rows(container)).toHaveLength(3);
  });

  it('collapse all and expand all', async () => {
    const { container } = show();
    await fireEvent.click(screen.getByRole('button', { name: 'Collapse all folders' }));
    expect(rows(container)).toEqual(['docs 1 file · none viewed', 'src 2 files · 1 with comments · 1 not viewed']);
    await fireEvent.click(screen.getByRole('button', { name: 'Expand all folders' }));
    expect(rows(container)).toHaveLength(5);
  });

  it('what is folded is kept for the review: the tree made again folds it, another review’s doesn’t', async () => {
    const first = show();
    await fireEvent.click(screen.getByRole('button', { name: 'Collapse src' }));
    first.unmount();
    const again = show();
    expect(screen.getByRole('button', { name: 'Expand src' })).toBeTruthy();
    again.unmount();
    show({ reviewId: 'r2' });
    expect(screen.getByRole('button', { name: 'Collapse src' })).toBeTruthy();
  });

  it('the file gone to opens the folders on its way', async () => {
    const { rerender } = show();
    await fireEvent.click(screen.getByRole('button', { name: 'Collapse src' }));
    await rerender({ atFile: 'src/a.rs' });
    expect(screen.getByRole('button', { name: 'Collapse src' })).toBeTruthy();
  });

  it('no files: says so', () => {
    show({ files: [] });
    expect(screen.getByText('No files changed here.')).toBeTruthy();
  });
});
