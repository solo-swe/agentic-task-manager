<script lang="ts">
  import { inApp } from '../api/http';
  import { imageSource } from '../api/images';
  import { ownProjectColor } from '../project-colors';
  import { monogram } from '../projects';

  let {
    project,
    size = 16,
    color: given = null,
  }: {
    project: { id: string; name: string; logo?: string | null };
    size?: number;
    color?: string | null;
  } = $props();

  let failed = $state<string | null>(null);
  let loaded = $state<{ logo: string; source: string | null } | null>(null);
  $effect(() => {
    const logo = project.logo;
    if (!logo || !inApp) return;
    void imageSource(logo).then((source) => (loaded = { logo, source }));
  });
  const source = $derived(
    !project.logo ? null : !inApp ? project.logo : loaded?.logo === project.logo ? loaded.source : null,
  );
  const src = $derived(failed !== project.logo ? source : null);
  const color = $derived(given ?? ownProjectColor(project.id));
</script>

<span
  class="project-logo"
  class:monogram={!src}
  style:width="{size}px"
  style:height="{size}px"
  style:--monogram-color={color}
  style:font-size="{Math.round(size * 0.55)}px"
  data-initials={src ? null : monogram(project.name)}
  aria-hidden="true"
>
  <!-- The initials are drawn by CSS (::before), so they stay out of the text of the option or card they sit in -->
  {#if src}
    <img {src} alt="" width={size} height={size} onerror={() => (failed = project.logo ?? null)} />
  {/if}
</span>

<style>
  /* A fixed box, so nothing moves while the image loads. ATM-1144: from app.css */
  .project-logo {
    display: inline-flex;
    flex-shrink: 0;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    border-radius: var(--radius-sm);
    line-height: 1;
  }
  .project-logo img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  .project-logo.monogram {
    background: color-mix(in srgb, var(--monogram-color) 22%, var(--surface));
    color: color-mix(in srgb, var(--monogram-color) 60%, var(--text));
    /* Larger and heavier than a label's letters (ATM-964): at 16 px, two initials still read */
    font-weight: 800;
    letter-spacing: -0.04em;
  }
  .project-logo.monogram::before {
    content: attr(data-initials);
  }
</style>
