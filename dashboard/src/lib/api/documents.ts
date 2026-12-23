// A project's documents (docs/documents-design.md §5, ATM-765, ATM-766): the listing the Documents page shows, read as
// the other routes are (conditionally, by `ETag`), typed by atm's own types (ATM-1200).
import type { DocumentList } from '$generated/api';
import { browserFetch, documentsUrl, fetchFile, type Fetch, type Validators } from './http';

export type DocumentsResult = { unchanged: true } | { unchanged: false; listing: DocumentList; validators: Validators };

/** The project's documents, those `q` names (titles and paths), every one without */
export async function loadDocuments(
  project: string,
  q = '',
  fetchFn: Fetch = browserFetch,
  since?: Validators,
): Promise<DocumentsResult> {
  const file = await fetchFile(documentsUrl(project, q), fetchFn, since);
  if (file.unchanged) return file;
  return { unchanged: false, listing: file.data as DocumentList, validators: file.validators };
}
