import { fireEvent, render } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import ProgressWidget from '../../src/lib/progress/ProgressWidget.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

beforeEach(() => {
  customization.value = { ...defaultCustomization(), features: everything().features };
  loadIntoDashboard(standard);
});

describe('the Progress pill', () => {
  it('basic: the ring as information, nothing to open', () => {
    customization.value = { ...customization.value, pills: 'basic' };
    const { container } = render(ProgressWidget);
    const card = container.querySelector('#progress-card')!;
    expect(card.tagName).toBe('SPAN');
    expect(card.getAttribute('role')).toBe('img');
  });

  it('advanced: the button opens the details and closes them; Escape closes them, focus back on the button', async () => {
    customization.value = { ...customization.value, pills: 'advanced' };
    const { container } = render(ProgressWidget);
    const card = container.querySelector<HTMLButtonElement>('#progress-card')!;
    const panel = () => container.querySelector('#progress-panel');
    expect(card.getAttribute('aria-expanded')).toBe('false');
    expect(panel()).toBeNull();

    await fireEvent.click(card);
    expect(card.getAttribute('aria-expanded')).toBe('true');
    expect(panel()?.getAttribute('role')).toBe('dialog');
    expect(panel()?.getAttribute('aria-label')).toBe('Progress details');
    expect(panel()?.querySelector('#progress-by-sprint')).not.toBeNull();
    await fireEvent.click(card);
    await vi.waitFor(() => expect(panel()).toBeNull());

    card.focus();
    await fireEvent.click(card);
    await vi.waitFor(() => expect(document.activeElement).not.toBe(card));
    await fireEvent.keyDown(document.activeElement ?? document.body, { key: 'Escape' });
    await vi.waitFor(() => expect(panel()).toBeNull());
    await vi.waitFor(() => expect(document.activeElement).toBe(card));
  });
});
