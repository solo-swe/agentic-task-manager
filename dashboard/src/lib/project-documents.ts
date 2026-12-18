// The task manager's document source (ATM-571): a project's files from its working copy, through the REST API (or
// the app's commands), as the document viewer reads them (lib/documents/source.ts).
import { browserFetch, v1FileUrl } from './api/http';
import { documentTitle, loadDocument, repositoryFile } from './documents';
import { learnDocuments } from './known-documents.svelte';
import { textOf, type DocumentSource } from './documents/source';
import { fileRef } from './repo';

type Meta = Parameters<typeof repositoryFile>[2];

/** Project `id`'s files; `meta` gives its repository's web address (read when a file is shown, so it stays current) */
export function projectDocuments(id: string, meta: () => Meta): DocumentSource {
  return {
    id,
    load: async (path, since) => {
      const result = await loadDocument(id, path, browserFetch, since);
      // Its title, for the sidebar's card tabs (ATM-1110)
      if ('document' in result) learnDocuments(id, [{ path, title: documentTitle(result.document) }]);
      return result;
    },
    // The working copy's file; in the app, read through its commands (CompMd's view folder, ATM-898)
    imageUrl: (path) => v1FileUrl(id, path),
    repositoryLink: (doc, ref) => {
      // Only for a file git tracks, at the commit the server named; a file in a submodule in the submodule's own
      // repository (T-408)
      const where = repositoryFile(doc, ref.path, meta());
      return where ? fileRef(where.meta, where.commit, where.path, ref.lines) : null;
    },
  };
}

/** A file of project `id`'s working copy as text, by its path from the root, or null (ATM-1102): what a task's text's
 * own frontmatter names (its data, the documents it imports) */
export function projectText(id: string, path: string): Promise<string | null> {
  return textOf({ load: (file, since) => loadDocument(id, file, browserFetch, since) }, path);
}
