// The Content-Security-Policy `atm serve` sends with the dashboard (atm-api's page_csp), rebuilt here
// for the e2e server (serve.mjs), so every e2e test runs under it; tests/scripts/serve.test.mjs checks the two agree.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

/** CompMD's part, as the dashboard's build wrote it for atm serve (build/compmd-csp.ts, ATM-1029), read when asked:
 * the e2e build writes it after this module may be loaded */
const POLICY = new URL('../../dist/compmd-csp.json', import.meta.url);

/** atm's own part (page_csp's OWN_POLICY): its inline scripts by hash and the CompMD runtime join script-src */
const OWN = [
  ['default-src', ["'none'"]],
  ['script-src', ["'wasm-unsafe-eval'"]],
  ['style-src', ["'unsafe-inline'"]],
  ['img-src', ["'self'", 'data:', 'blob:', 'https:', 'http:']],
  ['font-src', ['data:']],
  ['connect-src', ["'self'", 'https:', 'http:']],
  ['base-uri', ["'none'"]],
  ['form-action', ["'none'"]],
  ['frame-ancestors', ["'none'"]],
];

/**
 * The policy for a page (its bytes) served at `origin` (`http://<host>`): its own inline scripts by hash and the
 * CompMD runtime from the server's asset folder, which may compile WebAssembly; a document's images and data from the
 * web, which CompMD's gate decides on (ATM-1101); and what CompMD's cspFor asks for its bundle there, its frames the only ones
 * (docs/compmd-rendering-design.md §2, §3c)
 */
export function pageCsp(page, origin) {
  const compmd = JSON.parse(readFileSync(POLICY, 'utf8'));
  const hashes = [
    ...Buffer.from(page)
      .toString('latin1')
      .matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi),
  ]
    .filter(([, attrs]) => !attrs.includes('src='))
    .map(([, , body]) => `'sha256-${createHash('sha256').update(Buffer.from(body, 'latin1')).digest('base64')}'`);
  const policy = new Map(OWN.map(([directive, sources]) => [directive, [...sources]]));
  policy.get('script-src').unshift(...hashes);
  policy.get('script-src').push(`${origin}/assets/compmd/${compmd.version}/compmd.js`);
  // As atm-common reads it: by directive name, in order
  for (const directive of Object.keys(compmd.server).sort()) {
    if (!policy.has(directive)) policy.set(directive, []);
    const list = policy.get(directive);
    for (const source of compmd.server[directive].map((s) => s.replaceAll('{origin}', origin)))
      if (!list.includes(source)) list.push(source);
  }
  return [...policy].map(([directive, sources]) => [directive, ...sources].join(' ')).join('; ');
}
