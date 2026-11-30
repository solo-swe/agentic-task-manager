<script lang="ts">
  // The All projects board's legend (ATM-795): each project on it, its logo, name and colour, the colour its cards are
  // marked with. Its swatch picks another of the palette's, or the project's own again.
  import { DropdownMenu } from 'bits-ui';
  import { PROJECT_COLOR_COUNT, projectColor } from '../project-colors';
  import Icon from '../ui/Icon.svelte';
  import ProjectLogo from '../ui/ProjectLogo.svelte';

  let {
    projects,
    colors,
    picked,
    onpick,
  }: {
    /** The projects on the board, in the board's order */
    projects: readonly { id: string; name: string; logo?: string | null }[];
    /** Each one's colour, a palette index */
    colors: ReadonlyMap<string, number>;
    /** Those the user picked */
    picked: Readonly<Record<string, number>>;
    /** A colour picked for a project, or `null` for its own */
    onpick: (id: string, index: number | null) => void;
  } = $props();

  const palette = Array.from({ length: PROJECT_COLOR_COUNT }, (_, i) => i);
</script>

<ul class="board-legend" id="board-legend" aria-label="The projects' colours">
  {#each projects as project (project.id)}
    {@const color = colors.get(project.id) ?? 0}
    <li class="board-legend-item" data-project={project.id} data-color={color}>
      <DropdownMenu.Root>
        <DropdownMenu.Trigger>
          {#snippet child({ props })}
            <button
              {...props}
              class="board-legend-swatch"
              style:--project-color={projectColor(color)}
              aria-label="{project.name}'s colour: pick another"
              title="Pick {project.name}'s colour"
            ></button>
          {/snippet}
        </DropdownMenu.Trigger>
        <DropdownMenu.ContentStatic preventScroll={false} aria-label="{project.name}'s colour">
          {#snippet child({ props })}
            <span {...props} class="menu board-legend-menu">
              <span class="board-legend-palette">
                {#each palette as index (index)}
                  <DropdownMenu.Item onSelect={() => onpick(project.id, index)}>
                    {#snippet child({ props })}
                      <button
                        {...props}
                        class="board-legend-choice"
                        style:--project-color={projectColor(index)}
                        data-index={index}
                        aria-label="Colour {index + 1}"
                        aria-current={index === color ? 'true' : undefined}
                        >{#if index === color}<Icon name="check" size={12} />{/if}</button
                      >
                    {/snippet}
                  </DropdownMenu.Item>
                {/each}
              </span>
              {#if project.id in picked}
                <DropdownMenu.Item onSelect={() => onpick(project.id, null)}>
                  {#snippet child({ props })}
                    <button {...props} class="menu-item board-legend-own">Its own colour</button>
                  {/snippet}
                </DropdownMenu.Item>
              {/if}
            </span>
          {/snippet}
        </DropdownMenu.ContentStatic>
      </DropdownMenu.Root>
      <ProjectLogo {project} size={14} color={projectColor(color)} />
      <span class="board-legend-name">{project.name}</span>
    </li>
  {/each}
</ul>

<style>
  .board-legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3) var(--space-7);
    list-style: none;
    margin: 0 0 var(--space-5);
    padding: 0;
  }
  .board-legend-item {
    align-items: center;
    color: var(--text-muted);
    display: inline-flex;
    font-size: var(--text-xs);
    gap: var(--space-3);
    /* the colour menu (`.menu`) opens under its swatch, not under the board (CR-197) */
    position: relative;
  }
  .board-legend-swatch,
  .board-legend-choice {
    align-items: center;
    background: var(--project-color);
    border: 1px solid color-mix(in srgb, var(--text) 20%, transparent);
    border-radius: var(--radius-round);
    color: var(--bg);
    cursor: pointer;
    display: inline-flex;
    height: 12px;
    justify-content: center;
    padding: 0;
    width: 12px;
  }
  .board-legend-choice {
    height: 20px;
    width: 20px;
  }
  .board-legend-swatch:hover,
  .board-legend-choice:hover,
  :global(.board-legend-choice[data-highlighted]) {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .board-legend-palette {
    display: grid;
    gap: var(--space-3);
    grid-template-columns: repeat(4, 20px);
    padding: var(--space-3);
  }
  .board-legend-own {
    background: none;
    border: none;
    border-radius: var(--radius-md);
    color: var(--text);
    cursor: pointer;
    font: inherit;
    font-size: var(--text-sm);
    padding: var(--space-3) var(--space-4);
    text-align: left;
    width: 100%;
  }
  .board-legend-own:hover,
  :global(.board-legend-own[data-highlighted]) {
    background: var(--surface2);
  }
</style>
