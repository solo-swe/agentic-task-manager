import { beforeEach, describe, expect, it, vi } from 'vitest';
import { FakeLink } from './dom.fakes';
import { followInPlace, newTabAddress, plainClick } from '../../src/lib/new-tab-clicks';

// Where a ⌘-click opens a new tab (lib/new-tab-clicks.ts, T-515, ATM-698, ATM-788). The link a click is on and its
// address (compmd.ts), a document's reference in an address (documents.ts) and a task's address (routes.ts) are other
// modules': faked, recording what they were asked. On a real page, those modules with it:
// new-tab-clicks.integration.test.ts
const fakes = vi.hoisted(() => ({
  link: null as unknown,
  href: null as string | null,
  own: null as string | null,
  asked: [] as unknown[][],
}));
vi.mock('../../src/lib/compmd', () => ({
  linkAt: (target: unknown) => (fakes.asked.push(['linkAt', target]), fakes.link),
  hrefOf: (link: unknown) => (fakes.asked.push(['hrefOf', link]), fakes.href),
  dashboardAddress: (href: string, page: string) => (fakes.asked.push(['dashboardAddress', href, page]), fakes.own),
}));
vi.mock('../../src/lib/documents', () => ({
  docOf: (href: string) => (href.startsWith('?doc=') ? { path: href.slice(5) } : null),
  withDoc: (address: string, doc: { path: string }) => `${address} with doc ${doc.path}`,
}));
vi.mock('../../src/lib/routes', () => ({
  withTask: (address: string, task: string) => `${address} with task ${task}`,
}));

/** An element the click landed on, inside a card with `id` (or none) */
const inCard = (id: string | null) => ({
  closest: (selector: string) => {
    fakes.asked.push(['closest', selector]);
    return id ? { dataset: { id } } : null;
  },
});
const HERE = '/projects/abc/kanban';
const PAGE = 'http://localhost:8765/projects/abc/kanban';

beforeEach(() => {
  fakes.link = null;
  fakes.href = null;
  fakes.own = null;
  fakes.asked = [];
});

describe('newTabAddress', () => {
  it('a document’s link: the document over this page', () => {
    fakes.link = new FakeLink({ href: '?doc=a.md' });
    fakes.href = '?doc=a.md';
    expect(newTabAddress(inCard('T-1') as never, HERE, PAGE)).toBe(`${HERE} with doc a.md`);
  });

  it('a link to one of the dashboard’s pages: its address, resolved from the page shown, never its card’s task', () => {
    fakes.link = {};
    fakes.href = 'reviews/CR-7';
    fakes.own = '/projects/abc/reviews/CR-7';
    expect(newTabAddress(inCard('T-1') as never, HERE, PAGE)).toBe('/projects/abc/reviews/CR-7');
    expect(fakes.asked).toContainEqual([
      'dashboardAddress',
      'http://localhost:8765/projects/abc/reviews/CR-7',
      'http://localhost:8765/projects/abc/kanban',
    ]);
    // On the app's own scheme: from its URL, whatever its origin
    fakes.asked = [];
    newTabAddress(inCard(null) as never, HERE, 'tauri://localhost/projects/abc/kanban');
    expect(fakes.asked).toContainEqual([
      'dashboardAddress',
      'tauri://localhost/projects/abc/reviews/CR-7',
      'tauri://localhost/projects/abc/kanban',
    ]);
  });

  it('a `#…` link is the text’s own, another site’s none of the dashboard’s: the card’s task, or nothing', () => {
    fakes.link = {};
    fakes.href = '#task=ATM-1';
    expect(newTabAddress(inCard('T-1') as never, HERE, PAGE)).toBe(`${HERE} with task T-1`);
    expect(fakes.asked.some(([name]) => name === 'dashboardAddress')).toBe(false);
    fakes.href = 'https://example.com/';
    expect(newTabAddress(inCard(null) as never, HERE, PAGE)).toBeNull();
  });

  it('no link: a task’s card or row opens its task; anything else, or nothing clicked, nothing', () => {
    expect(newTabAddress(inCard('T-2') as never, HERE, PAGE)).toBe(`${HERE} with task T-2`);
    expect(fakes.asked).toContainEqual(['closest', '.kanban-card[data-id], .task-card[data-id]']);
    expect(newTabAddress(inCard(null) as never, HERE, PAGE)).toBeNull();
    expect(newTabAddress(null, HERE, PAGE)).toBeNull();
  });

  it('the page’s own URL by default', () => {
    fakes.link = {};
    fakes.href = '/projects/abc/list';
    newTabAddress(null, HERE);
    expect(fakes.asked.find(([name]) => name === 'dashboardAddress')?.[2]).toBe(new URL(HERE, location.href).href);
  });
});

describe('a click in place', () => {
  const click = (more: Partial<MouseEvent> = {}) => {
    const e = {
      button: 0,
      metaKey: false,
      ctrlKey: false,
      shiftKey: false,
      altKey: false,
      ...more,
      preventDefault: vi.fn(),
      stopPropagation: vi.fn(),
    };
    return e as unknown as MouseEvent & { preventDefault: ReturnType<typeof vi.fn> };
  };

  it.each([
    [{}, true],
    [{ metaKey: true }, false],
    [{ ctrlKey: true }, false],
    [{ shiftKey: true }, false],
    [{ altKey: true }, false],
    [{ button: 1 }, false],
  ])('%j is a plain click: %s', (more, plain) => {
    expect(plainClick(click(more))).toBe(plain);
  });

  it('a plain one opens in place and goes no further; any other is left alone', () => {
    const open = vi.fn();
    const plain = click();
    followInPlace(plain, open);
    expect([open.mock.calls.length, plain.preventDefault.mock.calls.length]).toEqual([1, 1]);
    const other = click({ metaKey: true });
    followInPlace(other, open);
    expect([open.mock.calls.length, other.preventDefault.mock.calls.length]).toEqual([1, 0]);
  });
});
