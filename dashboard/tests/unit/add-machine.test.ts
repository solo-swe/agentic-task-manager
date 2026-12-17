import { describe, expect, it } from 'vitest';
import {
  SHOWN_SUGGESTIONS,
  connectingView,
  formOf,
  installingLabel,
  matchingSuggestions,
  shortName,
  sourceLabel,
} from '../../src/lib/add-machine';
import type { ConnectionState, MachineSuggestion } from '../../src/lib/api/machines';

// ATM-1037: the Add machine dialog's rules
describe('the form', () => {
  it('is the host, and a user and a port only when given, trimmed', () => {
    expect(formOf({ host: ' box ', user: '', port: '' })).toEqual({ ok: true, form: { host: 'box' } });
    expect(formOf({ host: 'box.lan', user: ' me ', port: ' 2222 ' })).toEqual({
      ok: true,
      form: { host: 'box.lan', user: 'me', port: 2222 },
    });
    expect(formOf({ host: 'box', user: '', port: '65535' })).toEqual({ ok: true, form: { host: 'box', port: 65535 } });
  });

  it.each([
    [{ host: '  ', user: '', port: '' }, 'Type the machine’s host: a name, an address or a ~/.ssh/config alias.'],
    [{ host: '-oProxyCommand=x', user: '', port: '' }, '-oProxyCommand=x isn’t a host.'],
    [{ host: 'a box', user: '', port: '' }, 'a box isn’t a host.'],
    [{ host: 'box', user: '-l', port: '' }, '-l isn’t a user name.'],
    [{ host: 'box', user: 'me you', port: '' }, 'me you isn’t a user name.'],
    [{ host: 'box', user: '', port: '0' }, '0 isn’t a port: 1 to 65535.'],
    [{ host: 'box', user: '', port: '65536' }, '65536 isn’t a port: 1 to 65535.'],
    [{ host: 'box', user: '', port: '22a' }, '22a isn’t a port: 1 to 65535.'],
    [{ host: 'box', user: '', port: '-22' }, '-22 isn’t a port: 1 to 65535.'],
  ])('refuses %o', (fields, message) => {
    expect(formOf(fields)).toEqual({ ok: false, message });
  });
});

describe('the suggestions shown', () => {
  const of = (...hosts: string[]): MachineSuggestion[] => hosts.map((host) => ({ host, source: 'ssh_config' }));

  it('are those with what is typed, in any case, but the one typed exactly', () => {
    const all = of('build-box', 'gpu-vm', 'Box');
    expect(matchingSuggestions(all, '')).toEqual(all);
    expect(matchingSuggestions(all, ' BOX')).toEqual(of('build-box'));
    expect(matchingSuggestions(all, 'nothing')).toEqual([]);
  });

  it('are at most a few', () => {
    const many = of(...Array.from({ length: 20 }, (_, n) => `h${n}`));
    expect(matchingSuggestions(many, 'h')).toHaveLength(SHOWN_SUGGESTIONS);
  });

  it('say where they were found', () => {
    expect(sourceLabel({ host: 'box', source: 'ssh_config' })).toBe('~/.ssh/config');
  });
});

describe('a machine’s short name', () => {
  it.each([
    ['box', 'box'],
    ['box.tail1234.ts.net', 'box'],
    ['me@box.lan', 'box'],
    ['10.0.0.4', '10.0.0.4'],
    ['100.64.0.1', '100.64.0.1'],
    ['fe80::1', 'fe80::1'],
    ['', ''],
  ])('of %s is %s', (host, name) => {
    expect(shortName(host)).toBe(name);
  });
});

describe('the steps of connecting the first time', () => {
  it('say how much of the bridge is sent, once its size is known', () => {
    expect(installingLabel(0, 0)).toBe('Uploading corridor’s bridge…');
    expect(installingLabel(1024 * 1024, 2 * 1024 * 1024)).toBe('Uploading corridor’s bridge (1 of 2 MB)');
    expect(installingLabel(1.5 * 1024 * 1024, 3 * 1024 * 1024)).toBe('Uploading corridor’s bridge (1.5 of 3 MB)');
    expect(installingLabel(30 * 1024 * 1024, 20 * 1024 * 1024)).toBe('Uploading corridor’s bridge (20 of 20 MB)');
  });

  it.each<[ConnectionState, ReturnType<typeof connectingView>]>([
    [{ kind: 'connecting' }, { step: 'connecting' }],
    [{ kind: 'connected' }, { step: 'connecting' }],
    [{ kind: 'reconnecting', retry_in: 5, why: 'lost' }, { step: 'connecting' }],
    [{ kind: 'offline' }, { step: 'connecting' }],
    [{ kind: 'host_key_unknown', fingerprint: 'SHA256:abc' }, { step: 'connecting' }],
    [
      { kind: 'installing', attempt: 1, sent: 1024 * 1024, total: 2 * 1024 * 1024 },
      {
        step: 'installing',
        label: 'Uploading corridor’s bridge (1 of 2 MB)',
        sent: 1024 * 1024,
        total: 2 * 1024 * 1024,
      },
    ],
    [
      { kind: 'awaiting_approval', url: 'https://login.tailscale.com/a/1' },
      { step: 'approval', url: 'https://login.tailscale.com/a/1' },
    ],
    [{ kind: 'host_key_changed' }, { step: 'failure', title: 'box’s host key changed' }],
    [
      { kind: 'auth_failed', reason: 'publickey' },
      { step: 'failure', title: 'Authentication failed' },
    ],
    [
      { kind: 'unsupported_platform', os: 'FreeBSD', arch: 'amd64' },
      { step: 'failure', title: 'No build for FreeBSD on amd64' },
    ],
    [
      { kind: 'install_failed', reason: 'disk full' },
      { step: 'failure', title: 'corridor couldn’t be installed on box' },
    ],
    [{ kind: 'endpoint_unavailable' }, { step: 'failure', title: 'atm isn’t running on box' }],
    [
      { kind: 'version_mismatch', update: 'machine', here: 3, there: 2 },
      { step: 'failure', title: 'atm on box is too old' },
    ],
    [
      { kind: 'version_mismatch', update: 'this_app', here: 2, there: 3 },
      { step: 'failure', title: 'atm on box is too new for this app' },
    ],
    [
      { kind: 'failed', message: 'lost' },
      { step: 'failure', title: 'Couldn’t reach box' },
    ],
  ])('%o shows %o', (state, view) => {
    expect(connectingView(state, 'box')).toEqual(view);
  });
});
