<script lang="ts">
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
