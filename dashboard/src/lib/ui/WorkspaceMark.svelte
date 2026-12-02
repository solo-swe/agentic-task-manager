<script lang="ts" module>
  import type { WorkspaceEntry } from '../load';

  /** What a workspace is called: its name, else its ID (ATM-839) */
  export function workspaceName(workspace: Pick<WorkspaceEntry, 'id' | 'name'>): string {
    return workspace.name || workspace.id;
  }
</script>

<script lang="ts">
  // A workspace's mark (docs/workspaces-sidebar-design.md §4.1, ATM-846): its emoji, or its name's initial, on its color
  // (a neutral one without). The title bar's switcher shows it; the sidebar's (ATM-843) can too. Text only: an emoji
  // or a letter, never markup.
  import { workspaceColor } from '../project-colors';

  let { workspace, size = 18 }: { workspace: WorkspaceEntry; size?: number } = $props();

  const color = $derived(workspaceColor(workspace.color));
  /** The emoji, else the name's first letter, in capitals */
  const mark = $derived(workspace.icon || [...workspaceName(workspace)][0]?.toUpperCase() || '?');
</script>

<span
  class="workspace-mark"
  class:emoji={!!workspace.icon}
  data-color={workspace.color ?? null}
  style:--mark-color={color}
  style:--mark-size="{size}px"
  aria-hidden="true">{mark}</span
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
  .workspace-mark.emoji {
    font-size: calc(var(--mark-size) * 0.7);
  }
</style>
