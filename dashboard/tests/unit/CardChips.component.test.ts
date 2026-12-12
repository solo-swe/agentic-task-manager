import { render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import {
  CARD_CHIPS,
  defaultCustomization,
  everything,
  withFeature,
  type CardChip,
  type CardChipName,
  type ChipLook,
} from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { tagColor } from '../../src/lib/theme';
import type { Task } from '../../src/lib/types';
import CardChips from '../../src/lib/ui/CardChips.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';
import { vocabulary } from './views';

// A task card's chips (ATM-905, docs/ui-simplification-design.md §5.2): those the user's customization shows, in its
// order, each as text or as a swatch of its color named for screen readers. Kanban's and the Task List's cards draw
// them through it (TaskCard.component.test.ts has the card around them)

/** A customization's chips: `shown` shown, in that order, each as `look`; the others hidden after them */
function showing(shown: CardChipName[], look: ChipLook = 'text'): CardChip[] {
  const rest = CARD_CHIPS.filter((c) => !shown.includes(c));
  return [
    ...shown.map((chip) => ({ chip, shown: true, look })),
    ...rest.map((chip) => ({ chip, shown: false, look: 'text' as const })),
  ];
}

/** T-001 as a feature, with three labels (one the project names `UX`) and two components (one it doesn't have) */
const task = (): Task => ({
  ...(dashboard.taskMap.get('T-001') as Task),
  type: 'feature',
  priority: 'P0',
  labels: ['spike-2', 'ux', 'later'],
  components: ['api', 'gone'],
});

/** `chips`, with every feature on (Components' chip needs it, ATM-964) */
function show(chips: CardChip[], compact = false, features = everything().features) {
  customization.value = { ...defaultCustomization(), card_chips: chips, features };
  return render(CardChips, { task: task(), compact });
}

/** What each chip drawn says: its text, or a swatch's name */
const drawn = (container: HTMLElement) =>
  [...container.querySelectorAll('.badge, .label-chip, .chip-swatch')].map((c) =>
    c.classList.contains('chip-swatch') ? `[${c.getAttribute('aria-label')}]` : c.textContent,
  );

beforeEach(() => {
  loadIntoDashboard(
    standard,
    undefined,
    vocabulary({
      labels: [{ id: 'ux', label: 'UX' }],
      components: [{ id: 'api', label: 'REST API', paths: [] }],
    }),
  );
});

describe('CardChips', () => {
  it('a new user’s cards show the priority alone, as text', () => {
    customization.value = defaultCustomization();
    const { container } = render(CardChips, { task: task() });
    expect(drawn(container)).toEqual(['P0']);
    expect(container.querySelector('.priority-badge')).toHaveAttribute('data-priority', 'P0');
  });

  it.each<[string, CardChipName[], (string | null)[]]>([
    ['each chip alone: priority', ['priority'], ['P0']],
    ['kind', ['kind'], ['feature']],
    ['labels, in the project’s order, by their names', ['labels'], ['UX', 'later', 'spike-2']],
    ['components, by their names, one the project lacks by its ID', ['components'], ['REST API', 'gone']],
    ['in the order chosen', ['labels', 'kind', 'priority'], ['UX', 'later', 'spike-2', 'feature', 'P0']],
    ['none: no chip', [], []],
  ])('as text: %s', (_case, shown, expected) => {
    const { container } = show(showing(shown));
    expect(drawn(container)).toEqual(expected);
  });

  it('as color: a swatch each, of the chip’s color, named in its tooltip and for screen readers', () => {
    const { container } = show(showing(['priority', 'kind', 'labels', 'components'], 'color'));
    expect(drawn(container)).toEqual([
      '[P0 Critical priority]',
      '[Kind: Feature]',
      '[Label: UX]',
      '[Label: later]',
      '[Label: spike-2]',
      '[Component: REST API]',
      '[Component: gone]',
    ]);
    expect(screen.getByRole('img', { name: 'Label: UX' })).toHaveAttribute('title', 'Label: UX');
    expect(screen.getByRole('img', { name: 'Label: UX' })).toHaveAttribute('data-label', 'ux');
    // A label's color is its ID's: the same on every card of every project
    expect(screen.getByRole('img', { name: 'Label: UX' }).style.background).toBe(tagColor('ux'));
    expect(screen.getByRole('img', { name: 'Component: gone' }).style.background).toBe(tagColor('gone'));
    expect(screen.getByRole('img', { name: 'P0 Critical priority' }).style.background).toBe('var(--red)');
  });

  it('no Components chip with Components off (ATM-964), whatever the customization shows', () => {
    const { container } = show(
      showing(['components', 'kind']),
      false,
      withFeature(everything(), 'components', false).features,
    );
    expect(drawn(container)).toEqual(['feature']);
  });

  it('each chip its own look: text beside color', () => {
    const chips = showing(['kind', 'labels']);
    chips[1] = { ...chips[1], look: 'color' };
    const { container } = show(chips);
    expect(drawn(container)).toEqual(['feature', '[Label: UX]', '[Label: later]', '[Label: spike-2]']);
  });

  it('compact (Kanban’s cards): the labels past two behind a +N, as text only', () => {
    const { container } = show(showing(['labels']), true);
    expect(drawn(container)).toEqual(['UX', 'later', '+1']);
    const swatches = show(showing(['labels'], 'color'), true);
    expect(swatches.container.querySelectorAll('.chip-swatch')).toHaveLength(3);
  });

  it('a change to the customization shows at once', async () => {
    const { container } = show(showing(['priority']));
    expect(drawn(container)).toEqual(['P0']);
    customization.value = { ...customization.value, card_chips: showing(['kind'], 'color') };
    await Promise.resolve();
    expect(drawn(container)).toEqual(['[Kind: Feature]']);
  });
});
