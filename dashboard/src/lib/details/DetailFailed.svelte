<script lang="ts">
  let { onretry }: { onretry: () => void } = $props();
</script>

<p class="detail-failed" id="detail-failed" role="alert">
  The details couldn’t be loaded.
  <button type="button" class="link-button" id="detail-retry" onclick={onretry}>Try again</button>
</p>

<style>
  .detail-failed {
    margin-top: var(--space-5);
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
</style>
