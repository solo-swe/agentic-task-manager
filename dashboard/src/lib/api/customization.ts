// The user's customization (docs/ui-simplification-design.md §6, ATM-903), kept by atm: read and replaced whole, in the
// app through its commands, in the browser through `api/v1/customization`, from atm's own page with its session token.
// A change names the revision it was made from (the `ETag` read, as `If-Match`): one another window changed since is
// refused (a conflict), never written over.
import { invoke } from '@tauri-apps/api/core';
// What atm takes: its own type (ATM-1195, `cargo make types`), which the page's own model, with its narrower names,
// must fit
import type { Customization } from '$generated/requests';
import { CUSTOMIZATION_URL, browserFetch, inApp, request, type Fetch } from './http';
import { token } from './review-changes';

export { CUSTOMIZATION_URL };

/** The customization as atm keeps it, and the revision it is at (none when unknown: the next change is kept whatever
 * it is at) */
export interface CustomizationSnapshot {
  customization: unknown;
  revision: string | null;
  /** Whether the user has kept one (ATM-961): false only when atm says it keeps none, the defaults standing in, so
   * the page can tell a new user from one who chose the defaults */
  kept: boolean;
}

/** atm's `kept`: only an explicit false says nothing is kept (a missing or malformed one changes nothing) */
const keptIn = (body: Record<string, unknown>) => body.kept !== false;

/** atm's answer to a change: what it keeps now, or its refusal */
export type CustomizationAnswer =
  { ok: true; snapshot: CustomizationSnapshot } | { ok: false; conflict: boolean; message: string };

/** The revision an `ETag` names: its text, without its quotes or weak mark */
const revisionOf = (tag: string | null) => (tag ? tag.replace(/^W\//, '').replace(/^"|"$/g, '') : null);

const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);

/** What atm keeps; null when it can't be reached or answers something else (the page uses its copy then) */
export async function loadCustomization(fetchFn: Fetch = browserFetch): Promise<CustomizationSnapshot | null> {
  try {
    if (inApp) {
      const answer = await invoke<unknown>('customization');
      if (!isObject(answer)) return null;
      return {
        customization: answer.customization,
        revision: typeof answer.revision === 'string' ? answer.revision : null,
        kept: keptIn(answer),
      };
    }
    const answer = await request<unknown>(CUSTOMIZATION_URL, { cache: 'no-store' }, fetchFn);
    if (!answer.ok || answer.unchanged || !isObject(answer.body)) return null;
    const body = answer.body;
    return { customization: body.customization, revision: revisionOf(answer.etag), kept: keptIn(body) };
  } catch {
    return null;
  }
}

/** `customization` kept by atm if it is still at `revision`: what it keeps now and its revision, or the refusal */
export async function saveCustomization(
  customization: Customization,
  revision: string | null,
  fetchFn: Fetch = fetch,
): Promise<CustomizationAnswer> {
  if (inApp) {
    try {
      const answer = await invoke<unknown>('customize', { customization, revision });
      const body = isObject(answer) ? answer : {};
      return {
        ok: true,
        snapshot: {
          customization: body.customization,
          revision: typeof body.revision === 'string' ? body.revision : null,
          kept: true,
        },
      };
    } catch (e) {
      const error = e as { kind?: string; message?: string };
      return { ok: false, conflict: error.kind === 'conflict', message: error.message ?? String(e) };
    }
  }
  const session = await token();
  if (!session)
    return {
      ok: false,
      conflict: false,
      message: 'This page wasn’t served by atm, so it can’t keep the customization.',
    };
  const headers: Record<string, string> = { 'X-Atm-Session': session };
  if (revision) headers['If-Match'] = `"${revision}"`;
  const answer = await request<Record<string, unknown>>(
    CUSTOMIZATION_URL,
    { method: 'PUT', headers, body: customization, cache: 'no-store' },
    fetchFn,
  );
  if (!answer.ok) return { ok: false, conflict: answer.status === 409, message: answer.message };
  const body = answer.unchanged ? {} : answer.body;
  const tag = answer.unchanged ? null : answer.etag;
  return { ok: true, snapshot: { customization: body.customization, revision: revisionOf(tag), kept: true } };
}
