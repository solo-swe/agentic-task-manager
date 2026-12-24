<script lang="ts">
  // Why the List or the board shows no tasks (ATM-1243): a remote project whose atm speaks another API than this
  // app's (an older one doesn't page its tasks)
  let { words }: { words: string } = $props();
</script>

<div class="views-held" role="status">{words}</div>

<style>
  .views-held {
    padding: var(--space-6);
    color: var(--text-muted);
    font-size: var(--text-lg);
  }
</style>
