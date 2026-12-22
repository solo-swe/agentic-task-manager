// A review's changes from the page (docs/code-review-design.md §3.12, ATM-572): in the browser the REST routes that
// change something, from atm's own page with its session token (the `atm-session` meta tag the server puts in it), as
// JSON; in the app the app's commands of the same names. Either acts as the user; only ever on the user's action.
import { invoke } from '@tauri-apps/api/core';
import { type Answer, inApp, projectChangeUrl, request } from './http';
import { remoteFetch, remoteRoute } from './remote';
import { apiWorkspace } from './workspace';

/** What a change answered, or why it was refused */
export type ChangeResult = { ok: true; body: Record<string, unknown> } | { ok: false; message: string };

/** The session token the server put in the page, or null (a page atm didn't serve, or no page: Node) */
export function sessionToken(): string | null {
  return globalThis.document?.querySelector<HTMLMetaElement>('meta[name="atm-session"]')?.content || null;
}

/** The token: the page's; in development (`pnpm run dev`, whose page is Vite's) the dev server's copy of the API's
 * (build/dev-api.ts SESSION_ROUTE). The build has no such branch. The workspaces' changes send it too (ATM-844). */
export async function token(): Promise<string | null> {
  const own = sessionToken();
  if (own || !import.meta.env.DEV) return own;
  try {
    const answer = (await (await fetch('/__dev/atm-session', { cache: 'no-store' })).json()) as { token?: string };
    return answer.token ?? null;
  } catch {
    return null;
  }
}

/** One change: its REST method, its resource (under the project's `area`: its reviews, its inbox, ATM-762, or its
 * tasks, ATM-1171), and its command with the arguments past workspace and project */
export interface Change {
  method: 'POST' | 'PATCH' | 'PUT' | 'DELETE';
  area?: 'reviews' | 'inbox' | 'tasks';
  resource: string;
  body: unknown;
  command: string;
  args: Record<string, unknown>;
}

/** What a change of each area changes, in a refusal's words */
const AREA_NAMES: Record<NonNullable<Change['area']>, string> = {
  reviews: 'a review',
  inbox: 'the inbox',
  tasks: 'a task',
};

/** `.` or `..` as an ID in a change's path (ATM-676, audit D7): the URL parser works it out, so the write would go to
 * another route */
const DOTTED = new Set(['.', '..']);
const dotted = (segments: string[]) => segments.some((s) => DOTTED.has(s));

/** A change's answer as the change's result: its body, or the error it says. A success that isn't JSON (a 204) is
 * done, with an empty body: the change was made (`request` rejects only for that) */
export async function changeResult(asked: Promise<Answer<Record<string, unknown>>>): Promise<ChangeResult> {
  const answer = await asked.catch(() => null);
  if (!answer) return { ok: true, body: {} };
  if (!answer.ok) return { ok: false, message: answer.message };
  return { ok: true, body: answer.unchanged ? {} : answer.body };
}

/** A change of the project's, from the page, as the user: the app's command, or the REST route with the page's token.
 * A remote project's (ATM-1051) is its REST route on its machine, through the app (`remoteFetch`: refused while the
 * machine is away, said maybe lost when the link drops before its answer), as its reads are */
export async function send(project: string, change: Change): Promise<ChangeResult> {
  const workspace = apiWorkspace();
  if (dotted([workspace, project, ...change.resource.split('/').map((s) => decodeURIComponent(s))]))
    return { ok: false, message: 'A review, project or workspace ID can’t be . or ..' };
  const area = change.area ?? 'reviews';
  const url = projectChangeUrl(workspace, project, area, change.resource);
  const remote = inApp ? remoteRoute(url) : null;
  if (remote) {
    const sent = (_: RequestInfo | URL, init?: RequestInit) => remoteFetch(remote, init);
    return changeResult(request(url, { method: change.method, body: change.body }, sent));
  }
  if (inApp) {
    try {
      const body = await invoke<Record<string, unknown>>(change.command, { workspace, project, ...change.args });
      return { ok: true, body };
    } catch (e) {
      return { ok: false, message: (e as { message?: string }).message ?? String(e) };
    }
  }
  const session = await token();
  if (!session)
    return {
      ok: false,
      message: `This page wasn’t served by atm, so it can’t change ${AREA_NAMES[area]}.`,
    };
  const options = {
    method: change.method,
    body: change.body,
    headers: { 'X-Atm-Session': session },
    cache: 'no-store' as const,
  };
  return changeResult(request(url, options, fetch));
}

const ref = (review: string) => `/${encodeURIComponent(review)}`;

/** A new chain on lines of a file (or a whole file, or the review) */
export interface NewComment {
  path?: string | null;
  lines?: [number, number] | null;
  side?: 'new' | 'old';
  quote?: string | null;
  round?: number | null;
  body: string;
}

export function addComment(project: string, review: string, comment: NewComment): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    resource: `${ref(review)}/comments`,
    body: comment,
    command: 'add_review_comment',
    args: { review, comment },
  });
}

/** An unsaved live view's first comment (ATM-628): it saves the view as a live review against `base` (else `HEAD`),
 * answered with the review saved (`review`, its reference). A live review's comment is on no round */
export interface FirstLiveComment {
  base: string | null;
  path?: string | null;
  lines?: [number, number] | null;
  side?: 'new' | 'old';
  quote?: string | null;
  body: string;
}

export function saveLiveReview(project: string, first: FirstLiveComment): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    resource: '/live/comments',
    body: first,
    command: 'add_review_comment',
    args: { review: 'live', comment: first },
  });
}

export function replyTo(project: string, review: string, comment: string, body: string): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    resource: `${ref(review)}/comments/${encodeURIComponent(comment)}/replies`,
    body: { body },
    command: 'reply_to_review_comment',
    args: { review, comment, body },
  });
}

/** A poke (ATM-611): the user's nudge on the whole review, which its agent hears and answers; an optional message */
export function pokeReview(project: string, review: string, body?: string): Promise<ChangeResult> {
  const message = body?.trim() || undefined;
  return send(project, {
    method: 'POST',
    resource: `${ref(review)}/pokes`,
    body: message ? { body: message } : {},
    command: 'poke_review',
    args: { review, body: message ?? null },
  });
}

export function resolveComment(
  project: string,
  review: string,
  comment: string,
  resolved: boolean,
): Promise<ChangeResult> {
  return send(project, {
    method: 'PATCH',
    resource: `${ref(review)}/comments/${encodeURIComponent(comment)}`,
    body: { resolved },
    command: 'update_review_comment',
    args: { review, comment, update: { resolved } },
  });
}

/** One's own comment's text changed (ATM-638; atm refuses another's) */
export function editComment(project: string, review: string, comment: string, body: string): Promise<ChangeResult> {
  return send(project, {
    method: 'PATCH',
    resource: `${ref(review)}/comments/${encodeURIComponent(comment)}`,
    body: { body },
    command: 'update_review_comment',
    args: { review, comment, update: { body } },
  });
}

/** A review opened from the page: a live one follows the working copy against `base` (HEAD by default; ATM-576), and
 * names no task (ATM-1123) */
export interface Opening {
  title: string;
  summary?: string;
  start: 'live';
  change: { base?: string };
}

/** The review opened: its header (`reference`, CR-7, among it) */
export function openReview(project: string, opening: Opening): Promise<ChangeResult> {
  return send(project, { method: 'POST', resource: '', body: opening, command: 'create_review', args: { opening } });
}

/** A review closed, ended without approval, with why; with `rejectTasks`, its tasks in review rejected too
 * (`atm review close --reject-tasks`, ATM-747) */
export function closeReview(
  project: string,
  review: string,
  reason: string,
  rejectTasks = false,
): Promise<ChangeResult> {
  const closing = rejectTasks ? { status: 'closed', reason, reject_tasks: true } : { status: 'closed', reason };
  return send(project, {
    method: 'PATCH',
    resource: ref(review),
    body: closing,
    command: 'close_review',
    args: { review, closing },
  });
}

/** A person's *Skip task* (ATM-1111): the review's tasks in review skipped, with why, and the review closed with them */
export function skipReviewTasks(project: string, review: string, reason: string): Promise<ChangeResult> {
  const closing = { status: 'closed', reason, skip_tasks: true };
  return send(project, {
    method: 'PATCH',
    resource: ref(review),
    body: closing,
    command: 'close_review',
    args: { review, closing },
  });
}

/** An approved or closed review opened again, with why (ATM-1111): it waits on its reviewers, its tasks back in review */
export function reopenReview(project: string, review: string, reason: string): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    resource: `${ref(review)}/reopenings`,
    body: { reason },
    command: 'reopen_review',
    args: { review, reason },
  });
}

/** A live review's working copy compared with another commit (ATM-1123): `baseline` a commit or a branch, which atm
 * resolves to the commit it is at; the answer its header */
export function setReviewBaseline(project: string, review: string, baseline: string): Promise<ChangeResult> {
  return send(project, {
    method: 'PUT',
    resource: `${ref(review)}/baseline`,
    body: { baseline },
    command: 'set_review_baseline',
    args: { review, baseline },
  });
}

/** A draft of the user's (ATM-612): a comment (placed as a new comment is) or a reply, only they see until it is sent
 * with their decision (or *Publish comments*) */
export type Draft = { id: string; at: string; body: string } & (
  | {
      kind: 'comment';
      path: string | null;
      lines: [number, number] | null;
      side: 'new' | 'old';
      quote: string | null;
      round: number | null;
    }
  | { kind: 'reply'; to: string }
);

/** A new draft: a comment's place and text, or the comment it answers and its text; `unfinished`, what a box held as it
 * was typed (ATM-883), never sent */
export type NewDraft = (NewComment | { reply_to: string; body: string }) & { unfinished?: boolean };

export function addDraft(project: string, review: string, draft: NewDraft): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    resource: `${ref(review)}/drafts`,
    body: draft,
    command: 'add_review_draft',
    args: { review, draft },
  });
}

export function updateDraft(project: string, review: string, draft: string, body: string): Promise<ChangeResult> {
  return send(project, {
    method: 'PATCH',
    resource: `${ref(review)}/drafts/${encodeURIComponent(draft)}`,
    body: { body },
    command: 'update_review_draft',
    args: { review, draft, body },
  });
}

export function removeDraft(project: string, review: string, draft: string): Promise<ChangeResult> {
  return send(project, {
    method: 'DELETE',
    resource: `${ref(review)}/drafts/${encodeURIComponent(draft)}`,
    body: {},
    command: 'remove_review_draft',
    args: { review, draft },
  });
}

/** The user's drafts on a review, the oldest first: a read, as the user (the app's command, or the REST GET); none
 * when they can't be had (a page atm didn't serve), with why */
export async function listDrafts(
  project: string,
  review: string,
): Promise<{ ok: true; drafts: Draft[] } | { ok: false; message: string }> {
  const workspace = apiWorkspace();
  try {
    const body = inApp
      ? await invoke<{ drafts: Draft[] }>('list_review_drafts', { workspace, project, review })
      : await (async () => {
          const url = projectChangeUrl(workspace, project, 'reviews', `${ref(review)}/drafts`);
          const answer = await request<{ drafts?: Draft[] }>(url, { cache: 'no-store' }, fetch);
          if (!answer.ok) throw new Error(answer.message);
          return { drafts: (!answer.unchanged && answer.body.drafts) || [] };
        })();
    return { ok: true, drafts: body.drafts };
  } catch (e) {
    return { ok: false, message: (e as { message?: string }).message ?? String(e) };
  }
}

/** A reviewer's decision, with a comment on the whole review; the user's drafts go with it (a comment with no words
 * of its own only sends them: *Publish comments*) */
export interface Decision {
  decision: 'approve' | 'request_changes' | 'comment';
  body?: string;
}

export function submitDecision(project: string, review: string, decision: Decision): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    resource: `${ref(review)}/decisions`,
    body: decision,
    command: 'submit_review_decision',
    args: { review, decision },
  });
}
