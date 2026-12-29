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

const api = vi.hoisted(() => ({
  saved: [] as unknown[],
  answer: null as null | { ok: false; conflict: boolean; message: string },
  inApp: false,
}));
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<object>()),
  get inApp() {
    return api.inApp;
  },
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
  api.inApp = false;
  customization.value = defaultCustomization();
  customization.problem = null;
});

describe('FeaturesSection', () => {
  it('what is always on, as chips; then each group as a card, each switch with what it brings; a new user’s all off', () => {
    const { container } = render(FeaturesSection);
    expect(container.querySelector('#features-always')).toHaveTextContent('Kanban');
    const groups = [...container.querySelectorAll('.feature-group-title')].map((h) => h.textContent);
    expect(groups).toEqual(['Tasks', 'Code reviews', 'Inbox', 'Timeline', 'Analysis', 'Projects', 'Tabs']);
    const boxes = [...container.querySelectorAll<HTMLInputElement>('input[role=switch]')];
    expect(boxes.every((b) => !b.checked)).toBe(true);
    expect(container.querySelector('#features-tasks .feature-group-head input')).toBeNull();
    expect(box(container, 'reviews')).toHaveAccessibleName('Code reviews');
    expect(container.querySelector('#features-always')).not.toHaveTextContent('Review');
    expect(box(container, 'inbox')).toHaveAccessibleName('Inbox');
    expect(box(container, 'live_reviews').closest('label')).toHaveTextContent('before it is committed');
  });

  it('Frozen tabs, off for a new user, under Tabs; turned on, kept (ATM-1153)', async () => {
    const { container } = render(FeaturesSection);
    expect(box(container, 'frozen_tabs').closest('#features-app-tabs')).not.toBeNull();
    expect(box(container, 'frozen_tabs').closest('label')).toHaveTextContent('opens in a new tab');
    expect(box(container, 'frozen_tabs').checked).toBe(false);
    await fireEvent.click(box(container, 'frozen_tabs'));
    await settle();
    expect(featureOn(customization.value, 'frozen_tabs')).toBe(true);
    expect(switchOn(api.saved.at(-1) as Customization, 'frozen_tabs')).toBe(true);
  });

  it('the zoom shell: not in the browser’s Settings; in the app’s, its group’s switch, off, turned on and kept (ATM-1390)', async () => {
    const browser = render(FeaturesSection);
    expect(browser.container.querySelector('#features-app-shell')).toBeNull();
    expect(box(browser.container, 'zoom_shell')).toBeNull();
    browser.unmount();
    api.inApp = true;
    const { container } = render(FeaturesSection);
    const groups = [...container.querySelectorAll('.feature-group-title')].map((h) => h.textContent);
    expect(groups.at(-1)).toBe('Zoom shell');
    expect(box(container, 'zoom_shell').closest('#features-app-shell .feature-group-head')).not.toBeNull();
    expect(box(container, 'zoom_shell').checked).toBe(false);
    await fireEvent.click(box(container, 'zoom_shell'));
    await settle();
    expect(featureOn(customization.value, 'zoom_shell')).toBe(true);
    expect(switchOn(api.saved.at(-1) as Customization, 'zoom_shell')).toBe(true);
  });

  it('the project switcher (ATM-1415): under the zoom shell, on, grayed while the zoom shell is off; turned off, kept', async () => {
    api.inApp = true;
    const { container } = render(FeaturesSection);
    const switcher = box(container, 'project_switcher');
    expect(switcher.closest('#features-app-shell .feature-rows')).not.toBeNull();
    expect(switcher.checked).toBe(true);
    expect(switcher.disabled).toBe(true);
    await fireEvent.click(box(container, 'zoom_shell'));
    await settle();
    expect(box(container, 'project_switcher').disabled).toBe(false);
    await fireEvent.click(box(container, 'project_switcher'));
    await settle();
    expect(featureOn(customization.value, 'project_switcher')).toBe(false);
    expect(switchOn(api.saved.at(-1) as Customization, 'project_switcher')).toBe(false);
  });

  describe('the review mode for new projects', () => {
    const radio = (container: HTMLElement, mode: string) =>
      container.querySelector<HTMLInputElement>(`#new-project-review-${mode}`)!;
    const checked = (container: HTMLElement) =>
      [...container.querySelectorAll<HTMLInputElement>('#new-project-review input')]
        .filter((r) => r.checked)
        .map((r) => r.value);

    it('the four modes, each saying what it means; a new user’s none, disabled with Review off', () => {
      const { container } = render(FeaturesSection);
      const modes = [...container.querySelectorAll<HTMLInputElement>('#new-project-review input')].map((r) => r.value);
      expect(modes).toEqual(['none', 'async', 'blocker', 'batch']);
      expect(radio(container, 'none').closest('label')).toHaveTextContent('done when its work is committed');
      expect(radio(container, 'blocker').closest('label')).toHaveTextContent('before anything goes on');
      expect(checked(container)).toEqual(['none']);
      expect(container.querySelector('#new-project-review')).toBeDisabled();
      expect(container.querySelector('#new-project-review')).toHaveTextContent('keeps its own mode');
    });

    it('with Review on: a mode chosen at once and sent; off again, none shown and the choice kept', async () => {
      customization.value = withFeature(defaultCustomization(), 'reviews', true);
      const { container } = render(FeaturesSection);
      expect(container.querySelector('#new-project-review')).not.toBeDisabled();
      await fireEvent.click(radio(container, 'blocker'));
      await settle();
      expect(customization.value.new_project_review).toBe('blocker');
      expect(api.saved).toHaveLength(1);
      expect(checked(container)).toEqual(['blocker']);
      await fireEvent.click(box(container, 'reviews'));
      await settle();
      expect(checked(container)).toEqual(['none']);
      expect(customization.value.new_project_review).toBe('blocker');
      await fireEvent.click(box(container, 'reviews'));
      await settle();
      expect(checked(container)).toEqual(['blocker']);
    });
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
