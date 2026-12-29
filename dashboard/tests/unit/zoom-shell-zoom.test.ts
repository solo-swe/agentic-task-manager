import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', () => ({ navigate }));

const { zoomTo } = await import('../../src/lib/shell/zoom/zoom');

type Update = () => Promise<void>;

function fakeDocument(transitions: boolean) {
  const style = new Map<string, string>();
  const root = {
    dataset: {} as Record<string, string>,
    style: { setProperty: (name: string, value: string) => style.set(name, value) },
  };
  let finish = () => {};
  const finished = new Promise<void>((resolve) => (finish = resolve));
  const updates: Update[] = [];
  const doc = {
    documentElement: root,
    ...(transitions
      ? {
          startViewTransition: (update: Update) => {
            updates.push(update);
            return { finished };
          },
        }
      : {}),
  };
  return { doc, root, style, updates, finish };
}

function reducedMotion(reduced: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: reduced && query.includes('reduce') }));
}

describe('zoomTo (ATM-1421)', () => {
  beforeEach(() => navigate.mockClear());
  afterEach(() => vi.unstubAllGlobals());

  it.each([
    ['the webview has no view transitions', false, false],
    ['motion is reduced', true, true],
  ])('goes at once when %s', (_, transitions, reduced) => {
    const fake = fakeDocument(transitions);
    vi.stubGlobal('document', fake.doc);
    reducedMotion(reduced);
    zoomTo('/projects/p1/list', 'in');
    expect(navigate).toHaveBeenCalledWith('/projects/p1/list');
    expect(fake.updates).toEqual([]);
    expect(fake.root.dataset.zoom).toBeUndefined();
  });

  it('zooms from the middle of what was clicked: the step made inside the transition, the mark gone after it', async () => {
    const fake = fakeDocument(true);
    vi.stubGlobal('document', fake.doc);
    reducedMotion(false);
    const tile = { getBoundingClientRect: () => ({ left: 100, top: 40, width: 200, height: 60 }) } as Element;
    zoomTo('/projects/p1/list', 'in', tile);
    expect(fake.root.dataset.zoom).toBe('in');
    expect([...fake.style]).toEqual([
      ['--zoom-x', '200px'],
      ['--zoom-y', '70px'],
    ]);
    expect(navigate).not.toHaveBeenCalled();
    await fake.updates[0]();
    expect(navigate).toHaveBeenCalledWith('/projects/p1/list');
    fake.finish();
    await vi.waitFor(() => expect(fake.root.dataset.zoom).toBeUndefined());
  });

  it('with nothing clicked (Backspace), out from the window’s middle', () => {
    const fake = fakeDocument(true);
    vi.stubGlobal('document', fake.doc);
    reducedMotion(false);
    zoomTo('/projects', 'out');
    expect(fake.root.dataset.zoom).toBe('out');
    expect([...fake.style]).toEqual([
      ['--zoom-x', '50%'],
      ['--zoom-y', '50%'],
    ]);
  });
});
