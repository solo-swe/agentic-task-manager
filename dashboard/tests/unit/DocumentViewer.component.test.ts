import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import DocumentViewer from '../../src/lib/documents/DocumentViewer.svelte';
import type { ProjectDocument } from '$generated/api';
import type { DocumentRef, DocumentResult } from '../../src/lib/documents';
import type { DocumentSource } from '../../src/lib/documents/source';

// The document viewer as a component of its own (docs/code-review-design.md §3.1, ATM-571): it reads its files from
// the source it is given (here a review's round, made up), knows no dashboard state, and says what Back, Close and a
// document link do through its handlers
const loadCompmd = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/compmd', async (actual) => ({ ...(await actual()), loadCompmd }));
// Printing is its own module's (documents/print.ts): recorded, with whether the page is the app's
const printing = vi.hoisted(() => ({ inApp: false, printDocument: vi.fn(async () => {}) }));
vi.mock('../../src/lib/documents/print', () => ({ printDocument: printing.printDocument }));
vi.mock('../../src/lib/api/http', async (actual) => ({
  ...(await actual()),
  get inApp() {
    return printing.inApp;
  },
}));

const file = (path: string, text: string): ProjectDocument => ({
  path,
  kind: 'markdown',
  language: null,
  text,
  document: text,
  line_offset: 0,
  lines: text.split('\n').length,
  bytes: text.length,
  modified_at: null,
  tracked: true,
  commit: 'abc1234',
  submodule: null,
});

/** A round's files at its revision: whatever was asked for, and how often */
function roundSource(files: Record<string, string>): DocumentSource & { asked: string[] } {
  const asked: string[] = [];
  return {
    id: 'CR-7/round-2',
    asked,
    async load(path): Promise<DocumentResult> {
      asked.push(path);
      const text = files[path];
      return text === undefined
        ? { unchanged: false, error: 'missing', message: `${path}: not in round 2` }
        : { unchanged: false, document: file(path, text), validators: {} };
    },
    imageUrl: () => null,
    repositoryLink: (_doc, ref) => ({ href: `https://example.invalid/blob/abc1234/${ref.path}`, host: 'example' }),
  };
}

const handlers = () => ({ onback: vi.fn(), onclose: vi.fn(), onopen: vi.fn<(ref: DocumentRef) => void>() });

afterEach(() => {
  vi.restoreAllMocks();
  loadCompmd.mockReset();
});

describe('DocumentViewer, with a source of its own', () => {
  it('shows the file its source gives, and links where the source says', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    loadCompmd.mockRejectedValue(new Error('no CompMD in this test')); // the text then shows as written
    const source = roundSource({ 'docs/plan.md': '# The plan\n\nShip it.' });
    const on = handlers();
    render(DocumentViewer, {
      source,
      ref: { path: 'docs/plan.md' },
      refresh: { every: null, reloadedAt: 0 },
      ...on,
    });
    expect(await screen.findByText(/Ship it\./)).toBeInTheDocument();
    expect(source.asked).toEqual(['docs/plan.md']);
    expect(document.querySelector('#doc-path')).toHaveTextContent('docs/plan.md');
    expect(document.querySelector('#doc-repo')).toHaveAttribute(
      'href',
      'https://example.invalid/blob/abc1234/docs/plan.md',
    );
    await fireEvent.click(document.querySelector('#doc-back')!);
    await fireEvent.click(document.querySelector('#doc-close')!);
    expect(on.onback).toHaveBeenCalledOnce();
    expect(on.onclose).toHaveBeenCalledOnce();
  });

  // ATM-909: Print / Save as PDF prints this viewer, through the browser's dialog or, in the app, its own command
  it('Print / Save as PDF prints this viewer: the browser’s dialog, or the app’s print command', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    loadCompmd.mockRejectedValue(new Error('no CompMD in this test'));
    for (const app of [false, true]) {
      printing.inApp = app;
      printing.printDocument.mockClear();
      const { unmount } = render(DocumentViewer, {
        source: roundSource({ 'docs/plan.md': '# The plan\n\nShip it.' }),
        ref: { path: 'docs/plan.md' },
        refresh: { every: null, reloadedAt: 0 },
        ...handlers(),
      });
      await screen.findByText(/Ship it\./);
      const button = screen.getByRole('button', { name: 'Print / Save as PDF' });
      await fireEvent.click(button);
      expect(printing.printDocument).toHaveBeenCalledOnce();
      const [viewer, page] = printing.printDocument.mock.calls[0] as unknown as [HTMLElement, Record<string, unknown>];
      expect(viewer).toBe(document.querySelector('#doc-viewer'));
      expect(page.root).toBe(document.documentElement);
      expect(page.view).toBe(window);
      expect(typeof page.printWindow, `in the app: ${app}`).toBe(app ? 'function' : 'undefined');
      unmount();
    }
    printing.inApp = false;
  });

  it('nothing to print before the document is there', () => {
    render(DocumentViewer, {
      source: { ...roundSource({}), load: () => new Promise<DocumentResult>(() => {}) },
      ref: { path: 'docs/plan.md' },
      refresh: { every: null, reloadedAt: 0 },
      ...handlers(),
    });
    expect(document.querySelector('#doc-print')).toBeNull();
  });

  // Hakan, CR-228: in the app every reload answers the document whole (the viewer keeps the one shown when it is the
  // same, so the page isn't drawn again; jsdom draws no layout, so that part is the app's to see)
  it('a reload answering the same document keeps it shown; a changed one is shown', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    loadCompmd.mockRejectedValue(new Error('no CompMD in this test'));
    const files = { 'docs/plan.md': '# The plan\n\nShip it.' };
    const source = roundSource(files);
    const later = Date.now() + 60_000;
    const props = { source, ref: { path: 'docs/plan.md' }, refresh: { every: null, reloadedAt: 0 }, ...handlers() };
    const { rerender } = render(DocumentViewer, props);
    const shown = await screen.findByText(/Ship it\./);
    await rerender({ ...props, refresh: { every: null, reloadedAt: later } });
    await vi.waitFor(() => expect(source.asked).toHaveLength(2));
    await new Promise((r) => setTimeout(r, 0));
    expect(screen.getByText(/Ship it\./)).toBe(shown);
    files['docs/plan.md'] = '# The plan\n\nShip it today.';
    await rerender({ ...props, refresh: { every: null, reloadedAt: later + 60_000 } });
    expect(await screen.findByText(/Ship it today\./)).toBeInTheDocument();
  });

  // A reload started before the document was asked for (its answer coming in after the document opened) has nothing
  // newer to show: the document isn't asked for again
  it('a reload started before the document was asked for asks nothing again', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    loadCompmd.mockRejectedValue(new Error('no CompMD in this test'));
    const source = roundSource({ 'docs/plan.md': '# The plan\n\nShip it.' });
    const started = Date.now() - 1;
    const props = { source, ref: { path: 'docs/plan.md' }, refresh: { every: null, reloadedAt: 0 }, ...handlers() };
    const { rerender } = render(DocumentViewer, props);
    await screen.findByText(/Ship it\./);
    await rerender({ ...props, refresh: { every: null, reloadedAt: started } });
    await new Promise((r) => setTimeout(r, 0));
    expect(source.asked).toHaveLength(1);
  });

  // ATM-864: − / the level / +, and ⌘+ / ⌘− / ⌘0 while the document has focus; kept for the window and for a page
  // apart. The page drawn at the level is the e2e spec's (jsdom lays nothing out)
  it('zooms by its buttons and keys within 50% to 200%, the level kept per viewer', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    loadCompmd.mockRejectedValue(new Error('no CompMD in this test'));
    localStorage.clear();
    const props = {
      source: roundSource({ 'docs/plan.md': '# The plan\n\nShip it.' }),
      ref: { path: 'docs/plan.md' },
      refresh: { every: null, reloadedAt: 0 },
      ...handlers(),
    };
    const { unmount } = render(DocumentViewer, props);
    await screen.findByText(/Ship it\./);
    const level = () => document.querySelector('#doc-zoom-level')!.textContent;
    expect(level()).toBe('100%');
    await fireEvent.click(document.querySelector('#doc-zoom-in')!);
    expect(level()).toBe('110%');
    await fireEvent.keyDown(document.body, { key: '-', metaKey: true });
    await fireEvent.keyDown(document.body, { key: '-', ctrlKey: true });
    expect(level()).toBe('90%');
    await fireEvent.click(document.querySelector('#doc-zoom-level')!);
    expect(level()).toBe('100%');
    for (let i = 0; i < 12; i++) await fireEvent.keyDown(document.body, { key: '+', metaKey: true });
    expect(level()).toBe('200%');
    expect(document.querySelector('#doc-zoom-in')).toBeDisabled();
    // Typing in a field elsewhere keeps the browser's own keys
    const field = document.body.appendChild(document.createElement('input'));
    field.focus();
    await fireEvent.keyDown(field, { key: '0', metaKey: true });
    expect(level()).toBe('200%');
    field.remove();
    await fireEvent.keyDown(document.body, { key: '0', metaKey: true });
    expect(level()).toBe('100%');
    for (let i = 0; i < 12; i++) await fireEvent.click(document.querySelector('#doc-zoom-out')!);
    expect(level()).toBe('50%');
    expect(document.querySelector('#doc-zoom-out')).toBeDisabled();
    unmount();
    // Opened again: the window's level; a page's is its own
    const again = render(DocumentViewer, props);
    await screen.findByText(/Ship it\./);
    expect(level()).toBe('50%');
    again.unmount();
    render(DocumentViewer, { ...props, page: true });
    await screen.findByText(/Ship it\./);
    expect(level()).toBe('100%');
  });

  // ATM-864: Fit width and Fit page follow the viewer until a level is chosen; pressed again, a fit lets go and the
  // level stays; kept per viewer
  it('fits the width or the page until a level is chosen, the fit kept per viewer', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    loadCompmd.mockRejectedValue(new Error('no CompMD in this test'));
    localStorage.clear();
    const props = {
      source: roundSource({ 'docs/plan.md': '# The plan\n\nShip it.' }),
      ref: { path: 'docs/plan.md' },
      refresh: { every: null, reloadedAt: 0 },
      ...handlers(),
    };
    const { unmount } = render(DocumentViewer, props);
    await screen.findByText(/Ship it\./);
    const width = () => document.querySelector('#doc-zoom-fit-width')!;
    const whole = () => document.querySelector('#doc-zoom-fit-page')!;
    expect([width().getAttribute('aria-pressed'), whole().getAttribute('aria-pressed')]).toEqual(['false', 'false']);
    await fireEvent.click(width());
    expect(width()).toHaveAttribute('aria-pressed', 'true');
    // The other fit takes over; a level chosen lets go of either
    await fireEvent.click(whole());
    expect([width().getAttribute('aria-pressed'), whole().getAttribute('aria-pressed')]).toEqual(['false', 'true']);
    unmount();
    // Opened again: the window's fit; a page's is its own
    const again = render(DocumentViewer, props);
    await screen.findByText(/Ship it\./);
    expect(whole()).toHaveAttribute('aria-pressed', 'true');
    await fireEvent.click(document.querySelector('#doc-zoom-in')!);
    expect(whole()).toHaveAttribute('aria-pressed', 'false');
    await fireEvent.click(width());
    await fireEvent.click(width());
    expect(width()).toHaveAttribute('aria-pressed', 'false');
    again.unmount();
    render(DocumentViewer, { ...props, page: true });
    await screen.findByText(/Ship it\./);
    expect([width().getAttribute('aria-pressed'), whole().getAttribute('aria-pressed')]).toEqual(['false', 'false']);
  });

  it('a file the source hasn’t says so; with no source, nothing shows', async () => {
    const on = handlers();
    const { unmount } = render(DocumentViewer, {
      source: roundSource({}),
      ref: { path: 'gone.md' },
      refresh: { every: null, reloadedAt: 0 },
      ...on,
    });
    expect(await screen.findByText('gone.md: not in round 2')).toBeInTheDocument();
    expect(document.querySelector('#doc-fallback')).toHaveAttribute('data-error', 'missing');
    unmount();
    render(DocumentViewer, { source: null, ref: { path: 'a.md' }, refresh: { every: null, reloadedAt: 0 }, ...on });
    expect(document.querySelector('#doc-viewer')).toBeNull();
  });
});
