import { browserFetch, v1FileUrl } from './api/http';
import { documentTitle, loadDocument, repositoryFile } from './documents';
import { learnDocuments, learnDrawnTitle } from './known-documents.svelte';
import { textOf, type DocumentSource } from './documents/source';
import { fileRef } from './repo';

type Meta = Parameters<typeof repositoryFile>[2];

/** Project `id`'s files; `meta` gives its repository's web address (read when a file is shown, so it stays current) */
export function projectDocuments(id: string, meta: () => Meta): DocumentSource {
  return {
    id,
    load: async (path, since) => {
      const result = await loadDocument(id, path, browserFetch, since);
      if ('document' in result) learnDocuments(id, [{ path, title: documentTitle(result.document) }]);
      return result;
    },
    imageUrl: (path) => v1FileUrl(id, path),
    repositoryLink: (doc, ref) => {
      const where = repositoryFile(doc, ref.path, meta());
      return where ? fileRef(where.meta, where.commit, where.path, ref.lines) : null;
    },
    drewTitle: (path, title) => learnDrawnTitle(id, path, title),
  };
}

/** A file of project `id`'s working copy as text, by its path from the root, or null (ATM-1102): what a task's text's
 * own frontmatter names (its data, the documents it imports) */
export function projectText(id: string, path: string): Promise<string | null> {
  return textOf({ load: (file, since) => loadDocument(id, file, browserFetch, since) }, path);
}
