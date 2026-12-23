// A task's conversation (docs/inbox-as-tasks-design.md §4.1, ATM-1169), as its details and cards show it (ATM-1172):
// threads, each a first comment and its replies, oldest first. A thread is an issue while its latest `issue` says so
// and no resolution follows it. atm decides who may write what; the page shows what it answers.
import type { Task } from './types';
import { taskKind } from './vocab';

/** One entry of a conversation, as atm keeps it */
export type Comment = NonNullable<Task['comments']>[number];

/** A thread: its first comment's ID, its comments (the first one first, then its replies, oldest first, resolutions
 * among them), and whether it is an open issue */
export interface Thread {
  id: string;
  comments: Comment[];
  issue: boolean;
}

/** The task's threads, oldest first; a reply whose thread isn't there is left out, as is a first comment without an
 * ID (one atm never writes) */
export function threadsOf(task: Task): Thread[] {
  const comments = Array.isArray(task.comments) ? task.comments : [];
  const threads = comments.flatMap((first) =>
    !first.reply_to && first.id ? [{ id: first.id, comments: [first] }] : [],
  );
  const byId = new Map(threads.map((t) => [t.id, t]));
  for (const c of comments) if (c.reply_to) byId.get(c.reply_to)?.comments.push(c);
  return threads.map(({ id, comments: entries }) => ({ id, comments: entries, issue: issueOf(entries) }));
}

/** Whether a thread's comments leave it an open issue: its latest `issue` ticked, and no resolution after it */
function issueOf(comments: readonly Comment[]): boolean {
  let issue = false;
  for (const c of comments) {
    if (c.resolved) issue = false;
    else if (typeof c.issue === 'boolean') issue = c.issue;
  }
  return issue;
}

/** What a task's open issues say of it while it is open (docs/inbox-replies-design.md §4): *Question for you* when one
 * waits on its requester, a person here; *Waiting on the requester* when another project's left it (it answers there);
 * none when it has no open issue, or isn't open */
export function conversationMark(task: Task): 'for-you' | 'requester' | null {
  if (taskKind(task) !== 'todo' || !threadsOf(task).some((t) => t.issue)) return null;
  return task.from_project ? 'requester' : 'for-you';
}

/** The words for each mark */
export const CONVERSATION_MARKS = { 'for-you': 'Question for you', requester: 'Waiting on the requester' } as const;

/** A comment's words for who wrote it: its writer, and their project when another */
export function writerOf(comment: Comment): string {
  const by = comment.by ?? 'someone';
  return comment.from_project ? `${by} (${comment.from_project})` : by;
}
