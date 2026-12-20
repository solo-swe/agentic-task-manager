import { describe, expect, it } from 'vitest';
import { knownDocumentTitle, learnDocuments } from '../../src/lib/known-documents.svelte';

// The documents' titles the page has read (ATM-1110), for the sidebar's card tabs
describe('the documents’ titles known', () => {
  it('none until listed or read; then each by its project and path, the latest title kept', () => {
    expect(knownDocumentTitle('p1', 'docs/a.md')).toBeNull();
    learnDocuments('p1', [
      { path: 'docs/a.md', title: 'A' },
      { path: 'docs/b.md', title: 'B' },
    ]);
    expect(knownDocumentTitle('p1', 'docs/a.md')).toBe('A');
    expect(knownDocumentTitle('p1', 'docs/b.md')).toBe('B');
    // Another project's document of the same path is its own
    expect(knownDocumentTitle('p2', 'docs/a.md')).toBeNull();
    learnDocuments('p1', [{ path: 'docs/a.md', title: 'A, renamed' }]);
    expect(knownDocumentTitle('p1', 'docs/a.md')).toBe('A, renamed');
  });

  it('an empty title is not one', () => {
    learnDocuments('p3', [{ path: 'x.md', title: '' }]);
    expect(knownDocumentTitle('p3', 'x.md')).toBeNull();
  });
});
