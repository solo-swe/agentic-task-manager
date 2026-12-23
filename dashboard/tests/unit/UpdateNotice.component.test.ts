import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import UpdateNotice from '../../src/lib/shell/UpdateNotice.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { pluginInfo } from '../../src/lib/plugin-info';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// The update notice (ATM-891): one line, the message, the Update pill, What's new and ×, in each state

describe('UpdateNotice', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    dashboard.updates.appUpdate = null;
    dashboard.updates.newVersionReady = false;
    dashboard.updates.newVersion = null;
    dashboard.updates.updateStep = null;
    dashboard.updates.updateDownload = null;
    dashboard.updates.updateError = null;
  });
  afterEach(() => {
    dashboard.updates.appUpdate = null;
    dashboard.updates.newVersionReady = false;
    dashboard.updates.changesHeld = false;
    vi.restoreAllMocks();
  });

  const app = (notes: string | null = null) =>
    (dashboard.updates.appUpdate = {
      version: '9.9.9',
      current_version: '0.47.0',
      notes,
    } as typeof dashboard.updates.appUpdate);
  const parts = (root: HTMLElement) =>
    [...root.querySelectorAll<HTMLElement>('.update-notice > :not(.update-notes)')].map(
      (el) => el.textContent?.trim() || el.getAttribute('aria-label'),
    );

  it('nothing to offer: nothing shown', () => {
    const { container } = render(UpdateNotice);
    expect(container.querySelector('.update-notice')).toBeNull();
  });

  it('the dashboard ready: atm’s version, Update, What’s new (its release page), ×', () => {
    dashboard.updates.newVersionReady = true;
    dashboard.updates.newVersion = '0.48.0';
    const { container } = render(UpdateNotice);
    expect(parts(container)).toEqual(['atm 0.48.0 is ready', 'Update', 'What’s new', 'Not now']);
    const link = container.querySelector<HTMLAnchorElement>('a#update-whats-new')!;
    expect(link.href).toBe(`${pluginInfo.repository.replace(/\/$/, '')}/releases/tag/v0.48.0`);
    expect(link.target).toBe('_blank');
  });

  it('the dashboard ready from a server that doesn’t say its version: the old message, no What’s new', () => {
    dashboard.updates.newVersionReady = true;
    const { container } = render(UpdateNotice);
    expect(parts(container)).toEqual(['A new version of the dashboard is ready', 'Update', 'Not now']);
  });

  it('changes held (ATM-1196): says why, Reload, and no × to put it off, over the dashboard’s offer', () => {
    dashboard.updates.changesHeld = true;
    dashboard.updates.newVersionReady = true;
    const { container } = render(UpdateNotice);
    expect(parts(container)).toEqual(['atm was updated: reload to keep editing', 'Reload']);
    expect(container.querySelector('#changes-held')?.getAttribute('role')).toBe('alert');
  });

  it('× on the dashboard’s: put off', async () => {
    dashboard.updates.newVersionReady = true;
    const dismiss = vi.spyOn(dashboard.updates, 'dismissNewVersion');
    const { getByRole } = render(UpdateNotice);
    await fireEvent.click(getByRole('button', { name: 'Not now' }));
    expect(dismiss).toHaveBeenCalled();
  });

  it('the app’s available: its version (yours on hover), Update installs, What’s new opens its notes', async () => {
    app('- One thing.');
    const install = vi.spyOn(dashboard.updates, 'installAppUpdate').mockResolvedValue();
    const { container, getByRole } = render(UpdateNotice);
    expect(parts(container)).toEqual(['atm 9.9.9 is ready', 'Update', 'What’s new', 'Not now']);
    expect(container.querySelector('.update-message')).toHaveAttribute('title', 'You have 0.47.0');
    await fireEvent.click(getByRole('button', { name: 'What’s new' }));
    expect(container.querySelector('#update-notes')).toHaveTextContent('- One thing.');
    expect(getByRole('button', { name: 'What’s new' })).toHaveAttribute('aria-expanded', 'true');
    await fireEvent.click(getByRole('button', { name: 'Update' }));
    expect(install).toHaveBeenCalled();
  });

  it('downloading: the step and a thin bar on the line; no Update or What’s new, × waits', () => {
    app();
    dashboard.updates.updateStep = 'downloading';
    dashboard.updates.updateDownload = { downloaded: 1024 * 1024, total: 4 * 1024 * 1024 };
    const { container, getByRole } = render(UpdateNotice);
    expect(parts(container)).toEqual([
      'atm 9.9.9 is ready',
      'Downloading… 1.0 of 4.0 MB',
      'Downloading the update',
      'Not now',
    ]);
    expect(container.querySelector('progress')).toHaveAttribute('max', String(4 * 1024 * 1024));
    expect(getByRole('button', { name: 'Not now' })).toBeDisabled();
  });

  it('installed: Restart now restarts', async () => {
    app();
    dashboard.updates.updateStep = 'installed';
    const restart = vi.spyOn(dashboard.updates, 'restartApp').mockResolvedValue();
    const { container, getByRole } = render(UpdateNotice);
    expect(container.querySelector('.update-message')).toHaveTextContent('atm 9.9.9 is installed');
    await fireEvent.click(getByRole('button', { name: 'Restart now' }));
    expect(restart).toHaveBeenCalled();
  });

  it('an error: why, on the line, and Try again', () => {
    app();
    dashboard.updates.updateError = 'the signature does not verify';
    const { container } = render(UpdateNotice);
    expect(parts(container)).toEqual([
      'atm 9.9.9 is ready',
      'Couldn’t install it: the signature does not verify',
      'Try again',
      'What’s new',
      'Not now',
    ]);
  });

  it('× on the app’s: put off', async () => {
    app();
    const dismiss = vi.spyOn(dashboard.updates, 'dismissAppUpdate');
    const { getByRole } = render(UpdateNotice);
    await fireEvent.click(getByRole('button', { name: 'Not now' }));
    expect(dismiss).toHaveBeenCalled();
  });
});
