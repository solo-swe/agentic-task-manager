import { createHash } from 'node:crypto';
import type { ServerResponse } from 'node:http';
import type { Plugin } from 'vite';
import { compmdVersion } from './compmd.ts';
import { bundlePath, compmdConfig, mergeSources, policyText, sourcesFor, type Sources } from './compmd-csp.ts';

/**
 * What the dev page needs beyond `atm serve`'s policy (atm-common's `page_csp`, T-226), and nothing
 * else: its scripts and styles are the dev server's own files (`'self'`, which also covers the CompMD runtime the
 * server's policy names by its path, forwarded by dev-api.ts), and Vite's client talks over a WebSocket.
 * tests/checks/security-headers.test.ts holds the two policies to this.
 */
export const DEV_ADDITIONS: Sources = {
  'script-src': ["'self'"],
  'style-src': ["'self'"],
  'connect-src': ['ws://localhost:*', 'ws://127.0.0.1:*'],
};

/** atm's own part of the dev page's policy: the server's (`page_csp`'s OWN_POLICY) with DEV_ADDITIONS; the inline
 * scripts' hashes join script-src */
const DEV_OWN: Sources = {
  'default-src': ["'none'"],
  'script-src': ["'self'", "'wasm-unsafe-eval'"],
  'style-src': ["'self'", "'unsafe-inline'"],
  // A document's images and data from anywhere; CompMD's gate decides which load (ATM-1101)
  'img-src': ["'self'", 'data:', 'blob:', 'https:', 'http:'],
  'connect-src': ["'self'", 'https:', 'http:', 'ws://localhost:*', 'ws://127.0.0.1:*'],
  'base-uri': ["'none'"],
  'form-action': ["'none'"],
  'frame-ancestors': ["'none'"],
};

/** The dev page's Content-Security-Policy at `origin` (`http://<host>`): atm's own, for its inline scripts
 * (`hashes`), and what CompMD's cspFor asks for its bundle there, which dev-api.ts forwards to atm (ATM-1029) */
export function devCsp(hashes: string[], origin: string): string {
  const own = { ...DEV_OWN, 'script-src': [DEV_OWN['script-src'][0], ...hashes, ...DEV_OWN['script-src'].slice(1)] };
  const compmd = sourcesFor([origin + bundlePath(compmdVersion())], compmdConfig());
  return policyText(mergeSources(own, compmd));
}

/** The hashes of a page's inline scripts, as the server computes them for the built page */
export function inlineScriptHashes(html: string): string[] {
  return [...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi)]
    .filter(([, attrs]) => !attrs.includes('src='))
    .map(([, , body]) => `'sha256-${createHash('sha256').update(body).digest('base64')}'`);
}

type Headers = Record<string, string | string[] | number | undefined>;

/**
 * Hold an HTML response until it ends, then send it with `csp(body)` as its policy: SvelteKit renders the dev page
 * per request, with its own inline start-up script (T-428), so the hashes come from the page as sent. Anything that
 * isn't HTML passes through as it is.
 */
export function withPagePolicy(res: ServerResponse, csp: (html: string) => string): void {
  const writeHead = res.writeHead.bind(res) as (status: number, headers?: Headers) => ServerResponse;
  const write = res.write.bind(res) as (chunk: unknown, ...rest: unknown[]) => boolean;
  const end = res.end.bind(res) as (chunk?: unknown, ...rest: unknown[]) => ServerResponse;
  let head: [number, Headers | undefined] | null = null;
  let html: boolean | null = null;
  const chunks: Buffer[] = [];
  const contentType = () =>
    String(head?.[1]?.['content-type'] ?? head?.[1]?.['Content-Type'] ?? res.getHeader('Content-Type') ?? '');
  const isHtml = () => (html ??= /text\/html/i.test(contentType()));
  // Node's own end and write send the head through `this.writeHead` when nothing sent it yet (`_implicitHeader`): give
  // them back before handing over, or that call would only be held here and the response go out without its head
  const restore = () => {
    res.writeHead = writeHead as typeof res.writeHead;
    res.write = write as typeof res.write;
    res.end = end as typeof res.end;
  };
  const flushHead = () => {
    restore();
    if (head) writeHead(...head);
    head = null;
  };
  const piece = (chunk: unknown) =>
    typeof chunk === 'string' ? Buffer.from(chunk) : chunk instanceof Uint8Array ? Buffer.from(chunk) : null;
  res.writeHead = ((status: number, ...rest: unknown[]) => {
    const headers = rest.find((r) => r && typeof r === 'object') as Headers | undefined;
    head = [status, headers];
    return res;
  }) as typeof res.writeHead;
  res.write = ((chunk: unknown, ...rest: unknown[]) => {
    if (!isHtml()) {
      flushHead();
      return write(chunk, ...rest);
    }
    const bytes = piece(chunk);
    if (bytes) chunks.push(bytes);
    return true;
  }) as typeof res.write;
  res.end = ((chunk?: unknown, ...rest: unknown[]) => {
    if (!isHtml()) {
      // A 304 has no body to hash, and the browser keeps the headers it sends for what it stored: the policy without
      // the page's hashes would block the stored page's inline scripts. The stored response's policy stands
      if ((head?.[0] ?? res.statusCode) === 304) {
        res.removeHeader('Content-Security-Policy');
        if (head?.[1])
          for (const key of Object.keys(head[1])) if (/^content-security-policy$/i.test(key)) delete head[1][key];
      }
      flushHead();
      return end(chunk, ...rest);
    }
    const bytes = typeof chunk === 'function' ? null : piece(chunk);
    if (bytes) chunks.push(bytes);
    const body = Buffer.concat(chunks);
    const policy = csp(body.toString('utf8'));
    if (head?.[1]) {
      for (const key of Object.keys(head[1])) if (/^content-(security-policy|length)$/i.test(key)) delete head[1][key];
    }
    res.setHeader('Content-Security-Policy', policy);
    res.setHeader('Content-Length', body.length);
    flushHead();
    return end(body);
  }) as typeof res.end;
}

/**
 * The dev server sends the headers `atm serve` sends, so something the policy would block shows up while
 * developing. Scripts are the dev server's own files here, plus the page's inline ones (by hash, as in the built
 * page, computed from the page as sent); Vite's client also needs its WebSocket.
 */
export function securityHeaders(): Plugin {
  return {
    name: 'atm-security-headers',
    apply: 'serve',
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        // A page is rendered again on every load, never answered with a 304: its policy is its own inline scripts'
        // hashes, so it comes with the page
        if (/text\/html/i.test(req.headers.accept ?? '')) delete req.headers['if-none-match'];
        // A source with a path needs the origin the browser uses
        const origin = `http://${req.headers.host ?? 'localhost'}`;
        res.setHeader('Content-Security-Policy', devCsp([], origin));
        res.setHeader('X-Content-Type-Options', 'nosniff');
        res.setHeader('Cross-Origin-Resource-Policy', 'same-origin');
        withPagePolicy(res, (html) => devCsp(inlineScriptHashes(html), origin));
        next();
      });
    },
  };
}
