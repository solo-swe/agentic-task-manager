import { fireEvent, render, screen } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import { version as compmdVersion } from 'virtual:atm-compmd';
import AboutDialog from '../../src/lib/dialogs/AboutDialog.svelte';
import { pluginInfo } from '../../src/lib/plugin-info';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard, press, settled } from './components.helpers';
import { vocabulary } from './views';

const overlay = () => document.querySelector('#about-overlay')!;

describe('AboutDialog', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    dashboard.closeDialog();
  });

  it('is closed until opened, then shows the plugin facts', () => {
    render(AboutDialog);
    expect(overlay()).not.toHaveClass('open');
    dashboard.openDialog('about');
    flushSync();
    expect(overlay()).toHaveClass('open');
    const dialog = screen.getByRole('dialog', { name: 'About' });
    expect(document.querySelector('.about-name')).toHaveTextContent(/^Agentic Task Manager \(atm\)$/);
    expect(dialog).toHaveTextContent(pluginInfo.description);
    expect(dialog).toHaveTextContent(`Version ${pluginInfo.version}`);
    expect(dialog).toHaveTextContent('Author Hakan Serce');
    expect(dialog).toHaveTextContent('License Apache License 2.0');
    expect(screen.getByRole('link', { name: pluginInfo.repository })).toHaveAttribute('target', '_blank');
    // App-wide (ATM-697): the address stays as it was
    expect(location.search).toBe('');
  });

  it('names what renders Markdown: CompMD, with its version, license and site', () => {
    render(AboutDialog);
    dashboard.openDialog('about');
    flushSync();
    const dialog = screen.getByRole('dialog', { name: 'About' });
    // Apache 2.0 from CompMD 0.15.0 (ATM-896)
    expect(dialog).toHaveTextContent(`Rendering CompMD ${compmdVersion} (Apache-2.0)`);
    expect(document.querySelector('#about-compmd')).toHaveTextContent(
      new RegExp(`^CompMD ${compmdVersion} \\(Apache-2\\.0\\)$`),
    );
    const link = screen.getByRole('link', { name: 'CompMD' });
    expect(link).toHaveAttribute('href', 'https://compmd.dev/');
    expect(link).toHaveAttribute('target', '_blank');
    expect(link).toHaveAttribute('rel', 'noopener noreferrer');
    expect(dialog).not.toHaveTextContent('Mermaid');
  });

  it("shows the project's vocabularies, short: statuses, phases and types, the defaults or atm's lists (T-255)", () => {
    render(AboutDialog);
    dashboard.openDialog('about');
    flushSync();
    const vocab = () => document.querySelector('#about-vocab')!;
    expect(vocab()).toHaveTextContent('In Review (review)');
    expect(vocab()).toHaveTextContent('Numbered, without names');
    // Priorities and the workflow are on the Project tab
    expect(vocab()).not.toHaveTextContent('Priorities');

    // The project's own vocabulary, as atm serves it
    loadIntoDashboard(
      standard,
      undefined,
      vocabulary({
        statuses: [
          { id: 'todo', label: 'Backlog', kind: 'todo' },
          { id: 'doing', label: 'Doing', kind: 'active' },
          { id: 'shipped', label: 'Shipped', kind: 'done' },
        ],
        phaseNames: new Map([[1, 'Core']]),
        types: [{ id: 'spike', label: 'Spike' }],
        workflow: { type: 'pull-request', verify: true, trailers: [] },
      }),
    );
    flushSync();
    expect(vocab()).toHaveTextContent('Statuses Backlog (todo) · Doing (active) · Shipped (done)');
    expect(vocab()).toHaveTextContent('Phases 1 Core');
    expect(vocab()).toHaveTextContent('Types Spike');
    expect(vocab()).not.toHaveTextContent('Workflow');
  });

  it('Project details closes the dialog and opens the Project tab (T-255)', async () => {
    // From another tab: a project opens on its Project tab, its Overview (ATM-751)
    dashboard.selectTab('kanban');
    render(AboutDialog);
    dashboard.openDialog('about');
    flushSync();
    await fireEvent.click(screen.getByRole('button', { name: 'Project details' }));
    expect(dashboard.dialog).toBeNull();
    expect(dashboard.tab).toBe('project');
    expect(location.search).toContain('view=project');
    dashboard.selectTab('kanban');
  });

  it("heads the project's section with its name and logo, and leaves it out away from a project (T-217)", () => {
    const projects = [{ id: 'p1', name: 'Shop', logo: 'p/p1/logo' }];
    Object.assign(dashboard, { projects, route: { page: 'project', id: 'p1' } });
    render(AboutDialog);
    dashboard.openDialog('about');
    flushSync();
    const heading = () => document.querySelector('#about-project');
    expect(heading()).toHaveTextContent(new RegExp(`^${dashboard.projectName}$`)); // as the title bar names it
    expect(heading()!.querySelector('.project-logo img')).toHaveAttribute('src', 'p/p1/logo');
    expect(document.querySelector('#about-vocab')).not.toBeNull();

    // The overview: the project state still holds the last project, so the section would be stale
    dashboard.route = { page: 'overview' };
    flushSync();
    expect(heading()).toBeNull();
    expect(document.querySelector('#about-vocab')).toBeNull();
    expect(screen.getByRole('dialog', { name: 'About' })).toHaveTextContent(`Version ${pluginInfo.version}`);
    Object.assign(dashboard, { projects: [], route: { page: 'project', id: '' } });
  });

  it('closes with the close button, Escape and the backdrop, and drops the address flag', async () => {
    render(AboutDialog);
    for (const close of [
      () => fireEvent.click(screen.getByRole('button', { name: 'Close' })),
      () => fireEvent.keyDown(document, { key: 'Escape' }),
      () => press(overlay()),
    ]) {
      dashboard.openDialog('about');
      flushSync();
      await settled();
      await close();
      expect(dashboard.dialog).toBeNull();
      expect(location.search).not.toContain('about');
    }
  });

  it('moves focus to the close button, and back to the opener when closed', async () => {
    const opener = document.body.appendChild(document.createElement('button'));
    opener.focus();
    render(AboutDialog);
    dashboard.openDialog('about');
    flushSync();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Close' }));
    dashboard.closeDialog();
    flushSync();
    expect(document.activeElement).toBe(opener);
    opener.remove();
  });
});
