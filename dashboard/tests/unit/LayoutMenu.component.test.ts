import { fireEvent, render } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { describe, expect, it } from 'vitest';
import LayoutMenu from '../../src/lib/reviews/LayoutMenu.svelte';
import type { DiffMode } from '../../src/lib/reviews/diff';
import { reactive } from './runes.svelte';

// The document bar's Layout menu (lib/reviews/LayoutMenu.svelte, ATM-1138): its button names the layout; the menu
// picks one, and turns Wrap long lines and, where the range has others' lines, Color this review's lines on and off

function show(colorable: boolean, mode: DiffMode = 'split') {
  // State, as the page's bound values are: what the menu writes is read back
  const props = reactive({ mode, wrap: false, color: false, colorable });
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

  it('Wrap long lines and Color this review’s lines turn on and off; Color only where the range has others’ lines', async () => {
    const { props, unmount } = show(true);
    await open();
    const wrap = () => document.getElementById('review-wrap') as HTMLElement;
    const color = () => document.getElementById('review-color') as HTMLElement;
    expect(wrap()).toHaveAttribute('aria-checked', 'false');
    await fireEvent.click(wrap());
    flushSync();
    expect(props.wrap).toBe(true);
    await open();
    await fireEvent.click(color());
    flushSync();
    expect(props.color).toBe(true);
    await open();
    expect(color()).toHaveAttribute('aria-checked', 'true');
    unmount();
    show(false);
    await open();
    expect(document.getElementById('review-wrap')).not.toBeNull();
    expect(document.getElementById('review-color')).toBeNull();
  });
});
