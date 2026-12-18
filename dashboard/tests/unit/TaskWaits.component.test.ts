import { render } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import TaskWaits from '../../src/lib/ui/TaskWaits.svelte';
import type { WaitLine } from '../../src/lib/waiting';

// A card's waiting line (ATM-745), shared by the Kanban and Task List cards: atm's text, styled by the wait's kind and
// whether it is on the user, with the review's note, else the questions, on hover

const line = (container: HTMLElement) => container.firstElementChild as HTMLElement;
const wait = (over: Partial<WaitLine>): WaitLine => ({
  text: 'Blocked · 3 d',
  kind: 'block',
  onUser: false,
  questions: [],
  ...over,
});

describe('TaskWaits', () => {
  it('says the wait, with the card’s class and the wait’s kind', () => {
    const { container } = render(TaskWaits, { wait: wait({}), name: 'kanban-waiting' });
    const l = line(container);
    expect(l.textContent?.trim()).toBe('Blocked · 3 d');
    expect([...l.classList]).toEqual(['kanban-waiting', 'block-wait']);
  });

  it('a wait on the user is marked so', () => {
    const { container } = render(TaskWaits, {
      wait: wait({ text: 'Waiting on you · 1 h · 2 questions', onUser: true }),
      name: 'task-waiting',
    });
    expect(line(container).classList.contains('on-user')).toBe(true);
  });

  it('its questions, as plain text, are its tooltip', () => {
    const { container } = render(TaskWaits, {
      wait: wait({ questions: ['Which **one**?', 'Use `x`?'] }),
      name: 'task-waiting',
    });
    expect(line(container).title).toBe('Which one?\nUse x?');
  });

  it('a review’s note, when there is one, is its tooltip rather than the questions', () => {
    const { container } = render(TaskWaits, {
      wait: wait({
        kind: 'review',
        text: 'Waiting for review · 2 h',
        questions: ['ignored'],
        note: { kind: 'review', text: 'Check the *diff*', at: '2026-12-18T10:00:00Z', by: 'agent' },
      }),
      name: 'kanban-waiting',
    });
    const l = line(container);
    expect(l.classList.contains('review-wait')).toBe(true);
    expect(l.title).toBe('Check the diff');
  });
});
