<script lang="ts">
  import { Popover } from 'bits-ui';
  import Icon, { type IconName } from '../ui/Icon.svelte';
  import type { LineItem, LineItems, LineTarget } from './annotations';

  // What is behind a line (ATM-1133): a button per kind it has (its tasks, the review rounds it went through, the
  // comments on it), left of its +. One item opens at once, in a tab of its own; several, a list of them, Bits UI's
  // popover (in a portal: the run clips what is drawn past it). What an item says is text, never markup.
  let {
    items,
    line,
    left,
    top = '50%',
    onopen,
    onlist,
  }: {
    /** A list opened or closed: its host keeps the buttons while one is open, the pointer gone to it */
    onlist?: (open: boolean) => void;
    items: LineItems;
    /** The line, for the buttons' labels */
    line: number;
    left: string;
    top?: string;
    onopen: (target: LineTarget) => void;
  } = $props();

  const KINDS = [
    { kind: 'tasks', icon: 'list-todo', many: 'tasks' },
    { kind: 'reviews', icon: 'file-diff', many: 'reviews' },
    { kind: 'comments', icon: 'message-square', many: 'comments' },
  ] as const satisfies readonly { kind: keyof LineItems; icon: IconName; many: string }[];

  /** The kind whose list is open */
  let listed = $state<keyof LineItems | null>(null);
  $effect(() => {
    onlist?.(listed !== null);
    return () => onlist?.(false);
  });

  function press(kind: keyof LineItems) {
    const list = items[kind];
    if (list.length === 1) onopen(list[0].target);
    else listed = listed === kind ? null : kind;
  }
  function pick(item: LineItem) {
    listed = null;
    onopen(item.target);
  }
</script>

<div class="line-marks" style:left style:top>
  {#each KINDS as { kind, icon, many } (kind)}
    {@const list = items[kind]}
    {#if list.length}
      {@const label = list.length === 1 ? `Open ${list[0].label}` : `${list.length} ${many} behind line ${line}`}
      <Popover.Root open={listed === kind} onOpenChange={(open) => (listed = open ? kind : null)}>
        <Popover.Trigger>
          {#snippet child({ props })}
            <button
              {...props}
              class="line-mark line-mark-{kind}"
              tabindex="-1"
              aria-label={label}
              title={list.length === 1 ? `${list[0].label}${list[0].detail ? `: ${list[0].detail}` : ''}` : label}
              data-count={list.length}
              onmousedown={(e) => e.stopPropagation()}
              onclick={(e) => {
                e.preventDefault();
                press(kind);
              }}
              ><Icon name={icon} size={12} />{#if list.length > 1}<span class="line-mark-count">{list.length}</span
                >{/if}</button
            >
          {/snippet}
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content
            side="bottom"
            align="start"
            sideOffset={4}
            preventScroll={false}
            trapFocus={false}
            onOpenAutoFocus={(e) => e.preventDefault()}
          >
            {#snippet child({ props, wrapperProps })}
              <div {...wrapperProps}>
                <div {...props} class="line-marks-list" role="dialog" aria-label="The {many} behind line {line}">
                  <ul>
                    {#each list as item (item.label)}
                      <li>
                        <button class="line-marks-item" title="Open {item.label}" onclick={() => pick(item)}>
                          <span class="line-marks-label">{item.label}</span>
                          {#if item.detail}<span class="line-marks-detail">{item.detail}</span>{/if}
                          {#if item.resolved}<span class="line-marks-resolved">resolved</span>{/if}
                        </button>
                      </li>
                    {/each}
                  </ul>
                </div>
              </div>
            {/snippet}
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
    {/if}
  {/each}
</div>

<style>
  .line-marks {
    pointer-events: auto;
    position: absolute;
    transform: translateY(-50%);
    display: flex;
    gap: var(--space-1);
    max-height: 100%;
  }
  .line-mark {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    height: var(--space-7);
    max-height: 100%;
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-xs);
    line-height: 1;
    cursor: pointer;
    user-select: none;
  }
  .line-mark:hover,
  .line-mark[aria-expanded='true'] {
    color: var(--accent);
    border-color: var(--accent);
  }
  .line-marks-list {
    z-index: 70;
    min-width: 220px;
    max-width: min(420px, calc(100vw - 48px));
    max-height: 320px;
    overflow-y: auto;
    padding: var(--space-2);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: 0 6px 18px color-mix(in srgb, var(--overlay) 45%, transparent);
  }
  .line-marks-list ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .line-marks-item {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-2) var(--space-4);
    width: 100%;
    padding: var(--space-3) var(--space-4);
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
  }
  .line-marks-item:hover,
  .line-marks-item:focus-visible {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .line-marks-label {
    font-weight: 600;
    white-space: nowrap;
  }
  .line-marks-detail {
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  .line-marks-resolved {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
</style>
