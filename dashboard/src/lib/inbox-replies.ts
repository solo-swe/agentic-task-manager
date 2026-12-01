// Replies on an inbox item on the Inbox page (ATM-812, docs/inbox-replies-design.md §4, §6): what a reply can be, and
// what an item says of its open questions. atm decides who may write what (ATM-810); the page offers only what the
// item's state allows, and shows what atm refuses.
import type { InboxItem, ReplyKind } from './api/inbox';

/** One choice of the reply box's kind: a note, a question, or an answer to one of the item's open questions */
export interface ReplyChoice {
  /** `note`, `question`, or `answer:r3` */
  value: string;
  label: string;
}

/** The kinds a reply on `item` can be: a note always; a question while the item is open; an answer to each open
 * question */
export function replyChoices(item: InboxItem): ReplyChoice[] {
  const choices: ReplyChoice[] = [{ value: 'note', label: 'Note' }];
  if (item.state === 'created') choices.push({ value: 'question', label: 'Question' });
  for (const question of item.open_questions ?? []) {
    choices.push({ value: `answer:${question}`, label: `Answer ${question}` });
  }
  return choices;
}

/** The reply a choice makes: its kind, and for an answer the question it answers */
export function replyOf(value: string): { kind: ReplyKind; answers?: string } {
  if (value.startsWith('answer:')) return { kind: 'answer', answers: value.slice('answer:'.length) };
  return { kind: value === 'question' ? 'question' : 'note' };
}

/** What an item says of its open questions (§4): *Question for you* when one waits on its requester, the user here;
 * *Waiting on the requester* when its requester is another project's (it answers there); none otherwise */
export function questionMark(item: InboxItem): 'for-you' | 'requester' | null {
  if (!item.waiting_on_requester) return null;
  return item.from_project ? 'requester' : 'for-you';
}

/** The words for each mark */
export const QUESTION_MARKS = { 'for-you': 'Question for you', requester: 'Waiting on the requester' } as const;
