import type { SyncAnswer, SyncStatus } from '$generated/api';
import { browserFetch, syncUrl, type Fetch } from './api/http';
import { formatAgo, formatDateTime } from './format';

/** atm's sync status for `project`: none for a store that doesn't sync */
export async function loadSync(project: string, fetchFn: Fetch = browserFetch): Promise<SyncStatus | null> {
  const resp = await fetchFn(syncUrl(project), { cache: 'no-store' });
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  return ((await resp.json()) as SyncAnswer).sync ?? null;
}

/** What the sync line shows: its text, its tooltip, and whether it is offline (its dot red) */
export interface SyncLineView {
  text: string;
  title: string;
  offline: boolean;
}

/** The line for `status`, as of `now` (ms) */
export function syncLineOf(status: SyncStatus, now: number): SyncLineView {
  const waiting = status.writes === 'waiting';
  const tail = waiting ? ' · changes waiting' : '';
  const waitingNote = waiting ? 'Changes made here wait for the next sync that works.' : '';
  const lastSynced = status.last_success ? `Last synced ${formatDateTime(status.last_success)}.` : 'Never synced.';
  const lines = (...parts: string[]) => parts.filter(Boolean).join('\n');
  switch (status.state) {
    case 'offline': {
      const failure = status.last_failure;
      return {
        text: `Offline${tail}`,
        title: lines(
          'The remote can’t be reached.',
          failure ? `Sync failed ${formatDateTime(failure.at)}: ${failure.message}` : '',
          lastSynced,
          waitingNote,
        ),
        offline: true,
      };
    }
    case 'failing': {
      const failure = status.last_failure;
      return {
        text: `Sync failing${tail}`,
        title: lines(
          'The remote answered, but the sync didn’t go through. The next sync tries again.',
          failure ? `Sync failed ${formatDateTime(failure.at)}: ${failure.message}` : '',
          lastSynced,
          waitingNote,
        ),
        offline: true,
      };
    }
    case 'refused': {
      const failure = status.last_failure;
      return {
        text: `Remote refuses atm’s data${tail}`,
        title: lines(
          'The remote won’t hold atm’s data, so this project shares nothing through it.',
          'Move it to the task files, which travel on its branches: atm db convert --to json-git',
          failure ? `Sync refused ${formatDateTime(failure.at)}: ${failure.message}` : '',
          lastSynced,
          waitingNote,
        ),
        offline: true,
      };
    }
    case 'synced':
      return {
        text: `Synced ${status.last_success ? formatAgo(status.last_success, now) : ''}`.trimEnd() + tail,
        title: lines(lastSynced, waitingNote),
        offline: false,
      };
    default:
      return { text: `Not synced yet${tail}`, title: lines(lastSynced, waitingNote), offline: false };
  }
}
