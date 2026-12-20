<script lang="ts">
  // A remote project's page, over its content: its machine's connection when it isn't connected
  // (docs/remote-projects-design.md §5.2, ATM-1039). A quiet line while it connects; a banner to approve it in the
  // browser; while the machine is away or the connection stopped, what happened (atm-lib's words, saying what to do),
  // that the page shows its last answer, read-only, and Retry now. Meanwhile the page reads again on a timer, as its
  // changes are pushed only while connected.
  import { remoteHome } from '../api/remote';
  import { openUrl } from '../api/shell';
  import { linkShow, linkWords, offersRetry } from '../machine-link';
  import { dashboard } from '../state.svelte';
  import { machineLinks } from './links.svelte';

  const home = $derived(dashboard.projectId ? remoteHome(dashboard.projectId) : undefined);
  const link = $derived(home ? machineLinks.of(home.machine) : undefined);
  const show = $derived(link ? linkShow(link.state) : 'none');
  const since = $derived(
    new Date(dashboard.loadedAt).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }),
  );
  let retrying = $state(false);
  // The countdown to the next retry, a second at a time while it is away and retrying (ATM-1055)
  let now = $state(Date.now());
  $effect(() => {
    if (link?.state.kind !== 'reconnecting') return;
    now = Date.now();
    const tick = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(tick);
  });
  const words = $derived(home && link ? linkWords(link, home.machineName, now) : null);

  $effect(() => {
    if (!dashboard.remoteDown) return;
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
    id="remote-status"
    data-machine={home.machine}
    role={show === 'quiet' ? 'status' : 'alert'}
  >
    <span class="remote-status-words">{words}</span>
    {#if (show === 'away' || show === 'stopped') && dashboard.loaded}
      <span class="remote-status-kept">Showing what it last answered, at {since}, read-only.</span>
    {/if}
    {#if link.state.kind === 'awaiting_approval'}
      {@const url = link.state.url}
      <button type="button" class="workspace-button primary" id="remote-approve" onclick={() => void openUrl(url)}
        >Open approval page</button
      >
    {/if}
    {#if offersRetry(show)}
      <button type="button" class="workspace-button" id="remote-retry" disabled={retrying} onclick={() => void retry()}
        >{show === 'away' ? 'Retry now' : 'Retry'}</button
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
