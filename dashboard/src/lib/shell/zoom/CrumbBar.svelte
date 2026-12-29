<script lang="ts">
  import { placeOf } from '../../address';
  import { crumbsOf } from '../../crumbs';
  import { knownDocumentTitle } from '../../known-documents.svelte';
  import { navigate } from '../../navigation';
  import { projectOf, withProject } from '../../routes';
  import { dashboard } from '../../state.svelte';
  import { tabActions, wantsNewTab } from '../../tab-actions';
  import { withView } from '../../tabs';

  const tabs = tabActions();

  const address = $derived.by(() => {
    const shown = dashboard.address;
    const route = dashboard.route;
    return route.page === 'project' && projectOf(shown) === null
      ? withView(withProject(shown, route.id), dashboard.tab)
      : shown;
  });
  const documentTitle = $derived.by(() => {
    const place = placeOf(address);
    return place.level === 'item' && place.item.kind === 'document'
      ? knownDocumentTitle(place.project, place.item.path)
      : null;
  });
  const crumbs = $derived(
    crumbsOf(address, {
      workspaces: dashboard.workspaces,
      projects: dashboard.projects.map((p) => ({ id: p.id, name: dashboard.nameOf(p.id) ?? p.name })),
      documentTitle,
    }),
  );

  function follow(e: MouseEvent, href: string) {
    e.preventDefault();
    if (wantsNewTab(e)) tabs.open(href);
    else navigate(href);
  }
</script>

<!-- The zoom shell's bar (ATM-1392, docs/zoom-shell-design.md §1): where you are, each level a link to its page; the
     last is where you are -->
<nav class="crumb-bar" id="crumb-bar" aria-label="Where you are">
  {#each crumbs as crumb, i (i)}
    {#if i > 0}<span class="crumb-sep" aria-hidden="true">›</span>{/if}
    {#if i === crumbs.length - 1 || !crumb.address}
      <span class="crumb current" data-level={crumb.level} class:mark={i === 0} aria-current="page">{crumb.label}</span>
    {:else}
      <a
        class="crumb"
        class:mark={i === 0}
        data-level={crumb.level}
        href={crumb.address}
        onclick={(e) => follow(e, crumb.address!)}>{crumb.label}</a
      >
    {/if}
  {/each}
</nav>

<style>
  .crumb-bar {
    align-items: center;
    display: flex;
    flex: 0 1 auto;
    font-size: var(--text-sm);
    gap: var(--space-2);
    min-width: 0;
    overflow: hidden;
    padding-left: var(--space-3);
    white-space: nowrap;
  }
  .crumb {
    color: var(--text-muted);
    min-width: 0;
    overflow: hidden;
    text-decoration: none;
    text-overflow: ellipsis;
  }
  a.crumb:hover {
    color: var(--text);
    text-decoration: underline;
  }
  .crumb.current {
    color: var(--text);
    font-weight: 600;
  }
  .crumb.mark {
    font-weight: 700;
  }
  .crumb-sep {
    color: var(--text-muted);
    flex: none;
  }
</style>
