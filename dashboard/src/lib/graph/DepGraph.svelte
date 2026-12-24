<script lang="ts">
  import { untrack } from 'svelte';
  import { dependencyChain, graphFocus, layoutGraph, NODE_H, NODE_W } from './layout';
  import { PLACEHOLDER } from './placeholder';
  import {
    anyNodeVisible,
    autoFitView,
    clampView,
    fitBox,
    fitView,
    interpolateView,
    nodesBox,
    isFullyVisible,
    panToContent,
    toViewBox,
    zoomAt,
    type View,
  } from './view';
  import { dashboard } from '../state.svelte';
  import { graphNodeBg, KIND_EMOJI, TYPE_EMOJI, typeStyle } from '../theme';
  import { kindOf, taskKind } from '../vocab';
  import { taskLabel } from '../keys';
  import { filterTasks } from '../filters';
  import { graphSource } from './graph-source.svelte';
  import { graphTasks } from './task-graph';
  import GraphControls from './GraphControls.svelte';
  import Minimap from './Minimap.svelte';

  const DRAG_THRESHOLD = 4;
  const KEY_PAN = 60;
  const ZOOM_STEP = 1.25;
  /** Room around the matching tasks when fitting them, in content units */
  const MATCH_MARGIN = 20;
  const ANIMATION_MS = 280;

  // The graph's own read (ATM-1224): atm's nodes, asked again with each change while the graph is shown, not the
  // tasks loaded into the page; the search and filters run on the nodes. Asked ahead of the tab's first visit
  // (ATM-1238), so it draws what it holds at once
  const source = graphSource;
  $effect(() => {
    void dashboard.loadedAt;
    if (dashboard.loaded && dashboard.tab === 'graph') void source.show(dashboard.projectId);
  });
  const loading = $derived(source.current === null);
  // Archived tasks only with "Include archived" (D-5.3)
  const base = $derived(graphTasks(source.current, dashboard.includeArchived));
  const filtered = $derived(
    filterTasks(
      dashboard.search.matches(base, dashboard.view.query),
      dashboard.view.filters,
      dashboard.vocab,
      dashboard.sprints,
    ),
  );
  // "Dim": lay out every task and gray out the ones the search and filters exclude, so the shape stays put
  const dim = $derived(dashboard.view.graphFiltered === 'dim');
  const shown = $derived(dim ? base : filtered);
  const matching = $derived(new Set(filtered.map((t) => t.id)));
  const narrowed = $derived(filtered.length < base.length);
  const layout = $derived(layoutGraph(shown));
  // Grayed out: outside the search and filters, or done while "Dim done" is on (whatever the filters)
  const dimmed = $derived(
    new Set(
      layout.nodes
        .filter(({ task }) => !matching.has(task.id) || (dashboard.view.graphDimDone && taskKind(task) === 'done'))
        .map(({ task }) => task.id),
    ),
  );
  const empty = $derived(!loading && shown.length === 0);
  const content = $derived({ w: layout.width, h: layout.height });

  // Hovering a task highlights it and everything it waits for, directly or not; the rest fades
  let hovered = $state<string | null>(null);
  const chain = $derived(hovered ? dependencyChain(layout.edges, hovered) : null);
  /** The status's kind icon; none for a status no vocabulary defines */
  const statusEmoji = (status: string) => {
    const kind = kindOf(dashboard.vocab, status);
    return kind ? KIND_EMOJI[kind] : '';
  };
  // When the graph overflows, the initial view centers on the task in progress, else the next one to do (by kind)
  const focus = $derived(graphFocus(layout.nodes, matching));

  let svg: SVGSVGElement;
  let vw = $state(0);
  let vh = $state(0);
  const viewport = $derived({ w: vw, h: vh });
  // `view` is where the graph goes; `shownView` is what is drawn, animated there for fits, zoom buttons and filter
  // changes (T-341), at once for dragging, the wheel, resizing and with reduced motion. A few lines of
  // requestAnimationFrame rather than svelte/motion's Tween: the shipped file has a size budget.
  let view = $state<View>({ k: 1, x: 0, y: 0 });
  let shownView = $state<View>({ k: 1, x: 0, y: 0 });
  let animateNext = false;
  let frame = 0;
  const reducedMotion = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  /** Draw `target` at once, stopping any animation */
  function jump(target: View) {
    cancelAnimationFrame(frame);
    shownView = target;
  }
  $effect(() => {
    const target = view;
    const animate = untrack(() => animateNext && !reducedMotion());
    animateNext = false;
    if (!animate) return jump(target);
    cancelAnimationFrame(frame);
    const at = interpolateView(
      untrack(() => shownView),
      target,
      untrack(() => viewport),
    );
    const start = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, (now - start) / ANIMATION_MS);
      shownView = at(1 - (1 - t) ** 3); // ease out (cubic)
      if (t < 1) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  });
  /** Move the view, animated */
  function animateTo(v: View) {
    animateNext = true;
    view = v;
  }
  const active = $derived(dashboard.loaded && !loading && !empty && vw > 0 && vh > 0);
  // Labels only where they can be read (ATM-629, decided with Hakan): below this zoom the nodes' 12 and 10 px text is
  // under 6 px on screen, and shaping it was most of what the tab took to show with 500 tasks (their fitted view is
  // that small). A node then names its task on hover; zoomed in, its labels are drawn
  const LABEL_MIN_ZOOM = 0.5;
  const labeled = $derived(view.k >= LABEL_MIN_ZOOM);

  const nodeSize = { w: NODE_W, h: NODE_H };
  // The tasks the search and filters leave in (in "Dim", the others are laid out too, grayed out)
  const matchBox = $derived(
    nodesBox(
      layout.nodes.filter((n) => matching.has(n.task.id)),
      nodeSize,
      MATCH_MARGIN,
    ),
  );
  // Fitting the matches differs from fitting everything only when grayed-out tasks are laid out too
  const canFitMatches = $derived(dim && narrowed && matchBox !== null);
  const matchesView = () => (matchBox ? fitBox(matchBox, viewport) : fitView(content, viewport));
  // What auto-fit keeps fitted: the last fit button pressed ("All" in Hide mode is the matches anyway)
  const targetView = () =>
    dashboard.view.graphFitTarget === 'all' || !canFitMatches ? fitView(content, viewport) : matchesView();

  // Auto-fit on (T-341, the default): every change of the matching tasks, the data, the mode or the panel's size
  // fits the target again (the last fit button pressed, saved with the view); panning or zooming turns it off. Off,
  // only the first layout is fitted automatically (FR-6.3); while the view is still that automatic fit, resizing
  // re-fits it. Once the user pans/zooms or the visible tasks change, the zoom level is kept; the view only pans
  // when no task would be left on screen (FR-6.4).
  let fitted = false;
  let untouched = true;
  let shownKey = '';
  let lastSize = '';

  $effect(() => {
    const key = filtered.map((t) => t.id).join(',');
    const auto = dashboard.view.graphAutoFit;
    if (!active) return;
    const current = untrack(() => view);
    // Animated, except the first view and while the panel is being resized
    const size = `${vw}x${vh}`;
    animateNext = fitted && size === lastSize;
    lastSize = size;
    if (auto) {
      view = targetView();
    } else if (!fitted) {
      // A saved position (FR-5.7) is used if some task is still on screen there; otherwise the automatic view
      const saved = dashboard.view.graphView ? clampView(dashboard.view.graphView, content, viewport) : null;
      if (saved && anyNodeVisible(saved, layout.nodes, nodeSize, viewport)) {
        view = saved;
        untouched = false;
      } else {
        view = autoFitView(content, viewport, focus);
      }
    } else if (key !== shownKey) {
      untouched = false;
      view = anyNodeVisible(current, layout.nodes, nodeSize, viewport)
        ? clampView(current, content, viewport)
        : panToContent(current, content, viewport, focus);
    } else {
      view = untouched ? autoFitView(content, viewport, focus) : clampView(current, content, viewport);
    }
    fitted = true;
    shownKey = key;
  });

  /** The user moved the view: auto-fit goes off. Animated for the zoom buttons and keys, not for dragging. Saved with
   * the project's view, except while a drag moves it: then once, when it ends (ATM-680, audit D13: every pointer move
   * wrote the whole view to the browser's storage) */
  function setView(v: View, animate = false, save = true) {
    animateNext = animate;
    view = clampView(v, content, viewport);
    untouched = false;
    dashboard.view.graphAutoFit = false;
    if (save) dashboard.view.graphView = view;
  }

  const zoomBy = (factor: number) => setView(zoomAt(view, view.k * factor, vw / 2, vh / 2), true);
  const resetZoom = () => setView(zoomAt(view, 1, vw / 2, vh / 2), true);
  // The fit buttons leave auto-fit as it is; while it is on, they choose what it keeps fitted
  const fitTo = (target: 'all' | 'matches') => {
    dashboard.view.graphFitTarget = target;
    animateTo(clampView(targetView(), content, viewport));
    dashboard.view.graphView = view;
  };
  const fitAll = () => fitTo('all');
  const fitMatches = () => fitTo('matches');

  // Drag to pan. Pointer capture starts only after a real drag, so plain clicks still open task details.
  let drag: { sx: number; sy: number; x: number; y: number; id: number; moved: boolean } | null = null;
  let panning = $state(false);
  let suppressClick = false;

  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || !active) return;
    jump(view); // a drag starts where the graph is going, not mid-animation
    drag = { sx: e.clientX, sy: e.clientY, x: view.x, y: view.y, id: e.pointerId, moved: false };
  }

  function onPointerMove(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    const dx = e.clientX - drag.sx;
    const dy = e.clientY - drag.sy;
    if (!drag.moved) {
      if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
      drag.moved = true;
      svg.setPointerCapture(e.pointerId);
      panning = true;
    }
    setView({ k: view.k, x: drag.x + dx, y: drag.y + dy }, false, false);
  }

  function endDrag() {
    if (drag?.moved) {
      dashboard.view.graphView = view;
      suppressClick = true;
      setTimeout(() => (suppressClick = false), 0);
    }
    drag = null;
    panning = false;
  }

  function onClickCapture(e: MouseEvent) {
    if (suppressClick) {
      e.stopPropagation();
      e.preventDefault();
    }
  }

  // Ctrl/Cmd + wheel (and trackpad pinch) zooms around the cursor; a plain wheel scrolls the page.
  // Registered manually: it must be non-passive to preventDefault.
  $effect(() => {
    const onWheel = (e: WheelEvent) => {
      if (!(e.ctrlKey || e.metaKey) || !active) return;
      e.preventDefault();
      const r = svg.getBoundingClientRect();
      setView(zoomAt(view, view.k * Math.exp(-e.deltaY * 0.002), e.clientX - r.left, e.clientY - r.top));
    };
    svg.addEventListener('wheel', onWheel, { passive: false });
    return () => svg.removeEventListener('wheel', onWheel);
  });

  function onKeydown(e: KeyboardEvent) {
    if (!active || e.ctrlKey || e.metaKey) return;
    const keys: Record<string, () => void> = {
      '+': () => zoomBy(ZOOM_STEP),
      '=': () => zoomBy(ZOOM_STEP),
      '-': () => zoomBy(1 / ZOOM_STEP),
      '0': resetZoom,
      f: fitAll,
      // Shift+F: the matches, where they differ from everything
      F: () => (canFitMatches ? fitMatches() : fitAll()),
      ArrowLeft: () => setView({ ...view, x: view.x + KEY_PAN }),
      ArrowRight: () => setView({ ...view, x: view.x - KEY_PAN }),
      ArrowUp: () => setView({ ...view, y: view.y + KEY_PAN }),
      ArrowDown: () => setView({ ...view, y: view.y - KEY_PAN }),
    };
    const action = keys[e.key];
    if (!action) return;
    e.preventDefault();
    action();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (keyboard pan/zoom when focused) -->
<div
  class="graph-container"
  id="graph-container"
  tabindex="0"
  role="application"
  aria-label="Dependency graph"
  bind:clientWidth={vw}
  bind:clientHeight={vh}
  onkeydown={onKeydown}
>
  <svg
    bind:this={svg}
    id="dep-graph"
    class="dep-graph"
    class:panning
    role="presentation"
    viewBox={active ? toViewBox(shownView, viewport) : undefined}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={endDrag}
    onpointercancel={endDrag}
    onclickcapture={onClickCapture}
  >
    <!-- Drawn only while the graph is shown (T-525): its panel stays mounted while hidden, keeping its view (FR-2.4),
         but a project's 500 nodes needn't be built for another view, or a switch of project -->
    {#if dashboard.loaded && dashboard.tab === 'graph' && !loading}
      {#if empty}
        <text x="20" y="54" fill="var(--text-muted)" font-size="14">No tasks match current filters</text>
      {:else}
        <defs
          ><marker id="arrow" viewBox="0 0 10 6" refX="10" refY="3" markerWidth="8" markerHeight="6" orient="auto"
            ><path d="M0,0 L10,3 L0,6 Z" fill="var(--text-muted)" /></marker
          ><marker
            id="arrow-chain"
            viewBox="0 0 10 6"
            refX="10"
            refY="3"
            markerWidth="6"
            markerHeight="4.5"
            orient="auto"><path d="M0,0 L10,3 L0,6 Z" fill="var(--accent)" /></marker
          ><!-- A node's text, zoomed out too far to read it: two wiggly lines in its place (ATM-735), drawn once -->
          <symbol id="graph-placeholder" class="graph-placeholder" overflow="visible"
            ><path d={PLACEHOLDER.title} class="graph-placeholder-title" /><path
              d={PLACEHOLDER.name}
              class="graph-placeholder-name"
            /></symbol
          ></defs
        >
        {#each layout.edges as edge (edge.from + '>' + edge.to)}
          {@const onChain = chain?.has(edge.to) ?? false}
          <path
            d={edge.d}
            fill="none"
            stroke={onChain ? 'var(--accent)' : 'var(--text-muted)'}
            stroke-width={onChain ? 2.5 : 1.5}
            marker-end={onChain ? 'url(#arrow-chain)' : 'url(#arrow)'}
            class:graph-dimmed={dimmed.has(edge.from) || dimmed.has(edge.to)}
            class:graph-chain={onChain}
            class:graph-faded={chain && !onChain}
          />
        {/each}
        {#each layout.nodes as node (node.task.id)}
          {@const t = node.task}
          {@const ts = typeStyle(t.type)}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <g
            onclick={() => dashboard.showDetail(t.id)}
            onpointerenter={() => !panning && (hovered = t.id)}
            onpointerleave={() => hovered === t.id && (hovered = null)}
            style="cursor:pointer;--node-color:{ts.color}"
            class="graph-node"
            class:graph-dimmed={dimmed.has(t.id)}
            class:graph-chain={chain?.has(t.id)}
            class:graph-hovered={hovered === t.id}
            class:graph-faded={chain && !chain.has(t.id)}
            data-id={t.id}
            data-labeled={labeled ? '' : undefined}
          >
            <rect
              x={node.x}
              y={node.y}
              width={NODE_W}
              height={NODE_H}
              rx="8"
              fill={graphNodeBg(t.type)}
              stroke={ts.color}
              stroke-width="1.5"
            />
            {#if labeled}
              <text x={node.x + 8} y={node.y + 18} fill={ts.color} font-weight="700" font-size="12"
                >{`${statusEmoji(t.status)} ${taskLabel(t)} ${TYPE_EMOJI[t.type] ?? ''}`}</text
              >
              <text x={node.x + 8} y={node.y + 36} fill="var(--text-muted)" font-size="10" font-weight="400"
                >{node.label}</text
              >
            {:else}
              <title>{taskLabel(t)} {t.name}</title>
              <use href="#graph-placeholder" x={node.x} y={node.y} />
            {/if}
          </g>
        {/each}
      {/if}
    {/if}
  </svg>
  <!-- Only while the graph is shown too: the minimap reads the layout, which a graph asked ahead of the tab's first
       visit (ATM-1238) would otherwise work out while hidden, in the middle of whatever the user does then -->
  {#if dashboard.loaded && dashboard.tab === 'graph' && !loading && !empty}
    <GraphControls
      k={view.k}
      onzoom={zoomBy}
      onfit={fitAll}
      onfitmatches={canFitMatches ? fitMatches : undefined}
      fitted={dashboard.view.graphAutoFit
        ? dashboard.view.graphFitTarget === 'all' || !canFitMatches
          ? 'all'
          : 'matches'
        : null}
      onreset={resetZoom}
      {narrowed}
    />
    <!-- The zoom label (above) and whether the minimap shows follow where the view goes; its frame, the view drawn -->
    <Minimap
      nodes={layout.nodes}
      {nodeSize}
      {content}
      view={shownView}
      {viewport}
      hidden={!active || isFullyVisible(view, content, viewport)}
      oncenter={(x, y) => setView({ k: view.k, x: vw / 2 - x * view.k, y: vh / 2 - y * view.k })}
    />
  {/if}
</div>

<style>
  /* ATM-1144: from app.css */
  .graph-container {
    position: relative;
    border-radius: var(--radius-lg);
    /* Takes exactly the panel's height (basis 0), so the SVG's size never pushes the page longer */
    flex: 1 1 0;
    min-height: 400px;
    overflow: hidden;
    /* The toolbar and the hint adapt to the panel's width (T-341, GraphControls' container query) */
    container: graph / inline-size;
  }
  .graph-container:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  svg.dep-graph {
    display: block;
    width: 100%;
    height: 100%;
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  svg.dep-graph.panning {
    cursor: grabbing;
  }
  svg.dep-graph text {
    font-family: var(--font-sans);
    font-size: var(--text-xs);
  }
  /* Grayed out (.graph-dimmed, app.css, the Agents tab's too), a hovered task shows more */
  .graph-node.graph-dimmed:hover {
    opacity: 0.55;
  }
  /* Hovering a task highlights it and its dependency chain (bolder border, a glow); the rest fades */
  .graph-node rect,
  .dep-graph path[marker-end] {
    transition:
      opacity 0.15s ease,
      stroke-width 0.15s ease,
      filter 0.15s ease;
  }
  .dep-graph .graph-faded {
    opacity: 0.25;
  }
  .dep-graph .graph-chain {
    opacity: 1;
  }
  .graph-node.graph-chain rect {
    stroke-width: 3;
    filter: drop-shadow(0 0 5px color-mix(in srgb, var(--node-color) 70%, transparent));
  }
  .graph-node.graph-hovered rect {
    stroke-width: 3.5;
    filter: drop-shadow(0 0 9px var(--node-color));
  }
  /* Zoomed out too far for its text, a node shows two wiggly lines in its place (ATM-735): its key's line in its
     type's color, its name's muted; thick enough to see at the zoom the text gives way at (under 50%) */
  .graph-placeholder path {
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .graph-placeholder-title {
    stroke: var(--node-color);
    stroke-width: 4;
  }
  .graph-placeholder-name {
    stroke: var(--text-muted);
    stroke-width: 3;
    opacity: 0.7;
  }
</style>
