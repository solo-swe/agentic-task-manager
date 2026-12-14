import { beforeEach, describe, expect, it, vi } from 'vitest';

// CompMD's cspFor, the files and the installed version are stubbed: the module's own work is which origins it asks
// for, how it merges what CompMD asks with atm's own, and what it writes where
const fs = vi.hoisted(() => ({ readFileSync: vi.fn(), writeFileSync: vi.fn() }));
const compmd = vi.hoisted(() => ({ cspFor: vi.fn(), readConfig: vi.fn() }));
vi.mock('node:fs', () => fs);
vi.mock('@compmd/vite', () => compmd);
vi.mock('../../build/compmd.ts', () => ({ compmdVersion: () => '9.1.0' }));

const {
  APP_ORIGINS,
  ORIGIN,
  POLICY_FILE,
  bundlePath,
  compmdConfig,
  compmdPolicy,
  mergeSources,
  policyText,
  sourcesFor,
  writeCompmdPolicy,
} = await import('../../build/compmd-csp');

/** cspFor as CompMD 1.0.0 has it, for a configuration fetching through the host */
function cspFor1(origin: string) {
  const base = origin.replace(/\/*$/, '/');
  return {
    'frame-src': [base],
    'script-src': [`${base}frames/`, "'wasm-unsafe-eval'"],
    'connect-src': [`${base}frames/`, `${base}registry/`],
    'frame-ancestors': ["'none'"],
  };
}

const CONFIG = { registries: { '*': 'https://registry.npmjs.org/' }, fetch: 'host' };

beforeEach(() => {
  vi.resetAllMocks();
  compmd.cspFor.mockImplementation(cspFor1);
});

describe('sourcesFor', () => {
  it('asks cspFor for each origin with the configuration, each source once, in the order first asked', () => {
    const sources = sourcesFor(APP_ORIGINS, CONFIG as never);
    expect(compmd.cspFor.mock.calls).toEqual(APP_ORIGINS.map((origin) => [origin, CONFIG]));
    expect(sources).toEqual({
      'frame-src': ['compmd://localhost/', 'http://compmd.localhost/'],
      'script-src': ['compmd://localhost/frames/', "'wasm-unsafe-eval'", 'http://compmd.localhost/frames/'],
      'connect-src': [
        'compmd://localhost/frames/',
        'compmd://localhost/registry/',
        'http://compmd.localhost/frames/',
        'http://compmd.localhost/registry/',
      ],
      'frame-ancestors': ["'none'"],
    });
  });

  it('none for no origin', () => {
    expect(sourcesFor([], CONFIG as never)).toEqual({});
  });
});

describe('mergeSources', () => {
  const own = { 'default-src': ["'none'"], 'script-src': ["'wasm-unsafe-eval'", 'atm://localhost/assets/compmd/'] };

  it('adds what CompMD asks after atm’s own, once, and a directive atm has none of after atm’s', () => {
    const merged = mergeSources(own, {
      'script-src': ['compmd://localhost/frames/', "'wasm-unsafe-eval'"],
      'frame-src': ['compmd://localhost/'],
    });
    expect(merged).toEqual({
      'default-src': ["'none'"],
      'script-src': ["'wasm-unsafe-eval'", 'atm://localhost/assets/compmd/', 'compmd://localhost/frames/'],
      'frame-src': ['compmd://localhost/'],
    });
    expect(Object.keys(merged)).toEqual(['default-src', 'script-src', 'frame-src']);
    // atm's own is left as it was
    expect(own['script-src']).toHaveLength(2);
  });

  it('a CompMD that asks for more gets it, one that asks for less gets no more than atm’s own', () => {
    expect(mergeSources(own, { 'worker-src': ['compmd://localhost/'] })['worker-src']).toEqual(['compmd://localhost/']);
    expect(mergeSources(own, {})).toEqual(own);
  });
});

describe('policyText', () => {
  it('writes each directive with its sources, in order', () => {
    expect(policyText({ 'default-src': ["'none'"], 'img-src': ["'self'", 'data:'] })).toBe(
      "default-src 'none'; img-src 'self' data:",
    );
  });
});

describe('compmdPolicy', () => {
  it('gives atm serve’s bundle on the page’s origin, still to be filled in, and the app’s two origins', () => {
    const policy = compmdPolicy('9.1.0', CONFIG as never);
    expect(policy.version).toBe('9.1.0');
    expect(bundlePath('9.1.0')).toBe('/assets/compmd/9.1.0/compmd/');
    expect(policy.server['frame-src']).toEqual([`${ORIGIN}/assets/compmd/9.1.0/compmd/`]);
    expect(policy.server['connect-src']).toContain(`${ORIGIN}/assets/compmd/9.1.0/compmd/registry/`);
    expect(policy.app['frame-src']).toEqual(['compmd://localhost/', 'http://compmd.localhost/']);
  });

  it('a configuration without the registry proxy gets none', () => {
    compmd.cspFor.mockImplementation((origin: string) => {
      const { 'connect-src': connect, ...rest } = cspFor1(origin);
      return { ...rest, 'connect-src': connect.filter((s) => !s.endsWith('registry/')) };
    });
    const policy = compmdPolicy('9.1.0', { registries: {}, fetch: 'host' } as never);
    expect(JSON.stringify(policy)).not.toContain('registry');
  });
});

describe('compmdConfig', () => {
  it('is compmd.config.json as CompMD reads it', () => {
    fs.readFileSync.mockReturnValue('{"registries": {}}');
    compmd.readConfig.mockReturnValue(CONFIG);
    expect(compmdConfig()).toBe(CONFIG);
    const [value, where] = compmd.readConfig.mock.calls[0];
    expect(value).toEqual({ registries: {} });
    expect(where).toMatch(/compmd\.config\.json$/);
  });
});

describe('writeCompmdPolicy', () => {
  type Hooks = { configResolved: (config: unknown) => void; closeBundle: () => void };
  const run = (outDir: string) => {
    fs.readFileSync.mockReturnValue('{}');
    compmd.readConfig.mockReturnValue(CONFIG);
    const plugin = writeCompmdPolicy('/repo/dashboard/dist/assets/compmd/') as unknown as Hooks;
    plugin.configResolved({ build: { outDir } });
    plugin.closeBundle();
  };

  it('writes the policy for the installed version beside the page when CompMD builds into dist', () => {
    run('/repo/dashboard/dist/assets/compmd/9.1.0');
    expect(fs.writeFileSync).toHaveBeenCalledOnce();
    const [file, text] = fs.writeFileSync.mock.calls[0];
    expect(file).toBe(POLICY_FILE);
    expect(POLICY_FILE).toMatch(/dist[\\/]compmd-csp\.json$/);
    expect(JSON.parse(text)).toEqual(compmdPolicy('9.1.0', CONFIG as never));
    expect(text.endsWith('}\n')).toBe(true);
  });

  it('writes nothing when CompMD builds elsewhere', () => {
    run('/tmp/fresh-check');
    expect(fs.writeFileSync).not.toHaveBeenCalled();
  });
});
