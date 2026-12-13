import { describe, expect, it } from 'vitest';
import { helpTopics, INTRODUCTION, topicOf } from '../../src/lib/help-topics';

// The Help page's topics (lib/help-topics.ts, ATM-964): the Help text cut at its `##` headings
describe('helpTopics', () => {
  const text = [
    'What this is.',
    '',
    'Jump to: [one](#one), [two](#two).',
    '',
    '## One',
    '',
    'First.',
    '',
    '### A part of one',
    '',
    '```md',
    '## not a heading',
    '```',
    '',
    '## Two: the second ##',
    'Second.',
  ].join('\n');

  it('an introduction from the text before the first heading, without its Jump to line; then each heading a topic', () => {
    const topics = helpTopics(text);
    expect(topics.map((t) => [t.slug, t.title])).toEqual([
      [INTRODUCTION.slug, INTRODUCTION.title],
      ['one', 'One'],
      ['two-the-second', 'Two: the second'],
    ]);
    expect(topics[0].text).toBe('What this is.');
    // Lower headings and a heading in a code block stay in their topic's text
    expect(topics[1].text).toContain('### A part of one');
    expect(topics[1].text).toContain('## not a heading');
    expect(topics[2].text).toBe('Second.');
  });

  it('no introduction when nothing comes before the first heading, or only its Jump to line', () => {
    expect(helpTopics('## One\nFirst.').map((t) => t.slug)).toEqual(['one']);
    expect(helpTopics('Jump to: [one](#one)\n\n## One\nFirst.').map((t) => t.slug)).toEqual(['one']);
  });

  it('a text without headings is its introduction; an empty one has no topics', () => {
    expect(helpTopics('Only this.')).toEqual([{ ...INTRODUCTION, text: 'Only this.' }]);
    expect(helpTopics('')).toEqual([]);
  });
});

describe('topicOf', () => {
  const topics = helpTopics('Intro.\n## One\nFirst.');
  it('the topic named, else the first; none with no topics', () => {
    expect(topicOf(topics, 'one')?.title).toBe('One');
    expect(topicOf(topics, 'nope')?.slug).toBe(INTRODUCTION.slug);
    expect(topicOf(topics, null)?.slug).toBe(INTRODUCTION.slug);
    expect(topicOf([], 'one')).toBeUndefined();
  });
});
