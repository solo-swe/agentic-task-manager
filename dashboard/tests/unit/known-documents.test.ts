import { describe, expect, it } from 'vitest';
import { knownDocumentTitle, learnDocuments, learnDrawnTitle } from '../../src/lib/known-documents.svelte';

describe('the documents’ titles known', () => {
  it('none until listed or read; then each by its project and path, the latest title kept', () => {
    expect(knownDocumentTitle('p1', 'docs/a.md')).toBeNull();
    learnDocuments('p1', [
      { path: 'docs/a.md', title: 'A' },
      { path: 'docs/b.md', title: 'B' },
    ]);
    expect(knownDocumentTitle('p1', 'docs/a.md')).toBe('A');
    expect(knownDocumentTitle('p1', 'docs/b.md')).toBe('B');
    expect(knownDocumentTitle('p2', 'docs/a.md')).toBeNull();
    learnDocuments('p1', [{ path: 'docs/a.md', title: 'A, renamed' }]);
    expect(knownDocumentTitle('p1', 'docs/a.md')).toBe('A, renamed');
  });

  it('an empty title is not one', () => {
    learnDocuments('p3', [{ path: 'x.md', title: '' }]);
    learnDrawnTitle('p3', 'x.md', '');
    expect(knownDocumentTitle('p3', 'x.md')).toBeNull();
  });

  it('drawn, its title as the page shows it wins over the one read from its text, read again or not (ATM-1462)', () => {
    learnDocuments('p4', [{ path: 'd.md', title: 'd.md' }]);
    learnDrawnTitle('p4', 'd.md', 'The design');
    expect(knownDocumentTitle('p4', 'd.md')).toBe('The design');
    learnDocuments('p4', [{ path: 'd.md', title: 'd.md' }]);
    expect(knownDocumentTitle('p4', 'd.md')).toBe('The design');
    expect(knownDocumentTitle('p4', 'other.md')).toBeNull();
  });
});
