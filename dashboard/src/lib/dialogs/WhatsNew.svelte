<script lang="ts">
  import { entryMarkdown, UNRELEASED } from '../changelog';
  import { pluginInfo } from '../plugin-info';
  import { releaseNotes } from '../release-notes';
  import { dashboard } from '../state.svelte';
  import CompMd from '../documents/CompMd.svelte';
  import Dialog from '../ui/Dialog.svelte';

  /** The notes render the first time What's new opens, and stay: CompMD loads only once the page shows Markdown */
  let opened = $state(false);
  $effect(() => {
    if (dashboard.whatsNewOpen) opened = true;
  });
  /** Every release's notes, on GitHub: What's new shows only the newest */
  const olderReleases = `${pluginInfo.repository.replace(/\/$/, '')}/blob/main/WHATS-NEW.md`;
</script>

<!-- A scrolling dialog (T-282), like Help: the title stays, the releases scroll below it, the hints count them -->
<Dialog
  id="whats-new"
  title="What's new"
  open={dashboard.whatsNewOpen}
  onclose={() => dashboard.closeWhatsNew()}
  scrollItem=".release"
>
  {#each releaseNotes as entry (entry.version)}
    <section class="release" data-version={entry.version}>
      <h4>
        {entry.version === UNRELEASED ? 'Unreleased' : 'v' + entry.version}{#if entry.date}<span class="release-date"
            >{entry.date}</span
          >{/if}
      </h4>
      {#if opened}<CompMd text={entryMarkdown(entry)} />{/if}
    </section>
  {/each}
  <!-- Only the newest releases are embedded (build/changelog.ts); every release is in the file on GitHub -->
  <p class="whats-new-older">
    Older releases: <a href={olderReleases} target="_blank" rel="noopener noreferrer">all release notes</a>
  </p>
</Dialog>

<style>
  /* ATM-1144: from app.css. What's new keeps its tighter padding, and compacts from it (the panel is Dialog's) */
  :global(#whats-new-panel) {
    padding: var(--space-7) var(--space-8);
  }
  :global(#whats-new-panel.scrolled) {
    padding-top: var(--space-5);
  }
  /* Under the newest releases: where the older ones are */
  .whats-new-older {
    margin: var(--space-7) 0 var(--space-2);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .whats-new-older a {
    color: var(--accent);
  }
  .release + .release {
    margin-top: var(--space-7);
  }
  .release > h4 {
    font-size: 15px;
    font-weight: 600;
    display: flex;
    align-items: baseline;
    gap: var(--space-5);
  }
  .release-date {
    font-size: var(--text-sm);
    font-weight: 400;
    color: var(--text-muted);
  }
  /* A release's notes, rendered by CompMD */
  .release :global(.compmd) {
    font-size: var(--text-md);
    line-height: 1.55;
  }
  .release :global(.compmd-page ul) {
    margin: var(--space-2) 0 0;
    padding-left: var(--space-7);
  }
  .release :global(.compmd-page h4) {
    margin: var(--space-4) 0 0;
    font-size: var(--text-xs);
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }
  .release :global(.compmd-page code) {
    white-space: nowrap;
  }
</style>
