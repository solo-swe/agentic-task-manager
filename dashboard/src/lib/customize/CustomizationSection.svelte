<script lang="ts">
  // Settings ▸ Customization (ATM-903, docs/ui-simplification-design.md §5): which tabs the user's pages show, in which
  // order. The default project view, the All Projects view with its Overview's timeline strip, and the project shown's
  // own view (or the one the dialog was opened at), which uses the default one until unchecked. Show everything and
  // Back to the defaults each ask first (§5.4). Every change shows at once and is kept by atm (§6).
  import {
    defaultCustomization,
    everything,
    ownView,
    withOwnView,
    withView,
    type Customization,
    type ViewChoice,
    type ViewTab,
  } from '../customization';
  import { customization } from '../customization.svelte';
  import { dashboard } from '../state.svelte';
  import { OVERVIEW_LABELS, VIEW_LABELS } from '../tabs';
  import ViewList from './ViewList.svelte';

  const c = $derived(customization.value);

  /** The project whose own view shows: the one the dialog was opened at, else the page's */
  const project = $derived.by(() => {
    const editing = customization.editing;
    if (editing?.kind === 'project') return { workspace: editing.workspace, id: editing.project };
    const route = dashboard.route;
    return route.page === 'project' ? { workspace: dashboard.workspace, id: route.id } : null;
  });
  const projectKey = $derived.by(() => {
    if (!project) return '';
    const listed = dashboard.projects.find((p) => p.id === project.id);
    return listed ? listed.summary?.key || listed.name : project.id;
  });
  const own = $derived(project ? ownView(c, project.workspace, project.id) : null);

  /** The reset asked about, until confirmed or canceled */
  let asking = $state<'everything' | 'defaults' | null>(null);

  const change = (next: Customization) => void customization.change(next);
  const changeView = (choice: ViewChoice) => (view: ViewTab[]) => change(withView(c, choice, view));

  function reset() {
    change(asking === 'everything' ? everything() : defaultCustomization());
    asking = null;
  }

  /** Escape cancels the question, not the dialog */
  function escape(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    asking = null;
  }
</script>

<div class="customization" id="customization">
  <ViewList
    id="customize-default"
    title="Default project view"
    view={c.project_view}
    labels={VIEW_LABELS}
    onchange={changeView({ kind: 'default' })}
  >
    <p class="menu-note">The tabs every project shows, unless it has its own view.</p>
  </ViewList>

  <ViewList
    id="customize-all"
    title="All Projects view"
    view={c.all_projects_view}
    labels={OVERVIEW_LABELS}
    onchange={changeView({ kind: 'all' })}
  >
    {#snippet after(tab)}
      {#if tab === 'projects'}
        <li class="customize-option">
          <label
            ><input
              type="checkbox"
              id="customize-timeline-strip"
              checked={c.timeline_strip}
              onchange={(e) => change({ ...c, timeline_strip: e.currentTarget.checked })}
            /> Show the timeline strip on Overview</label
          >
        </li>
      {/if}
    {/snippet}
  </ViewList>

  {#if project}
    {@const choice: ViewChoice = { kind: 'project', workspace: project.workspace, project: project.id }}
    {#if own}
      <ViewList
        id="customize-project"
        title="{projectKey} view"
        view={own}
        labels={VIEW_LABELS}
        onchange={changeView(choice)}
      >
        {@render useDefault(false)}
      </ViewList>
    {:else}
      <section class="customize-view" aria-labelledby="customize-project-title">
        <h4 class="menu-label" id="customize-project-title">{projectKey} view</h4>
        {@render useDefault(true)}
      </section>
    {/if}
  {/if}

  {#snippet useDefault(checked: boolean)}
    <label class="customize-option"
      ><input
        type="checkbox"
        id="customize-project-default"
        {checked}
        onchange={(e) => project && change(withOwnView(c, project.workspace, project.id, !e.currentTarget.checked))}
      /> Use the default project view</label
    >
  {/snippet}

  {#if customization.problem}
    <p class="customize-problem" id="customize-problem" role="alert">{customization.problem}</p>
  {/if}

  {#if asking}
    {@const action = asking === 'everything' ? 'Show everything' : 'Back to the defaults'}
    <div class="customize-confirm" id="customize-confirm" role="group" aria-label={action}>
      <p>
        {asking === 'everything'
          ? 'Every tab of every view, and the timeline strip?'
          : 'Kanban only in projects, Overview only in All Projects?'}
        Projects’ own views are dropped.
      </p>
      <div class="customize-actions">
        <button
          class="customize-button"
          id="customize-confirm-no"
          {@attach (b: HTMLButtonElement) => b.focus()}
          onkeydown={escape}
          onclick={() => (asking = null)}>Cancel</button
        >
        <button class="customize-button primary" id="customize-confirm-yes" onkeydown={escape} onclick={reset}
          >{action}</button
        >
      </div>
    </div>
  {:else}
    <div class="customize-actions">
      <button class="customize-button" id="customize-everything" onclick={() => (asking = 'everything')}
        >Show everything</button
      >
      <button class="customize-button" id="customize-defaults" onclick={() => (asking = 'defaults')}
        >Back to the defaults</button
      >
    </div>
  {/if}
</div>
