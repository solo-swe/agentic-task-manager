<script lang="ts">
  // The project selector next to the title (docs/multi-project-dashboard-proposal.md 3.4): the app's Projects rows as
  // a menu (ATM-904, docs/ui-simplification-design.md §4): the workspace's projects in its order, each with its
  // progress and a dot when something needs you, then All Projects when it has more than one. It opens in Bits UI's
  // popover (T-431): focus moves to the filter, Escape or a click outside closes it, and focus goes back to the button.
  // In it, Bits UI's Combobox (ATM-745): typing filters, the arrows move the highlighted row (`data-highlighted`),
  // Enter or a click opens it; the current project is the selected item (`aria-selected`), and the highlight starts
  // there. Home and End move the caret in the filter, as the WAI-ARIA combobox pattern has them.
  // The Workspaces screen is the ⋯ menu's (ATM-964).
  import { Combobox, Popover } from 'bits-ui';
  import { needsYou } from '../projects';
  import { dashboard } from '../state.svelte';
  import Icon from '../ui/Icon.svelte';
  import ProjectLogo from '../ui/ProjectLogo.svelte';

  /** All Projects' value: the Combobox takes '' as nothing selected */
  const OVERVIEW = 'overview';

  /** `badge`: the other projects' needs-you count on the button (the browser's title bar); the app's tab label
   * shows none (T-513). `floating`: the list drawn over the page, placed by the button, rather than inside the
   * button's box: in a tab, whose strip scrolls and so clips what is inside it (ATM-684) */
  let { badge = true, floating = false }: { badge?: boolean; floating?: boolean } = $props();

  let open = $state(false);
  let query = $state('');

  const current = $derived(dashboard.route.page === 'project' ? dashboard.route.id : OVERVIEW);
  /** What needs the user in the other projects: the badge on the button (tasks and code reviews, ATM-606) */
  const othersNeed = $derived(
    badge ? dashboard.projects.filter((p) => p.id !== current && !p.missing).reduce((n, p) => n + needsYou(p), 0) : 0,
  );
  const shown = $derived(dashboard.projects.filter((p) => p.name.toLowerCase().includes(query.trim().toLowerCase())));
  /** All Projects is a row only with more than one project (CR-279), and listed while the filter fits its name */
  const withAll = $derived(dashboard.projects.length > 1 && 'all projects'.includes(query.trim().toLowerCase()));
  const optionId = (id: string) => (id === OVERVIEW ? 'project-option-overview' : `project-option-${id}`);

  /** Opening: the whole list again */
  function onOpenChange(next: boolean) {
    if (next) query = '';
  }

  let filter = $state<HTMLInputElement | null>(null);

  function choose(id: string) {
    open = false;
    if (id && id !== current) dashboard.openProject(id === OVERVIEW ? null : id);
  }
</script>

<div class="menu-anchor project-selector">
  <!-- Open, typing goes to the filter field -->
  <Popover.Root bind:open {onOpenChange} onOpenChangeComplete={(next) => next && filter?.focus()}>
    <Popover.Trigger>
      {#snippet child({ props })}
        <button
          {...props}
          class="project-switch"
          id="project-selector"
          aria-label={othersNeed
            ? `Switch project (${othersNeed} task${othersNeed === 1 ? '' : 's'} in other projects need you)`
            : 'Switch project'}
          title="Switch project"
        >
          <Icon name="chevron-down" size={16} />
          {#if othersNeed}<span class="project-switch-badge" id="other-projects-need">{othersNeed}</span>{/if}
        </button>
      {/snippet}
    </Popover.Trigger>
    {#if floating}
      <Popover.Portal>
        <Popover.Content role="dialog" aria-label="Projects" side="bottom" align="start" sideOffset={6}>
          {#snippet child({ props, wrapperProps })}
            <div {...wrapperProps}>
              <div {...props} class="menu project-menu floating" id="project-menu">{@render list()}</div>
            </div>
          {/snippet}
        </Popover.Content>
      </Popover.Portal>
    {:else}
      <Popover.ContentStatic role="dialog" aria-label="Projects">
        {#snippet child({ props })}
          <div {...props} class="menu project-menu" id="project-menu">{@render list()}</div>
        {/snippet}
      </Popover.ContentStatic>
    {/if}
  </Popover.Root>
</div>

{#snippet list()}
  <!-- Open while the popover is: closing the list (Escape, a choice) closes the popover -->
  <Combobox.Root
    type="single"
    value={current}
    {open}
    onOpenChange={(next) => !next && (open = false)}
    onValueChange={choose}
    allowDeselect={false}
  >
    <Combobox.Input
      bind:ref={filter}
      class="project-filter"
      id="project-filter"
      placeholder="Filter projects"
      autocomplete="off"
      aria-label="Filter projects"
      oninput={(e) => (query = e.currentTarget.value)}
    />
    <!-- Focus stays in the filter; closed, the popover gives it back to the button. A disabled item gets
         aria-disabled from here: Bits UI marks it data-disabled only -->
    <Combobox.ContentStatic preventScroll={false}>
      {#snippet child({ props })}
        <ul {...props} class="project-options" id="project-options" aria-label="Projects">
          {#each shown as project (project.id)}
            {@const percent = project.summary?.percent ?? 0}
            <Combobox.Item value={project.id} label={project.name} disabled={project.missing} id={optionId(project.id)}>
              {#snippet child({ props })}
                <li
                  {...props}
                  class="project-option"
                  class:missing={project.missing}
                  role="option"
                  aria-disabled={project.missing}
                  data-id={project.id}
                  title={project.path}
                >
                  <ProjectLogo {project} size={16} />
                  <span class="project-option-name">{project.name}</span>
                  {#if project.missing}
                    <span class="project-option-note">not found</span>
                  {:else}
                    {#if needsYou(project)}
                      <span class="project-option-dot" title="{needsYou(project)} need you" aria-label="needs you"
                      ></span>
                    {/if}
                    <span class="project-option-bar" aria-label="{percent}% done"
                      ><span class="project-option-fill" style:width="{percent}%"></span></span
                    >
                  {/if}
                </li>
              {/snippet}
            </Combobox.Item>
          {/each}
          {#if withAll}
            <!-- All Projects, set apart under the projects, as the app's row is -->
            <Combobox.Item value={OVERVIEW} label="All Projects" id={optionId(OVERVIEW)}>
              {#snippet child({ props })}
                <li {...props} class="project-option all" data-id="overview">
                  <!-- Where each project shows its logo (T-348) -->
                  <span class="project-option-icon"><Icon name="layout-grid" size={16} /></span>
                  <span class="project-option-name">All Projects</span>
                </li>
              {/snippet}
            </Combobox.Item>
          {/if}
          {#if !withAll && !shown.length}
            <li class="project-option-empty">No project matches</li>
          {/if}
        </ul>
      {/snippet}
    </Combobox.ContentStatic>
  </Combobox.Root>
{/snippet}
