// What the Workspaces screen says of a machine (docs/remote-projects-design.md §6, ATM-1042): how it is reached, the
// state of its connection in a word or two, what atm there says of itself, and which workspaces here list projects on
// it, and which.
import { DEFAULT_WORKSPACE } from './api/workspace';
import type { ConnectionState, Machine, MachineFacts } from './api/machines';
import { remoteFrom } from './load';

/** A workspace here that lists projects on a machine, and which, in words (`ATM, LAB`, `all projects`) */
export interface MachineUse {
  workspace: string;
  projects: string;
}

/** The workspaces of `uses` (`list_machines`' `uses`: `[{workspace, entries}]`) that list projects on machine
 * `machine`, in their order; an entry that isn't one left out */
export function machineUses(uses: unknown, machine: string): MachineUse[] {
  return (Array.isArray(uses) ? uses : []).flatMap((u: unknown) => {
    if (!u || typeof u !== 'object') return [];
    const { workspace, entries } = u as Record<string, unknown>;
    if (typeof workspace !== 'string' || !workspace) return [];
    const named = remoteFrom(entries)
      .filter((e) => e.machine === machine)
      .map((e) =>
        e.all
          ? e.workspace === DEFAULT_WORKSPACE
            ? 'all projects'
            : `all projects of ${e.workspace}`
          : (e.name ?? e.id ?? 'a project'),
      );
    return named.length ? [{ workspace, projects: [...new Set(named)].join(', ') }] : [];
  });
}

const OS_NAMES: Record<string, string> = { linux: 'Linux', macos: 'macOS', windows: 'Windows' };
const ARCH_NAMES: Record<string, string> = { aarch64: 'arm64', x86_64: 'x64' };

/** The platform atm runs on, as people name it (`Linux arm64`); null when it doesn't say */
export function platformName(facts: MachineFacts | null): string | null {
  if (!facts?.os) return null;
  const os = OS_NAMES[facts.os] ?? facts.os;
  return facts.arch ? `${os} ${ARCH_NAMES[facts.arch] ?? facts.arch}` : os;
}

/** Where a machine is reached: `me@build-box.lan:2222`, a user and a port only when given */
export function machineAddress(machine: Machine): string {
  const at = machine.user ? `${machine.user}@${machine.host}` : machine.host;
  return machine.port ? `${at}:${machine.port}` : at;
}

/** How a machine is reached, as its detail line shows it: `SSH · me@build-box.lan · atm 0.48.0 · Linux arm64`,
 * what atm there says only once it has said it */
export function machineLine(machine: Machine, facts: MachineFacts | null): string {
  const route = (machine.route ?? 'ssh').toUpperCase();
  const parts = [route, machineAddress(machine)];
  if (facts) parts.push(`atm ${facts.version}`);
  const platform = platformName(facts);
  if (platform) parts.push(platform);
  return parts.join(' · ');
}

const STATE_WORDS: Record<ConnectionState['kind'], string> = {
  connected: 'connected',
  connecting: 'connecting',
  installing: 'installing atm',
  awaiting_approval: 'waiting for approval',
  reconnecting: 'reconnecting',
  offline: 'offline',
  endpoint_unavailable: 'atm not running',
  version_mismatch: 'versions differ',
  host_key_unknown: 'host key to confirm',
  host_key_changed: 'host key changed',
  auth_failed: 'sign-in failed',
  unsupported_platform: 'platform not supported',
  install_failed: 'install failed',
  failed: 'failed',
};

/** A machine's connection in a word or two, for its row; `not connected` before the app has told it */
export function stateWord(state: ConnectionState | undefined): string {
  return state ? (STATE_WORDS[state.kind] ?? state.kind) : 'not connected';
}
