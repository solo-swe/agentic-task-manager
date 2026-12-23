// The user's machines (docs/remote-projects-design.md §3, ATM-1037): the app's commands (ATM-1036), the app's only, as
// only the app reaches another machine. Each acts on the user's action in the page: the Add machine dialog's
// suggestions, a machine added once atm answers there (its new host key confirmed by the user first), and renamed.
import { Channel, invoke } from '@tauri-apps/api/core';
import type {
  ConnectionNotice,
  Machine,
  MachineAddition,
  MachineCatalog,
  MachineList,
  MachineNotice,
  MachineRemoval,
  MachineSuggestion,
  MachineSuggestionList,
  RemoteAddition,
  RemoteReply,
} from '$generated/api';
import { inApp } from './http';

/** A machine as the user types it: its host, a user and a port only when given, and what they call it */
export interface MachineForm {
  host: string;
  user?: string;
  port?: number;
  name?: string;
}

/** What adding came to: added, with atm's version there; a new host key for the user to confirm, nothing kept; or why
 * not, in words saying what to do */
export type AdditionResult = ({ ok: true } & MachineAddition) | { ok: false; message: string };

const message = (e: unknown) =>
  e && typeof e === 'object' && 'message' in e && typeof e.message === 'string' ? e.message : String(e);

/** How long the dialog waits for its suggestions (§3.2): later ones are left out, without a word */
export const SUGGESTIONS_WAIT_MS = 300;

/** The dialog's suggestions: none outside the app, when the app has none or can't say, or doesn't within
 * [`SUGGESTIONS_WAIT_MS`] */
export async function machineSuggestions(): Promise<MachineSuggestion[]> {
  if (!inApp) return [];
  const asked = invoke<MachineSuggestionList>('machine_suggestions').then(
    (answer) => answer.suggestions,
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
    return { ok: true, ...(await invoke<MachineAddition>('add_machine', { form, fingerprint, channel })) };
  } catch (e) {
    return { ok: false, message: message(e) };
  }
}

/** The user's machines, in the order they were added; none outside the app or when the app can't say */
export async function listMachines(): Promise<Machine[]> {
  return (await machinesInUse()).machines;
}

/** The user's machines, and the workspaces that list projects on them as the app says (read by `machine-uses.ts`);
 * none outside the app or when the app can't say */
export async function machinesInUse(): Promise<MachineList> {
  if (!inApp) return { machines: [], uses: [] };
  try {
    return await invoke<MachineList>('list_machines');
  } catch {
    return { machines: [], uses: [] };
  }
}

/** What atm on a machine says of itself: its version, and the platform it runs on when it says (an older atm
 * doesn't) */
export interface MachineFacts {
  version: string;
  os: string | null;
  arch: string | null;
  /** The change API it speaks (ATM-1196); null from an atm before versions */
  api: string | null;
}

/** What atm on machine `machine` answers to whoami, through its connection; null when it can't be asked */
export async function machineFacts(machine: string): Promise<MachineFacts | null> {
  try {
    const answer = await invoke<RemoteReply>('remote_request', {
      machine,
      request: { method: 'GET', path: '__atm/whoami', headers: [], body: [] },
    });
    if (answer.status !== 200) return null;
    const who = JSON.parse(new TextDecoder().decode(new Uint8Array(answer.body))) as Record<string, unknown>;
    if (who.atm !== true || typeof who.version !== 'string') return null;
    return {
      version: who.version,
      os: typeof who.os === 'string' ? who.os : null,
      arch: typeof who.arch === 'string' ? who.arch : null,
      api: typeof who.api === 'string' ? who.api : null,
    };
  } catch {
    return null;
  }
}

/** Machine `id` removed, first from every workspace here: the workspaces that listed projects on it, or why not.
 * Nothing on the machine changes */
export async function removeMachine(
  id: string,
): Promise<{ ok: true; workspaces: string[] } | { ok: false; message: string }> {
  try {
    const answer = await invoke<MachineRemoval>('remove_machine', { machine: id });
    return { ok: true, workspaces: answer.workspaces };
  } catch (e) {
    return { ok: false, message: message(e) };
  }
}

/** The workspaces of atm on machine `machine`, each with its projects, those workspace `workspace` here lists marked:
 * the app's answer as it is (read by `machine-projects.ts`), or why not */
export async function machineCatalog(
  machine: string,
  workspace: string,
): Promise<{ ok: true; answer: MachineCatalog } | { ok: false; message: string }> {
  if (!inApp) return { ok: false, message: 'Another machine’s projects are added in the atm app.' };
  try {
    return { ok: true, answer: await invoke<MachineCatalog>('machine_projects', { machine, workspace }) };
  } catch (e) {
    return { ok: false, message: message(e) };
  }
}

/** A project of a machine's workspace, as the user chose it */
export interface PickedRemoteProject {
  id: string;
  name: string;
  path: string;
}

/** Workspace `workspace` here lists `projects` of the machine's workspace `serverWorkspace`, or all of it (now and
 * later) with null: how many it didn't list before, or why not. Nothing on the machine changes */
export async function addRemoteProjects(
  workspace: string,
  machine: string,
  serverWorkspace: string,
  projects: PickedRemoteProject[] | null,
): Promise<{ ok: true; added: number } | { ok: false; message: string }> {
  try {
    const answer = await invoke<RemoteAddition>('add_remote_projects', {
      workspace,
      machine,
      serverWorkspace,
      projects,
    });
    return { ok: true, added: answer.added };
  } catch (e) {
    return { ok: false, message: message(e) };
  }
}

/** Be told `onNotice` of machine `machine`'s connection now and at each change; the function returned ends it (called
 * before the app has answered, it ends it as soon as it has). A machine the app can't watch says why, as a notice */
export function watchMachine(machine: string, onNotice: (notice: MachineNotice) => void): () => void {
  let ended = false;
  let id: number | null = null;
  const channel = new Channel<MachineNotice>();
  channel.onmessage = (notice) => {
    if (!ended) onNotice(notice);
  };
  invoke<number>('subscribe_machine', { machine, channel }).then(
    (subscribed) => {
      if (ended) void invoke('unsubscribe', { id: subscribed }).catch(() => {});
      else id = subscribed;
    },
    (e: unknown) => {
      if (!ended) onNotice({ machine, state: { kind: 'failed', message: message(e) }, words: message(e) });
    },
  );
  return () => {
    ended = true;
    if (id !== null) void invoke('unsubscribe', { id }).catch(() => {});
  };
}

/** Connect to machine `machine` again now (*Retry now*): its watchers then watch again */
export async function retryMachine(machine: string): Promise<{ ok: true } | { ok: false; message: string }> {
  try {
    await invoke('retry_machine', { machine });
    return { ok: true };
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
