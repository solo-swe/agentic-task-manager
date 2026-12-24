<script lang="ts">
  import Icon from '../ui/Icon.svelte';

  let {
    now,
    ready,
    drafting = false,
    reply = false,
    buttonClass = '',
    oncancel,
    ondraft,
  }: {
    now: () => void;
    ready: boolean;
    drafting?: boolean;
    reply?: boolean;
    buttonClass?: string;
    oncancel: () => void;
    ondraft?: () => void;
  } = $props();

  const sendLabel = $derived(ondraft ? (reply ? 'Reply now' : 'Comment now') : reply ? 'Reply' : 'Comment');
</script>

<button type="button" class={buttonClass} onclick={oncancel}>Cancel</button>
{#if ondraft && drafting}
  <button type="button" class="{buttonClass} composer-now" disabled={!ready} onclick={now}>{sendLabel}</button>
  <button type="submit" class="{buttonClass} primary composer-draft" disabled={!ready}
    ><Icon name="plus" size={13} /> Add to my review</button
  >
{:else}
  {#if ondraft}
    <button type="button" class="{buttonClass} composer-draft" disabled={!ready} onclick={ondraft}
      ><Icon name="plus" size={13} /> Add to my review</button
    >
  {/if}
  <button type="submit" class="{buttonClass} primary composer-now" disabled={!ready}
    >{#if reply}<Icon name="send" size={13} />{/if}
    {sendLabel}</button
  >
{/if}
