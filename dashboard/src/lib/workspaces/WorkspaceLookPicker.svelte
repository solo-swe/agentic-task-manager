<script lang="ts">
  // A workspace's mark on the Workspaces screen (ATM-844), a button: a click shows its colors and icons, and a click on
  // one picks it (`onpick`), the menu staying open for the other. Its initial is the mark without an icon; no color
  // shows it neutral. The icons (ATM-885): every workspace icon, Lucide's, in a scrolling grid, each drawn in the
  // workspace's color, so the choice shows as it will look.
  import { Popover } from 'bits-ui';
  import type { WorkspaceEntry } from '../load';
  import { WORKSPACE_COLORS, workspaceColor } from '../project-colors';
  import WorkspaceMark, { workspaceName } from '../ui/WorkspaceMark.svelte';
  import { iconLabel, WORKSPACE_ICONS } from './workspace-icons';

  let {
    workspace,
    onpick,
    id = 'workspace-look',
    size = 48,
  }: {
    workspace: WorkspaceEntry;
    onpick: (look: { icon?: string; color?: string }) => void;
    /** Prefix for the IDs: `<id>-trigger`, `<id>-menu` */
    id?: string;
    size?: number;
  } = $props();

  let open = $state(false);
  const initial = $derived([...workspaceName(workspace)][0]?.toUpperCase() || '?');
  const capital = (c: string) => c[0].toUpperCase() + c.slice(1);
</script>

<Popover.Root bind:open>
  <Popover.Trigger>
    {#snippet child({ props })}
      <button
        {...props}
        class="workspace-look-trigger"
        id="{id}-trigger"
        title="Its icon and color"
        aria-label="Icon and color of {workspaceName(workspace)}"
      >
        <WorkspaceMark {workspace} {size} />
      </button>
    {/snippet}
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content role="dialog" aria-label="Icon and color" side="bottom" align="start" sideOffset={6}>
      {#snippet child({ props, wrapperProps })}
        <div {...wrapperProps}>
          <div {...props} class="menu workspace-look-menu" id="{id}-menu">
            <span class="menu-label">Color</span>
            <div class="workspace-swatches" role="group" aria-label="Color">
              {#each ['', ...WORKSPACE_COLORS] as color (color)}
                <button
                  class="workspace-swatch"
                  class:none={!color}
                  data-color={color}
                  style:--swatch={workspaceColor(color)}
                  aria-label={color ? capital(color) : 'No color'}
                  title={color ? capital(color) : 'No color'}
                  aria-pressed={(workspace.color ?? '') === color}
                  onclick={() => onpick({ color })}
                ></button>
              {/each}
            </div>
            <span class="menu-label">Icon</span>
            <div
              class="workspace-icons"
              role="group"
              aria-label="Icon"
              style:--icon-color={workspaceColor(workspace.color) ?? 'var(--text)'}
            >
              <button
                class="workspace-icon-choice initial"
                data-icon=""
                aria-label="Its initial"
                title="Its initial"
                aria-pressed={!WORKSPACE_ICONS.has(workspace.icon ?? '')}
                onclick={() => onpick({ icon: '' })}>{initial}</button
              >
              {#each WORKSPACE_ICONS as [name, drawing] (name)}
                <button
                  class="workspace-icon-choice"
                  data-icon={name}
                  aria-label={iconLabel(name)}
                  title={iconLabel(name)}
                  aria-pressed={workspace.icon === name}
                  onclick={() => onpick({ icon: name })}
                  ><svg
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                    >{#each drawing as [tag, attrs], i (i)}<svelte:element this={tag} {...attrs} />{/each}</svg
                  ></button
                >
              {/each}
            </div>
          </div>
        </div>
      {/snippet}
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>

<style>
  .workspace-look-trigger {
    background: none;
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    cursor: pointer;
    display: inline-flex;
    padding: var(--space-1);
  }
  .workspace-look-trigger:hover,
  .workspace-look-trigger[aria-expanded='true'] {
    border-color: var(--accent);
  }
  /* Placed by Bits UI's wrapper under its button */
  .workspace-look-menu {
    position: static;
    width: 320px;
  }
  .workspace-swatches,
  .workspace-icons {
    display: grid;
    gap: var(--space-2);
  }
  .workspace-swatches {
    grid-template-columns: repeat(9, 1fr);
  }
  /* Every icon (ATM-885): ten a row, scrolling past about six rows, down only (ATM-1109). The columns may shrink
     (`minmax(0, …)`, and no automatic minimum width on the square buttons), so where the scrollbar takes space
     (Windows, macOS showing scrollbars always) the row narrows instead of scrolling sideways; its gutter is kept
     either way, so the grid is as wide with an overlay scrollbar as with one that takes space */
  .workspace-icons {
    grid-template-columns: repeat(10, minmax(0, 1fr));
    max-height: 200px;
    overflow-x: hidden;
    overflow-y: auto;
    scrollbar-gutter: stable;
    padding-right: var(--space-1);
  }
  .workspace-swatch {
    aspect-ratio: 1;
    background: var(--swatch);
    border: 2px solid transparent;
    border-radius: var(--radius-pill);
    cursor: pointer;
    outline: 1px solid color-mix(in srgb, var(--text) 15%, transparent);
    padding: 0;
  }
  .workspace-swatch.none {
    background: linear-gradient(
      135deg,
      var(--surface) 45%,
      var(--text-muted) 45%,
      var(--text-muted) 55%,
      var(--surface) 55%
    );
  }
  .workspace-swatch[aria-pressed='true'] {
    border-color: var(--surface);
    outline: 2px solid var(--accent);
  }
  .workspace-icon-choice {
    align-items: center;
    aspect-ratio: 1;
    background: none;
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    color: var(--icon-color);
    cursor: pointer;
    display: inline-flex;
    justify-content: center;
    line-height: 1;
    min-width: 0;
    padding: 0;
  }
  .workspace-icon-choice svg {
    height: 18px;
    width: 18px;
  }
  .workspace-icon-choice.initial {
    font-size: var(--text-sm);
    font-weight: 600;
  }
  .workspace-icon-choice:hover {
    background: var(--surface2);
  }
  .workspace-icon-choice[aria-pressed='true'] {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }
</style>
