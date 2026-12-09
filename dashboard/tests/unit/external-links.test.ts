import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { externalUrl, sendExternalLink } from '../../src/lib/external-links';
import { FakeLink } from './dom.fakes';

// What it asks compmd.ts (another module, stubbed): the link a click is on, its address, and whether a URL is one of
// the dashboard's own pages (none, unless a test says)
const compmd = vi.hoisted(() => ({
  dashboardAddress: vi.fn<(href: string, page: string) => string | null>(),
  hrefOf: vi.fn<(link: unknown) => string>(),
  linkAt: vi.fn<(target: unknown) => unknown>(),
}));
vi.mock('../../src/lib/compmd', () => compmd);

/** A click's event, faked: what it landed on, its button, whether the page handled it already */
function clickOn(target: unknown, init: { button?: number; defaultPrevented?: boolean } = {}) {
  const event = {
    target,
    button: init.button ?? 0,
    defaultPrevented: init.defaultPrevented ?? false,
    preventDefault: vi.fn(() => {
      event.defaultPrevented = true;
    }),
  };
  return event;
}

/** A click on a link to `href`: what was sent to the app, and whether the link was left to the page */
function click(href: string | null, init: { button?: number; defaultPrevented?: boolean } = {}) {
  const link = href === null ? null : new FakeLink({ href });
  compmd.linkAt.mockReturnValue(link);
  compmd.hrefOf.mockReturnValue(href ?? '');
  const event = clickOn(new FakeLink({}, link), init);
  const sent: string[] = [];
  const result = sendExternalLink(event as unknown as MouseEvent, (url) => sent.push(url));
  return { sent, kept: !event.preventDefault.mock.calls.length, result };
}

beforeEach(() => {
  compmd.dashboardAddress.mockReset().mockReturnValue(null);
  compmd.hrefOf.mockReset();
  compmd.linkAt.mockReset();
  // What the unit checks a click's target against: the fake elements
  vi.stubGlobal('Element', FakeLink);
});

afterEach(() => vi.unstubAllGlobals());

describe('external links open in the user’s browser in the app (T-551)', () => {
  const page = 'tauri://localhost/projects/abc/kanban';

  it('absolute web links with a host and mail links are external, as the URL reads them', () => {
    for (const href of ['https://github.com/solo-swe/x/commit/abc', 'http://example.com/', 'mailto:me@example.com'])
      expect(externalUrl(href, page), href).toBe(href);
    expect(externalUrl('  https://example.com  ', page)).toBe('https://example.com/');
  });

  it('the page’s own links, relative links and other schemes aren’t', () => {
    for (const href of [
      '#top',
      '?task=T-1',
      '?doc=docs%2Fa.md',
      '/projects/abc/list',
      'docs/a.md',
      'javascript:alert(1)',
      'file:///etc/passwd',
      'atm://projects/abc',
      'vscode://file/x',
      '',
    ])
      expect(externalUrl(href, page), href).toBeNull();
  });

  it('a link to one of the dashboard’s own pages stays in the page: compmd says which, for this page', () => {
    compmd.dashboardAddress.mockReturnValue('/projects/abc/list');
    expect(externalUrl('http://127.0.0.1:7777/projects/abc/list', 'http://127.0.0.1:7777/')).toBeNull();
    expect(compmd.dashboardAddress).toHaveBeenCalledWith(
      'http://127.0.0.1:7777/projects/abc/list',
      'http://127.0.0.1:7777/',
    );
    // The page is the one shown by default
    externalUrl('https://example.com/');
    expect(compmd.dashboardAddress).toHaveBeenLastCalledWith('https://example.com/', location.href);
  });

  it('a click on an external link sends it to the app and keeps it from the page', () => {
    expect(click('https://github.com/solo-swe/agentic-task-manager')).toEqual({
      sent: ['https://github.com/solo-swe/agentic-task-manager'],
      kept: false,
      result: true,
    });
    // A middle click too: there is no tab to open it in
    expect(click('https://example.com/', { button: 1 }).sent).toEqual(['https://example.com/']);
  });

  it('internal links, clicks off a link and links the page already handled stay in the page', () => {
    for (const href of ['?task=T-1', '#heading', '/projects/abc/list', '?doc=docs%2Fa.md'])
      expect(click(href), href).toEqual({ sent: [], kept: true, result: false });
    expect(click(null)).toEqual({ sent: [], kept: true, result: false });
    // A right click is the context menu's
    expect(click('https://example.com/', { button: 2 })).toEqual({ sent: [], kept: true, result: false });
    expect(click('https://example.com/', { defaultPrevented: true }).sent).toEqual([]);
  });

  it('a click on what isn’t an element (the document, a text node) is left to the page', () => {
    const event = clickOn({});
    expect(sendExternalLink(event as unknown as MouseEvent, () => expect.fail('sent'))).toBe(false);
    expect(compmd.linkAt).not.toHaveBeenCalled();
  });
});
