<script lang="ts">
  import { loadProblem } from '../load-problem';
  import { dashboard } from '../state.svelte';

  let retrying = $state(false);

  async function retry() {
    retrying = true;
    await dashboard.loader.load();
    retrying = false;
  }
</script>

<!-- In the page's place when its project could not be loaded at all (found trying the app, ATM-1411): what happened in
     the person's words and a way on; what atm said, folded under Details -->
{#if !dashboard.loaded && dashboard.loader.loadError !== null}
  <div class="load-error" id="load-error" role="alert">
    <h2 class="load-error-title">Couldn’t load this project</h2>
    <p class="load-error-why" id="load-error-why">{loadProblem(dashboard.loader.loadError)}</p>
    <button class="load-error-retry" id="load-error-retry" disabled={retrying} onclick={() => void retry()}
      >{retrying ? 'Trying…' : 'Try again'}</button
    >
    {#if dashboard.loader.loadError}
      <details class="load-error-details">
        <summary>Details</summary>
        <code id="load-error-detail">{dashboard.loader.loadError}</code>
      </details>
    {/if}
  </div>
{/if}

<style>
  .load-error {
    align-items: flex-start;
    align-self: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin: var(--space-9) auto;
    max-width: 520px;
    padding: var(--space-8);
    width: 100%;
  }
  .load-error-title {
    font-size: var(--text-xl);
    margin: 0;
  }
  .load-error-why {
    color: var(--text-muted);
    margin: 0;
  }
  .load-error-retry {
    background: var(--accent);
    border: none;
    border-radius: var(--radius-md);
    color: var(--on-accent);
    cursor: pointer;
    font: inherit;
    font-weight: 600;
    padding: var(--space-2) var(--space-5);
  }
  .load-error-retry:disabled {
    opacity: 0.6;
  }
  .load-error-details {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .load-error-details code {
    display: block;
    font-family: var(--font-mono);
    margin-top: var(--space-2);
    overflow-wrap: anywhere;
  }
</style>
