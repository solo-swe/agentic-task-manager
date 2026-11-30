<script lang="ts">
  // The Omniboard's project filter (ATM-796, inbox IN-14): each project shown or left out, with All and None. The page
  // keeps the choice in its address (`?hide=`) and remembers it; this shows it and says what is shown
  import { DropdownMenu } from 'bits-ui';
  import Icon from '../ui/Icon.svelte';

  let {
    projects,
    hidden,
    onchoose,
  }: {
    /** The projects it can show, in the page's order */
    projects: readonly { id: string; name: string }[];
    /** Those left out */
    hidden: readonly string[];
    /** Another choice: the projects left out, in the projects' order */
    onchoose: (hidden: string[]) => void;
  } = $props();

  let open = $state(false);
  const left = $derived(new Set(hidden));
  const showing = $derived(projects.filter((p) => !left.has(p.id)));
  const label = $derived(
    showing.length === projects.length
      ? 'All projects'
      : showing.length === 0
        ? 'No projects'
        : showing.length === 1
          ? showing[0]!.name
          : `${showing.length} of ${projects.length} projects`,
  );

  /** `id` shown, or left out, the others as they are, in the projects' order */
  function toggle(id: string) {
    const leftOutNext = (p: { id: string }) => (p.id === id ? !left.has(id) : left.has(p.id));
    onchoose(projects.filter(leftOutNext).map((p) => p.id));
  }
</script>

<span class="board-projects-anchor">
  <DropdownMenu.Root bind:open>
    <DropdownMenu.Trigger>
      {#snippet child({ props })}
        <button
          {...props}
          class="board-projects"
          id="board-projects"
          aria-label="Projects: {label}; choose others"
          data-hidden={hidden.join(',')}
          ><Icon name="folder" size={14} /><span class="board-projects-label">{label}</span><Icon
            name="chevron-down"
            size={14}
          /></button
        >
      {/snippet}
    </DropdownMenu.Trigger>
    <DropdownMenu.ContentStatic preventScroll={false} aria-label="Projects">
      {#snippet child({ props })}
        <span {...props} class="menu board-projects-menu" id="board-projects-menu">
          <DropdownMenu.Item closeOnSelect={false} onSelect={() => onchoose([])}>
            {#snippet child({ props })}
              <button {...props} class="menu-item" data-choice="all">All</button>
            {/snippet}
          </DropdownMenu.Item>
          <DropdownMenu.Item closeOnSelect={false} onSelect={() => onchoose(projects.map((p) => p.id))}>
            {#snippet child({ props })}
              <button {...props} class="menu-item" data-choice="none">None</button>
            {/snippet}
          </DropdownMenu.Item>
          <DropdownMenu.Separator class="menu-separator" />
          {#each projects as project (project.id)}
            <DropdownMenu.CheckboxItem
              checked={!left.has(project.id)}
              closeOnSelect={false}
              onCheckedChange={() => toggle(project.id)}
            >
              {#snippet child({ props, checked })}
                <button {...props} class="menu-item" data-project={project.id}
                  ><span class="board-projects-check"
                    >{#if checked}<Icon name="check" size={14} />{/if}</span
                  >{project.name}</button
                >
              {/snippet}
            </DropdownMenu.CheckboxItem>
          {/each}
        </span>
      {/snippet}
    </DropdownMenu.ContentStatic>
  </DropdownMenu.Root>
</span>

<style>
  .board-projects-anchor {
    position: relative;
    display: inline-flex;
  }
  .board-projects {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    height: 28px;
    padding: 0 var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
    white-space: nowrap;
  }
  .board-projects:hover {
    border-color: var(--accent);
  }
  .board-projects-label {
    max-width: 14rem;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .board-projects-menu {
    gap: var(--space-1);
  }
  .board-projects-menu :global(.menu-item) {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    padding: var(--space-3) var(--space-4);
    border: none;
    border-radius: var(--radius-md);
    background: none;
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
  }
  .board-projects-menu :global(.menu-item:hover),
  .board-projects-menu :global(.menu-item[data-highlighted]) {
    background: var(--surface2);
  }
  .board-projects-menu :global(.menu-separator) {
    height: 1px;
    margin: var(--space-1) 0;
    background: var(--border);
  }
  .board-projects-check {
    display: inline-flex;
    width: 14px;
  }
</style>
