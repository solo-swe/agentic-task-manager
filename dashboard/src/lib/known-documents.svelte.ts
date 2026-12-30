const titles = $state<Record<string, string>>({});
const drawn = $state<Record<string, string>>({});

const key = (project: string, path: string) => `${project}\u0000${path}`;

/** What the page knows of document `path`'s title in `project`, if anything: the title the viewer drew, else the one
 * read from its text */
export function knownDocumentTitle(project: string, path: string): string | null {
  return drawn[key(project, path)] ?? titles[key(project, path)] ?? null;
}

/** Documents of `project` just listed or read, with their titles */
export function learnDocuments(project: string, documents: readonly { path: string; title: string }[]): void {
  for (const d of documents)
    if (d.title && titles[key(project, d.path)] !== d.title) titles[key(project, d.path)] = d.title;
}

/** Document `path` of `project` drawn, its title as the page shows it (its data filled in, ATM-1462) */
export function learnDrawnTitle(project: string, path: string, title: string): void {
  if (title && drawn[key(project, path)] !== title) drawn[key(project, path)] = title;
}
