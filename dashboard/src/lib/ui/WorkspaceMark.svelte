<script lang="ts" module>
  import type { WorkspaceEntry } from '../load';

  /** What a workspace is called: its name, else its ID (ATM-839) */
  export function workspaceName(workspace: Pick<WorkspaceEntry, 'id' | 'name'>): string {
    return workspace.name || workspace.id;
  }
</script>

<script lang="ts">
  // A workspace's mark (docs/workspaces-sidebar-design.md §4.1, ATM-846, ATM-885): its icon, a Lucide line icon drawn
  // in its color, or its name's initial, on its color (a neutral one without). The switchers and the Workspaces screen
  // show it. Drawn from the page's own icons (workspaces/workspace-icons.ts) as elements, never markup; an icon that
  // isn't one of them (an emoji from before) shows the initial.
  import { workspaceColor } from '../project-colors';
  import { workspaceIcon } from '../workspaces/workspace-icons';

  let { workspace, size = 18 }: { workspace: WorkspaceEntry; size?: number } = $props();

  const color = $derived(workspaceColor(workspace.color));
  const icon = $derived(workspaceIcon(workspace.icon));
  /** The name's first letter, in capitals */
  const initial = $derived([...workspaceName(workspace)][0]?.toUpperCase() || '?');
</script>

<span
  class="workspace-mark"
  class:drawn={!!icon}
  data-color={workspace.color ?? null}
  data-icon={icon ? workspace.icon : null}
  style:--mark-color={color}
  style:--mark-size="{size}px"
  aria-hidden="true"
  >{#if icon}<svg
      class="workspace-mark-icon"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
      >{#each icon as [tag, attrs], i (i)}<svelte:element this={tag} {...attrs} />{/each}</svg
    >{:else}{initial}{/if}</span
>

<style>
  .workspace-mark {
    align-items: center;
    background: color-mix(in srgb, var(--mark-color, var(--text-muted)) 22%, transparent);
    border: 1px solid color-mix(in srgb, var(--mark-color, var(--text-muted)) 55%, transparent);
    border-radius: var(--radius-sm);
    color: var(--mark-color, var(--text-muted));
    display: inline-flex;
    flex: none;
    font-size: calc(var(--mark-size) * 0.62);
    font-weight: 600;
    height: var(--mark-size);
    justify-content: center;
    line-height: 1;
    width: var(--mark-size);
  }
  /* The icon's lines in the workspace's color, inside the mark's frame */
  .workspace-mark-icon {
    height: 66%;
    width: 66%;
  }
</style>
