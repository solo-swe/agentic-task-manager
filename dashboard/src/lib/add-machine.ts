// The Add machine dialog's rules (docs/remote-projects-design.md §3.2, §3.3, ATM-1037): what the user typed made a
// form, the suggestions matching it, and what each of the connection's states shows while it connects the first time.
// The app checks the form again (atm-lib's MachineAddress); this only says early what it would refuse.
import type { LinkState, MachineSuggestion } from '$generated/api';
import type { MachineForm } from './api/machines';

/** The most suggestions shown under the host field */
export const SHOWN_SUGGESTIONS = 8;

/** Help's topic on what a machine needs (docs/help.md's *Projects on another machine*, by its heading's slug), which a
 * failure links to (ATM-1060) */
export const MACHINES_HELP_TOPIC = 'projects-on-another-machine';

/** The dialog's fields, as typed */
export interface MachineFields {
  host: string;
  user: string;
  port: string;
}

/** The fields made a form: the host and user trimmed, a user and a port only when given; or what is wrong */
export function formOf(fields: MachineFields): { ok: true; form: MachineForm } | { ok: false; message: string } {
  const host = fields.host.trim();
  if (!host) return { ok: false, message: 'Type the machine’s host: a name, an address or a ~/.ssh/config alias.' };
  if (/\s/.test(host) || host.startsWith('-')) return { ok: false, message: `${host} isn’t a host.` };
  const form: MachineForm = { host };
  const user = fields.user.trim();
  if (user) {
    if (/\s/.test(user) || user.startsWith('-')) return { ok: false, message: `${user} isn’t a user name.` };
    form.user = user;
  }
  const port = fields.port.trim();
  if (port) {
    const n = /^\d{1,5}$/.test(port) ? Number(port) : NaN;
    if (!(n >= 1 && n <= 65535)) return { ok: false, message: `${port} isn’t a port: 1 to 65535.` };
    form.port = n;
  }
  return { ok: true, form };
}

/** The suggestions for what is typed in the host field: those whose host has it (in any case), the one typed exactly
 * left out; all with nothing typed; at most [`SHOWN_SUGGESTIONS`] */
export function matchingSuggestions(suggestions: MachineSuggestion[], typed: string): MachineSuggestion[] {
  const text = typed.trim().toLowerCase();
  return suggestions
    .filter((s) => s.host.toLowerCase().includes(text) && s.host.toLowerCase() !== text)
    .slice(0, SHOWN_SUGGESTIONS);
}

/** Where a suggestion was found, as the list says it */
export function sourceLabel(suggestion: MachineSuggestion): string {
  return suggestion.source === 'ssh_config' ? '~/.ssh/config' : suggestion.source;
}

/** The name a machine is shown by until the user gives one: its host's short name (`box` of `box.lan`, `me@box`'s
 * `box`); an address as it is */
export function shortName(host: string): string {
  const bare = host.slice(host.lastIndexOf('@') + 1);
  if (/^[\d.]+$/.test(bare) || bare.includes(':')) return bare;
  return bare.split('.')[0] || bare;
}

/** What the dialog shows for a state while it connects: a step in progress, or a failure that stops it */
export type ConnectingView =
  | { step: 'connecting' }
  | { step: 'installing'; label: string; sent: number; total: number }
  | { step: 'approval'; url: string }
  | { step: 'failure'; title: string };

const MB = 1024 * 1024;
const megabytes = (bytes: number) => (bytes / MB).toFixed(bytes < 10 * MB && bytes % MB ? 1 : 0);

/** The progress label of corridor installing its bridge: how much is sent of how much, once it says */
export function installingLabel(sent: number, total: number): string {
  if (total <= 0) return 'Uploading corridor’s bridge…';
  return `Uploading corridor’s bridge (${megabytes(Math.min(sent, total))} of ${megabytes(total)} MB)`;
}

/** What the dialog shows for `state` of the machine called `name` */
export function connectingView(state: LinkState, name: string): ConnectingView {
  switch (state.kind) {
    case 'installing':
      return {
        step: 'installing',
        label: installingLabel(state.sent, state.total),
        sent: state.sent,
        total: state.total,
      };
    case 'awaiting_approval':
      return { step: 'approval', url: state.url };
    case 'host_key_changed':
      return { step: 'failure', title: `${name}’s host key changed` };
    case 'auth_failed':
      return { step: 'failure', title: 'Authentication failed' };
    case 'unsupported_platform':
      return { step: 'failure', title: `No build for ${state.os} on ${state.arch}` };
    case 'install_failed':
      return { step: 'failure', title: `corridor couldn’t be installed on ${name}` };
    case 'endpoint_unavailable':
      return { step: 'failure', title: `atm isn’t running on ${name}` };
    case 'version_mismatch':
      return {
        step: 'failure',
        title: state.update === 'machine' ? `atm on ${name} is too old` : `atm on ${name} is too new for this app`,
      };
    case 'failed':
      return { step: 'failure', title: `Couldn’t reach ${name}` };
    default:
      return { step: 'connecting' };
  }
}
