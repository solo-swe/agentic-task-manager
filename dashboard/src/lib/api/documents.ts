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
