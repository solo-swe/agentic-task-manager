// Hand-written fakes of what the dashboard's logic reads of the browser (ATM-918): its storages, the page's location
// and its history. The unit tests run in Node, where there is no browser; `node-browser.ts` puts these where the
// browser's own would be, so a module that reads `localStorage` or moves through `history` is tested against them.

/** The browser's `localStorage` or `sessionStorage`: strings by key, in memory */
export class MemoryStorage implements Storage {
  #items = new Map<string, string>();

  get length(): number {
    return this.#items.size;
  }

  clear(): void {
    this.#items.clear();
  }

  getItem(key: string): string | null {
    return this.#items.get(key) ?? null;
  }

  key(index: number): string | null {
    return [...this.#items.keys()][index] ?? null;
  }

  removeItem(key: string): void {
    this.#items.delete(key);
  }

  setItem(key: string, value: string): void {
    this.#items.set(key, String(value));
  }
}

/** A page's `document` as far as the dashboard's logic reads it: the `<meta name>` tags the server and the build stamp
 * in (the session token, the version, the build ID). `meta` sets one (null takes it out); install it with
 * `vi.stubGlobal('document', page)` */
export class FakeDocument {
  #meta = new Map<string, string>();

  meta(name: string, content: string | null): this {
    if (content === null) this.#meta.delete(name);
    else this.#meta.set(name, content);
    return this;
  }

  querySelector(selector: string): { content: string } | null {
    const name = /^meta\[name="([^"]+)"\]$/.exec(selector)?.[1];
    const content = name === undefined ? undefined : this.#meta.get(name);
    return content === undefined ? null : { content };
  }
}

/** One entry of a page's history: its address and the state written with it */
interface PageEntry {
  url: URL;
  state: unknown;
}

/** The parts of an address a `location` shows, each read from the entry shown */
const LOCATION_PARTS = [
  'href',
  'origin',
  'protocol',
  'host',
  'hostname',
  'port',
  'pathname',
  'search',
  'hash',
] as const;

type FakeLocation = Pick<Location, (typeof LOCATION_PARTS)[number] | 'reload'>;

type FakeHistory = Pick<History, 'length' | 'state' | 'pushState' | 'replaceState' | 'go' | 'back' | 'forward'>;

/** A page's history and the location it shows, which every step moves: as the browser's, without a document. A step
 * back or forward is at once (the browser's comes later, with a `popstate`, which nothing here listens for) */
export class FakePage {
  #entries: PageEntry[];
  #at = 0;
  /** How many times the page was asked to reload */
  reloads = 0;

  constructor(start = 'http://localhost:3000/') {
    this.#entries = [{ url: new URL(start), state: null }];
  }

  #current = (): PageEntry => this.#entries[this.#at];

  #resolve = (url?: string | URL | null): URL => new URL(url ?? this.#current().url, this.#current().url);

  /** What the page's `location` shows */
  readonly location: FakeLocation = Object.defineProperties(
    {
      reload: () => {
        this.reloads += 1;
      },
      toString: () => this.#current().url.href,
    },
    Object.fromEntries(
      LOCATION_PARTS.map((part) => [part, { get: () => this.#current().url[part], enumerable: true }]),
    ),
  ) as unknown as FakeLocation;

  #go = (delta = 0) => {
    this.#at = Math.min(Math.max(this.#at + delta, 0), this.#entries.length - 1);
  };

  /** The page's `history` */
  readonly history: FakeHistory = Object.defineProperties(
    {
      pushState: (state: unknown, _unused: string, url?: string | URL | null) => {
        this.#entries = [...this.#entries.slice(0, this.#at + 1), { url: this.#resolve(url), state }];
        this.#at = this.#entries.length - 1;
      },
      replaceState: (state: unknown, _unused: string, url?: string | URL | null) => {
        this.#entries[this.#at] = { url: this.#resolve(url), state };
      },
      go: (delta?: number) => this.#go(delta),
      back: () => this.#go(-1),
      forward: () => this.#go(1),
    },
    {
      length: { get: () => this.#entries.length, enumerable: true },
      state: { get: () => this.#current().state, enumerable: true },
    },
  ) as unknown as FakeHistory;
}
