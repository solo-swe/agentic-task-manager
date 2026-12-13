import { fireEvent, render } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import { defaultCustomization, everything, withFeature, type PillStyle } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import ActivityWidget from '../../src/lib/progress/ActivityWidget.svelte';
import ProgressWidget from '../../src/lib/progress/ProgressWidget.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import type { Task } from '../../src/lib/types';
import { loadIntoDashboard } from './components.helpers';

// The headers' Progress and Activity pills as the user's customization has them (ATM-906, docs/ui-simplification-
// design.md §5.3): hidden, not drawn; basic, plain information with its tooltip, no button and no popup; advanced,
// buttons that open their popups

const NOW = Date.parse('2026-04-01T12:00:00Z');
const done = (id: string, at: string): Task => ({
  id,
  name: id,
  phase: 1,
  description: '',
  type: 'feature',
  status: 'done',
  started_at: at,
  completed_at: at.replace(':00:00', ':30:00'),
});

const PILLS = [
  { name: 'Progress', card: '#progress-card', panel: '#progress-panel', label: /^Progress / },
  { name: 'Activity', card: '#activity-card', panel: '#activity-panel', label: /^Activity: / },
] as const;

function show(pill: (typeof PILLS)[number], pills: PillStyle, features = everything().features) {
  customization.value = { ...defaultCustomization(), pills, features };
  // Each as the header draws it, without props
  return pill.name === 'Progress' ? render(ProgressWidget) : render(ActivityWidget);
}

beforeEach(() => {
  loadIntoDashboard({ tasks: [done('T-1', '2026-04-01T08:00:00Z'), done('T-2', '2026-04-01T10:00:00Z')] });
  dashboard.loadedAt = NOW;
});

describe.each(PILLS)('the $name pill', (pill) => {
  it('hidden: not drawn', () => {
    const { container } = show(pill, 'hidden');
    expect(container.querySelector(pill.card)).toBeNull();
    expect(container.querySelector('.widget')).toBeNull();
  });

  it('basic: what it shows as plain information, named, its tooltip saying what it is; not a button, no popup', async () => {
    const { container } = show(pill, 'basic');
    const card = container.querySelector<HTMLElement>(pill.card)!;
    expect(card.tagName).toBe('SPAN');
    expect(card).toHaveClass('widget-basic');
    expect(card).toHaveAttribute('role', 'img');
    expect(card.getAttribute('aria-label')).toMatch(pill.label);
    expect(card.getAttribute('title')).toMatch(
      new RegExp(`^${pill.name === 'Progress' ? 'Progress: ' : 'Tasks completed'}`),
    );
    expect(card.getAttribute('title')).not.toContain('click');
    expect(card.querySelector('svg')).not.toBeNull();
    expect(container.querySelector('button')).toBeNull();
    await fireEvent.click(card);
    expect(container.querySelector(pill.panel)).toBeNull();
  });

  it('advanced: a button that opens its popup', async () => {
    const { container } = show(pill, 'advanced');
    const card = container.querySelector<HTMLElement>(pill.card)!;
    expect(card.tagName).toBe('BUTTON');
    expect(card.getAttribute('title')).toContain('click for details');
    await fireEvent.click(card);
    expect(card).toHaveAttribute('aria-expanded', 'true');
    expect(container.querySelector(pill.panel)).not.toBeNull();
  });

  it('a change to the customization shows at once', async () => {
    const { container } = show(pill, 'advanced');
    customization.value = { ...customization.value, pills: 'hidden' };
    await Promise.resolve();
    expect(container.querySelector(pill.card)).toBeNull();
  });

  it('gone with its feature off, or its group’s (ATM-964), whatever the style', () => {
    const feature = pill.name === 'Progress' ? 'progress' : 'activity';
    for (const off of [feature, 'analysis'] as const) {
      const { container, unmount } = show(pill, 'advanced', withFeature(everything(), off, false).features);
      expect(container.querySelector(pill.card), off).toBeNull();
      unmount();
    }
  });
});
