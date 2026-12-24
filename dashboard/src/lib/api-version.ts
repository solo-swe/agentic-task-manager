// The change API's version (ATM-1196): the page has the one it was built with (atm-common's `API_VERSION`, in the
// generated types), and whoami says the server's. A server of the same major, and at least the page's minor, reads
// every change the page sends; otherwise the page holds its changes back before they are sent, and reading goes on.
import { API_VERSION } from '$generated/api';

/** How a server's change API fits the page's: it reads what the page sends; it is behind the page; it is a newer major;
 * or it didn't say, or said something that isn't a version */
export type ApiFit = 'compatible' | 'server-older' | 'server-newer' | 'unknown';

/** `text` as `[major, minor]`, or null when it isn't `MAJOR.MINOR` */
function versionOf(text: unknown): [number, number] | null {
  if (typeof text !== 'string') return null;
  const match = /^(\d+)\.(\d+)$/.exec(text);
  return match ? [Number(match[1]), Number(match[2])] : null;
}

/** How the server's change API `server` (whoami's `api`) fits the page's, `page` */
export function apiFit(server: unknown, page: string = API_VERSION): ApiFit {
  const there = versionOf(server);
  const here = versionOf(page);
  if (!there || !here) return 'unknown';
  if (there[0] > here[0]) return 'server-newer';
  if (there[0] < here[0] || there[1] < here[1]) return 'server-older';
  return 'compatible';
}

/** Whether a fit holds changes back: a server that said a version the page's doesn't fit */
export function holdsChanges(fit: ApiFit): boolean {
  return fit === 'server-older' || fit === 'server-newer';
}

/** Why this page's changes are held: its own atm is of another change API (it was updated under an open page) */
export const PAGE_CHANGES_HELD = 'atm was updated: reload to keep editing';

/** Why a remote machine's changes are held: the atm there is of another change API than this app's */
export function machineChangesHeld(machineName: string, fit: ApiFit): string {
  return fit === 'server-newer'
    ? `${machineName} runs a newer atm: update this app to make changes there.`
    : `${machineName} runs an older atm: update it to make changes there.`;
}

/** Why a remote project's List and board show no tasks (ATM-1243): the atm there is of another API than this app's,
 * whose queries an older one doesn't page */
export function machineViewsHeld(machineName: string, fit: ApiFit): string {
  return fit === 'server-newer'
    ? `${machineName} runs a newer atm: update this app to see its tasks here.`
    : `${machineName} runs an older atm: update it to see its tasks here.`;
}
