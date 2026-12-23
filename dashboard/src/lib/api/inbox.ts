// A project's *Asked of you* (ATM-814): the questions other projects' inboxes ask about what this one left there. Its
// items are the inbox collection's tasks, read and changed through the task routes (ATM-1172, ATM-1182: `task-edits`),
// and a conversation is a task's. Injecting is an agent's (the triage skill's), never the page's. What atm answers is
// its own type (`cargo make types`).
import type { AskedItem, AskedList } from '$generated/api';
import { askedUrl, browserFetch, fetchFile, type Fetch, type Validators } from './http';

export type AskedResult = { unchanged: true } | { unchanged: false; asked: AskedItem[]; validators: Validators };

/** *Asked of you*: the questions other projects' inboxes ask about what this one left there */
export async function loadAsked(
  project: string,
  fetchFn: Fetch = browserFetch,
  since?: Validators,
): Promise<AskedResult> {
  const file = await fetchFile(askedUrl(project), fetchFn, since);
  if (file.unchanged) return file;
  const data = file.data as AskedList | null;
  return { unchanged: false, asked: data?.asked ?? [], validators: file.validators };
}
