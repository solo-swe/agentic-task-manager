import { describe, expect, it, vi } from 'vitest';
import type { ViewFile } from '$generated/api';
import { ReviewFiles } from '../../src/lib/reviews/shown-files.svelte';

const files = [{ path: 'a.rs' }, { path: 'b.rs' }] as ViewFile[];

describe('ReviewFiles (ATM-1422)', () => {
  it('each review page’s files by its review, held until that page lets go', () => {
    const pages = new ReviewFiles();
    const seven = { files, atFile: 'b.rs', show: vi.fn() };
    const eight = { files: files.slice(0, 1), atFile: null, show: vi.fn() };
    pages.hold('CR-7', seven);
    pages.hold('CR-8', eight);
    expect([pages.of('CR-7'), pages.of('CR-8'), pages.of('CR-9')]).toEqual([seven, eight, null]);
    pages.release('CR-7');
    expect([pages.of('CR-7'), pages.of('CR-8')]).toEqual([null, eight]);
  });

  it('held again as the page scrolls, the newest wins', () => {
    const pages = new ReviewFiles();
    const show = vi.fn();
    pages.hold('CR-7', { files, atFile: null, show });
    pages.hold('CR-7', { files, atFile: 'a.rs', show });
    expect(pages.of('CR-7')?.atFile).toBe('a.rs');
  });
});
