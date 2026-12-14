// How a remote project's page shows its machine's connection (docs/remote-projects-design.md §5.2, ATM-1039): nothing
// once connected; a quiet line while it connects; a banner to approve it in the browser; and while the machine is away
// or the connection stopped, what happened in the page's header, with Retry now, over the page's last answer, dimmed
// and read-only.
import type { ConnectionState } from './api/machines';

/** What the page shows for a connection's state */
export type LinkShow =
  /** Connected: nothing extra */
  | 'none'
  /** Connecting, or installing corridor's bridge: a quiet line */
  | 'quiet'
  /** A tailnet's approval to give in the browser: a banner with its button */
  | 'approval'
  /** Lost, and trying again by itself (or waiting for the network): the header line, Retry now */
  | 'away'
  /** Stopped (atm not running there, the versions, a host key, the login, a failure): what to do, Retry; it doesn't
   * retry by itself */
  | 'stopped';

export function linkShow(state: ConnectionState): LinkShow {
  switch (state.kind) {
    case 'connected':
      return 'none';
    case 'connecting':
    case 'installing':
      return 'quiet';
    case 'awaiting_approval':
      return 'approval';
    case 'reconnecting':
    case 'offline':
      return 'away';
    default:
      return 'stopped';
  }
}

/** Whether the page keeps its last answer, dimmed and read-only, and reads again on a timer: any state but connected */
export function linkDown(state: ConnectionState | undefined): boolean {
  return state !== undefined && state.kind !== 'connected';
}

/** What the page says of a connection at `now` (ms) for the machine called `machineName` (ATM-1055): atm-lib's words,
 * but while it is away and retrying, the seconds left counted down from when it was told (`toldAt`), and *retrying…*
 * once it is due */
export function linkWords(
  link: { state: ConnectionState; words: string | null; toldAt?: number },
  machineName: string,
  now: number,
): string | null {
  if (link.state.kind !== 'reconnecting' || link.toldAt === undefined) return link.words;
  const left = link.state.retry_in - Math.floor(Math.max(0, now - link.toldAt) / 1000);
  return left > 0 ? `${machineName} offline · retrying in ${left} s` : `${machineName} offline · retrying…`;
}

/** Whether the page offers Retry now: the machine is away, or the connection stopped */
export function offersRetry(show: LinkShow): boolean {
  return show === 'away' || show === 'stopped';
}
