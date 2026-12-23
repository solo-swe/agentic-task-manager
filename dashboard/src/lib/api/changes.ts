// The page reacts to changes instead of polling. In the atm app (T-506) the app subscribes to the workspace and the
// project (T-456: `subscribe_workspace`, `subscribe_project`) and says on a channel when something changed; in the
// browser (ATM-1213) the page asks atm serve to answer when something changed (`…/<w>/changes`, a long poll), and asks
// again each time. Either way atm-lib's subscriptions tell it: a project on sidedb by its change feed, one on files by
// its watcher. The page then reloads, with what it already has as validators.
import { Channel, invoke } from '@tauri-apps/api/core';
import { inApp, waitForChanges } from './http';
import { remoteHome } from './remote';

/** How long the page waits before asking again when atm refused to wait or couldn't be reached */
export const RETRY_MS = 5000;

/** `ms` gone by, or `signal` ended first */
function pause(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const timer = setTimeout(resolve, ms);
    signal.addEventListener('abort', () => (clearTimeout(timer), resolve()), { once: true });
  });
}

/**
 * Ask atm, again and again, to answer when workspace `workspace` or project `project` changes: `onChange` for each
 * answer (a change, or a while without one, after which reading again costs a 304). A refusal or a failed request is
 * asked again after {@link RETRY_MS}, without `onChange`. Returns the function that ends it, the request under way too.
 */
export function waitForEachChange(
  workspace: string,
  project: string | null,
  onChange: (changed: ChangeNotice) => void,
  wait: typeof waitForChanges = waitForChanges,
  after: typeof pause = pause,
): () => void {
  const stop = new AbortController();
  const loop = async () => {
    while (!stop.signal.aborted) {
      const answered = await wait(workspace, project, stop.signal).catch(() => false);
      if (stop.signal.aborted) return;
      if (answered) onChange({ workspace, project });
      else await after(RETRY_MS, stop.signal);
    }
  };
  void loop();
  return () => stop.abort();
}

/** What the app says changed: the workspace, and the project for a project's subscription */
export interface ChangeNotice {
  workspace: string;
  project: string | null;
}

/** The app's subscriptions `commands` (each a command and its arguments), ended together by the function returned;
 * called before the app has answered, it ends them as soon as it has */
function subscribeAll(
  commands: [string, Record<string, unknown>][],
  onChange: (changed: ChangeNotice) => void,
): () => void {
  let ended = false;
  const ids: number[] = [];
  const subscribe = async (command: string, args: Record<string, unknown>) => {
    const channel = new Channel<ChangeNotice>();
    channel.onmessage = (changed) => {
      if (!ended) onChange(changed);
    };
    const id = await invoke<number>(command, { ...args, channel });
    if (ended) void unsubscribe(id);
    else ids.push(id);
  };
  const failed = (e: unknown) => console.error('Watching for changes failed:', e);
  for (const [command, args] of commands) void subscribe(command, args).catch(failed);
  return () => {
    ended = true;
    for (const id of ids.splice(0)) void unsubscribe(id);
  };
}

/**
 * Be told when the workspace `workspace` (its list of projects) or, with `project`, that project's data changes:
 * `onChange` for each message (in the browser, each answer of atm serve's). Returns the function that ends both
 * subscriptions; called before the app has answered, it ends them as soon as it has.
 */
export function watchChanges(
  workspace: string,
  project: string | null,
  onChange: (changed: ChangeNotice) => void,
): () => void {
  if (!inApp) return waitForEachChange(workspace, project, onChange);
  return subscribeAll(
    [['subscribe_workspace', { workspace }], ...(project ? [projectWatch(workspace, project, 'project')] : [])],
    onChange,
  );
}

/** The subscription to project `project`'s data (`project`) or working copy: a local one's in this app, a remote
 * one's pushed by atm on its machine (ATM-1048, ATM-1039: its notices only say to read again) */
function projectWatch(
  workspace: string,
  project: string,
  what: 'project' | 'working_copy',
): [string, Record<string, unknown>] {
  const home = remoteHome(project);
  if (!home) return [`subscribe_${what}`, { workspace, project }];
  return [
    'subscribe_remote',
    { machine: home.machine, watch: { kind: what, workspace: home.workspace, project: home.project } },
  ];
}

/**
 * Be told when project `project`'s working copy changes as a live review shows it (ATM-607): a file of the work
 * written, not one in `.git/`, atm's task folder or one git ignores. A live review's page asks again on each, instead
 * of every few seconds. Returns the function that ends the subscription.
 */
export function watchWorkingCopy(workspace: string, project: string, onChange: () => void): () => void {
  return subscribeAll([projectWatch(workspace, project, 'working_copy')], () => onChange());
}

function unsubscribe(id: number): Promise<void> {
  return invoke('unsubscribe', { id }).then(
    () => undefined,
    (e: unknown) => console.error('Unsubscribing failed:', e),
  );
}
