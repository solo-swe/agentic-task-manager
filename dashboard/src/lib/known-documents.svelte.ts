// The documents' titles the page has read, by project and path (ATM-1110): the sidebar's card tabs show a document's
// title from them, and never ask the server for it. The Documents page's listing and the document viewer's loads fill
// it.

const titles = $state<Record<string, string>>({});

const key = (project: string, path: string) => `${project}\u0000${path}`;

/** What the page knows of document `path`'s title in `project`, if anything */
export function knownDocumentTitle(project: string, path: string): string | null {
  return titles[key(project, path)] ?? null;
}

/** Documents of `project` just listed or read, with their titles */
export function learnDocuments(project: string, documents: readonly { path: string; title: string }[]): void {
  for (const d of documents)
    if (d.title && titles[key(project, d.path)] !== d.title) titles[key(project, d.path)] = d.title;
}
