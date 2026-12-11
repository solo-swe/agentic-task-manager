import { beforeEach, describe, expect, it, vi } from 'vitest';
import { printDocument, type PrintPage } from '../../src/lib/documents/print';

// Print / Save as PDF (lib/documents/print.ts, ATM-909): the page's root, the viewer printed and the window are fakes:
// what printing marks, which dialog it opens, and that it puts the page back when the printing is over

/** An element as printing reads it: its data attributes */
const element = () => ({ dataset: {} as DOMStringMap });
type Fake = ReturnType<typeof element>;

let root: Fake & { querySelector: (s: string) => Fake | null };
let viewer: Fake;
let view: EventTarget & { print: ReturnType<typeof vi.fn>; requestAnimationFrame: (f: FrameRequestCallback) => number };
/** What the page showed when the dialog opened */
let atDialog: { mode: string | undefined; marked: boolean } | null;

function page(extra: Partial<PrintPage> = {}): PrintPage {
  return { root: root as unknown as HTMLElement, view: view as unknown as PrintPage['view'], ...extra };
}
const opened = () => ({ mode: root.dataset.mode, marked: viewer.dataset.printRoot !== undefined });

beforeEach(() => {
  viewer = element();
  root = Object.assign(element(), {
    querySelector: (selector: string) =>
      selector === '[data-print-root]' && viewer.dataset.printRoot !== undefined ? viewer : null,
  });
  root.dataset.mode = 'dark';
  atDialog = null;
  view = Object.assign(new EventTarget(), {
    print: vi.fn(() => {
      atDialog = opened();
    }),
    requestAnimationFrame: (f: FrameRequestCallback) => {
      queueMicrotask(() => f(0));
      return 0;
    },
  });
});

describe('printDocument', () => {
  it('opens the browser’s dialog with the viewer marked and the page light, then puts it back after printing', async () => {
    await printDocument(viewer as unknown as HTMLElement, page());
    expect(view.print).toHaveBeenCalledOnce();
    expect(atDialog).toEqual({ mode: 'light', marked: true });
    // Until the page says the printing is over
    expect(opened()).toEqual({ mode: 'light', marked: true });
    view.dispatchEvent(new Event('afterprint'));
    expect(opened()).toEqual({ mode: 'dark', marked: false });
  });

  it('in the app, its own print command, not the page’s; put back at the next click or key', async () => {
    for (const next of ['pointerdown', 'keydown']) {
      const printWindow = vi.fn(async () => {
        atDialog = opened();
      });
      await printDocument(viewer as unknown as HTMLElement, page({ printWindow }));
      expect(printWindow).toHaveBeenCalledOnce();
      expect(view.print).not.toHaveBeenCalled();
      expect(atDialog).toEqual({ mode: 'light', marked: true });
      view.dispatchEvent(new Event(next));
      expect(opened(), next).toEqual({ mode: 'dark', marked: false });
    }
  });

  it('a page without a mode set is left without one', async () => {
    delete root.dataset.mode;
    await printDocument(viewer as unknown as HTMLElement, page());
    view.dispatchEvent(new Event('afterprint'));
    expect('mode' in root.dataset).toBe(false);
  });

  it('nothing while another print is being made; once put back, the next one prints', async () => {
    await printDocument(viewer as unknown as HTMLElement, page());
    await printDocument(viewer as unknown as HTMLElement, page());
    expect(view.print).toHaveBeenCalledOnce();
    view.dispatchEvent(new Event('afterprint'));
    // Put back once: a later event changes nothing
    root.dataset.mode = 'dark';
    view.dispatchEvent(new Event('keydown'));
    expect(root.dataset.mode).toBe('dark');
    await printDocument(viewer as unknown as HTMLElement, page());
    expect(view.print).toHaveBeenCalledTimes(2);
  });
});
