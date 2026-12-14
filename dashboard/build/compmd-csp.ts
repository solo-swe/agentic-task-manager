import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { cspFor, readConfig, type ReadConfig } from '@compmd/vite';
import type { Plugin } from 'vite';
import { compmdVersion } from './compmd.ts';

// CompMD's part of atm's page policies (ATM-1029): what CompMD's `cspFor` says a host page must allow, for each origin
// atm serves CompMD at, and nothing of atm's own on top. The build writes it beside the page (POLICY_FILE): atm serve
// (atm-common's page_csp), the app's build.rs and the e2e server merge it with their own entries; the dev server asks
// `cspFor` itself. A CompMD release that changes what a host page must allow then needs no change here.

/** {directive: sources}, in the order they are written */
export type Sources = Record<string, string[]>;

/** CompMD's sources for atm serve's page (`server`, its origin written as ORIGIN, which atm serve replaces with the
 * page's own) and the app's window (`app`), and the CompMD version they are for, whose runtime the page loads */
export interface CompmdPolicy {
  version: string;
  server: Sources;
  app: Sources;
}

/** Where the build writes the policy: in dist/, which atm and the app embed, never committed (T-477) */
export const POLICY_FILE = fileURLToPath(new URL('../dist/compmd-csp.json', import.meta.url));
/** The page's origin in the server's sources, replaced by atm serve with the one the browser uses */
export const ORIGIN = '{origin}';
/** The app's CompMD origins: its plugin's scheme as macOS and Linux, and Windows, name it (ADR-004) */
export const APP_ORIGINS = ['compmd://localhost', 'http://compmd.localhost'];
const CONFIG = fileURLToPath(new URL('../compmd.config.json', import.meta.url));

/** CompMD's bundle under atm serve's origin, as vite.compmd.config.ts writes it (its `out`) */
export function bundlePath(version: string): string {
  return `/assets/compmd/${version}/compmd/`;
}

/** What `cspFor` asks for each of `origins`, together: each source once, in the order first asked */
export function sourcesFor(origins: string[], config: ReadConfig): Sources {
  const sources: Sources = {};
  for (const origin of origins) {
    for (const [directive, asked] of Object.entries(cspFor(origin, config))) {
      const list = (sources[directive] ??= []);
      for (const source of asked) if (!list.includes(source)) list.push(source);
    }
  }
  return sources;
}

/** `own` with each of `compmd`'s sources it lacks added after its own, a directive it lacks after its own ones */
export function mergeSources(own: Sources, compmd: Sources): Sources {
  const merged: Sources = Object.fromEntries(Object.entries(own).map(([directive, list]) => [directive, [...list]]));
  for (const [directive, sources] of Object.entries(compmd)) {
    const list = (merged[directive] ??= []);
    for (const source of sources) if (!list.includes(source)) list.push(source);
  }
  return merged;
}

/** The policy's header value */
export function policyText(sources: Sources): string {
  return Object.entries(sources)
    .map(([directive, list]) => [directive, ...list].join(' '))
    .join('; ');
}

/** CompMD's sources for each host, for `version`'s bundle */
export function compmdPolicy(version: string, config: ReadConfig): CompmdPolicy {
  return {
    version,
    server: sourcesFor([ORIGIN + bundlePath(version)], config),
    app: sourcesFor(APP_ORIGINS, config),
  };
}

/** The dashboard's compmd.config.json, as CompMD reads it */
export function compmdConfig(): ReadConfig {
  return readConfig(JSON.parse(readFileSync(CONFIG, 'utf8')), CONFIG);
}

/** Writes POLICY_FILE when CompMD's build into `dist` (`within`) ends; not when it builds elsewhere */
export function writeCompmdPolicy(within: string): Plugin {
  let outDir = '';
  return {
    name: 'atm-compmd-policy',
    apply: 'build',
    configResolved(config) {
      outDir = config.build.outDir;
    },
    closeBundle() {
      if (!outDir.startsWith(within)) return;
      writeFileSync(POLICY_FILE, JSON.stringify(compmdPolicy(compmdVersion(), compmdConfig()), null, 2) + '\n');
    },
  };
}
