import { render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import { version as compmdVersion } from 'virtual:atm-compmd';
import { version as corridorVersion } from 'virtual:atm-corridor';
import AboutSection from '../../src/lib/settings/AboutSection.svelte';
import { pluginInfo } from '../../src/lib/plugin-info';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// Settings ▸ About (ATM-964): the About dialog before
describe('AboutSection', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
  });

  it('shows atm’s facts', () => {
    render(AboutSection);
    const section = screen.getByRole('region', { name: 'About' });
    expect(document.querySelector('.about-name')).toHaveTextContent(/^Agentic Task Manager \(atm\)$/);
    expect(section).toHaveTextContent(pluginInfo.description);
    expect(section).toHaveTextContent(`Version ${pluginInfo.version}`);
    expect(section).toHaveTextContent('Author Hakan Serce');
    expect(section).toHaveTextContent('License Apache License 2.0');
    expect(screen.getByRole('link', { name: pluginInfo.repository })).toHaveAttribute('target', '_blank');
  });

  it('names what renders Markdown: CompMD, with its version, license and site', () => {
    render(AboutSection);
    expect(document.querySelector('#about-compmd')).toHaveTextContent(
      new RegExp(`^CompMD ${compmdVersion} \\(Apache-2\\.0\\)$`),
    );
    const link = screen.getByRole('link', { name: 'CompMD' });
    expect(link).toHaveAttribute('href', 'https://compmd.dev/');
    expect(link).toHaveAttribute('rel', 'noopener noreferrer');
  });

  // ATM-1096: right after Rendering, with the version Cargo.lock builds atm with
  it('names what reaches remote machines: corridor, with its version, license and repository', () => {
    render(AboutSection);
    const corridor = document.querySelector('#about-corridor')!;
    expect(corridor).toHaveTextContent(
      new RegExp(`^corridor ${corridorVersion.replaceAll('.', '\\.')} \\(Apache-2\\.0\\)$`),
    );
    expect(corridorVersion).toMatch(/^\d+\.\d+\.\d+/);
    expect(corridor.previousElementSibling).toHaveTextContent(/^Remoting$/);
    expect(corridor.previousElementSibling?.previousElementSibling).toHaveAttribute('id', 'about-compmd');
    const link = screen.getByRole('link', { name: 'corridor' });
    expect(link).toHaveAttribute('href', 'https://github.com/solo-swe/corridor');
    expect(link).toHaveAttribute('target', '_blank');
    expect(link).toHaveAttribute('rel', 'noopener noreferrer');
  });

  it('has no buttons: What’s new is the ⋯ menu’s and the version badge’s', () => {
    render(AboutSection);
    expect(screen.queryAllByRole('button')).toEqual([]);
  });
});
