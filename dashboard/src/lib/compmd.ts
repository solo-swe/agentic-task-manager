// CompMD renders all Markdown the dashboard shows (docs/compmd-rendering-design.md): task text in the details panel,
// and Help and What's new, which come with the plugin. Task text is untrusted: anyone who can change tasks.json wrote
// it, so it is CompMD's sandbox that keeps it safe, as CompMD designs it: atm adds no filter of its own over what
// CompMD renders. This module builds what CompMD is given (the frontmatter the dashboard puts in front of every text,
// and the request, §3 and §3b), loads CompMD from atm serve's asset folder (§2), and ties the rendered text to the
// project (its files, its tasks) and to the dashboard (its links).
// Types only: the processor itself is in the module served from the asset folder, never in the dashboard's bundle
import type { Request } from '@compmd/processor';
import { version as compmdVersion } from 'virtual:atm-compmd';
import type { Task } from './types';
import { addressOf, isPagePath } from './address';
import { resolvePath } from './documents';
import { convertFileSrc } from '@tauri-apps/api/core';
import { inApp, webFetch, type Fetch } from './api/http';
import { parse as parseYaml } from 'yaml';

/** "Filters and saved views" → "filters-and-saved-views": what a `#` link names a heading by (CompMD gives headings no
 * IDs, so a link finds its heading by this) */
export function slug(text: string): string {
  return text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
}

/** The record `md.data.task` holds: the task's fields and what atm derives for it, a derived value replacing the
 * stored one of the same name (the effective priority). Only this task: never another task's or project's data. */
export function taskData(task: Task): Record<string, unknown> {
  const { derived, ...stored } = task;
  return { ...stored, ...(derived ?? {}) };
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

/** The frontmatter in front of every text, never stored in tasks.json (§3b). Written as JSON, which YAML reads as it
 * is, so no value needs quoting rules. A task's text gets its task as `md.data.task`; a text that isn't a task's (Help)
 * gets none. `host:task` has no `schema`: in CompMD 0.3.0 a schema makes data a list of records, and the task is one
 * record; its values are typed when evaluated instead. Packs aren't here: compmd.config.json makes the Mermaid pack
 * ambient (§3c).
 *
 * `own`: the text's own frontmatter, read (ownFrontmatter, ATM-1102), merged in: CompMD reads one frontmatter, never
 * two (spec §2.1), so its fields, imports and data join the dashboard's. The dashboard's `md.version` stands, and so
 * does its `task`: an entry of the text's own named `task` is left out, so a text can't replace `md.data.task`. */
export function frontmatter(withTask = true, own: Record<string, unknown> = {}): string {
  const ownMd = isRecord(own.md) ? own.md : {};
  const ownData = Array.isArray(ownMd.data)
    ? ownMd.data.filter((entry) => !(isRecord(entry) && entry.as === 'task'))
    : [];
  const data = withTask ? [{ from: 'host:task', as: 'task' }, ...ownData] : ownData;
  const md: Record<string, unknown> = { ...ownMd, version: 1, data };
  if (!data.length) delete md.data;
  return `---\n${JSON.stringify({ ...own, md })}\n---\n`;
}

/** A YAML frontmatter at the start of a text (spec §2.1: `---` lines, a byte order mark ignored), its block and the
 * text after it */
const FRONTMATTER_BLOCK = /^---[ \t]*\r?\n(?:([\s\S]*?)\r?\n)?---[ \t]*(?:\r?\n|$)/;
const BYTE_ORDER_MARK = String.fromCharCode(0xfeff);

/**
 * A text's own frontmatter (ATM-1102): its fields, read as YAML, and the text after it. null when the text starts with
 * none, or with one that isn't a map of fields (a list, a scalar, YAML that doesn't parse): the text is then rendered
 * as it was before, behind the dashboard's frontmatter, its `---` lines shown as written. YAML's core schema: no
 * dates or custom tags, so every value is JSON's.
 */
export function ownFrontmatter(written: string): { fields: Record<string, unknown>; body: string } | null {
  const text = written.startsWith(BYTE_ORDER_MARK) ? written.slice(1) : written;
  const found = FRONTMATTER_BLOCK.exec(text);
  if (!found) return null;
  let fields: unknown;
  try {
    fields = parseYaml(found[1] ?? '', { schema: 'core' }) ?? {};
  } catch {
    return null;
  }
  return isRecord(fields) ? { fields, body: text.slice(found[0].length) } : null;
}

/** The document CompMD is given for a text: the dashboard's frontmatter, merged with the text's own if it has one, then
 * the text. A text with its own frontmatter starts after the merged one, which is FRONTMATTER_LINES long too */
export function textDocument(text: string, withTask = true): string {
  const own = ownFrontmatter(text);
  return own ? frontmatter(withTask, own.fields) + own.body : frontmatter(withTask) + text;
}

/** How many lines the frontmatter takes: a diagnostic's line in the text is its line in the document less these */
export const FRONTMATTER_LINES = frontmatter().split('\n').length - 1;

export const DOCUMENT = 'task.comp.md';

/** @compmd/vite's request (`virtual:compmd`, from compmd.config.json): the packs, which are ambient, and their policy,
 * and the origins images and remote data load from without asking: every one (`"any"`, ATM-1062, the user's decision;
 * docs/security-architecture.md). The module served from the asset folder gives it; tests give it from the same
 * configuration. */
export type BaseRequest = Pick<Request, 'packs' | 'ambient' | 'policy' | 'allowedOrigins'>;

/** What CompMD's processor is given for one task text (§3): @compmd/vite's request (the plugin's packs, each strict:
 * its components run in a strict frame with no network), and the dashboard's own parts: the text behind the
 * dashboard's frontmatter, merged with its own (textDocument), and the task's own data, if it is a task's, as the
 * `host:task` source. The files, packs and remote data a text's own frontmatter names are added by CompMd.svelte
 * (withDocumentFiles, withRegistryPacks, withRemoteData; ATM-1102) */
export function compmdRequest(
  base: BaseRequest,
  text: string,
  task: Task | undefined,
  now = new Date(),
  timeZone = localTimeZone(),
  origins = false,
) {
  return {
    ...base,
    path: DOCUMENT,
    files: { [DOCUMENT]: textDocument(text, !!task) },
    now: now.toISOString(),
    tz: timeZone,
    host: task ? { task: taskData(task) } : {},
    // Where each line was drawn, for a caller that reads the view's lines() (a diff's wrapped run, ATM-616); the
    // text's lines then count from the frontmatter's first (FRONTMATTER_LINES before the text's own)
    ...(origins ? { origins: true } : {}),
  };
}

/** What CompMD's processor is given for a file of the project in the document viewer (docs/compmd-viewer-design.md
 * §5): the document as atm wrapped it, under its own path, with its own frontmatter (none of the dashboard's), and the
 * rest as for task text: the plugin's packs, no `host:` data. Only this file: the viewer adds the project's files it
 * reads (withDocumentFiles, ATM-1070) */
export function documentRequest(
  base: BaseRequest,
  path: string,
  text: string,
  now = new Date(),
  timeZone = localTimeZone(),
) {
  return {
    ...base,
    path,
    files: { [path]: text },
    now: now.toISOString(),
    tz: timeZone,
    host: {},
    // Each node carries the source range it came from (spec §12.3): CompMD places each line of the text from it, for
    // the gutter's line numbers (the view's lines(), T-406)
    origins: true,
  };
}

/** A box, in CSS pixels from the top left of the page CompMD renders into */
export interface LineRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** A line of a document where CompMD drew it (the view's `lines()`, CompMD 0.5.0): the boxes its text shows in, one
 * per visual line it covers. What draws nothing (a blank line, frontmatter, a fence) has none. */
export interface DrawnLine {
  line: number;
  rects: readonly LineRect[];
}

/** A row of a Markdown document's gutter: the source lines it numbers (one, or several that share a visual line:
 * a soft line break shows as a space), where it is, and whether CompMD drew them or they fill a gap */
export interface GutterRow {
  from: number;
  to: number;
  top: number;
  height: number;
  drawn: boolean;
}

/**
 * Every line of a document, 1 to `total`, in its gutter (T-406). A line CompMD drew is numbered at its first box,
 * as tall as it; lines that share a visual line (the same top) share a row. A line that draws nothing (a blank line,
 * frontmatter, a fence, a component's lines after its first) goes in the gap around it, the lines of a gap spread
 * evenly over it: from the end of the line drawn before (its last box; a box much taller than a line, a diagram, ends
 * a line below its top, so the component's own lines spread over it) to the next one's top, the page's `top` before the
 * first and its `bottom` after the last. CompMD says where each line is; nothing here matches the text.
 */
/**
 * The rows whose numbers can be read (Hakan, CR-228): each number is centered in its row, and one that would overlap the
 * last shown (`label` tall) isn't shown: lines crowded in a small gap (a frontmatter CompMD draws nothing of, many blank
 * lines) show their first, then the next that has room. A line that draws text takes the place of a blank one it would
 * overlap. The rows themselves stay as they are (a press picks among all of them); this is what the gutter draws.
 */
export function legibleRows(rows: readonly GutterRow[], label: number): GutterRow[] {
  const center = (r: GutterRow) => r.top + r.height / 2;
  const shown: GutterRow[] = [];
  for (const row of rows) {
    // Pop the blank ones this text line would overlap; then it is shown if it clears what is left
    while (row.drawn && shown.length && !shown.at(-1)!.drawn && center(row) - center(shown.at(-1)!) < label)
      shown.pop();
    const last = shown.at(-1);
    if (!last || center(row) - center(last) >= label) shown.push(row);
  }
  return shown;
}

export function gutterRows(
  drawn: readonly DrawnLine[],
  total: number,
  { top = 0, bottom, first: start = 1 }: { top?: number; bottom: number; first?: number },
): GutterRow[] {
  // `first`: the lines numbered start there (a rendered diff's part, ATM-591), the document's first by default
  const placed = new Map<number, readonly LineRect[]>();
  for (const d of drawn) {
    const rects = d.rects.filter((r) => r.height > 0);
    if (d.line >= start && d.line <= total && rects.length && !placed.has(d.line)) placed.set(d.line, rects);
  }
  const heights = [...placed.values()].map((r) => r[0].height).sort((a, b) => a - b);
  const typical = heights.length ? heights[Math.floor(heights.length / 2)] : 20;
  const rows: GutterRow[] = [];
  let gap: number[] = [];
  let gapStart = top;
  const fill = (end: number) => {
    if (!gap.length) return;
    const step = Math.max(0, end - gapStart) / gap.length;
    gap.forEach((line, i) => rows.push({ from: line, to: line, top: gapStart + i * step, height: step, drawn: false }));
    gap = [];
  };
  let last: GutterRow | null = null;
  for (let line = start; line <= total; line++) {
    const rects = placed.get(line);
    if (!rects) {
      gap.push(line);
      continue;
    }
    const [first] = rects;
    fill(first.y);
    const box = rects.length === 1 && first.height > 3 * typical;
    const height = box ? typical : first.height;
    if (last && last.to === line - 1 && Math.abs(last.top - first.y) < 1) last.to = line;
    else {
      last = { from: line, to: line, top: first.y, height, drawn: true };
      rows.push(last);
    }
    gapStart = box ? first.y + typical : Math.max(...rects.map((r) => r.y + r.height));
  }
  fill(Math.max(gapStart, bottom));
  return rows.sort((a, b) => a.from - b.from);
}

function localTimeZone(): string {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
  } catch {
    return 'UTC';
  }
}

/**
 * Where atm's CompMD build comes from (compmd.js and its WebAssembly): this page's server (atm serve), or in the atm
 * app the app's own asset scheme, which serves them at the same paths (ADR-006; `assets.rs`). `atm://localhost`, or
 * `http://atm.localhost` on Windows: Tauri's helper knows which. The sandbox's frames and the packs' modules are the
 * bundle's: atm serve's, or in the app CompMD's plugin's, on `compmd:` (sandboxOptions).
 */
export function compmdOrigin(app = inApp): string {
  return app ? convertFileSrc('', 'atm').replace(/\/$/, '') : location.origin;
}

/** Where this build's CompMD is served: dist/assets/compmd/<version>/ (embedded in atm; the app's own build, in the
 * app), at /assets/compmd/<version>/ (§2) */
export function compmdAssetUrl(file: string, origin = compmdOrigin()): string {
  return new URL(`/assets/compmd/${compmdVersion}/${file}`, origin).href;
}

/** Where a pack's built module is (a component's `module`), as the processor gives it */
export type ModulePlace = unknown;
/** Where the sandbox gets a built module from (`@compmd/sandbox`'s BundleModuleSource): a path under the bundle's
 * origin, or a URL, with its hash */
export type ModuleSource = (
  place: ModulePlace,
) => { path: string; integrity: string } | { url: string; integrity: string } | { code: Blob } | undefined;

/**
 * The sandbox's options, host mode: @compmd/vite's (`virtual:compmd`'s `sandbox`: the bundle's frames and packs'
 * modules by their paths), under the bundle's origin, as CompMD 0.7.0 means them (ADR-006). In the app, the `compmd:`
 * origin CompMD's plugin gives the page (`__COMPMD__`), which the sandbox reads itself; under atm serve, where it
 * serves the bundle, `/assets/compmd/<version>/compmd/`, which the page gives.
 */
export function sandboxOptions(compmd: Pick<CompmdModule, 'sandbox'>, app = inApp) {
  // A registry pack's built module is the one its resolve fetched and checked; the bundle's otherwise
  const modules: ModuleSource = (place) => fetchedModule(place) ?? compmd.sandbox.modules(place);
  return app
    ? { ...compmd.sandbox, modules, page: 'host' as const }
    : { ...compmd.sandbox, modules, origin: compmdAssetUrl('compmd/'), page: 'host' as const };
}

/** What `resolvePacks` gave for a text (@compmd/registry): its request with the fetched releases, and their modules */
type PackResolution = { request: unknown; modules: (place: never) => { code: Blob } | undefined };

/** Every resolve this page made, newest first: the sandbox is the page's one (ATM-646), and a module's place names
 * its pack's version, so any of them answers for it. Kept to the last RESOLVES_KEPT. */
const resolves: PackResolution[] = [];
const RESOLVES_KEPT = 50;

/** A registry pack's module fetched by one of this page's resolves */
function fetchedModule(place: ModulePlace) {
  for (const resolved of resolves) {
    const found = resolved.modules?.(place as never);
    if (found) return found;
  }
  return undefined;
}

let cache: unknown = null;

/**
 * How the page fetches registry packs (@compmd/registry's `fetch`): under atm serve through the host's proxy, on the
 * page's own origin (`host`); in the app from the registries themselves (`direct`, ATM-1070, the user's decision):
 * `host` lets a page fetch only from its own origin, and the app's proxy is CompMD's plugin's, on `compmd:`, another
 * origin than the app's page, so every registry pack was refused there. The app's `connect-src` names the registries.
 */
export function registryOptions(registry: Record<string, unknown>, cache: unknown, app = inApp) {
  return app ? { ...registry, fetch: 'direct', cache } : { ...registry, cache };
}

/**
 * `request` with the packs its document imports that atm doesn't bundle, fetched from the registries the
 * configuration names (@compmd/registry's `resolvePacks`, as @compmd/vite's README has a page do it; who fetches:
 * registryOptions). Without registries, or when resolving fails, the request as it was: the processor then reports
 * the missing pack and its uses show their fallbacks.
 */
export async function withRegistryPacks<R>(compmd: CompmdModule, request: R): Promise<R> {
  if (!compmd.registry) return request;
  try {
    cache ??= compmd.defaultCache();
    const resolved = await compmd.resolvePacks(request, registryOptions(compmd.registry, cache));
    resolves.unshift(resolved);
    resolves.length = Math.min(resolves.length, RESOLVES_KEPT);
    return resolved.request as R;
  } catch (e) {
    console.warn('CompMD: a document’s packs could not be fetched:', e);
    return request;
  }
}

/** What a document's frontmatter names (@compmd/processor's `frontmatterOf`, as far as withDocumentFiles reads it):
 * its data sources and its component imports, each `from` as written */
export interface FrontmatterSources {
  data: readonly { from: string }[];
  settings: { import?: readonly { from: string }[] };
}

/** The most files a document is given beside itself: its data and the documents it imports, theirs too */
export const DOCUMENT_FILES_MAX = 20;

/** Whether a `from` names a file of the project: not a URL, a `host:` source or a pack's file (`@acme/kit/x.json`), and
 * not one written with an expression (`{{md.input.x}}`), which only the processor can resolve */
const projectSource = (from: string) => !from.startsWith('@') && !from.includes('{{');

/**
 * `request` with the project's files its document reads (ATM-1070: `md.data`'s `from: ./sales.csv`, an `md.import`
 * of another document of the project), read with `read` (the viewer's source, as it reads the document; null when it
 * can't be), so CompMD processes them as it does on its own: `files` is the document's root folder
 * (spec §8.6). An imported document's own files too, to DOCUMENT_FILES_MAX in all. Each `from` resolves from the file
 * it is written in and never leaves the project (resolvePath); a file that can't be read is left out, and the
 * processor reports it and shows its fallback, as before. A frontmatter CompMD can't read gives nothing more.
 */
export async function withDocumentFiles<R extends { path: string; files: Record<string, string> }>(
  compmd: Pick<CompmdModule, 'frontmatterOf'>,
  request: R,
  read: (path: string) => Promise<string | null>,
): Promise<R> {
  const files = { ...request.files };
  const tried = new Set(Object.keys(files));
  const documents = [request.path];
  for (let next = documents.shift(); next !== undefined; next = documents.shift()) {
    let named: FrontmatterSources;
    try {
      named = compmd.frontmatterOf({ ...request, files, path: next });
    } catch {
      continue;
    }
    const sources = [...named.data, ...(named.settings.import ?? [])].map((s) => s.from).filter(projectSource);
    for (const from of sources) {
      const file = resolvePath(from, next);
      if (!file || tried.has(file)) continue;
      if (tried.size - 1 >= DOCUMENT_FILES_MAX) return { ...request, files };
      tried.add(file);
      const text = await read(file);
      if (text === null) continue;
      files[file] = text;
      if (/\.md$/i.test(file)) documents.push(file);
    }
  }
  return { ...request, files };
}

/** A remote source's copy, as the page fetched it (@compmd/processor's `RemoteResponse`): its `Content-Type` decides the
 * format, else the URL's extension */
export interface RemoteCopy {
  text: string;
  contentType?: string | null;
}

/** The most remote sources a document is given, and the largest copy of one: a document from a project is anyone's
 * who can commit to it, so it can't make the page fetch without end. Past either, the source is left out and CompMD
 * shows its fallback. */
export const REMOTE_SOURCES_MAX = 20;
export const REMOTE_COPY_MAX_BYTES = 10 * 1024 * 1024;

/** How long a copy is used again before it is fetched anew: the page renders a document again on each change, and a
 * copy is kept for the page's life no longer than this */
export const REMOTE_COPY_KEPT_MS = 5 * 60 * 1000;

const remoteCopies = new Map<string, { copy: RemoteCopy; at: number }>();

/**
 * The page's fetch of a remote source (ATM-1101): no cookies or credentials (spec §8.6, documents carry none), no
 * referrer, redirects followed (the copy is the final URL's, as CompMD keys it), at most REMOTE_COPY_MAX_BYTES. The
 * page's `connect-src` lets it reach the web; CompMD's gate decided the origin before it was listed. null when it
 * fails, isn't a success or is too large.
 */
export async function fetchRemote(url: string, fetcher: Fetch = webFetch): Promise<RemoteCopy | null> {
  try {
    const response = await fetcher(url, { credentials: 'omit', referrerPolicy: 'no-referrer', redirect: 'follow' });
    if (!response.ok) return null;
    const length = Number(response.headers.get('content-length') ?? 0);
    if (length > REMOTE_COPY_MAX_BYTES) return null;
    const text = await response.text();
    if (new TextEncoder().encode(text).length > REMOTE_COPY_MAX_BYTES) return null;
    return { text, contentType: response.headers.get('content-type') };
  } catch {
    return null;
  }
}

/**
 * `request` with the remote data its document reads (`md.data`'s `from: https://…`, ATM-1101): CompMD's processor
 * fetches nothing, so the page asks it what the render needs (`sources`), fetches each URL with `fetchRemote` and
 * gives the copies back as the request's `remote`, as @compmd/processor's README has a host do. Which origins are
 * listed is CompMD's gate (`allowedOrigins`, from compmd.config.json's `origins`); a disallowed one is never fetched.
 * A source that fails is left out: its data is its `fallback`, or null. A copy fetched less than
 * REMOTE_COPY_KEPT_MS ago is used again. A request CompMD can't read gives nothing more.
 */
export async function withRemoteData<R>(
  compmd: Pick<CompmdModule, 'sources'>,
  request: R,
  fetcher: (url: string) => Promise<RemoteCopy | null> = fetchRemote,
  now: () => number = Date.now,
): Promise<R> {
  let urls: readonly string[];
  try {
    urls = compmd.sources(request).remote;
  } catch {
    return request;
  }
  if (!urls.length) return request;
  const remote: Record<string, RemoteCopy> = {};
  for (const url of urls.slice(0, REMOTE_SOURCES_MAX)) {
    const kept = remoteCopies.get(url);
    if (kept && now() - kept.at < REMOTE_COPY_KEPT_MS) {
      remote[url] = kept.copy;
      continue;
    }
    const copy = await fetcher(url);
    if (!copy) continue;
    remoteCopies.set(url, { copy, at: now() });
    remote[url] = copy;
  }
  return { ...request, remote };
}

/** Forget every remote copy (tests) */
export function forgetRemoteCopies() {
  remoteCopies.clear();
}

/** What the served module gives (dashboard/compmd/entry.ts) */
export interface CompmdModule {
  init(): Promise<unknown>;
  /** What a render needs that the page fetches (@compmd/processor's `sources`): `remote`, its remote data's URLs, each
   * once, those of origins CompMD's gate allows */
  sources(request: unknown): { remote: readonly string[] };
  /** What a document's frontmatter names (@compmd/processor's `frontmatterOf`, given a request) */
  frontmatterOf(request: unknown): FrontmatterSources;
  OpenDocument: new (request: ReturnType<typeof compmdRequest> | ReturnType<typeof documentRequest>) => {
    readonly expanded: unknown;
    readonly components: readonly unknown[];
    free(): void;
  };
  request: BaseRequest;
  /** The registries a document's other packs come from, with who fetches and the size cap; none without registries */
  registry?: Record<string, unknown>;
  resolvePacks(request: unknown, options: Record<string, unknown>): Promise<PackResolution>;
  defaultCache(): unknown;
  /** No `origin`: the bundle is built for a host that gives it (`out`), the page or CompMD's plugin */
  sandbox: { origin?: string; frames: string; trusted?: Readonly<Record<string, unknown>>; modules: ModuleSource };
  createSandbox(options: {
    origin?: string;
    frames: string;
    trusted?: Readonly<Record<string, unknown>>;
    modules: ModuleSource;
    page: 'host';
  }): {
    open(
      container: HTMLElement,
      options: { components: readonly unknown[] } & Partial<ViewFolder>,
    ): {
      render(tree: unknown): void;
      scheme(): void;
      /** Each line of the text that draws something, with its boxes, from the container's top left (CompMD 0.5.0) */
      lines(from?: number): AsyncGenerator<DrawnLine>;
      /** Each code line named at least that tall, by its line in the text, in CSS pixels, through later renders until the
       * next call (CompMD 0.8.0): a diff's two sides kept level (ATM-616) */
      lineHeights(heights: ReadonlyMap<number, number>): void;
      /** A component shows its fallback, and why (`@compmd/sandbox`'s `ViewEvents.error`); `failed` and `missing`
       * draw nothing at all */
      on(
        type: 'error',
        listener: (event: {
          component: string;
          reason: 'missing' | 'threw' | 'failed' | 'not-here';
          message: string;
        }) => void,
      ): void;
      /** `layout`: what the page shows may have moved, so its lines may have (CompMD 0.5.0) */
      on(type: 'rendered' | 'layout', listener: (event: unknown) => void): void;
      destroy(): void;
    };
  };
}

/** What the processor is given for a text: a project's document's request (`path`), else a text's */
export function textRequest(compmd: CompmdModule, text: string, task?: Task, path?: string, origins = false) {
  return path
    ? documentRequest(compmd.request, path, text)
    : compmdRequest(compmd.request, text, task, undefined, undefined, origins);
}

/**
 * A text's request (textRequest) with everything its frontmatter names, so whatever processes the text gets the same
 * document (the page that draws it, and a rendered diff that asks which blocks it has): the project's files it reads
 * (withDocumentFiles, with `readText`; none without it), the packs atm doesn't bundle (withRegistryPacks) and its remote
 * data (withRemoteData). A text that isn't a file's and has no frontmatter of its own names nothing: nearly all task
 * text, so it skips the second pass resolving takes (ATM-1102; a review renders hundreds of them).
 */
export async function completeRequest(
  compmd: CompmdModule,
  text: string,
  {
    task,
    path,
    origins = false,
    readText,
  }: { task?: Task; path?: string; origins?: boolean; readText?: (path: string) => Promise<string | null> } = {},
): Promise<ReturnType<typeof textRequest>> {
  const asked = textRequest(compmd, text, task, path, origins);
  if (path === undefined && !ownFrontmatter(text)) return asked;
  const withFiles = readText ? await withDocumentFiles(compmd, asked, readText) : asked;
  return withRemoteData(compmd, await withRegistryPacks(compmd, withFiles));
}

/** A text processed: its expanded tree, tied to the project (projectTree), and every component it names, as the
 * processor gives them: the sandbox runs each at its trust level. `request`: the text's, with its registry packs
 * already fetched (withRegistryPacks) */
export function processText(
  compmd: CompmdModule,
  text: string,
  task?: Task,
  path?: string,
  links: ProjectLinks = {},
  origins = false,
  request: ReturnType<typeof textRequest> = textRequest(compmd, text, task, path, origins),
) {
  const document = new compmd.OpenDocument(request);
  try {
    return { tree: projectTree(document.expanded, links), components: document.components };
  } finally {
    document.free();
  }
}

let loading: Promise<CompmdModule> | null = null;

/**
 * CompMD, loaded once per page, the first time task text renders, and kept (§2). A dynamic import() of the served
 * module, not a fetch: the browser loads it as a script, which the page's CSP allows from the asset folder only, and
 * the module's own glue fetches its WebAssembly beside it. A failure is kept too: the page shows task text as written
 * until it is reloaded (R2).
 */
export function loadCompmd(importer: (url: string) => Promise<unknown> = (url) => import(/* @vite-ignore */ url)) {
  // Where the bundle is, as a host that serves it writes it on the page (@compmd/sandbox's README): CompMD's plugin
  // does in the app; under atm serve, its asset folder. The runtime reads it as it loads, for the registry proxy
  // (`compmd/registry/`, ATM-897) as for the frames
  if (!inApp) (globalThis as { __COMPMD__?: { origin: string } }).__COMPMD__ ??= { origin: compmdAssetUrl('compmd/') };
  loading ??= importer(compmdAssetUrl('compmd.js')).then(async (module) => {
    const compmd = module as CompmdModule;
    await compmd.init();
    return compmd;
  });
  return loading;
}

/** Forget the loaded module (tests) */
export function resetCompmd() {
  loading = null;
}

/** What a destination is for, as `@compmd/render` asks its resolver (CompMD 0.18.0) */
export type DestinationKind = 'link' | 'image' | 'font' | 'file';

/** A view's document's folder, as the sandbox's `open()` takes it (CompMD 0.18.0): the address each relative
 * destination of the document stands for, and, where the page can't load that address, its file */
export interface ViewFolder {
  resolve: (destination: string, kind: DestinationKind) => string;
  files?: (url: string, kind: Exclude<DestinationKind, 'link'>) => Promise<Blob | undefined>;
}

/** An address that loads nothing: a relative image outside the project shows its alt text */
export const NOWHERE = 'data:,';

/**
 * The folder of a project's text (ATM-898, docs/compmd-viewer-design.md V5): its relative images, fonts and files,
 * resolved from the document's folder (`from`, its path; the project's root without one), load from `fileUrl`, the
 * project file's address (the files route, at the working copy or a review's revision); a destination leaving the
 * project, or one `fileUrl` has no address for, loads nothing. A relative link stays as written: projectTree made the
 * project's documents viewer links. CompMD never asks it about a fragment, an address with a scheme or a pack's own
 * file.
 */
export function documentFolder(fileUrl: (path: string) => string | null, from?: string): ViewFolder {
  return {
    resolve: (destination, kind) => {
      if (kind === 'link') return destination;
      const path = resolvePath(destination, from);
      return (path && fileUrl(path)) || NOWHERE;
    },
  };
}

/** How a project's text links the project (projectTree) */
export interface ProjectLinks {
  docLink?: (url: string) => string | null;
  /** A task key written in the text (ATM-593: `ATM-12`, `LFB-5`): whether it names a task the page knows, which then
   * links to it (`#task=<key>`); a key naming nothing stays text */
  taskKnown?: (key: string) => boolean;
}

/** What task keys in a text link to (ATM-593): which ones name a task, and what opening one does */
export interface TaskLinks {
  known: (key: string) => boolean;
  open: (key: string, newTab: boolean) => void;
}

/** A task key as people write one: a project's key, a dash, a number (`ATM-12`; `~ATM-12` as an older atm printed it,
 * before ADR-009; `T-7`, an ID from before task keys); whether it names a task is `taskKnown`'s to say */
const TASK_KEY = /~?\b[A-Z][A-Z0-9]{0,9}-\d+\b/g;

/** The link a task key in a text is made (ATM-593), and the key back from one */
export const taskHref = (key: string) => `#task=${encodeURIComponent(key)}`;
export function taskOfHref(href: string): string | null {
  return href.startsWith('#task=') ? safeDecode(href.slice('#task='.length)) || null : null;
}

/** A node of CompMD's expanded tree, as far as projectTree reads it (mdast's fields) */
interface TreeNode {
  type: string;
  url?: string;
  alt?: string | null;
  identifier?: string;
  value?: unknown;
  children?: TreeNode[];
  /** Where it is in the source: a document's tree has it (T-406), task text's hasn't */
  origin?: { start?: { line?: number }; end?: { line?: number; column?: number } };
}

/** A top-level block of a document (a paragraph, a list, a table, a diagram): the source lines it spans */
export interface Block {
  from: number;
  to: number;
}

/** What a block's lines are, if the tree says (its `origin`; a block ending with a newline ends on the line before) */
const spanOf = (node: TreeNode): Block | null => {
  const from = node.origin?.start?.line;
  if (typeof from !== 'number') return null;
  const end = node.origin?.end;
  let to = typeof end?.line === 'number' && end.line >= from ? end.line : from;
  // An end at the very start of a line (a list takes its last newline) is the end of the line before
  if (to > from && (end?.column === 0 || end?.column === 1)) to -= 1;
  return { from, to };
};

/** A document's top-level blocks, in order, from its expanded tree (ATM-591: the rendered diff folds whole blocks).
 * Definitions render nothing, so they aren't blocks */
export function topBlocks<T>(tree: T): Block[] {
  const root = tree as TreeNode;
  return (root.children ?? [])
    .filter((n) => n.type !== 'definition' && n.type !== 'footnoteDefinition' && n.type !== 'yaml')
    .map(spanOf)
    .filter((b): b is Block => b !== null);
}

/** The tree with only the top-level blocks that reach into `from`–`to` (ATM-591: a rendered diff's segment), and every
 * definition, so a reference, an image's or a footnote's, still finds what it names wherever it is in the document */
export function blocksIn<T>(tree: T, [from, to]: readonly [number, number]): T {
  const root = tree as TreeNode;
  const kept = (root.children ?? []).filter((n) => {
    if (n.type === 'definition' || n.type === 'footnoteDefinition' || n.type === 'yaml') return true;
    const span = spanOf(n);
    return !!span && span.to >= from && span.from <= to;
  });
  return { ...root, children: kept } as T;
}

const XLINK = 'http://www.w3.org/1999/xlink';
/** What a click on rendered text follows (ATM-676, audit D4): HTML's `a` and `area`, and an SVG `a` (a diagram's),
 * by `href` or the older `xlink:href` */
export const LINK_SELECTOR = 'a[href], area[href], a[*|href]';
/** A link's address, trimmed; '' when it has none */
export function hrefOf(link: Element): string {
  return (link.getAttribute('href') ?? link.getAttributeNS(XLINK, 'href') ?? '').trim();
}
/** The link a click on `target` is on, or null */
export function linkAt(target: EventTarget | null): Element | null {
  return target instanceof Element ? target.closest(LINK_SELECTOR) : null;
}
/** `text` percent-decoded, or null when it isn't valid (`%E0`): decodeURIComponent throws there (ATM-676, audit D9) */
export function safeDecode(text: string): string | null {
  try {
    return decodeURIComponent(text);
  } catch {
    return null;
  }
}

/**
 * The expanded tree tied to the project, for a project's text (task text, a document in the viewer;
 * docs/compmd-viewer-design.md): `docLink` gives a relative link's viewer link (`#doc=…`), which opens the
 * document viewer (V1a–V1c); `taskKnown` makes a task key a link to its task (ATM-593). Null from either: the node as
 * CompMD gave it. A relative image is the view's to resolve (documentFolder, ATM-898). Nothing else changes: what the
 * text may show and run is CompMD's to say.
 */
export function projectTree<T>(tree: T, { docLink, taskKnown }: ProjectLinks = {}): T {
  const root = tree as TreeNode;
  /** A text's task keys that name a task the page knows, as links to it; the rest as it was (ATM-593) */
  const withKeys = (node: TreeNode): TreeNode[] => {
    const text = String(node.value ?? '');
    if (!taskKnown || !TASK_KEY.test(text)) return [node];
    TASK_KEY.lastIndex = 0;
    const parts: TreeNode[] = [];
    let at = 0;
    for (const match of text.matchAll(TASK_KEY)) {
      const key = match[0];
      if (!taskKnown(key)) continue;
      if (match.index > at) parts.push({ type: 'text', value: text.slice(at, match.index) });
      parts.push({ type: 'link', url: taskHref(key), children: [{ type: 'text', value: key }] });
      at = match.index + key.length;
    }
    if (!parts.length) return [node];
    if (at < text.length) parts.push({ type: 'text', value: text.slice(at) });
    return parts;
  };
  /** `inLink`: inside a link already, where a key stays text */
  const visit = (node: TreeNode, inLink = false): TreeNode[] => {
    switch (node.type) {
      case 'text':
        return inLink ? [node] : withKeys(node);
      case 'link': {
        const inside = (node.children ?? []).flatMap((c) => visit(c, true));
        const viewer = docLink?.(node.url ?? '');
        return [{ ...node, ...(viewer ? { url: viewer } : {}), children: inside }];
      }
    }
    return node.children ? [{ ...node, children: node.children.flatMap((c) => visit(c, inLink)) }] : [node];
  };
  return { ...root, children: (root.children ?? []).flatMap((c) => visit(c)) } as T;
}

/** The address of a web link to this dashboard itself (one of its pages on this server, T-429, or an old `#…` link to
 * it: a project, a task or a document linked by its URL), which the dashboard follows in place; null for any other
 * link */
export function dashboardAddress(href: string, page: string = location.href): string | null {
  let url: URL;
  let here: URL;
  try {
    url = new URL(href.trim());
    here = new URL(page);
  } catch {
    return null;
  }
  // The page's own scheme and host (ATM-788): http(s) under atm serve, and the app's page on its own, tauri://localhost
  // on macOS (http://tauri.localhost on Windows), whose `origin` WebKit makes opaque, so they are compared, not it
  if (!/^(https?|tauri):$/.test(url.protocol) || url.protocol !== here.protocol || url.host !== here.host) return null;
  return isPagePath(url.pathname) ? addressOf(url) : null;
}

/**
 * The links CompMD rendered in `root` (which links it renders is CompMD's to say) that lead out of the dashboard open
 * in a new tab, without access to this page; `#` links and links to the dashboard itself stay, to open here.
 */
export function externalLinks(root: ParentNode) {
  // An image map's area and a diagram's SVG link too (ATM-676)
  for (const a of root.querySelectorAll(LINK_SELECTOR)) {
    const href = hrefOf(a);
    if (href.startsWith('#') || dashboardAddress(href) !== null) continue;
    a.setAttribute('target', '_blank');
    a.setAttribute('rel', 'noopener noreferrer');
  }
}
