import { Channel, invoke } from '@tauri-apps/api/core';

/** The checkout the app was built from, a build of a branch (ATM-1497); null for a release, or when the app can't say */
export async function appCheckout(): Promise<string | null> {
  try {
    return (await invoke<string | null>('checkout')) || null;
  } catch {
    return null;
  }
}

/** An update the app can install */
export interface AppUpdate {
  version: string;
  current_version: string;
  /** Its What's new, as plain text */
  notes: string | null;
}

/** How often the app looks for an update while it runs (on start, then at most this often, when its window is
 * focused) */
export const UPDATE_CHECK_MS = 6 * 60 * 60 * 1000;

/** How long the page waits for the app to restart before it offers Restart Now (the app quits within a second or
 * two; a page still here after this the restart didn't take) */
export const RESTART_WAIT_MS = 10_000;

/** Where the running app stands against the latest release (ATM-908): `check_update`'s answer (a newer release to
 * install, up to date, or a build that doesn't update itself), or unknown when the check failed, with why */
export type ReleaseStatus =
  | { status: 'available'; update: AppUpdate }
  | { status: 'up_to_date'; current_version: string }
  | { status: 'not_updatable'; current_version: string }
  | { status: 'unknown'; error: string };

/** Ask the app where it stands against the latest release; a failed check is logged and answered as unknown, with
 * why */
export async function checkAppUpdate(): Promise<ReleaseStatus> {
  try {
    return await invoke<ReleaseStatus>('check_update');
  } catch (e) {
    console.error('Checking for an update failed:', e);
    const error = e as { message?: unknown };
    return { status: 'unknown', error: typeof error?.message === 'string' ? error.message : String(e) };
  }
}

/** How an install goes, as the app sends it while `install_update` runs (T-526) */
export type UpdateProgress = { step: 'downloading'; downloaded: number; total: number | null } | { step: 'installing' };

/** What an install came to: installed (the app is restarted next, `restartApp`), nothing to install, or why it
 * failed */
export type InstallResult = { installed: boolean } | { error: string };

/** Download, verify and install the update, telling `onProgress` how it goes; the running app stays as it is until
 * `restartApp` */
export async function installAppUpdate(onProgress: (p: UpdateProgress) => void): Promise<InstallResult> {
  const progress = new Channel<UpdateProgress>();
  progress.onmessage = onProgress;
  try {
    return { installed: await invoke<boolean>('install_update', { progress }) };
  } catch (e) {
    const error = e as { message?: unknown };
    return { error: typeof error?.message === 'string' ? error.message : String(e) };
  }
}

/** Restart the app into the version just installed: the app quits and starts again, so this returns before it does
 * (or, if it never does, the page stays and offers it again) */
export async function restartApp(): Promise<void> {
  try {
    await invoke('restart_app');
  } catch (e) {
    console.error('Restarting the app failed:', e);
  }
}
