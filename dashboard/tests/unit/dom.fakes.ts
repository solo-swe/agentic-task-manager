// A page's nodes, faked for unit tests in Node (ATM-918): elements and text nodes in a tree, with what modules walk
// them with (a tree walker over the text, ranges). Only what the units read: a test that needs the browser's real
// layout or events is an integration test.

/** A text node */
export class FakeText {
  parentElement: FakeElement | null = null;
  constructor(public data: string) {}
  get ownerDocument(): FakeTreeDocument | null {
    return this.parentElement?.ownerDocument ?? null;
  }
}

/** An element: its tag (upper case, as the browser has it) and children */
export class FakeElement {
  parentElement: FakeElement | null = null;
  readonly children: (FakeElement | FakeText)[] = [];
  constructor(
    public tagName: string,
    public ownerDocument: FakeTreeDocument,
  ) {}
}

/** A range over the tree's text nodes: where it starts and ends, and the text between */
export class FakeRange {
  start: [FakeText, number] | null = null;
  end: [FakeText, number] | null = null;
  constructor(private readonly doc: FakeTreeDocument) {}
  setStart(node: FakeText, offset: number) {
    this.start = [node, offset];
  }
  setEnd(node: FakeText, offset: number) {
    this.end = [node, offset];
  }
  toString(): string {
    if (!this.start || !this.end) return '';
    const texts = this.doc.texts();
    const [from, fromOffset] = this.start;
    const [to, toOffset] = this.end;
    const first = texts.indexOf(from);
    const last = texts.indexOf(to);
    if (first === last) return from.data.slice(fromOffset, toOffset);
    const middle = texts.slice(first + 1, last).map((t) => t.data);
    return [from.data.slice(fromOffset), ...middle, to.data.slice(0, toOffset)].join('');
  }
}

/** The document the tree belongs to: it makes elements, walks the text nodes in order, makes ranges */
export class FakeTreeDocument {
  root: FakeElement | null = null;

  /** `tag` holding `children`: strings are text nodes */
  el(tag: string, ...children: (FakeElement | FakeText | string)[]): FakeElement {
    const element = new FakeElement(tag.toUpperCase(), this);
    for (const child of children) {
      const node = typeof child === 'string' ? new FakeText(child) : child;
      node.parentElement = element;
      element.children.push(node);
    }
    return element;
  }

  /** Every text node under the root, in document order */
  texts(root: FakeElement | null = this.root): FakeText[] {
    if (!root) return [];
    return root.children.flatMap((child) => (child instanceof FakeText ? [child] : this.texts(child)));
  }

  /** The text nodes under `root` one at a time (the only walk the units ask for: NodeFilter.SHOW_TEXT) */
  createTreeWalker(root: FakeElement) {
    const texts = this.texts(root);
    let i = 0;
    return { nextNode: () => texts[i++] ?? null };
  }

  createRange(): FakeRange {
    return new FakeRange(this);
  }
}

/** An element with attributes (a link CompMD drew, what a click landed on): `xlink:href` is the attribute in the
 * xlink namespace; `closest` answers the link it is in (itself by default, or `within`), and keeps the selector asked */
export class FakeLink {
  readonly attributes: Map<string, string>;
  closestAsked: string | null = null;
  constructor(
    attributes: Record<string, string> = {},
    private readonly within: FakeLink | null | 'self' = 'self',
  ) {
    this.attributes = new Map(Object.entries(attributes));
  }
  getAttribute(name: string): string | null {
    return this.attributes.get(name) ?? null;
  }
  getAttributeNS(namespace: string, name: string): string | null {
    return namespace === 'http://www.w3.org/1999/xlink' ? (this.attributes.get(`xlink:${name}`) ?? null) : null;
  }
  setAttribute(name: string, value: string) {
    this.attributes.set(name, value);
  }
  hasAttribute(name: string): boolean {
    return this.attributes.has(name);
  }
  closest(selector: string): FakeLink | null {
    this.closestAsked = selector;
    return this.within === 'self' ? this : this.within;
  }
}

type Make = FakeTreeDocument['el'];

/** The tree `build` makes with `el(tag, ...children)` (strings are text nodes), its root in a document of its own */
export function fakeTree(build: (el: Make) => FakeElement): FakeElement {
  const doc = new FakeTreeDocument();
  const root = build(doc.el.bind(doc));
  doc.root = root;
  return root;
}
