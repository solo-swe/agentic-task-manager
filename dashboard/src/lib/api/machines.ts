// The user's machines (docs/remote-projects-design.md §3, ATM-1037): the app's commands (ATM-1036), the app's only, as
// only the app reaches another machine. Each acts on the user's action in the page: the Add machine dialog's
// suggestions, a machine added once atm answers there (its new host key confirmed by the user first), and renamed.
import { Channel, invoke } from '@tauri-apps/api/core';
import { inApp } from './http';

/** A machine as the user types it: its host, a user and a port only when given, and what they call it */
export interface MachineForm {
  host: string;
  user?: string;
  port?: number;
  name?: string;
}

/** A host the dialog suggests, and where it was found */
export interface MachineSuggestion {
  host: string;
  source: 'ssh_config';
}

/** A connection's state, as atm-lib's `LinkState` reads (`{kind, …}`) */
export type ConnectionState =
  | { kind: 'connecting' }
  | { kind: 'installing'; attempt: number; sent: number; total: number }
  | { kind: 'awaiting_approval'; url: string }
  | { kind: 'connected' }
  | { kind: 'reconnecting'; retry_in: number; why: string }
  | { kind: 'offline' }
  | { kind: 'endpoint_unavailable' }
  | { kind: 'version_mismatch'; update: 'this_app' | 'machine' }
  | { kind: 'host_key_unknown'; fingerprint: string }
  | { kind: 'host_key_changed' }
  | { kind: 'auth_failed'; reason: string }
  | { kind: 'unsupported_platform'; os: string; arch: string }
  | { kind: 'install_failed'; reason: string }
  | { kind: 'failed'; message: string };

/** What the app tells while a machine is being added: its connection's state, and the words for it */
export interface ConnectionNotice {
  state: ConnectionState;
  words: string | null;
}

/** A machine as the app keeps it */
export interface Machine {
  id: string;
  name: string;
  host: string;
}

/** What adding came to: added, with atm's version there; a new host key for the user to confirm, nothing kept; or why
 * not, in words saying what to do */
export type AdditionResult =
  | { ok: true; outcome: 'added'; machine: Machine; version: string }
  | { ok: true; outcome: 'host_key_unknown'; fingerprint: string }
  | { ok: false; message: string };

const message = (e: unknown) =>
  e && typeof e === 'object' && 'message' in e && typeof e.message === 'string' ? e.message : String(e);

/** How long the dialog waits for its suggestions (§3.2): later ones are left out, without a word */
export const SUGGESTIONS_WAIT_MS = 300;

/** The dialog's suggestions: none outside the app, when the app has none or can't say, or doesn't within
 * [`SUGGESTIONS_WAIT_MS`] */
export async function machineSuggestions(): Promise<MachineSuggestion[]> {
  if (!inApp) return [];
  const asked = invoke<{ suggestions?: unknown }>('machine_suggestions').then(
    (answer) =>
      (Array.isArray(answer.suggestions) ? answer.suggestions : []).filter(
        (s): s is MachineSuggestion => !!s && typeof s === 'object' && typeof s.host === 'string',
      ),
    () => [],
  );
  const late = new Promise<MachineSuggestion[]>((resolve) => setTimeout(() => resolve([]), SUGGESTIONS_WAIT_MS));
  return Promise.race([asked, late]);
}

/** Add the machine in `form` once atm answers there, `onNotice` told its connection's states meanwhile; with
 * `fingerprint`, the host key the user confirmed is trusted first */
export async function addMachine(
  form: MachineForm,
  fingerprint: string | null,
  onNotice: (notice: ConnectionNotice) => void,
): Promise<AdditionResult> {
  if (!inApp) return { ok: false, message: 'A machine is added in the atm app.' };
  const channel = new Channel<ConnectionNotice>();
  channel.onmessage = onNotice;
  try {
    const added = await invoke<Record<string, unknown>>('add_machine', { form, fingerprint, channel });
    if (added.outcome === 'host_key_unknown')
      return { ok: true, outcome: 'host_key_unknown', fingerprint: String(added.fingerprint) };
    return { ok: true, outcome: 'added', machine: added.machine as Machine, version: String(added.version) };
  } catch (e) {
    return { ok: false, message: message(e) };
  }
}

/** Machine `id` called `name` now */
export async function renameMachine(id: string, name: string): Promise<{ ok: true } | { ok: false; message: string }> {
  try {
    await invoke('rename_machine', { machine: id, name });
    return { ok: true };
  } catch (e) {
    return { ok: false, message: message(e) };
  }
}
