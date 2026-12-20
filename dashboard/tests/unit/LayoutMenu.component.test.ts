import { fireEvent, render } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { describe, expect, it } from 'vitest';
import LayoutMenu from '../../src/lib/reviews/LayoutMenu.svelte';
import type { DiffMode } from '../../src/lib/reviews/diff';
import { reactive } from './runes.svelte';

// The toolbar's Layout combo (lib/reviews/LayoutMenu.svelte, ATM-1138): its button names the layout; the menu picks
// one, and turns Annotations on and off where the page has them

function show(annotatable: boolean, mode: DiffMode = 'split', colorable = true) {
  // State, as the page's bound values are: what the menu writes is read back
  const props = reactive({ mode, wrap: false, color: false, annotating: false, colorable, annotatable });
  const result = render(LayoutMenu, { props });
  return { ...result, props };
}

const trigger = () => document.getElementById('review-layout') as HTMLButtonElement;

async function open() {
  if (trigger().dataset.state !== 'open') await fireEvent.click(trigger());
  await new Promise((done) => setTimeout(done, 0));
  flushSync();
}

describe('LayoutMenu', () => {
  it('its button names the layout; a layout picked is the page’s, the button following', async () => {
    const { props } = show(true, 'unified');
    expect(trigger().textContent?.replace(/\s+/g, ' ').trim()).toBe('Layout: Unified');
    await open();
    const layouts = [...document.querySelectorAll<HTMLElement>('#review-layout-menu [data-layout]')];
    expect(layouts.map((l) => [l.dataset.layout, l.getAttribute('aria-checked')])).toEqual([
      ['split', 'false'],
      ['unified', 'true'],
      ['final', 'false'],
    ]);
    await fireEvent.click(layouts[2]);
    flushSync();
    expect(props.mode).toBe('final');
    expect(trigger().textContent).toContain('Final');
  });

  it('Annotations turns on and off, the menu staying open; offered only where the page has them', async () => {
    const { props, unmount } = show(true);
    await open();
    const annotate = () => document.getElementById('review-annotate') as HTMLElement;
    expect(annotate()).toHaveAttribute('aria-checked', 'false');
    await fireEvent.click(annotate());
    flushSync();
    expect(props.annotating).toBe(true);
    expect(annotate()).toHaveAttribute('aria-checked', 'true');
    unmount();
    show(false);
    await open();
    expect(document.querySelector('#review-layout-menu [data-layout]')).not.toBeNull();
    expect(document.getElementById('review-annotate')).toBeNull();
  });

  it('Wrap long lines turns on and off; which lines are colored is a choice of two, offered only with others’ lines', async () => {
    const { props, unmount } = show(true);
    await open();
    const wrap = () => document.getElementById('review-wrap') as HTMLElement;
    const coloring = (value: string) =>
      document.querySelector(`#review-layout-menu [data-coloring="${value}"]`) as HTMLElement;
    expect(wrap()).toHaveAttribute('aria-checked', 'false');
    await fireEvent.click(wrap());
    flushSync();
    expect(props.wrap).toBe(true);
    expect([coloring('review'), coloring('all')].map((c) => c.getAttribute('aria-checked'))).toEqual(['false', 'true']);
    await fireEvent.click(coloring('review'));
    flushSync();
    expect(props.color).toBe(true);
    await fireEvent.click(coloring('all'));
    flushSync();
    expect(props.color).toBe(false);
    unmount();
    show(true, 'split', false);
    await open();
    expect(wrap()).not.toBeNull();
    expect(document.querySelector('#review-layout-menu [data-coloring]')).toBeNull();
  });
});
