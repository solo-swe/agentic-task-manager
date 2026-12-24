import { describe, expect, it } from 'vitest';
import { findTextFragment } from '../../src/lib/documents';

describe('text fragments: #:~:text=… in a page', () => {
  it('finds the first match: case and whitespace aside, across inline elements, with prefix, suffix and range', () => {
    const root = document.createElement('div');
    root.innerHTML =
      '<h2>Routes</h2><p>One   <strong>route</strong> per project.</p><table><tr><td>SR-2.1</td><td>Sprint states</td></tr></table>' +
      '<p>One route again, then the end.</p>';
    const text = (d: Parameters<typeof findTextFragment>[1]) => findTextFragment(root, d)?.toString();
    expect(text({ start: 'one route' })).toBe('One   route');
    expect(text({ start: 'SR-2.1' })).toBe('SR-2.1');
    expect(text({ start: 'one route', suffix: 'again' })).toBe('One route');
    expect(findTextFragment(root, { start: 'one route', suffix: 'again' })?.startContainer.parentElement?.tagName).toBe(
      'P',
    );
    expect(text({ prefix: 'Routes', start: 'One' })).toBe('One');
    expect(text({ start: 'One route again', end: 'the end' })).toBe('One route again, then the end');
    expect(text({ start: 'SR-2.1 Sprint' })).toBe('SR-2.1Sprint');
    expect(text({ start: 'nowhere' })).toBeUndefined();
  });
});
