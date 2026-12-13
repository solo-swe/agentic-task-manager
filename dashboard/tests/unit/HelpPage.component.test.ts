import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import help from 'virtual:atm-help';
import HelpPage from '../../src/lib/help/HelpPage.svelte';
import { helpTopics } from '../../src/lib/help-topics';
import { currentAddress } from '../../src/lib/navigation';
import standard from '../fixtures/standard.json';
import { compmdSettled } from './compmd.helpers';
import { loadIntoDashboard } from './components.helpers';

// Help renders docs/help.md with the real CompMD, as the served module has it
const loadCompmd = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/compmd', async (actual) => {
  const { realCompmd } = await import('./compmd.helpers');
  loadCompmd.mockImplementation(realCompmd);
  return { ...(await actual()), loadCompmd };
});

async function shown(address: string) {
  render(HelpPage, { address });
  await compmdSettled();
  return document.querySelector<HTMLElement>('#help-topic')!;
}

// The Help page (ATM-964, docs/settings-page-design.md §4): the Help dialog before
describe('HelpPage', () => {
  beforeEach(() => loadIntoDashboard(standard));

  it('lists the Help text’s topics on the left, and shows the first, the introduction, at /help', async () => {
    const topic = await shown('/help');
    const items = [...document.querySelectorAll('#help-list button')].map((b) => b.textContent);
    expect(items[0]).toBe('Introduction');
    expect(items).toContain('Statuses and kinds');
    expect(items).toContain('Running agents in parallel');
    expect(topic).toHaveAttribute('data-topic', 'introduction');
    expect(topic.querySelector('.compmd')).toHaveAttribute('data-compmd', 'ready');
    // The list beside it is where to jump from: the text's own "Jump to:" line is gone
    expect(topic).not.toHaveTextContent('Jump to:');
    expect(document.querySelector('#help-item-introduction')).toHaveAttribute('aria-current', 'page');
  });

  it('shows the topic its address names, and a click on another goes to its address', async () => {
    const topic = await shown('/help?topic=statuses-and-kinds');
    expect(topic.querySelector('.help-topic-title')).toHaveTextContent('Statuses and kinds');
    await fireEvent.click(screen.getByRole('button', { name: 'The skills' }));
    expect(currentAddress()).toBe('/help?topic=the-skills');
  });

  it('shows the first topic for one it doesn’t know', async () => {
    const topic = await shown('/help?topic=nothing-here');
    expect(topic).toHaveAttribute('data-topic', 'introduction');
  });
});

describe('docs/help.md', () => {
  it('covers the topics D-1.3 asks for, and its links off the page go to the repository, CompMD and Mermaid', () => {
    const topics = helpTopics(help);
    const slugs = topics.map((t) => t.slug);
    for (const id of [
      'views',
      'filters-and-search',
      'statuses-and-kinds',
      'waiting-on-you',
      'priorities-and-labels',
      'the-task-details',
      'workflows-and-stages',
      'the-archive',
      'the-skills',
      'running-agents-in-parallel',
    ])
      expect(slugs).toContain(id);
    const links = [
      ...topics
        .map((t) => t.text)
        .join('\n')
        .matchAll(/\]\(([^)\s]+)/g),
    ].map((m) => m[1]);
    for (const href of links)
      expect(href).toMatch(
        /^https:\/\/(github\.com\/solo-swe\/agentic-task-manager|compmd\.dev\/$|mermaid\.js\.org\/$)/,
      );
  });
});
