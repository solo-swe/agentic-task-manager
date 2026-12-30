<script lang="ts">
  import { dashboard } from '../state.svelte';
  import { headerCounts } from '../tally';

  const tallied = $derived(headerCounts(dashboard.tally));
  const counts = $derived(
    `${tallied.tasks} tasks` +
      (tallied.sprints ? ` across ${tallied.sprints} sprint${tallied.sprints !== 1 ? 's' : ''}` : '') +
      (tallied.backlog && tallied.sprints ? ` · ${tallied.backlog} in the backlog` : ''),
  );
</script>

<!-- One text node when nothing is archived, as before the archive existed (screenshots compare glyphs exactly) -->
{#if dashboard.archivedCount}
  <!-- The archive one click away (T-354, found in T-277): it toggles Include archived -->
  {counts} ·
  <button
    class="archived-toggle"
    id="archived-count"
    aria-pressed={dashboard.includeArchived}
    title={dashboard.includeArchived
      ? 'Hide the archived tasks again'
      : 'Show the archived tasks too (search, List, Graph, Agents)'}
    onclick={() => dashboard.setIncludeArchived(!dashboard.includeArchived)}
    >{dashboard.includeArchived ? 'showing ' : ''}{dashboard.archivedCount} archived</button
  >
{:else}
  {counts}
{/if}

<style>
  /* The counts' "N archived": a toggle for Include archived (T-354), looking like a link */
  .archived-toggle {
    padding: 0;
    border: none;
    background: none;
    font: inherit;
    color: var(--accent);
    cursor: pointer;
    text-decoration: underline dotted;
    text-underline-offset: 3px;
  }
  .archived-toggle:hover {
    text-decoration-style: solid;
  }
</style>
