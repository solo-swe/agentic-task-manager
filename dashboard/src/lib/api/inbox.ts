// A project's inbox (docs/inbox-design.md §6–§7, ATM-762): the page's changes, as the user: add, discard with a
// reason, restore; and *Asked of you* (ATM-814). Its items are read as the inbox collection's tasks (ATM-1172), and a
// conversation is a task's. Injecting is an agent's (the triage skill's), never the page's.
import { askedUrl, browserFetch, fetchFile, type Fetch, type Validators } from './http';
import { send, type ChangeResult } from './review-changes';

/** What a task an item became is now, as atm answers it (ATM-773): another project's names its `project` */
export interface TaskState {
  key: string;
  found: boolean;
  name?: string;
  status?: string;
  kind?: string | null;
  archived?: boolean;
  project?: string;
  /** The sprint it is in, when it is in one (this project's tasks only, ATM-798) */
  sprint?: string;
}

/** What a reply on an item is (docs/inbox-replies-design.md §1) */
export type ReplyKind = 'note' | 'question' | 'answer';

/** A reply on an item (ATM-810): its `r<n>` ID, kind, text, who and when; an answer names its question; a question
 * says whether it is still open (atm works that out) */
export interface InboxReply {
  id: string;
  kind: ReplyKind;
  body: string;
  by?: string;
  at?: string;
  answers?: string;
  open?: boolean;
  /** From the project the item came from (an answer only) */
  from_project?: string;
}

/** An item, as atm keeps it (`inbox.json`), with what atm adds to its answer (`task_states`) */
export interface InboxItem {
  /** Its ID in its project's inbox (`IN-3`): what the routes take */
  id: string;
  /** Its name, with its project's key (`ATM-IN-3`, ATM-831): one item across projects; none from an older atm */
  key?: string;
  text: string;
  state: 'created' | 'discarded' | 'injected';
  reason?: string;
  tasks?: string[];
  created_at?: string;
  created_by?: string;
  /** The project it came from, when another project's agent or person added it (ATM-772) */
  from_project?: string;
  /** Injected: what each of its tasks is now, in `tasks`' order (ATM-773); `found: false` for a task atm can't find */
  task_states?: TaskState[];
  updated_at?: string;
  decided_at?: string;
  decided_by?: string;
  /** Its thread, oldest first (ATM-810) */
  replies?: InboxReply[];
  /** Its questions no answer names yet */
  open_questions?: string[];
  /** Open, with a question waiting on its requester */
  waiting_on_requester?: boolean;
}

/** An item this project left in another project, with a question waiting on it (ATM-814, *Asked of you*) */
export interface AskedItem {
  /** The project it is in: its ID, and its key or name */
  project: string;
  project_name: string;
  item: InboxItem;
}

export type AskedResult = { unchanged: true } | { unchanged: false; asked: AskedItem[]; validators: Validators };

/** *Asked of you*: the questions other projects' inboxes ask about what this one left there; anything unexpected in
 * the answer left out */
export async function loadAsked(
  project: string,
  fetchFn: Fetch = browserFetch,
  since?: Validators,
): Promise<AskedResult> {
  const file = await fetchFile(askedUrl(project), fetchFn, since);
  if (file.unchanged) return file;
  const data = (file.data ?? {}) as { asked?: unknown };
  const asked = (Array.isArray(data.asked) ? data.asked : []).filter(
    (a): a is AskedItem =>
      !!a &&
      typeof a === 'object' &&
      typeof a.project === 'string' &&
      typeof a.project_name === 'string' &&
      !!a.item &&
      typeof a.item.id === 'string' &&
      typeof a.item.text === 'string',
  );
  return { unchanged: false, asked, validators: file.validators };
}

const item = (id: string) => `/${encodeURIComponent(id)}`;

/** A new item, as the user */
export function addItem(project: string, text: string): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    area: 'inbox',
    resource: '',
    body: { text },
    command: 'add_inbox_item',
    args: { item: { text } },
  });
}

/** An item discarded, with why */
export function discardItem(project: string, id: string, reason: string): Promise<ChangeResult> {
  const decision = { decision: 'discarded', reason };
  return send(project, {
    method: 'POST',
    area: 'inbox',
    resource: `${item(id)}/decisions`,
    body: decision,
    command: 'decide_inbox_item',
    args: { id, decision },
  });
}

/** A discarded item brought back */
export function restoreItem(project: string, id: string): Promise<ChangeResult> {
  const decision = { decision: 'restored' };
  return send(project, {
    method: 'POST',
    area: 'inbox',
    resource: `${item(id)}/decisions`,
    body: decision,
    command: 'decide_inbox_item',
    args: { id, decision },
  });
}
