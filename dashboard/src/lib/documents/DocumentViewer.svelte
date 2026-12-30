<script lang="ts">
  import { untrack, type Snippet } from 'svelte';
  import { inApp, type Validators } from '../api/http';
  import { printWindow } from '../api/shell';
  import {
    clampGeometry,
    defaultGeometry,
    documentTitle,
    findTextFragment,
    isGeometry,
    parseTextFragment,
    pathToCopy,
    VIEWER_NARROW,
    type DocumentError,
    type DocumentRef,
    type ViewerGeometry,
  } from '../documents';
  import type { ProjectDocument } from '$generated/api';
  import { getPref, setPref } from '../prefs';
  import { slug, type DrawnLine, type GutterRow } from '../compmd';
  import { compactAt } from '../scroll';
  import { latest } from '../latest';
  import { textOf, type DocumentRefresh, type DocumentSource } from './source';
  import DocumentPage from './DocumentPage.svelte';
  import { printDocument } from './print';
  import Icon from '../ui/Icon.svelte';
  import FindBar from '../ui/FindBar.svelte';
  import { findAll, markMatches, stepped } from '../find';
  import {
    clampZoom,
    fitZoom,
    storedFit,
    storeFit,
    storedZoom,
    storeZoom,
    zoomIn,
    zoomKey,
    zoomOut,
    ZOOM_MAX,
    ZOOM_MIN,
    type ZoomFit,
    type ZoomViewer,
  } from '../zoom';

  let {
    source,
    ref,
    refresh,
    docStyle = 'auto',
    page = false,
    pageHref = null,
    onback,
    onclose,
    onopen,
    onopenpage,
    titleHost,
  }: {
    source: DocumentSource | null;
    ref: DocumentRef | null;
    refresh: DocumentRefresh;
    docStyle?: string;
    page?: boolean;
    pageHref?: string | null;
    onback: () => void;
    onclose: () => void;
    onopen: (ref: DocumentRef) => void;
    onopenpage?: (e: MouseEvent) => void;
    titleHost?: Snippet<[Snippet]>;
  } = $props();

  const open = $derived(ref !== null && source !== null);

  let doc = $state.raw<ProjectDocument | null>(null);
  let error = $state<{ kind: DocumentError; message: string } | null>(null);
  let loading = $state(false);
  let validators: Validators | undefined;
  let shownKey = '';
  const keyOf = (from: DocumentSource | null, path: string | undefined) => `${from?.id}\u0000${path}`;
  const loads = latest(() => keyOf(source, ref?.path));

  async function load(key: string, from: DocumentSource, path: string, poll: boolean) {
    askedAt = Date.now();
    const ask = loads.ask();
    const result = await from.load(path, poll ? validators : undefined).finally(() => ask.done());
    if (!ask.current(key)) return;
    loading = false;
    if (result.unchanged) return;
    if ('error' in result) {
      if (!poll || !doc || result.error !== 'failed') {
        doc = null;
        error = { kind: result.error, message: result.message };
      }
      return;
    }
    validators = result.validators;
    error = null;
    if (poll && doc && JSON.stringify(doc) === JSON.stringify(result.document)) return;
    doc = result.document;
  }

  $effect(() => {
    if (!open || !ref || !source) return;
    const key = keyOf(source, ref.path);
    if (key === shownKey) return;
    shownKey = key;
    doc = null;
    error = null;
    validators = undefined;
    loading = true;
    void load(key, source, ref.path, false);
  });

  $effect(() => {
    if (!open) shownKey = '';
  });

  $effect(() => {
    const every = refresh.every;
    if (!open || !ref || !source || every === null) return;
    const key = keyOf(source, ref.path);
    const from = source;
    const path = ref.path;
    const timer = setInterval(() => void load(key, from, path, true), every * 1000);
    return () => clearInterval(timer);
  });

  let askedAt = 0;
  $effect(() => {
    const at = refresh.reloadedAt;
    if (!at || !open || !ref || !source || at <= askedAt) return;
    void load(keyOf(source, ref.path), source, ref.path, true);
  });

  let drawnTitle = $state<{ path: string; text: string } | null>(null);
  const title = $derived(
    doc ? (drawnTitle?.path === doc.path ? drawnTitle.text : documentTitle(doc)) : (ref?.path.split('/').pop() ?? ''),
  );
  const repoFile = $derived(doc && ref && source ? source.repositoryLink(doc, ref) : null);

  const imageUrl = (path: string): string | null => source?.imageUrl(path) ?? null;

  const readText = async (path: string): Promise<string | null> => (source ? textOf(source, path) : null);

  let pageEl = $state<HTMLElement>();
  let lineLayout = $state<{ top: number; lineHeight: number; fontSize: number } | null>(null);
  let rows = $state.raw<GutterRow[]>([]);
  let drawnLines = $state.raw<DrawnLine[]>([]);

  function placedOn(placed: { drawn: DrawnLine[]; rows: GutterRow[] }) {
    if (doc?.kind !== 'markdown') return;
    if (JSON.stringify(placed.drawn) !== JSON.stringify(drawnLines)) drawnLines = placed.drawn;
    if (JSON.stringify(placed.rows) !== JSON.stringify(rows)) rows = placed.rows;
    scrollToMarkedRows();
  }

  const inLink = (from: number, to: number) => !!ref?.lines && from <= ref.lines[1] && to >= ref.lines[0];
  const markedRows = $derived(ref?.lines ? rows.filter((r) => inLink(r.from, r.to)) : []);
  const markedRects = $derived(
    ref?.lines ? drawnLines.filter((l) => inLink(l.line, l.line)).flatMap((l) => l.rects) : [],
  );

  const docPath = $derived(ref?.path);
  $effect(() => {
    void docPath;
    untrack(() => {
      rows = [];
      drawnLines = [];
    });
  });
  $effect(() => {
    if (markedRows.length) untrack(scrollToMarkedRows);
  });

  function scrollToMarkedRows() {
    if (!ref?.lines || !pageEl || !markedRows.length) return;
    const key = `${ref.path}:${ref.lines.join('-')}`;
    if (key === scrolledTo) return;
    scrolledTo = key;
    const body = pageEl.closest('.doc-body');
    body?.scrollTo({ top: Math.max(0, pageTopIn(body) + markedRows[0].top * (zoom / 100) - 48) });
  }
  let scrolledTo = '';

  function scrollToHeading() {
    if (!ref?.heading || !pageEl) return;
    const key = `${ref.path}#${ref.heading}`;
    if (key === scrolledTo) return;
    const wanted = ref.heading;
    const heading = [...pageEl.querySelectorAll<HTMLElement>('.compmd-page :is(h1, h2, h3, h4, h5, h6)')].find(
      (h) => slug(h.textContent ?? '') === wanted,
    );
    if (!heading) return;
    scrolledTo = key;
    const body = pageEl.closest('.doc-body');
    body?.scrollTo({
      top: Math.max(0, heading.getBoundingClientRect().top - body.getBoundingClientRect().top + body.scrollTop - 16),
    });
  }

  let fragmentMissing = $state(false);
  const FRAGMENT_HIGHLIGHT = 'atm-doc-fragment';
  function showTextFragment() {
    if (!ref?.text || !pageEl) return;
    const key = `${ref.path}#${ref.text}`;
    if (key === scrolledTo) return;
    const page = pageEl.querySelector('.compmd-page');
    if (!page || pageEl.querySelector('.compmd')?.getAttribute('data-compmd') !== 'ready') return;
    scrolledTo = key;
    const range = parseTextFragment(ref.text)
      .map((d) => findTextFragment(page, d))
      .find((r): r is Range => r !== null);
    fragmentMissing = !range;
    if (!range) return;
    if (typeof CSS !== 'undefined' && 'highlights' in CSS) CSS.highlights.set(FRAGMENT_HIGHLIGHT, new Highlight(range));
    const body = pageEl.closest('.doc-body');
    const box = range.getBoundingClientRect();
    if (body) body.scrollTo({ top: Math.max(0, box.top - body.getBoundingClientRect().top + body.scrollTop - 64) });
  }
  function clearTextFragment() {
    if (typeof CSS !== 'undefined' && 'highlights' in CSS) CSS.highlights.delete(FRAGMENT_HIGHLIGHT);
  }
  $effect(() => {
    if (!ref?.text) {
      clearTextFragment();
      fragmentMissing = false;
    }
  });

  type TocEntry = { level: number; text: string; el: HTMLElement };
  let toc = $state.raw<TocEntry[]>([]);
  let tocOpen = $state(false);
  let tocCurrent = $state(-1);
  let tocEl = $state<HTMLElement>();

  function readHeadings() {
    if (!pageEl || doc?.kind !== 'markdown') {
      if (toc.length) toc = [];
      return;
    }
    const first = pageEl.querySelector<HTMLElement>('.compmd-page :is(h1, h2, h3, h4, h5, h6)');
    const text = (first?.textContent ?? '').trim();
    if (doc && text && (drawnTitle?.path !== doc.path || drawnTitle.text !== text)) {
      drawnTitle = { path: doc.path, text };
      source?.drewTitle?.(doc.path, text);
    }
    const next = [...pageEl.querySelectorAll<HTMLElement>('.compmd-page :is(h1, h2, h3)')]
      .map((el) => ({ level: Number(el.tagName[1]), text: (el.textContent ?? '').trim(), el }))
      .filter((h) => h.text);
    if (next.length !== toc.length || next.some((h, i) => h.el !== toc[i].el || h.text !== toc[i].text)) {
      toc = next;
      followSection();
    }
  }

  function followSection() {
    const body = pageEl?.closest('.doc-body');
    if (!body || !toc.length) return;
    const top = body.getBoundingClientRect().top + 72;
    let found = -1;
    toc.forEach((h, i) => {
      if (h.el.getBoundingClientRect().top <= top) found = i;
    });
    tocCurrent = found;
  }

  function goToHeading(i: number) {
    const body = pageEl?.closest('.doc-body');
    const heading = toc[i]?.el;
    if (!body || !heading) return;
    body.scrollTo({
      top: Math.max(0, heading.getBoundingClientRect().top - body.getBoundingClientRect().top + body.scrollTop - 16),
    });
    tocOpen = false;
  }

  function onTocKeys(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    const entries = [...(tocEl?.querySelectorAll<HTMLElement>('.doc-toc-list button') ?? [])];
    if (!entries.length) return;
    e.preventDefault();
    const at = entries.indexOf(document.activeElement as HTMLElement);
    const next = at < 0 ? 0 : (at + (e.key === 'ArrowDown' ? 1 : -1) + entries.length) % entries.length;
    entries[next].focus();
  }

  function measureLines() {
    readHeadings();
    scrollToHeading();
    showTextFragment();
    const code = pageEl?.querySelector<HTMLElement>('.compmd-page pre > code');
    if (!pageEl || !code || !doc || (doc.kind !== 'code' && doc.kind !== 'text')) {
      lineLayout = null;
      return;
    }
    const style = getComputedStyle(code);
    const lineHeight = parseFloat(style.lineHeight) || parseFloat(style.fontSize) * 1.6;
    const top = (code.getBoundingClientRect().top - pageEl.getBoundingClientRect().top) / (zoom / 100);
    const next = { top, lineHeight, fontSize: parseFloat(style.fontSize) };
    if (JSON.stringify(next) !== JSON.stringify(lineLayout)) lineLayout = next;
    scrollToLines();
  }

  function scrollToLines() {
    if (!ref?.lines || !lineLayout || !pageEl) return;
    const key = `${ref.path}:${ref.lines.join('-')}`;
    if (key === scrolledTo) return;
    scrolledTo = key;
    const body = pageEl.closest('.doc-body');
    if (!body) return;
    const target = pageTopIn(body) + (lineLayout.top + (ref.lines[0] - 1) * lineLayout.lineHeight) * (zoom / 100);
    body.scrollTo({ top: Math.max(0, target - 48) });
  }

  const lineNumbers = $derived(Array.from({ length: doc?.lines ?? 0 }, (_, i) => i + 1));
  const isMarked = (line: number) => !!ref?.lines && line >= ref.lines[0] && line <= ref.lines[1];

  $effect(() => {
    const el = pageEl;
    if (!el || !doc) return;
    measureLines();
    const resize = new ResizeObserver(measureLines);
    resize.observe(el);
    const rendered = new MutationObserver(measureLines);
    rendered.observe(el, { childList: true, subtree: true, attributes: true, attributeFilter: ['data-compmd'] });
    return () => {
      resize.disconnect();
      rendered.disconnect();
    };
  });

  let scrolled = $state(false);
  $effect(() => {
    if (ref?.path) scrolled = false;
  });

  let copied = $state(false);
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;
  async function copyPath() {
    if (!ref) return;
    try {
      await navigator.clipboard.writeText(pathToCopy(ref));
      copied = true;
      clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => (copied = false), 1500);
    } catch (e) {
      console.error('Copying the path failed:', e);
    }
  }

  let width = $state(window.innerWidth);
  let height = $state(window.innerHeight);
  const narrow = $derived(page || width < VIEWER_NARROW);
  const stored = getPref('documentViewer', null);
  let geometry = $state<ViewerGeometry>(
    isGeometry(stored) ? stored : defaultGeometry(window.innerWidth, window.innerHeight),
  );
  const placed = $derived(clampGeometry(geometry, width, height));

  function save() {
    geometry = placed;
    setPref('documentViewer', { ...placed });
  }

  let drag: { kind: 'move' | 'resize'; x: number; y: number; from: ViewerGeometry } | null = null;

  function startDrag(e: PointerEvent, kind: 'move' | 'resize') {
    if (narrow || e.button !== 0) return;
    if (kind === 'move' && (e.target as Element).closest('button, a')) return;
    e.preventDefault();
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    drag = { kind, x: e.clientX, y: e.clientY, from: placed };
  }

  function onDrag(e: PointerEvent) {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    const from = drag.from;
    geometry =
      drag.kind === 'move' ? { ...from, x: from.x + dx, y: from.y + dy } : { ...from, w: from.w + dx, h: from.h + dy };
  }

  function endDrag() {
    if (!drag) return;
    drag = null;
    save();
  }

  const STEP = 16;
  function onKeys(e: KeyboardEvent, resize: boolean) {
    if (narrow) return;
    const delta = { ArrowLeft: [-STEP, 0], ArrowRight: [STEP, 0], ArrowUp: [0, -STEP], ArrowDown: [0, STEP] }[e.key] as
      [number, number] | undefined;
    if (!delta) return;
    e.preventDefault();
    const [dx, dy] = delta;
    geometry =
      resize || e.shiftKey
        ? { ...placed, w: placed.w + dx, h: placed.h + dy }
        : { ...placed, x: placed.x + dx, y: placed.y + dy };
    save();
  }

  let finding = $state(false);
  let findQuery = '';
  let found = $state.raw<Range[]>([]);
  let foundAt = $state(-1);
  function search(query: string) {
    findQuery = query;
    const page = pageEl?.querySelector('.compmd-page');
    found = page && query.trim() ? findAll(page, query) : [];
    foundAt = found.length ? 0 : -1;
    showFound();
  }
  function showFound() {
    markMatches(found, foundAt);
    const range = found[foundAt];
    const body = pageEl?.closest('.doc-body');
    if (!range || !body) return;
    const [box, view] = [range.getBoundingClientRect(), body.getBoundingClientRect()];
    if (box.top >= view.top + 48 && box.bottom <= view.bottom - 16) return;
    body.scrollTo({ top: Math.max(0, box.top - view.top + body.scrollTop - view.height / 3) });
  }
  function stepFound(step: 1 | -1) {
    if (found.some((r) => !r.startContainer.isConnected)) {
      const at = foundAt;
      search(findQuery);
      foundAt = Math.min(at, found.length - 1);
    }
    foundAt = stepped(foundAt, found.length, step);
    showFound();
  }
  function print() {
    const viewer = pageEl?.closest<HTMLElement>('.doc-viewer');
    if (!viewer) return;
    void printDocument(viewer, { root: document.documentElement, view: window, ...(inApp ? { printWindow } : {}) });
  }
  function closeFind() {
    finding = false;
    found = [];
    foundAt = -1;
    markMatches([], -1);
  }
  $effect(() => {
    if (!open) untrack(closeFind);
  });

  function onKeydownCapture(e: KeyboardEvent) {
    if (page && document.querySelector('#detail-overlay.open, [role="dialog"][data-state="open"]')) return;
    if (open && (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      e.stopImmediatePropagation();
      if (finding) document.querySelector<HTMLInputElement>('#find-input')?.select();
      finding = true;
      return;
    }
    const zoomed = open ? zoomKey(e, zoom) : null;
    if (zoomed !== null && !(e.target as Element | null)?.closest?.('input, textarea') && zoomFocused()) {
      e.preventDefault();
      e.stopImmediatePropagation();
      setZoom(zoomed);
      return;
    }
    if (!open || e.key !== 'Escape') return;
    e.stopImmediatePropagation();
    e.preventDefault();
    if (finding) {
      closeFind();
      return;
    }
    if (tocOpen) {
      tocOpen = false;
      return;
    }
    if (!page) onback();
  }

  const zoomViewer = $derived<ZoomViewer>(page ? 'page' : 'panel');
  let ownZoom = $state(untrack(() => storedZoom(page ? 'page' : 'panel')));
  let fit = $state<ZoomFit | null>(untrack(() => storedFit(page ? 'page' : 'panel')));
  let room = $state({ width: 0, height: 0 });
  let natural = $state({ width: 0, height: 0 });
  const zoom = $derived(fit ? fitZoom(fit, room, natural) : ownZoom);
  const scaled = $derived(zoom !== 100 && natural.width > 0);
  function setZoom(level: number) {
    ownZoom = clampZoom(level);
    fit = null;
    storeZoom(zoomViewer, ownZoom);
    storeFit(zoomViewer, null);
  }
  function setFit(next: ZoomFit) {
    fit = fit === next ? null : next;
    if (!fit) ownZoom = clampZoom(zoom);
    storeFit(zoomViewer, fit);
    storeZoom(zoomViewer, ownZoom);
  }
  let bodyEl = $state<HTMLElement>();
  $effect(() => {
    const el = bodyEl;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const measure = () => {
      const style = getComputedStyle(el);
      const pad = (a: string, b: string) =>
        parseFloat(style.getPropertyValue(a)) + parseFloat(style.getPropertyValue(b));
      const next = {
        width: Math.max(0, el.clientWidth - pad('padding-left', 'padding-right')),
        height: Math.max(0, el.clientHeight - pad('padding-top', 'padding-bottom')),
      };
      if (next.width !== room.width || next.height !== room.height) room = next;
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  });
  $effect(() => {
    const el = pageEl;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const measure = () => {
      const max = parseFloat(getComputedStyle(el).maxWidth);
      const roomy = Number.isFinite(max) ? Math.min(max, room.width) : room.width;
      const width = el.dataset.kind === 'markdown' ? el.offsetWidth : roomy;
      const next = { width, height: el.offsetHeight };
      if (next.width !== natural.width || next.height !== natural.height) natural = next;
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  });
  function pageTopIn(body: Element): number {
    return pageEl ? pageEl.getBoundingClientRect().top - body.getBoundingClientRect().top + body.scrollTop : 0;
  }
  let panning: { x: number; y: number; left: number; top: number } | null = null;
  function startPan(e: PointerEvent) {
    const body = bodyEl;
    if (!body || e.button !== 0 || (e.target as Element | null)?.closest('.doc-page, .doc-toc, .doc-find, button, a')) {
      return;
    }
    if (body.scrollWidth <= body.clientWidth && body.scrollHeight <= body.clientHeight) return;
    panning = { x: e.clientX, y: e.clientY, left: body.scrollLeft, top: body.scrollTop };
    body.setPointerCapture?.(e.pointerId);
    e.preventDefault();
  }
  function pan(e: PointerEvent) {
    if (!panning || !bodyEl) return;
    bodyEl.scrollLeft = panning.left - (e.clientX - panning.x);
    bodyEl.scrollTop = panning.top - (e.clientY - panning.y);
  }
  function endPan(e: PointerEvent) {
    if (!panning) return;
    panning = null;
    bodyEl?.releasePointerCapture?.(e.pointerId);
  }
  function zoomFocused(): boolean {
    const at = document.activeElement;
    return !at || at === document.body || !!at.closest('#doc-viewer, #doc-page');
  }

  const MESSAGES: Record<DocumentError, string> = {
    missing: 'Not in the project',
    refused: "Can't be shown here",
    failed: "Couldn't load it",
  };
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />
<svelte:document onkeydowncapture={onKeydownCapture} />

{#if open && ref}
  <div
    class="doc-viewer"
    class:narrow
    class:scrolled
    class:doc-page-view={page}
    id={page ? 'doc-page' : 'doc-viewer'}
    role={page ? 'region' : 'dialog'}
    aria-label="Document: {title}"
    data-kind={doc?.kind ?? ''}
    data-doc-style={docStyle === 'auto' ? null : docStyle}
    style:left={narrow ? null : `${placed.x}px`}
    style:top={narrow ? null : `${placed.y}px`}
    style:width={narrow ? null : `${placed.w}px`}
    style:height={narrow ? null : `${placed.h}px`}
  >
    <!-- The title bar: drag or arrow keys to move it (Shift: resize). A host may put it elsewhere: a document's own page,
         tab-focused, has it up in the app's title bar (ATM-830) -->
    {#if titleHost}
      {@render titleHost(titlebar)}
    {:else}
      {@render titlebar()}
    {/if}
    {#snippet titlebar()}
      <div
        class="doc-titlebar"
        role="toolbar"
        tabindex={page ? undefined : 0}
        aria-label={page ? 'Document' : 'Move the document window with the arrow keys; Shift and the arrows resize it'}
        onpointerdown={(e) => startDrag(e, 'move')}
        onpointermove={onDrag}
        onpointerup={endDrag}
        onpointercancel={endDrag}
        onkeydown={(e) => onKeys(e, false)}
      >
        {#if !page}
          <button class="doc-back" id="doc-back" aria-label="Back" title="Back" onclick={() => onback()}
            ><Icon name="chevron-left" /></button
          >
        {/if}
        <div class="doc-heading">
          <h3 class="doc-title" id="doc-title">{title}</h3>
          <div class="doc-path" id="doc-path">
            {ref.path}{ref.lines ? ` · lines ${ref.lines[0]}–${ref.lines[1]}` : ''}
          </div>
        </div>
        <!-- The zoom (ATM-864): smaller, the level (a click resets it), larger; then fitted: the page's width, the whole
             page (pressed again, the level stays where the fit had it) -->
        <div class="doc-zoom" id="doc-zoom" role="group" aria-label="Zoom">
          <button
            class="doc-zoom-step"
            id="doc-zoom-out"
            aria-label="Zoom out"
            title="Zoom out"
            disabled={zoom <= ZOOM_MIN}
            onclick={() => setZoom(zoomOut(zoom))}><Icon name="minus" size={13} /></button
          >
          <button
            class="doc-zoom-level"
            id="doc-zoom-level"
            title="Reset the zoom"
            aria-label="Zoom {zoom}%, reset"
            onclick={() => setZoom(100)}>{zoom}%</button
          >
          <button
            class="doc-zoom-step"
            id="doc-zoom-in"
            aria-label="Zoom in"
            title="Zoom in"
            disabled={zoom >= ZOOM_MAX}
            onclick={() => setZoom(zoomIn(zoom))}><Icon name="plus" size={13} /></button
          >
          <button
            class="doc-zoom-step doc-zoom-fit"
            id="doc-zoom-fit-width"
            aria-label="Fit width"
            title="Fit the page's width"
            aria-pressed={fit === 'width'}
            onclick={() => setFit('width')}><Icon name="move-horizontal" size={13} /></button
          >
          <button
            class="doc-zoom-step doc-zoom-fit"
            id="doc-zoom-fit-page"
            aria-label="Fit page"
            title="Fit the whole page (a long document: its width)"
            aria-pressed={fit === 'page'}
            onclick={() => setFit('page')}><Icon name="scan" size={13} /></button
          >
        </div>
        {#if doc}
          <button
            class="doc-action"
            id="doc-print"
            title="Print the document, or save it as a PDF from the print dialog"
            aria-label="Print / Save as PDF"
            onclick={print}><Icon name="printer" size={14} />Print</button
          >
        {/if}
        <button class="doc-action" id="doc-copy" title="Copy the path" onclick={copyPath}
          ><Icon name={copied ? 'check' : 'copy'} size={14} />{copied ? 'Copied' : 'Copy path'}</button
        >
        {#if repoFile}
          <a class="doc-action" id="doc-repo" href={repoFile.href} target="_blank" rel="noopener noreferrer"
            ><Icon name="external-link" size={14} />Open on {repoFile.host}</a
          >
        {/if}
        {#if pageHref && !page}
          <!-- The document's own page (ATM-806): in place, or a new tab with ⌘-click -->
          <a
            class="doc-action doc-open-page"
            id="doc-open-page"
            href={pageHref}
            title="Open as a page"
            aria-label="Open as a page"
            onclick={(e) => onopenpage?.(e)}><Icon name="maximize-2" size={14} /></a
          >
        {/if}
        {#if !page}
          <button class="doc-close" id="doc-close" aria-label="Close" title="Close" onclick={() => onclose()}
            ><Icon name="x" size={13} /></button
          >
        {/if}
      </div>
    {/snippet}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (a click only clears the
         text fragment's mark) -->
    <div
      class="doc-body"
      class:pannable={scaled}
      id="doc-body"
      bind:this={bodyEl}
      onscroll={(e) => {
        scrolled = compactAt(e.currentTarget.scrollTop, scrolled);
        followSection();
      }}
      onclick={clearTextFragment}
      onpointerdown={startPan}
      onpointermove={pan}
      onpointerup={endPan}
      onpointercancel={endPan}
    >
      {#if finding}
        <!-- The find bar (ATM-794): at the body's top right as it scrolls, over the document, taking no room in it -->
        <div class="doc-find">
          <FindBar count={found.length} current={foundAt} onquery={search} onstep={stepFound} onclose={closeFind} />
        </div>
      {/if}
      {#if doc && toc.length >= 2}
        <!-- The contents: one box in the viewer's top left corner (ATM-729), in view as it scrolls. Closed, it is a faint
             button; hovered or focused, the box itself grows into the list, so the pointer is already inside it -->
        <div class="doc-toc" class:open={tocOpen} id="doc-toc">
          <div
            class="doc-toc-box"
            bind:this={tocEl}
            role="presentation"
            onmouseenter={() => (tocOpen = true)}
            onmouseleave={() => (tocOpen = false)}
            onfocusin={() => (tocOpen = true)}
            onfocusout={(e) => {
              if (!tocEl?.contains(e.relatedTarget as Node | null)) tocOpen = false;
            }}
            onkeydown={onTocKeys}
          >
            <button
              class="doc-toc-button"
              id="doc-toc-button"
              aria-label="Contents"
              title="Contents"
              aria-expanded={tocOpen}
              onclick={(e) => {
                e.stopPropagation();
                tocOpen = !tocOpen;
              }}><Icon name="list" size={14} /><span class="doc-toc-title">Contents</span></button
            >
            <nav class="doc-toc-list" aria-label="Contents" inert={!tocOpen}>
              {#each toc as heading, i (i)}
                <button
                  class="doc-toc-level-{heading.level}"
                  class:current={i === tocCurrent}
                  aria-current={i === tocCurrent ? 'location' : undefined}
                  onclick={(e) => {
                    e.stopPropagation();
                    goToHeading(i);
                  }}>{heading.text}</button
                >
              {/each}
            </nav>
          </div>
        </div>
      {/if}
      {#if doc && fragmentMissing}
        <div class="doc-note" id="doc-fragment-missing">The text this link points to isn't in this document.</div>
      {/if}
      {#if doc}
        <!-- The document's page (ATM-645: DocumentPage, the same as a review's rendered Markdown), with the viewer's
             own marks over it: a code file's line numbers and the lines a link names; a Markdown document's link marks
             on their text (its line numbers are the page's own). Zoomed (ATM-864), the page is laid out at its width at
             100% and drawn larger or smaller as a whole, in a frame of the size it is drawn at, so the body scrolls it;
             at 100% the frame and the paper take no part in the layout -->
        <div
          class="doc-zoom-frame"
          class:scaled
          id="doc-zoom-frame"
          style:width={scaled ? `${(natural.width * zoom) / 100}px` : null}
          style:height={scaled ? `${(natural.height * zoom) / 100}px` : null}
        >
          <div
            class="doc-zoom-paper"
            style:width={scaled ? `${natural.width}px` : null}
            style:transform={scaled ? `scale(${zoom / 100})` : null}
            style:--doc-page-min={scaled ? `${Math.max(0, room.height - 4)}px` : null}
          >
            <DocumentPage
              text={doc.document}
              path={doc.path}
              kind={doc.kind}
              lines={doc.lines}
              {imageUrl}
              {readText}
              {onopen}
              marked={inLink}
              onplaced={placedOn}
              {zoom}
              bind:page={pageEl}
            >
              {#snippet overlay()}
                {#if lineLayout && doc}
                  <!-- The code's line numbers and the lines the link names: the viewer's own, beside CompMD's block -->
                  <div
                    class="doc-gutter"
                    id="doc-gutter"
                    aria-hidden="true"
                    style:top="{lineLayout.top}px"
                    style:line-height="{lineLayout.lineHeight}px"
                    style:font-size="{lineLayout.fontSize}px"
                  >
                    {#each lineNumbers as line (line)}<div class:marked={isMarked(line)}>{line}</div>{/each}
                  </div>
                  {#if ref?.lines}
                    <div
                      class="doc-line-mark"
                      id="doc-line-mark"
                      style:top="{lineLayout.top + (ref.lines[0] - 1) * lineLayout.lineHeight}px"
                      style:height="{(Math.min(ref.lines[1], doc.lines) - ref.lines[0] + 1) * lineLayout.lineHeight}px"
                    ></div>
                  {/if}
                {/if}
                {#each markedRects as rect, i (i)}
                  <div
                    class="doc-line-mark doc-text-mark"
                    id={i === 0 ? 'doc-line-mark' : undefined}
                    style:left="{rect.x}px"
                    style:top="{rect.y}px"
                    style:width="{rect.width}px"
                    style:height="{rect.height}px"
                  ></div>
                {/each}
              {/snippet}
            </DocumentPage>
          </div>
        </div>
      {:else if error}
        <div class="doc-fallback" id="doc-fallback" data-error={error.kind}>
          <strong>{MESSAGES[error.kind]}</strong>
          <span>{error.message}</span>
        </div>
      {:else if loading}
        <div class="doc-fallback">Loading…</div>
      {/if}
    </div>
    {#if !narrow}
      <!-- The corner grip: drag, or arrow keys when focused, to resize -->
      <div
        class="doc-grip"
        id="doc-grip"
        role="slider"
        tabindex="0"
        aria-label="Resize the document window"
        aria-valuenow={placed.w}
        onpointerdown={(e) => startDrag(e, 'resize')}
        onpointermove={onDrag}
        onpointerup={endDrag}
        onpointercancel={endDrag}
        onkeydown={(e) => onKeys(e, true)}
      ></div>
    {/if}
  </div>
{/if}
