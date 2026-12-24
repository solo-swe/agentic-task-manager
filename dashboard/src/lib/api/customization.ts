import { invoke } from '@tauri-apps/api/core';
import type {
  Customization,
  CustomizationAnswer as ServedCustomization,
  CustomizationSnapshot as KeptCustomization,
} from '$generated/api';
import { CUSTOMIZATION_URL, browserFetch, inApp, request, type Fetch } from './http';
import { token } from './review-changes';

export { CUSTOMIZATION_URL };

/** The customization as atm keeps it, and the revision it is at (none when unknown: the next change is kept whatever
 * it is at) */
export interface CustomizationSnapshot {
  customization: Customization;
  revision: string | null;
  /** Whether the user has kept one (ATM-961): false only when atm says it keeps none, the defaults standing in, so
   * the page can tell a new user from one who chose the defaults */
  kept: boolean;
}

/** atm's answer to a change: what it keeps now, or its refusal */
export type CustomizationAnswer =
  { ok: true; snapshot: CustomizationSnapshot } | { ok: false; conflict: boolean; message: string };

const revisionOf = (tag: string | null) => (tag ? tag.replace(/^W\//, '').replace(/^"|"$/g, '') : null);

/** What atm keeps; null when it can't be reached (the page uses its copy then) */
export async function loadCustomization(fetchFn: Fetch = browserFetch): Promise<CustomizationSnapshot | null> {
  try {
    if (inApp) return await invoke<KeptCustomization>('customization');
    const answer = await request<ServedCustomization>(CUSTOMIZATION_URL, { cache: 'no-store' }, fetchFn);
    if (!answer.ok || answer.unchanged) return null;
    return snapshotOf(answer.body, answer.etag);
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
      return { ok: true, snapshot: await invoke<KeptCustomization>('customize', { customization, revision }) };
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
  const answer = await request<ServedCustomization>(
    CUSTOMIZATION_URL,
    { method: 'PUT', headers, body: customization, cache: 'no-store' },
    fetchFn,
  );
  if (!answer.ok) return { ok: false, conflict: answer.status === 409, message: answer.message };
  if (answer.unchanged) return { ok: true, snapshot: { customization, revision: null, kept: true } };
  return { ok: true, snapshot: snapshotOf(answer.body, answer.etag) };
}

function snapshotOf(body: ServedCustomization, etag: string | null): CustomizationSnapshot {
  return { customization: body.customization, kept: body.kept, revision: revisionOf(etag) };
}
