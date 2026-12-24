<script lang="ts">
  import { BACKLOG } from '../filters';
  import { formatMinutes } from '../format';
  import { currentAddress } from '../navigation';
  import { sprintBoardAddress, statusListAddress } from '../sprint-param';
  import { actorsOf, vocabCounts } from '../projectinfo';
  import { histogramOf, numbersOf } from '../projectstats';
  import { repositoryOf } from '../repo';
  import { dashboard } from '../state.svelte';
  import { valueCounts, type ValueGroup } from '../tally';
  import InfoTip from '../ui/InfoTip.svelte';
  import ProjectLogo from '../ui/ProjectLogo.svelte';
  import SprintMarker from '../progress/SprintMarker.svelte';
  import TaskTimeHistogram from '../progress/TaskTimeHistogram.svelte';
  import TimelineStrip from '../timeline/TimelineStrip.svelte';

  // The project as a whole (docs/project-stats-proposal.md, T-252): who worked on it, how it pushes, and its
  // vocabularies, Information on the left; Stats on the right (T-253). From the history, archived tasks too, and
  // whatever the search and filters: it describes the project, not the slice on screen. Counted by atm's tally, the
  // archive's added (ATM-1230): the page loads no task for it
  const vocab = $derived(dashboard.vocab);
  const uses = (group: ValueGroup) => valueCounts(dashboard.tally, true, group);

  const project = $derived({
    id: dashboard.projectId ?? '',
    name: dashboard.projectName,
    logo: dashboard.projects.find((p) => p.id === dashboard.projectId)?.logo,
  });
  const repository = $derived(repositoryOf(dashboard.meta));
  const workflow = $derived(dashboard.vocab.workflow);
  // Who worked on it, its numbers and the time per task: atm's (ATM-722), over the whole history
  const who = $derived(actorsOf(dashboard.stats));
  const histogram = $derived(histogramOf(dashboard.stats));
  const counts = $derived(
    vocabCounts(
      { type: uses('type'), status: uses('status'), priority: uses('priority'), label: uses('label') },
      vocab,
      dashboard.sprints,
    ),
  );
  // Each component with how many tasks (archived ones too) are in it
  const componentCounts = $derived.by(() => {
    const inComponent = uses('component');
    return dashboard.components.map((c) => ({ ...c, count: inComponent.get(c.id) ?? 0 }));
  });
  // Closed sprints fold away, like on the Progress tab
  let showClosed = $state(false);
  const open = $derived(counts.sprints.filter((s) => s.state !== 'closed'));
  const closed = $derived(counts.sprints.filter((s) => s.state === 'closed'));
  const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`;

  // Links into the Board and the List (ATM-756, docs/sidebar-overhaul-design.md §2.4): to this project's pages, in its
  // workspace, which is all they take from the address (read again for another project)
  const here = $derived(dashboard.projectId === null ? '' : currentAddress());
  /** The statuses whose counts open the List: to do, in review, blocked */
  const LISTED_KINDS = new Set(['todo', 'review', 'blocked']);
  /** A status count clicked: the List of its tasks, with the status in the Filters, in place; ⌘ or Ctrl the link's own
   * way (a tab of its own, the status in its address too: ATM-894) */
  function openStatus(e: MouseEvent, status: string) {
    if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    dashboard.showStatus(status);
  }

  // Stats (T-253)
  const stats = $derived(numbersOf(dashboard.stats));
  const hours = (msValue: number) => (msValue ? formatMinutes(msValue / 60_000) : '0 m');
  const day = (t: number) =>
    new Date(t).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' });
  const span = (msValue: number) => {
    const days = Math.round(msValue / 86_400_000);
    return days >= 1 ? plural(days, 'day') : hours(msValue);
  };
  const numbers = $derived([
    {
      key: 'started',
      value: stats.started === null ? '–' : day(stats.started),
      label: 'started',
      title: 'When the first task was created',
    },
    {
      key: 'duration',
      value: stats.duration ? span(stats.duration.to - stats.duration.from) : '–',
      label: stats.duration?.ongoing ? 'so far' : 'duration',
      title: stats.duration
        ? `From the first task started (${day(stats.duration.from)}) to ${stats.duration.ongoing ? 'now: tasks are still open' : `the last one done (${day(stats.duration.to)})`}`
        : 'No task has been started yet',
    },
    {
      key: 'tasks',
      value: String(stats.tasks.total),
      label: 'tasks',
      title: `${stats.tasks.done} done, ${stats.tasks.open} open, ${stats.tasks.skipped} skipped (archived tasks count as done)`,
    },
    {
      key: 'sprints',
      value: String(stats.sprints.total),
      label: `sprints · ${stats.sprints.closed} closed`,
      title: 'The project’s sprints, and how many of them are closed',
    },
    {
      key: 'commits',
      value: String(stats.taskCommits),
      label: 'task commits',
      title: 'One per task: the commit atm made when finishing it. Fix-ups and other commits are not counted',
    },
    {
      key: 'prs',
      value: stats.pullRequests === null ? '–' : String(stats.pullRequests),
      label: 'pull requests',
      title:
        stats.pullRequests === null
          ? 'This project pushes straight to its branch'
          : 'Pull requests recorded on tasks (atm pr)',
    },
    {
      key: 'agent-time',
      value: hours(stats.agentMs),
      label: 'agent time',
      title: `Parallel agents add up: ${hours(stats.aloneMs)} on tasks agents did alone, ${hours(stats.withYouMs)} on tasks done with you`,
    },
    {
      key: 'most',
      value: String(stats.maxAgents),
      label: 'most at once',
      title: 'The most agents working at the same moment',
    },
  ]);
</script>

<div class="project-view" id="project">
  <!-- The logo and the name; no description line under it (T-267) -->
  <header class="project-head">
    <ProjectLogo {project} size={40} />
    <h2 class="project-title">
      <span id="project-name">{project.name}</span>
      <InfoTip label="the Project tab" id="project-info-tip">
        <p>
          The whole project: every task, archived ones too. The search and filters don't apply here, as they do on the
          other tabs.
        </p>
      </InfoTip>
    </h2>
  </header>

  <!-- The last two weeks (ATM-819, docs/timeline-design.md §5): a click opens the Timeline there -->
  {#if dashboard.projectId}<TimelineStrip project={dashboard.projectId} />{/if}

  <div class="project-columns">
    <section class="project-card" id="project-info" aria-labelledby="project-info-title">
      <h3 class="menu-label" id="project-info-title">Information</h3>
      <dl class="project-facts">
        <dt>Repository</dt>
        <dd id="project-repository">
          {#if repository}
            <a href={repository} target="_blank" rel="noopener noreferrer">{repository.replace(/^https?:\/\//, '')}</a>
          {:else}
            <span class="muted">Not set: <code>atm repository set &lt;url&gt;</code></span>
          {/if}
        </dd>
        <dt>Workflow</dt>
        <dd id="project-workflow">
          {#if workflow}
            <div>{workflow.type}{workflow.base ? ` → ${workflow.base}` : ''}</div>
            <div class="muted">{workflow.verify ? 'Verifies before pushing' : 'Pushes without verifying'}</div>
            {#if workflow.commitTemplate}<div><code>{workflow.commitTemplate}</code></div>{/if}
            {#if workflow.trailers.length}
              <div class="muted">
                Required trailers: {#each workflow.trailers as line (line)}<code>{line}</code>
                {/each}
              </div>
            {/if}
          {:else}
            <span class="muted">Not set: <code>/atm-push</code> asks the first time</span>
          {/if}
        </dd>
        <dt>People</dt>
        <dd id="project-people">
          {#each who.people as p (p.name)}
            <div class="project-person" data-name={p.name}>
              {p.name}
              <span class="muted">created {p.created} · started {p.started} · completed {p.completed}</span>
            </div>
          {:else}
            <span class="muted">None recorded</span>
          {/each}
        </dd>
        <dt>Agents</dt>
        <dd id="project-agents">
          {plural(who.agents.sessions, 'session')} · started {who.agents.started} · completed {who.agents.completed}
          · {who.agents.agentMs ? formatMinutes(who.agents.agentMs / 60_000) : '0 m'} agent time
        </dd>
      </dl>

      <h4 class="menu-label">Vocabulary</h4>
      <dl class="project-facts project-vocab" id="project-vocab">
        <!-- The sprints in the planning order, the backlog, then the closed ones, folded (T-323) -->
        <dt>Sprints</dt>
        <dd id="project-sprints">
          <!-- Each a link to the Board on it (ATM-756, docs/sidebar-overhaul-design.md §2.4), in place in the tab -->
          {#each open as s (s.id)}
            <a
              class="vocab-item vocab-link"
              data-sprint={s.id}
              data-state={s.state}
              href={sprintBoardAddress(here, s.id)}
              title="The Board on {s.id}"><SprintMarker state={s.state} />{s.id} <strong>{s.count}</strong></a
            >
          {/each}
          {#if counts.backlog || counts.sprints.length}
            <a
              class="vocab-item vocab-link"
              data-sprint="backlog"
              href={sprintBoardAddress(here, BACKLOG)}
              title="The Board on the backlog">Backlog <strong>{counts.backlog}</strong></a
            >
          {/if}
          {#if showClosed}
            {#each closed as s (s.id)}
              <a
                class="vocab-item vocab-link"
                data-sprint={s.id}
                data-state={s.state}
                href={sprintBoardAddress(here, s.id)}
                title="The Board on {s.id}"><SprintMarker state={s.state} />{s.id} <strong>{s.count}</strong></a
              >
            {/each}
          {/if}
          {#if closed.length}
            <button class="link-button" id="project-closed-toggle" onclick={() => (showClosed = !showClosed)}
              >{showClosed ? 'Hide closed' : `▸ ${closed.length} closed`}</button
            >
          {/if}
        </dd>
        <!-- The parts of the project (atm components), with their files' globs on hover (T-323) -->
        <dt>Components</dt>
        <dd id="project-components">
          {#each componentCounts as c (c.id)}
            <span
              class="vocab-item"
              data-component={c.id}
              title={c.paths.length ? `${c.id}: ${c.paths.join(', ')}` : `${c.id}: no files yet`}
              >{c.label} <strong>{c.count}</strong></span
            >
          {:else}
            <span class="muted">None: <code>atm components add</code></span>
          {/each}
        </dd>
        <dt>Labels</dt>
        <dd id="project-labels">
          {#each counts.labels as l (l.id)}
            <span class="vocab-item" data-label={l.id} title={l.text === l.id ? undefined : l.id}
              >{l.text} <strong>{l.count}</strong></span
            >
          {:else}
            <span class="muted">None</span>
          {/each}
        </dd>
        <dt>Types</dt>
        <dd id="project-types">
          {#each counts.types as t (t.id)}
            <span class="vocab-item" data-type={t.id}>{t.label} <strong>{t.count}</strong></span>
          {/each}
        </dd>
        <dt>Statuses</dt>
        <dd id="project-statuses">
          {#each counts.statuses as s (s.id)}
            {@const text = `${s.label}${s.kind && s.kind !== s.id ? ` (${s.kind})` : ''}`}
            {#if s.kind && LISTED_KINDS.has(s.kind)}
              <!-- To do, in review, blocked: the List of those tasks, every sprint (ATM-756) -->
              <a
                class="vocab-item vocab-link"
                data-status={s.id}
                href={dashboard.statusesAddress(statusListAddress(here), [s.id])}
                title="The List of the tasks {s.label.toLowerCase()}"
                onclick={(e) => openStatus(e, s.id)}>{text} <strong>{s.count}</strong></a
              >
            {:else}
              <span class="vocab-item" data-status={s.id}>{text} <strong>{s.count}</strong></span>
            {/if}
          {/each}
        </dd>
        <dt>Priorities</dt>
        <dd id="project-priorities">
          {#each counts.priorities as p (p.id)}
            <span class="vocab-item" data-priority={p.id}
              >{p.id} {p.label}{p.isDefault ? ' (default)' : ''} <strong>{p.count}</strong></span
            >
          {/each}
        </dd>
      </dl>
    </section>

    <section class="project-card" id="project-stats" aria-labelledby="project-stats-title">
      <h3 class="menu-label project-card-title">
        <span id="project-stats-title">Stats</span>
        <InfoTip label="the stats">
          <p>
            The whole project, archived tasks included. <strong>Agent time</strong> is the work time of every task, from its
            start until it asked for a review or was done; agents working in parallel add up. Hover a number for how it is
            counted.
          </p>
          <p>
            <strong>Task commits</strong> and <strong>pull requests</strong> are those atm recorded on tasks: atm doesn't
            read git history here.
          </p>
        </InfoTip>
      </h3>
      <div class="project-numbers">
        {#each numbers as n (n.key)}
          <div class="project-number" data-stat={n.key} title={n.title}>
            <span class="kpi-value">{n.value}</span>
            <span class="kpi-label">{n.label}</span>
          </div>
        {/each}
      </div>
      {#if stats.parallelism !== null}
        <p class="project-parallelism" id="project-parallelism">
          {stats.parallelism.toFixed(1)} agents working on average while any works
        </p>
      {/if}
      {#if histogram}<TaskTimeHistogram {histogram} />{/if}
    </section>
  </div>
</div>

<style>
  /* ATM-1144: from app.css. The Project tab (T-252): the logo and name, then Information and Stats side by side,
     stacked when narrow. Its cards' frame (.project-card, its h4 and title) is shared with the overview's and the last
     two weeks' cards and stays in app.css. */
  .project-view {
    padding: var(--space-2) var(--space-2) var(--space-6);
  }
  .project-head {
    display: flex;
    align-items: center;
    gap: var(--space-6);
    margin-bottom: var(--space-7);
  }
  .project-title {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    font-size: var(--text-2xl);
  }
  /* Its own and its parts' (the time per task, the last two weeks) */
  .project-view :global(.muted) {
    color: var(--text-muted);
  }
  .project-view :global(.link-button) {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
  }
  /* Side by side, the two panels end at the same height (T-268); stacked, each row is as tall as its panel */
  .project-columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(340px, 1fr));
    gap: var(--space-7);
    align-items: stretch;
  }
  /* Stats (T-253): the numbers in a grid, each with its label under it */
  .project-numbers {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
    gap: var(--space-6) var(--space-7);
    margin-top: var(--space-6);
  }
  .project-number {
    display: flex;
    flex-direction: column;
  }
  .project-parallelism {
    margin-top: var(--space-6);
    font-size: var(--text-md);
    color: var(--text-muted);
  }
  .project-facts {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-4) var(--space-7);
    margin-top: var(--space-5);
    font-size: var(--text-md);
  }
  .project-facts dt {
    color: var(--text-muted);
  }
  .project-facts dd {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .project-vocab dd {
    flex-direction: row;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-6);
  }
  .vocab-item strong {
    font-variant-numeric: tabular-nums;
  }
  /* A sprint or a status that opens the Board or the List (ATM-756): the text's own color, a link on hover */
  .vocab-link {
    color: inherit;
    text-decoration: none;
  }
  .vocab-link:hover {
    color: var(--accent);
    text-decoration: underline;
  }
</style>
