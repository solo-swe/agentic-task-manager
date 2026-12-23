import { render } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { CARD_CHIPS, defaultCustomization, type CardChipName, type ChipLook } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import type { BoardCard } from '../../src/lib/load';
import SummaryChips from '../../src/lib/overview/SummaryChips.svelte';
import { tagColor } from '../../src/lib/theme';

// A summary's card's chips (the Omniboard's, All Projects' Task List's; ATM-905): the user's choice of chips, on what a
// summary carries (its kind, priority and labels by their IDs; no components)

const CARD: BoardCard = {
  id: 'T-1',
  name: 'Draw',
  type: 'feature',
  sprint: null,
  priority: 'P1',
  labels: ['ux', 'later', 'spike'],
};

/** The chips `shown`, in that order, each as `look` */
function show(shown: CardChipName[], look: ChipLook = 'text', card: BoardCard = CARD, compact = false) {
  customization.value = {
    ...defaultCustomization(),
    card_chips: [
      ...shown.map((chip) => ({ chip, shown: true, look })),
      ...CARD_CHIPS.filter((c) => !shown.includes(c)).map((chip) => ({ chip, shown: false, look: 'text' as const })),
    ],
  };
  const { container } = render(SummaryChips, { card, compact });
  return [...container.querySelectorAll('.badge, .label-chip, .chip-swatch')].map((c) =>
    c.classList.contains('chip-swatch') ? `[${c.getAttribute('aria-label')}]` : c.textContent,
  );
}

describe('SummaryChips', () => {
  it('a new user’s: the priority alone', () => {
    expect(show(['priority'])).toEqual(['P1']);
  });

  it('as text, in the order chosen; compact, the labels past two behind a +N', () => {
    expect(show(['labels', 'kind', 'priority', 'components'])).toEqual(['ux', 'later', 'spike', 'feature', 'P1']);
    expect(show(['labels'], 'text', CARD, true)).toEqual(['ux', 'later', '+1']);
  });

  it('as color: a swatch each, named; a label’s color its ID’s, as on its project’s cards', () => {
    expect(show(['priority', 'kind', 'labels'], 'color')).toEqual([
      '[P1 priority]',
      '[Kind: feature]',
      '[Label: ux]',
      '[Label: later]',
      '[Label: spike]',
    ]);
    customization.value = { ...customization.value };
    const { container } = render(SummaryChips, { card: CARD });
    expect(container.querySelector<HTMLElement>('[data-label="ux"]')!.style.background).toBe(tagColor('ux'));
  });

  // A card always has a priority: atm serves the project's default for a task without one
  it('what the card hasn’t, no chip: no kind, no labels', () => {
    expect(show(['kind', 'labels'], 'text', { ...CARD, type: null, labels: [] })).toEqual([]);
  });
});
