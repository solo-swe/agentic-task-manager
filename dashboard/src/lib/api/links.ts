import { Channel, invoke } from '@tauri-apps/api/core';
import { isPagePath } from '../address';

/** `address` when it is one of the dashboard's pages (a path from the root, with its query), else null */
export function linkTarget(address: unknown): string | null {
  if (typeof address !== 'string' || !address.startsWith('/') || address.startsWith('//')) return null;
  const path = address.split(/[?#]/, 1)[0];
  return isPagePath(path) && !address.includes('#') ? address : null;
}

/** Listen for the app's links: `go` to the one it was started with, if any, and `later` (else `go`) to each that comes
 * while it runs (the app opens those in a new tab, T-514) */
export async function listenForLinks(
  go: (address: string) => void,
  later: (address: string) => void = go,
): Promise<void> {
  const channel = new Channel<string>();
  channel.onmessage = (address) => {
    const target = linkTarget(address);
    if (target) later(target);
  };
  const first = linkTarget(await invoke<string | null>('subscribe_links', { channel }));
  if (first) go(first);
}
