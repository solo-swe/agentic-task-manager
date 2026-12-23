// Where the document viewer gets its files (docs/code-review-design.md §3.1, ATM-571): the viewer is a component of
// its own, which knows no task and no dashboard state. Whoever shows it passes a source: the task manager its
// project's working copy (lib/project-documents.ts), a review a round's files at their revision.
import type { Validators } from '../api/http';
import type { ProjectDocument } from '$generated/api';
import type { DocumentRef, DocumentResult } from '../documents';

export interface DocumentSource {
  /** What it reads (a project, a review's round): another one, and the viewer loads the file afresh */
  readonly id: string;
  /** A file, with `since` a conditional request (unchanged: `{ unchanged: true }`) */
  load(path: string, since?: Validators): Promise<DocumentResult>;
  /** A file of the project by its path from the root (a document's relative image, ATM-898): its address on the
   * files route, or null (an image shows its alt text). In the app, the page reads it through the app's commands */
  imageUrl(path: string): string | null;
  /** Where the file is on the repository's host (Open on GitHub), or null */
  repositoryLink(doc: ProjectDocument, ref: DocumentRef): { href: string; host: string } | null;
}

/** A file of `source` as text: what a text's frontmatter names (its data, the documents it imports; ATM-1070,
 * ATM-1102). Null for one it can't read, or that has no text (an image, a binary file) */
export async function textOf(source: Pick<DocumentSource, 'load'>, path: string): Promise<string | null> {
  const read = await source.load(path).catch(() => null);
  return read && !read.unchanged && 'document' in read ? read.document.text : null;
}

/** When the viewer asks for the open file again */
export interface DocumentRefresh {
  /** Every so many seconds, a conditional request; null: no polling */
  every: number | null;
  /** Each time this changes (the app's reloads), once; 0: never */
  reloadedAt: number;
}
