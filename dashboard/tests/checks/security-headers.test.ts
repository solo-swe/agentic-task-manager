// @vitest-environment node
// The dev page runs under atm serve's Content-Security-Policy plus only what Vite needs (T-386, §11.9): a policy the
// server tightens, or the dev server loosens, fails here. CompMD's part of both is what its cspFor asks (ATM-1029).
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { compmdVersion } from '../../build/compmd';
import { bundlePath, compmdConfig, sourcesFor } from '../../build/compmd-csp';
import { DEV_ADDITIONS, devCsp, inlineScriptHashes } from '../../build/security-headers';

const SERVER = readFileSync(new URL('../../../crates/atm-api/src/dashboard_page.rs', import.meta.url), 'utf8');
const ORIGIN = 'http://localhost:5173';

/** A policy as {directive: sources} */
function parse(policy: string): Record<string, string[]> {
  return Object.fromEntries(
    policy.split(';').map((part) => {
      const [name, ...sources] = part.trim().split(/\s+/);
      return [name, sources];
    }),
  );
}

/** page_csp's OWN_POLICY in atm-common's dashboard.rs: atm's own part of the server's policy */
function serverOwn(): Record<string, string[]> {
  const start = SERVER.indexOf('const OWN_POLICY');
  const table = SERVER.slice(start, SERVER.indexOf('];', start));
  return Object.fromEntries(
    [...table.matchAll(/\("([a-z-]+)", "([^"]*)"\)/g)].map(([, name, sources]) => [name, sources.split(' ')]),
  );
}

describe('the dev page’s Content-Security-Policy (T-386)', () => {
  const hashes = ["'sha256-abc='"];

  it('is the server’s own, directive by directive, plus only the dev server’s own scripts, styles and WebSocket', () => {
    const own = serverOwn();
    expect(Object.keys(own)).toContain('frame-ancestors');
    const compmd = sourcesFor([ORIGIN + bundlePath(compmdVersion())], compmdConfig());
    const dev = parse(devCsp(hashes, ORIGIN));
    expect(Object.keys(dev).sort()).toEqual([...new Set([...Object.keys(own), ...Object.keys(compmd)])].sort());
    for (const name of Object.keys(dev)) {
      const expected = new Set([
        ...(own[name] ?? []),
        ...(name === 'script-src' ? hashes : []),
        ...(DEV_ADDITIONS[name] ?? []),
        ...(compmd[name] ?? []),
      ]);
      expect([...dev[name]].sort(), name).toEqual([...expected].sort());
    }
  });

  it('frames only CompMD’s bundle on the page’s origin, as its cspFor asks', () => {
    const dev = parse(devCsp(hashes, ORIGIN));
    expect(dev['frame-src']).toEqual([`${ORIGIN}${bundlePath(compmdVersion())}`]);
    expect(Object.values(dev).flat().join(' ')).not.toContain('packs');
  });

  it('the server’s own script-src is WebAssembly only, with the hashes and the runtime by path: never self or eval', () => {
    expect(serverOwn()['script-src']).toEqual(["'wasm-unsafe-eval'"]);
    const body = SERVER.slice(SERVER.indexOf('fn page_csp_with'));
    expect(body).toContain('let runtime = format!("{origin}{COMPMD_ASSETS}{}/compmd.js", compmd.version);');
    expect(body).toContain('list.splice(0..0, hashes.iter().cloned());');
    expect(body).toContain('list.push(runtime.clone());');
    expect(SERVER).toContain('pub const COMPMD_ASSETS: &str = "/assets/compmd/";');
  });

  it('hashes inline scripts only, as the server does for the built page', () => {
    const html = '<script>one()</script><script type="module" src="/src/main.ts"></script>';
    const found = inlineScriptHashes(html);
    expect(found).toHaveLength(1);
    expect(found[0]).toMatch(/^'sha256-[A-Za-z0-9+/]{43}='$/);
    expect(inlineScriptHashes('<script>two()</script>')).not.toEqual(found);
  });
});
