<script lang="ts">
  // One project on the overview (docs/multi-project-dashboard-proposal.md 3.5), from its server summary
  import { formatAgo, formatDateTime } from '../format';
  import { withIds, type ProjectEntry } from '../load';
  import { needsYou, statsLine } from '../projects';
  import { dashboard } from '../state.svelte';
  import { dueText } from '../sprints';
  import { phaseColor } from '../theme';
  import { safeUrl } from '../url';
  import Icon from '../ui/Icon.svelte';
  import NeedsYouMenu from '../shell/NeedsYouMenu.svelte';
  import { openReviewPage } from '../reviews/open';
  import ProjectLogo from '../ui/ProjectLogo.svelte';
  import Ring from '../ui/Ring.svelte';
  import TaskKey from '../ui/TaskKey.svelte';
  import { taskLabel } from '../keys';

  let { project }: { project: ProjectEntry } = $props();

  const s = $derived(project.summary);
  const need = $derived(needsYou(project));
  const needItems = $derived(project.missing ? [] : withIds(s?.needs_you_tasks ?? []));
  // Its reviews waiting on the user (ATM-575), in the same chip after the tasks
  const needReviews = $derived(project.missing ? [] : (s?.needs_you_reviews ?? []));
  const counted = $derived(s ? s.total - s.skipped : 0);
  // A project with sprints (SR-7.7): rings for its recent sprints, and the active sprint's line
  const sprints = $derived(s?.recent_sprints ?? null);
  const active = $derived(s?.active_sprint ?? null);
  // Days to its due date, as atm counts them (ATM-720: the project's day)
  const dueIn = $derived(active?.days_left ?? undefined);
  // The whole project's count, in the rings' tooltip
  const overall = $derived(
    s ? `${s.done} / ${counted} done${s.skipped ? ` · ${s.skipped} skipped` : ''} (${s.percent}%)` : '',
  );
  // meta.description, only on hover over the name (T-209)
  const nameTitle = $derived([project.name, s?.description, project.path].filter(Boolean).join('\n'));
  // What's going on, by task name (T-207): the agents' tasks, or else what the loop takes next. The first shows as a
  // mini task card on a stack of the others (T-335: up to two cards' edges behind it, and "+N more"). A server before
  // 0.18 sends neither: the foot then counts the agents instead.
  const working = $derived(s?.working ?? []);
  const nextUp = $derived(withIds(s?.next ?? []));
  const byName = $derived(s?.working !== undefined);
  const queue = $derived(working.length ? working : nextUp);
  const top = $derived(queue[0]);
  // What else is in progress or ready, from the board's counts (the active sprint's, else every task's): the stack
  // under the card and "+N more". A server without boards: the tasks it listed.
  const board = $derived(s ? (s.board_active_sprint ?? s.board ?? null) : null);
  const others = $derived(
    Math.max(0, board ? board.active.count + board.todo.count - 1 : queue.length - 1, queue.length - 1),
  );
  const stack = $derived(Math.min(3, others));
  // The cards under it, deepest first (painted first): each tilted by an angle from its task's ID, so the stack looks
  // tossed but stays still from one refresh to the next
  const tiltOf = (key: string) => {
    let h = 0;
    for (const c of key) h = (h * 31 + c.charCodeAt(0)) | 0;
    return ((Math.abs(h) % 7) - 3) * 1.1;
  };
  const layers = $derived(
    Array.from({ length: stack }, (_, i) => {
      const depth = stack - i;
      const t = queue[depth];
      const key = t ? ('task' in t ? t.task : t.id) : null;
      return { depth, tilt: tiltOf(key ?? String(depth)) || (depth % 2 ? 1.5 : -1.5) };
    }),
  );
  // The git line and the task finished last (T-208; absent from servers before 0.18)
  const git = $derived(s?.git);
  // Only an http(s) address becomes a link (T-225)
  const prUrl = $derived(safeUrl(git?.pr?.url));
  const lastDone = $derived(withIds(s?.last_done ? [s.last_done] : [])[0]);

  // Completions per day over the last 14 days: thin bars, like the Activity widget (narrow, so the last finished
  // task's name has room beside it)
  const W = 84;
  const H = 20;
  const days = $derived(s?.completions_14d ?? []);
  const max = $derived(Math.max(1, ...days));
  const step = $derived(days.length ? W / days.length : W);
</script>

<article class="project-card" class:missing={project.missing} data-id={project.id} data-project-menu={project.id}>
  <div class="project-card-head">
    <ProjectLogo {project} size={24} />
    {#if project.missing}
      <h3 class="project-card-name" title={nameTitle}>{project.name}</h3>
    {:else}
      <h3 class="project-card-name">
        <button class="project-card-open" title={nameTitle} onclick={() => dashboard.openProject(project.id)}
          >{project.name}</button
        >
      </h3>
    {/if}
    {#if s && !project.missing}{@render spark()}{/if}
  </div>

  <!-- What needs you: a badge on the card's top right corner, half outside it (T-335) -->
  {#if needItems.length || needReviews.length || need}<div class="project-card-badge">
      {#if needItems.length || needReviews.length}
        <!-- The tasks and reviews, from the server's summary: one opens it, several are listed under the chip -->
        <NeedsYouMenu
          items={needItems}
          onopen={(task) => dashboard.openProject(project.id, { task })}
          reviews={needReviews}
          onreview={(reference) => openReviewPage(project.id, reference)}
          chipClass="project-card-need"
          align="right"
        />
      {:else if need}
        <!-- A server without the list (before 0.17): the project's Kanban, filtered to review and blocked -->
        <button
          class="attention-chip project-card-need"
          title="Open its Kanban board, filtered to the tasks in review and blocked"
          onclick={() => dashboard.openProject(project.id, { needsYou: true })}
          >{need} need{need === 1 ? 's' : ''} you</button
        >
      {/if}
    </div>{/if}

  <!-- Completions per day, at the right of the title band (T-335) -->
  {#snippet spark()}
    <svg
      class="sparkline project-card-spark"
      width={W}
      height={H}
      viewBox="0 0 {W} {H}"
      role="img"
      aria-label="Tasks completed per day, last {days.length} days: {days.join(', ')}"
    >
      {#each days as n, i (i)}
        <rect
          x={i * step + 1}
          y={n ? H - (n / max) * (H - 2) : H - 1}
          width={Math.max(1, step - 2)}
          height={n ? (n / max) * (H - 2) : 1}
          rx="1.5"
          fill={n ? 'var(--series-remaining)' : 'var(--border)'}
        />
      {/each}
    </svg>
  {/snippet}

  {#if project.missing}
    <p class="project-card-note">
      Not found: its folder or tasks.json is gone. Remove it with <code
        >atm workspace prune{dashboard.workspace === 'default' ? '' : ` ${dashboard.workspace}`}</code
      >.
    </p>
  {:else if !s}
    <p class="project-card-note">No numbers yet</p>
  {:else}
    {#if sprints}
      <!-- The same layout with sprints: a ring per recent sprint, then the active sprint's progress and due date -->
      <div class="project-card-progress" title={overall}>
        {#if sprints.length}
          <ul class="project-card-rings" aria-label="Recent sprints; {overall}">
            {#each sprints as sp, i (sp.id)}
              <li
                class="project-card-ring"
                class:active={sp.state === 'active'}
                data-sprint={sp.id}
                title="{sp.id} ({sp.state}): {sp.done} / {sp.total} done"
              >
                <Ring
                  ratio={sp.total ? sp.done / sp.total : 0}
                  color={phaseColor(i)}
                  size={48}
                  stroke={5}
                  ariaLabel="{sp.id}: {sp.done} of {sp.total} done"
                />
                <span class="project-card-ring-label">{sp.id}</span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="project-card-note">No tasks in a sprint yet</p>
        {/if}
      </div>
      <p class="project-card-phase project-card-sprint" title={active?.goal ?? null}>
        {#if active}
          <span class="project-card-label">Sprint</span> <span class="project-card-phase-name">{active.id}</span><span
            class="project-card-phase-count"
            >&nbsp;— {active.done} / {active.total}{#if dueIn !== undefined}&nbsp;<span
                class="muted"
                class:overdue={dueIn < 0}>· {dueText(dueIn)}</span
              >{/if}</span
          >
        {:else}
          <span class="muted">No active sprint</span>
        {/if}
      </p>
    {:else}
      <!-- A project without sprints: one ring for all its tasks, in the same rows, so the cards of a row line up -->
      <div class="project-card-progress" title={overall}>
        {#if counted}
          <ul class="project-card-rings" aria-label="All tasks; {overall}">
            <li class="project-card-ring" title="All tasks: {s.done} / {counted} done">
              <Ring
                ratio={s.done / counted}
                color={phaseColor(0)}
                size={48}
                stroke={5}
                ariaLabel="All tasks: {s.done} of {counted} done"
              />
              <span class="project-card-ring-label">All tasks</span>
            </li>
          </ul>
        {:else}
          <p class="project-card-note">No tasks yet</p>
        {/if}
      </div>
      <p class="project-card-phase"><span class="muted">No sprints yet</span></p>
    {/if}

    {#if s.stats}
      <!-- One line of stats (T-255), archived tasks included; the Project tab has the rest -->
      <p class="project-card-stats">{statsLine(s.stats, dashboard.loadedAt)}</p>
    {/if}

    {#if byName}
      <!-- The task at work (or next up) as a mini task card, on a stack of the others (T-335) -->
      <ul
        class="project-card-work"
        class:next={!working.length}
        data-stack={stack}
        aria-label={working.length ? 'Working now' : 'Next up'}
      >
        {#each layers as layer (layer.depth)}
          <li
            class="project-card-task-layer"
            aria-hidden="true"
            style:--depth={layer.depth}
            style:--tilt="{layer.tilt}deg"
          ></li>
        {/each}
        {#if top}
          {@const id = 'task' in top ? top.task : top.id}
          <!-- An agent's claim on a task whose ID atm can't read names none: its name alone -->
          {@const shown = id ? { id, key: top.key } : undefined}
          {@const who = 'agent' in top ? [top.agent, top.branch].filter(Boolean).join(' · ') : 'next up'}
          <li
            class="project-card-work-line project-card-task"
            title="{shown ? `${taskLabel(shown)} ` : ''}{top.name} — {who}"
          >
            <div class="project-card-task-top">
              {#if working.length}
                <span class="project-card-label">Now</span>
                <Icon name="bot" size={13} />
              {:else}
                <span class="project-card-label project-card-next">Next</span>
              {/if}
              <span class="project-card-work-id"><TaskKey task={shown} /></span>
              {#if 'agent' in top}<span class="project-card-task-who">{top.agent}</span>{/if}
              {#if others}<span class="project-card-more">+{others} more</span>{/if}
            </div>
            <div class="project-card-work-name">{top.name}</div>
          </li>
        {/if}
      </ul>
    {/if}

    {#if git}
      <!-- The branch and the latest PR recorded on the tasks (T-208); no CI state. The row keeps its place when there's
           neither, so the cards of a row line up (T-209) -->
      <p class="project-card-git">
        {#if git.branch || git.pr}<Icon name="git-branch" size={13} />{/if}
        {#if git.branch}<span class="project-card-branch" title="Branch {git.branch}">{git.branch}</span>{/if}
        {#if git.pr}
          {#if git.branch}<span class="muted">·</span>{/if}
          {#if prUrl}
            <a
              class="project-card-pr"
              href={prUrl}
              target="_blank"
              rel="noopener noreferrer"
              title="Pull request #{git.pr.number}, {git.pr.state}">PR #{git.pr.number}</a
            >
          {:else}
            <span class="project-card-pr">PR #{git.pr.number}</span>
          {/if}
          <span class="project-card-pr-state {git.pr.state}">{git.pr.state}</span>
        {/if}
      </p>
    {/if}

    <div class="project-card-foot">
      {#if s.agents_working && !byName}
        <span class="project-card-agents"
          ><Icon name="bot" size={13} /> {s.agents_working} agent{s.agents_working === 1 ? '' : 's'} working</span
        >
      {/if}
      {#if lastDone}
        <!-- The task finished last, and when (T-208): replaces the bare "12 m ago" -->
        <span
          class="project-card-last"
          title="Last finished: {taskLabel(lastDone)} {lastDone.name}, {formatDateTime(lastDone.completed_at)}"
        >
          <!-- When, in the quiet label style (T-335) -->
          <span class="project-card-label project-card-last-when"
            >{lastDone.completed_at ? formatAgo(lastDone.completed_at, dashboard.loadedAt) : ''}</span
          >
          <Icon name="check" size={13} />
          <span class="project-card-work-id"><TaskKey task={lastDone} /></span>
          <span class="project-card-last-name">{lastDone.name}</span>
        </span>
      {:else}
        <span class="project-card-last muted">
          {s.last_activity ? formatAgo(s.last_activity, dashboard.loadedAt) : 'No activity yet'}
        </span>
      {/if}
    </div>
  {/if}
</article>

<style>
  /* ATM-1144: from app.css. The card's frame (.project-card, its hover, .missing, .muted, and its layer while what
     needs you is open) is shared with the Project tab's and the Timeline's cards and stays there, as do the quiet
     label (.project-card-label) and the sparkline. */
  /* The title band (T-335): a hairline under the name, inside the card's padding, with a soft shadow below it */
  .project-card-head {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    padding-bottom: var(--space-4);
    /* With the card's 12px gap: room between the title band and the rings */
    margin-bottom: var(--space-4);
    border-bottom: 1px solid var(--border);
    box-shadow: 0 3px 4px -2px color-mix(in srgb, var(--overlay) 30%, transparent);
  }
  /* One line for the name on every card (T-335), so the hairline sits right under it and the cards of a row line up;
     a longer name ends in "…" (full name on hover) */
  .project-card-name {
    flex: 1;
    margin: 0;
    font-size: 17px;
    font-weight: 650;
    letter-spacing: -0.01em;
    /* Whole pixels, the logo's height */
    line-height: 24px;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .project-card-open {
    max-width: 100%;
    padding: 0;
    border: none;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .project-card-open:hover {
    color: var(--accent);
    text-decoration: underline;
  }
  /* The rings' row: the same height on every card, with or without sprints (T-209). Up to 4 rings, on one line at any
     card width: each cell shrinks, and its ring (an SVG with a viewBox) scales down with it */
  .project-card-progress {
    display: flex;
    align-items: center;
    min-width: 0;
    min-height: 70px;
  }
  /* What needs you (T-335): a badge on the card's top right corner, half outside it, over the cards around it */
  .project-card-badge {
    position: absolute;
    top: 0;
    /* Over the card's top right corner: half above its top edge, a few pixels past its right edge */
    right: 0;
    z-index: 5;
    transform: translate(6px, -50%);
  }
  /* Its chip (NeedsYouMenu's, or the button of a server without the list): solid, so the card's edge and its
     neighbors don't show through it */
  .project-card-badge :global(.project-card-need) {
    flex-shrink: 0;
    margin-left: 0;
    border-color: color-mix(in srgb, var(--yellow) 60%, var(--surface));
    background: color-mix(in srgb, var(--yellow) 16%, var(--surface));
    box-shadow: 0 2px 6px color-mix(in srgb, var(--overlay) 40%, transparent);
  }
  .project-card-progress > .project-card-note {
    color: var(--text-muted);
  }
  .project-card-rings {
    display: flex;
    flex: 1;
    /* Shrinks, so the sparkline beside it stays inside the card, its right edge under the title hairline's end */
    min-width: 0;
    gap: var(--space-4);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .project-card-ring {
    flex: 0 1 56px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
  }
  .project-card-ring :global(.ring) {
    width: 100%;
    max-width: 48px;
    height: auto;
  }
  .project-card-ring-label {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--text-xs);
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  /* The active sprint's ring (T-335), the one the sprint line below is about: its name stands out, with a dot under
     it */
  .project-card-ring.active .project-card-ring-label {
    color: var(--text);
    font-weight: 600;
  }
  .project-card-ring.active {
    position: relative;
  }
  /* Out of the flow, so the card's rows stay level with the cards beside it */
  .project-card-ring.active::after {
    content: '';
    position: absolute;
    bottom: -6px;
    left: calc(50% - 2px);
    width: 4px;
    height: 4px;
    border-radius: var(--radius-round);
    background: var(--accent);
  }
  .project-card-phase,
  .project-card-note {
    margin: 0;
    font-size: var(--text-md);
  }
  .project-card-note {
    color: var(--text-muted);
  }
  /* The card's key figure (T-335): the active sprint and how far it is, a step above the lines below. One line, so the
     cards of a row keep their feet level: the name gives way (ellipsis), the counts don't */
  .project-card-phase {
    display: flex;
    min-width: 0;
    white-space: nowrap;
    font-size: var(--text-lg);
  }
  .project-card-phase-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 600;
  }
  .project-card-phase-count {
    flex-shrink: 0;
    font-variant-numeric: tabular-nums;
  }
  .project-card-sprint .overdue {
    color: var(--red);
  }
  /* A card with nothing to show (no numbers yet, a missing project): its note in the middle, so it looks empty on
     purpose (T-335) */
  .project-card > .project-card-note {
    margin: auto 0;
    padding: 0 var(--space-4);
    text-align: center;
    line-height: 1.6;
  }
  .project-card-note code {
    color: var(--text);
  }
  /* The task at work (or next up) as a mini task card on a stack of the others (T-335). The same height on every card,
     with or without a task, so the cards of a row line up (T-207): the card's two lines, its padding and the stack */
  .project-card-work {
    --task-bg: color-mix(in srgb, var(--text) 4%, var(--surface));
    --task-layer: color-mix(in srgb, var(--text) 2%, var(--surface));
    /* The mini card (52px), the deepest card's drop (12px) and a little room */
    min-height: 70px;
    margin: 0;
    padding: var(--space-1) 0 0;
    list-style: none;
    font-size: var(--text-sm);
    line-height: 17px;
  }
  .project-card-task {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    padding: var(--space-3) var(--space-5);
    border: 1px solid var(--border);
    border-left: 3px solid var(--accent);
    border-radius: var(--radius-md);
    background: var(--task-bg);
    white-space: nowrap;
    box-shadow: 0 1px 2px color-mix(in srgb, var(--overlay) 25%, transparent);
  }
  .project-card-work.next .project-card-task {
    border-left-color: var(--border);
  }
  /* The cards under it (up to 3): each deeper one further down and to the right, tilted, and more washed out */
  .project-card-work {
    position: relative;
  }
  .project-card-task {
    position: relative;
    z-index: 1;
  }
  .project-card-task-layer {
    position: absolute;
    top: 2px;
    left: 0;
    right: 0;
    /* The mini card's height: two 17px lines, a 2px gap, 7px padding and the border, top and bottom */
    height: 52px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--task-layer);
    box-shadow: 0 1px 2px color-mix(in srgb, var(--overlay) 20%, transparent);
    transform: translate(calc(var(--depth) * 5px), calc(var(--depth) * 4px)) rotate(var(--tilt));
    transform-origin: 30% 50%;
    opacity: calc(1 - var(--depth) * 0.08);
  }
  .project-card-task-top {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    color: var(--text-muted);
  }
  .project-card-task-top :global(.icon) {
    color: var(--accent);
  }
  .project-card-task-who {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .project-card-task .project-card-work-name {
    font-size: var(--text-md);
    font-weight: 500;
    color: var(--text);
  }
  .project-card-task-top .project-card-label,
  .project-card-last .project-card-label {
    margin-right: 0;
  }
  .project-card-task-top :global(.icon),
  .project-card-work-id,
  .project-card-next,
  .project-card-more {
    flex-shrink: 0;
  }
  .project-card-work-id {
    font-family: 'SF Mono', 'Fira Code', monospace;
    color: var(--text-muted);
  }
  .project-card-work-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .project-card-more {
    color: var(--text-muted);
    margin-left: auto;
  }
  /* One line of stats (T-255); on the narrowest cards it wraps rather than cut the agent time off */
  .project-card-stats {
    /* Right under the sprint line it belongs with (T-335), in place of the card's 12px gap */
    margin: calc(-1 * var(--space-6)) 0 0;
    font-size: 10.5px;
    line-height: 15px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  /* The branch and the latest PR (T-208) */
  .project-card-git {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    min-height: 20px;
    margin: 0;
    font-size: var(--text-sm);
    white-space: nowrap;
    color: var(--text-muted);
  }
  .project-card-git :global(.icon),
  .project-card-pr,
  .project-card-pr-state {
    flex-shrink: 0;
  }
  .project-card-branch {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-family: 'SF Mono', 'Fira Code', monospace;
    color: var(--text);
  }
  a.project-card-pr {
    color: var(--accent);
  }
  .project-card-pr-state {
    font-size: var(--text-xs);
    padding: 0 var(--space-3);
    border-radius: var(--radius-lg);
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .project-card-pr-state.merged {
    color: var(--purple);
    background: color-mix(in srgb, var(--purple) 12%, transparent);
  }
  /* The task finished last, cut off before its time and the sparkline */
  .project-card-last:has(.project-card-last-name) {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }
  .project-card-last :global(.icon) {
    flex-shrink: 0;
    color: var(--green);
  }
  .project-card-last-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* At the bottom of the card: the cards of a row are as tall as the tallest, so their feet line up. The task finished
     last, after when (T-335) */
  .project-card-foot {
    display: flex;
    align-items: center;
    min-width: 0;
    margin-top: auto;
    font-size: var(--text-sm);
  }
  .project-card-foot > * {
    max-width: 100%;
  }
  .project-card-last-when {
    white-space: nowrap;
  }
  .project-card-agents {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }
  .project-card-agents,
  .project-card-last {
    white-space: nowrap;
  }
  /* At the right of the title band, where the name ends */
  .project-card-spark {
    flex-shrink: 0;
  }
</style>
