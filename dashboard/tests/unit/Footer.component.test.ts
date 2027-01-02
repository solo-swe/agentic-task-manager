import { fireEvent, render, screen } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import Footer from '../../src/lib/shell/Footer.svelte';
import { pluginInfo } from '../../src/lib/plugin-info';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

describe('Footer', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    dashboard.whatsNewOpen = false;
  });

  it('has no archive notice below the threshold', () => {
    expect(render(Footer).container.querySelector('#archive-notice')).toBeNull();
  });

  it('says when tasks.json has grown past the archive threshold, as atm’s hint has it (T-372)', () => {
    dashboard.archiveHint = { bytes: 4096, finished: 6, archivable: 6, auto: true, text: '' };
    const { container } = render(Footer);
    expect(container.querySelector('#archive-notice')).toHaveTextContent(
      /^tasks\.json is 4 KB: `atm archive` would move 6 finished tasks to tasks-archive\.json$/,
    );
    dashboard.archiveHint = null;
  });

  it('shows the copyright from Cargo.toml', () => {
    render(Footer);
    expect(screen.getByText(`© ${pluginInfo.year} Hakan Serce · Apache License 2.0`)).toBeInTheDocument();
  });

  it('links to the repository in a new tab', () => {
    render(Footer);
    const link = screen.getByRole('link', { name: 'GitHub' });
    expect(link).toHaveAttribute('href', 'https://github.com/solo-swe/agentic-task-manager');
    expect(link).toHaveAttribute('target', '_blank');
    expect(link).toHaveAttribute('rel', 'noopener noreferrer');
  });

  it('a workspace change refused says why in the footer, as an alert (ATM-1093)', () => {
    dashboard.workspaceNotice = 'box: the link to the remote was lost';
    const { container } = render(Footer);
    expect(screen.getByRole('alert')).toHaveTextContent('box: the link to the remote was lost');
    expect(container.querySelector('#workspace-notice')).toHaveClass('footer-cut');
    expect(container.querySelector('.footer-copyright')).toHaveClass('footer-cut');
    dashboard.workspaceNotice = null;
  });

  it("opens What's new from the version", async () => {
    render(Footer);
    await fireEvent.click(screen.getByRole('button', { name: `v${pluginInfo.version}` }));
    expect(dashboard.whatsNewOpen).toBe(true);
  });

  it('names the checkout of a build of a branch after the version, and none for a release (ATM-1497)', async () => {
    render(Footer);
    expect(document.getElementById('footer-version')).toHaveTextContent(new RegExp(`^v${pluginInfo.version}$`));
    dashboard.updates.checkout = 'simpler-ui-round2.381bd1b';
    await tick();
    expect(document.getElementById('footer-version')).toHaveTextContent(
      `v${pluginInfo.version} · simpler-ui-round2.381bd1b`,
    );
    dashboard.updates.checkout = null;
  });
});
