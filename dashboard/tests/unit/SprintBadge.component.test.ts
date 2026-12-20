import { render } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import SprintBadge from '../../src/lib/ui/SprintBadge.svelte';

// A card's sprint badge (ATM-745), shared by the Kanban and Task List cards: the sprint in its color, Backlog without
// one, and a closed sprint's task marked as stranded (no loop takes it until it is moved)

const badge = (container: HTMLElement) => container.querySelector('span.badge') as HTMLElement;

describe('SprintBadge', () => {
  it('names its sprint, in the sprint’s color, with the card’s class', () => {
    const { container } = render(SprintBadge, {
      sprint: 'Code Reviews',
      color: '#ff0000',
      stranded: false,
      name: 'kanban-card-sprint',
    });
    const b = badge(container);
    expect(b.textContent).toBe('Code Reviews');
    expect(b.classList.contains('kanban-card-sprint')).toBe(true);
    expect(b.dataset.sprint).toBe('Code Reviews');
    expect(b.style.color).toBe('rgb(255, 0, 0)');
    expect(b.style.background).toContain('color-mix');
    expect(b.classList.contains('leftover')).toBe(false);
    expect(b.title).toBe('');
  });

  it('a task in no sprint is in the backlog', () => {
    const { container } = render(SprintBadge, {
      sprint: null,
      color: 'gray',
      stranded: false,
      name: 'task-card-sprint',
    });
    const b = badge(container);
    expect(b.textContent).toBe('Backlog');
    expect(b.dataset.sprint).toBe('backlog');
  });

  it('a task left in a closed sprint is marked, and says why no loop takes it', () => {
    const { container } = render(SprintBadge, {
      sprint: 'Old',
      color: 'gray',
      stranded: true,
      name: 'task-card-sprint',
    });
    const b = badge(container);
    expect(b.classList.contains('leftover')).toBe(true);
    expect(b.title).toBe('Old is closed: no loop takes this task until it is moved');
    expect(b.textContent).toContain('Old');
    expect(b.children.length).toBe(1);
  });
});
