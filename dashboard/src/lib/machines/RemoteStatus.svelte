<script lang="ts">
  import { remoteHome, type RemoteHome } from '../api/remote';
  import { openUrl } from '../api/shell';
  import { linkShow, linkWords, offersRetry } from '../machine-link';
  import { dashboard } from '../state.svelte';
  import Icon from '../ui/Icon.svelte';
  import { machineLinks } from './links.svelte';

  let { machine }: { machine?: Pick<RemoteHome, 'machine' | 'machineName'> } = $props();

  const onPage = $derived(!machine);
  const home = $derived(machine ?? (dashboard.projectId ? remoteHome(dashboard.projectId) : undefined));
  const link = $derived(home ? machineLinks.of(home.machine) : undefined);
  const show = $derived(link ? linkShow(link.state) : 'none');
  const since = $derived(
    new Date(dashboard.loadedAt).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }),
  );
  let retrying = $state(false);
  let now = $state(Date.now());
  $effect(() => {
    if (link?.state.kind !== 'reconnecting') return;
    now = Date.now();
    const tick = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(tick);
  });
  const words = $derived(home && link ? linkWords(link, home.machineName, now) : null);

  $effect(() => {
    if (!onPage || !dashboard.remoteDown) return;
    const timer = setInterval(() => dashboard.loader.poll(), dashboard.autoRefreshSeconds * 1000);
    return () => clearInterval(timer);
  });

  async function retry() {
    if (!home) return;
    retrying = true;
    await machineLinks.retry(home.machine);
    retrying = false;
    void dashboard.loader.reload();
  }
</script>

{#if home && link && show !== 'none'}
  <div
    class="remote-status {show}"
    id={onPage ? 'remote-status' : undefined}
    data-machine={home.machine}
    role={show === 'quiet' ? 'status' : 'alert'}
  >
    {#if show === 'quiet'}<span class="remote-status-spinner"><Icon name="refresh-cw" size={14} /></span>{/if}
    <span class="remote-status-words">{words ?? `Connecting to ${home.machineName}…`}</span>
    {#if onPage && (show === 'away' || show === 'stopped') && dashboard.loaded}
      <span class="remote-status-kept">Showing what it last answered, at {since}, read-only.</span>
    {/if}
    {#if link.state.kind === 'awaiting_approval'}
      {@const url = link.state.url}
      <button
        type="button"
        class="workspace-button primary remote-approve"
        id={onPage ? 'remote-approve' : undefined}
        onclick={() => void openUrl(url)}>Open approval page</button
      >
    {/if}
    {#if offersRetry(show)}
      <button
        type="button"
        class="workspace-button remote-retry"
        id={onPage ? 'remote-retry' : undefined}
        disabled={retrying}
        onclick={() => void retry()}>{show === 'away' ? 'Retry now' : 'Retry'}</button
      >
    {/if}
    {#if machineLinks.problem}<span class="remote-status-problem">{machineLinks.problem}</span>{/if}
  </div>
{/if}

<style>
  .remote-status {
    align-items: center;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    display: flex;
    flex-wrap: wrap;
    font-size: var(--text-sm);
    gap: var(--space-2) var(--space-4);
    margin: var(--space-3) 0;
    padding: var(--space-3) var(--space-5);
  }
  .remote-status.quiet {
    border-color: transparent;
    color: var(--text-muted);
    padding: 0;
  }
  .remote-status.approval {
    background: color-mix(in srgb, var(--accent) 10%, var(--surface));
    border-color: var(--accent);
  }
  .remote-status.away {
    background: color-mix(in srgb, var(--orange) 10%, var(--surface));
    border-color: var(--orange);
  }
  .remote-status.stopped {
    background: color-mix(in srgb, var(--red) 10%, var(--surface));
    border-color: var(--red);
  }
  .remote-status-spinner {
    animation: spin 1.2s linear infinite;
    display: inline-flex;
  }
  @media (prefers-reduced-motion: reduce) {
    .remote-status-spinner {
      animation: none;
    }
  }
  .remote-status-words {
    color: var(--text);
    font-weight: 600;
  }
  .remote-status.quiet .remote-status-words {
    color: var(--text-muted);
    font-weight: normal;
  }
  .remote-status-kept {
    color: var(--text-muted);
  }
  .remote-status-problem {
    color: var(--red);
  }
</style>
