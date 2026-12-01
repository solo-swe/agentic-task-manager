import { describe, expect, it } from 'vitest';
import type { InboxItem } from '../../src/lib/api/inbox';
import { filterCounts, isInboxFilter, itemsUnder } from '../../src/lib/inbox-outcome';
import { questionMark, replyChoices, replyOf } from '../../src/lib/inbox-replies';
import { inboxBadge, inboxQuestions } from '../../src/lib/projects';
import type { ProjectEntry } from '../../src/lib/load';

// Replies on the Inbox page (ATM-812, docs/inbox-replies-design.md §4, §6)

const item = (id: string, over: Partial<InboxItem> = {}): InboxItem => ({ id, text: id, state: 'created', ...over });

describe('the reply box’s kinds', () => {
  it('a note always; a question while open; an answer to each open question', () => {
    expect(replyChoices(item('IN-1')).map((c) => c.value)).toEqual(['note', 'question']);
    expect(replyChoices(item('IN-1', { open_questions: ['r1', 'r3'] })).map((c) => c.label)).toEqual([
      'Note',
      'Question',
      'Answer r1',
      'Answer r3',
    ]);
    // Decided: no more questions, but notes, and answers to one still open
    expect(replyChoices(item('IN-1', { state: 'injected', open_questions: ['r2'] })).map((c) => c.value)).toEqual([
      'note',
      'answer:r2',
    ]);
    expect(replyChoices(item('IN-1', { state: 'discarded' })).map((c) => c.value)).toEqual(['note']);
  });

  it.each([
    ['note', { kind: 'note' }],
    ['question', { kind: 'question' }],
    ['answer:r3', { kind: 'answer', answers: 'r3' }],
    ['anything else', { kind: 'note' }],
  ])('%s is %o', (value, reply) => {
    expect(replyOf(value)).toEqual(reply);
  });
});

describe('an item’s question mark and the Waiting on you filter', () => {
  const items = [
    item('IN-1', { waiting_on_requester: true }),
    item('IN-2', { waiting_on_requester: true, from_project: 'LFB' }),
    item('IN-3'),
    item('IN-4', { state: 'discarded' }),
  ];

  it('a question waiting on you, or on another project’s requester; none without one', () => {
    expect(items.map(questionMark)).toEqual(['for-you', 'requester', null, null]);
  });

  it('Waiting on you lists the items waiting on you, beside their own filter; counted apart', () => {
    expect(isInboxFilter('waiting')).toBe(true);
    expect(itemsUnder(items, 'waiting').map((i) => i.id)).toEqual(['IN-1']);
    expect(itemsUnder(items, 'created').map((i) => i.id)).toEqual(['IN-1', 'IN-2', 'IN-3']);
    const counts = filterCounts(items);
    expect([counts.waiting, counts.created, counts.discarded, counts.all]).toEqual([1, 3, 1, 4]);
  });
});

describe('the Inbox item’s badge', () => {
  const project = (open: number | undefined, questions: number | undefined): ProjectEntry =>
    ({
      id: 'p',
      name: 'p',
      path: '',
      missing: false,
      summary: open === undefined ? null : { inbox: { open, questions } },
    }) as unknown as ProjectEntry;

  it.each<[number | undefined, number | undefined, number, string]>([
    [3, 1, 4, 'the open items and the questions waiting on you'],
    [2, 0, 2, 'no question'],
    [0, 0, 0, 'nothing'],
    [undefined, undefined, 0, 'no summary yet'],
  ])('%s open, %s questions: %i (%s)', (open, questions, badge) => {
    const p = project(open, questions);
    expect(inboxBadge(p)).toBe(badge);
    expect(inboxQuestions(p)).toBe(questions ?? 0);
  });

  it('a summary from before replies: the open items only', () => {
    const p = { id: 'p', name: 'p', path: '', missing: false, summary: { inbox: { open: 2 } } };
    expect(inboxBadge(p as unknown as ProjectEntry)).toBe(2);
  });
});
