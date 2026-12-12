import { fireEvent, render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  defaultCustomization,
  everything,
  featureOn,
  shownTabs,
  switchOn,
  withFeature,
  type Customization,
} from '../../src/lib/customization';

// Settings ▸ Features (settings/FeaturesSection.svelte, ATM-964, docs/settings-page-design.md §3.4). What atm keeps is
// faked (lib/api/customization)
const api = vi.hoisted(() => ({
  saved: [] as unknown[],
  answer: null as null | { ok: false; conflict: boolean; message: string },
}));
vi.mock('../../src/lib/api/customization', () => ({
  loadCustomization: async () => null,
  saveCustomization: async (c: Customization) => {
    api.saved.push(c);
    return api.answer ?? { ok: true, snapshot: { customization: c, revision: `r${api.saved.length}` } };
  },
}));

const { customization } = await import('../../src/lib/customization.svelte');
const FeaturesSection = (await import('../../src/lib/settings/FeaturesSection.svelte')).default;

const settle = async () => {
  for (let i = 0; i < 5; i++) await tick();
};
const box = (container: HTMLElement, feature: string) =>
  container.querySelector<HTMLInputElement>(`#feature-${feature}`)!;

beforeEach(() => {
  api.saved = [];
  api.answer = null;
  customization.value = defaultCustomization();
  customization.problem = null;
});

describe('FeaturesSection', () => {
  it('what is always on, as chips; then each group as a card, each switch with what it brings; a new user’s all off', () => {
    const { container } = render(FeaturesSection);
    expect(container.querySelector('#features-always')).toHaveTextContent('Kanban');
    const groups = [...container.querySelectorAll('.feature-group-title')].map((h) => h.textContent);
    expect(groups).toEqual(['Tasks', 'Code reviews', 'Inbox', 'Timeline', 'Analysis', 'Projects']);
    const boxes = [...container.querySelectorAll<HTMLInputElement>('input[role=switch]')];
    expect(boxes.every((b) => !b.checked)).toBe(true);
    // Tasks and Code reviews have no group switch: what they have always on is their own
    expect(container.querySelector('#features-tasks .feature-group-head input')).toBeNull();
    expect(container.querySelector('#features-reviews .feature-group-head input')).toBeNull();
    expect(box(container, 'inbox')).toHaveAccessibleName('Inbox');
    expect(box(container, 'live_reviews').closest('label')).toHaveTextContent('before it is committed');
  });

  it('a tab that is only a tab has no switch here: Tabs shows or hides it', () => {
    const { container } = render(FeaturesSection);
    for (const gone of ['task_list', 'omniboard', 'dependencies', 'documents', 'agents', 'reviews_view'])
      expect(box(container, gone)).toBeNull();
  });

  it('those to come are grayed with Soon, without a switch', () => {
    const { container } = render(FeaturesSection);
    for (const feature of ['sprints', 'releases', 'forecasts']) {
      expect(box(container, feature)).toBeNull();
      expect(container.querySelector(`#feature-${feature}-soon`)).toHaveTextContent('Soon');
    }
    expect(container.querySelector('#features-reviews')).toHaveTextContent('Review metrics');
    expect(container.querySelector('#features-reviews')).toHaveTextContent('Agent reviews');
    expect(container.querySelector('#features-projects')).toHaveTextContent('Remote projects');
  });

  it('Projects: the Workspaces switch, its own, under a card without a switch', async () => {
    const { container } = render(FeaturesSection);
    expect(container.querySelector('#features-projects .feature-group-head input')).toBeNull();
    expect(box(container, 'workspaces')).toHaveAccessibleName(/^WorkspacesGroup projects into workspaces/);
    await fireEvent.click(box(container, 'workspaces'));
    await settle();
    expect(featureOn(customization.value, 'workspaces')).toBe(true);
  });

  it('a switch turned on at once and sent, its tabs shown in Tabs', async () => {
    const { container } = render(FeaturesSection);
    await fireEvent.click(box(container, 'inbox'));
    await settle();
    expect(switchOn(customization.value, 'inbox')).toBe(true);
    expect(shownTabs(customization.value.project_view)).toEqual(['kanban', 'inbox']);
    expect(api.saved).toHaveLength(1);
    await fireEvent.click(box(container, 'inbox'));
    await settle();
    expect(switchOn(customization.value, 'inbox')).toBe(false);
  });

  it('a group switched off grays its own switches and keeps them; on again, they are as they were', async () => {
    customization.value = { ...defaultCustomization(), features: everything().features };
    const { container } = render(FeaturesSection);
    await fireEvent.click(box(container, 'analysis'));
    await settle();
    expect(box(container, 'activity')).toBeDisabled();
    expect(box(container, 'activity').checked).toBe(true);
    expect(featureOn(customization.value, 'activity')).toBe(false);
    await fireEvent.click(box(container, 'analysis'));
    await settle();
    expect(box(container, 'activity')).not.toBeDisabled();
    expect(featureOn(customization.value, 'activity')).toBe(true);
  });

  it('the Timeline switch shows both views’ Timeline tabs', async () => {
    const { container } = render(FeaturesSection);
    await fireEvent.click(box(container, 'timeline'));
    await settle();
    expect(featureOn(customization.value, 'timeline')).toBe(true);
    expect(shownTabs(customization.value.project_view)).toEqual(['kanban', 'timeline']);
    expect(shownTabs(customization.value.all_projects_view)).toEqual(['projects', 'timeline']);
  });

  it('the timeline strip, under the Timeline: switched at once and sent, grayed with the timeline off', async () => {
    customization.value = withFeature(defaultCustomization(), 'timeline', true);
    const { container } = render(FeaturesSection);
    const strip = () => container.querySelector<HTMLInputElement>('#features-timeline #customize-timeline-strip')!;
    expect(strip().checked).toBe(false);
    await fireEvent.click(strip());
    await settle();
    expect(customization.value.timeline_strip).toBe(true);
    expect(api.saved).toHaveLength(1);
    await fireEvent.click(box(container, 'timeline'));
    await settle();
    expect(strip()).toBeDisabled();
    expect(strip().checked).toBe(true);
  });

  it('a change atm didn’t keep says why', async () => {
    api.answer = { ok: false, conflict: false, message: 'too large' };
    const { container } = render(FeaturesSection);
    await fireEvent.click(box(container, 'inbox'));
    await settle();
    expect(container.querySelector('[role=alert]')).toHaveTextContent('too large');
  });
});
