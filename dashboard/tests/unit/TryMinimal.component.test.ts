import { fireEvent, render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything, type Customization } from '../../src/lib/customization';

// The invitation to try the minimal style (customize/TryMinimal.svelte, ATM-961, docs/ui-simplification-design.md
// §7). What atm keeps is faked (lib/api/customization): it keeps what it is sent
const api = vi.hoisted(() => ({ saved: [] as unknown[] }));
vi.mock('../../src/lib/api/customization', () => ({
  loadCustomization: async () => null,
  saveCustomization: async (c: Customization) => {
    api.saved.push(c);
    return { ok: true, snapshot: { customization: c, revision: `r${api.saved.length}`, kept: true } };
  },
}));

const { customization } = await import('../../src/lib/customization.svelte');
const TryMinimal = (await import('../../src/lib/customize/TryMinimal.svelte')).default;

/** The defaults' views, chips and pills, the features left as they were (all on): Try minimal never turns one off
 * (ATM-964) */
const minimal = (): Customization => ({ ...defaultCustomization(), features: everything().features });

const settle = async () => {
  for (let i = 0; i < 5; i++) await tick();
};
const preview = (container: HTMLElement, style: string) => {
  const figure = container.querySelector<HTMLElement>(`.try-minimal-preview[data-style="${style}"]`)!;
  return {
    tabs: [...figure.querySelectorAll('.try-minimal-tab')].map((t) => t.textContent),
    chips: [...figure.querySelectorAll('.try-minimal-chip')].map((c) => c.textContent),
  };
};

beforeEach(() => {
  api.saved = [];
  customization.value = everything();
  customization.dismissInvitation();
});

describe('the invitation to try the minimal style (ATM-961)', () => {
  it('shows nothing until offered', () => {
    const { container } = render(TryMinimal);
    expect(container.querySelector('.try-minimal')).toBeNull();
  });

  it('offered: Everything beside Minimal, the same header and card, with Try minimal and Keep everything', async () => {
    customization.invitation = 'offered';
    const { container } = render(TryMinimal);
    await settle();
    expect(container.querySelector('#try-minimal-title')).toHaveTextContent('Try the minimal style?');
    expect(preview(container, 'everything').tabs).toHaveLength(10);
    expect(preview(container, 'everything').chips).toEqual(['feature', 'P1', 'Core', 'API']);
    expect(preview(container, 'minimal')).toEqual({ tabs: ['Kanban'], chips: ['P1'] });
    expect(container.querySelector('#try-minimal-yes')).toHaveTextContent('Try minimal');
    expect(container.querySelector('#try-minimal-no')).toHaveTextContent('Keep everything');
  });

  it('Try minimal: the defaults, kept, and Switch back in its place; Switch back returns to everything', async () => {
    customization.invitation = 'offered';
    const { container } = render(TryMinimal);
    await fireEvent.click(container.querySelector('#try-minimal-yes')!);
    await settle();
    expect(customization.value).toEqual(minimal());
    expect(api.saved.at(-1)).toEqual(minimal());
    expect(container.querySelector('#try-minimal')).toBeNull();
    expect(container.querySelector('#try-minimal-tried')).toHaveTextContent('You’re trying the minimal style.');
    await fireEvent.click(container.querySelector('#try-minimal-back')!);
    await settle();
    expect(customization.value).toEqual(everything());
    expect(container.querySelector('.try-minimal')).toBeNull();
  });

  it('Keep everything, or ×, puts it away and changes nothing; × after trying keeps the minimal style', async () => {
    for (const keep of ['#try-minimal-no', '.try-minimal-close']) {
      customization.invitation = 'offered';
      const { container, unmount } = render(TryMinimal);
      await fireEvent.click(container.querySelector(keep)!);
      await settle();
      expect(container.querySelector('.try-minimal'), keep).toBeNull();
      expect(api.saved, keep).toEqual([]);
      unmount();
    }
    customization.invitation = 'offered';
    const { container } = render(TryMinimal);
    await fireEvent.click(container.querySelector('#try-minimal-yes')!);
    await settle();
    await fireEvent.click(container.querySelector('#try-minimal-tried .try-minimal-close')!);
    await settle();
    expect(container.querySelector('.try-minimal')).toBeNull();
    expect(customization.value).toEqual(minimal());
  });
});
