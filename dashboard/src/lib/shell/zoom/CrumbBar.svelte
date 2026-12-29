<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import { placeOf, type Scope } from '../../address';
  import { crumbsOf, ITEM_VIEW } from '../../crumbs';
  import { customization } from '../../customization.svelte';
  import { levelTiles } from '../../level-tiles';
  import Icon from '../../ui/Icon.svelte';
  import { zoomTo } from './zoom';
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
  const siblings = $derived.by(() => {
    const place = placeOf(address);
    if (place.level !== 'view' && place.level !== 'item') return [];
    const scope: Scope = place.level === 'item' ? { kind: 'project', id: place.project } : place.scope;
    const view = place.level === 'item' ? ITEM_VIEW[place.item.kind] : place.view;
    return levelTiles(place.workspace, scope, customization.value, []).map((t) => ({ ...t, current: t.view === view }));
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
    else zoomTo(href, 'out', e.currentTarget as Element);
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
    {#if crumb.level === 'view' && siblings.length > 1}
      <DropdownMenu.Root>
        <DropdownMenu.Trigger>
          {#snippet child({ props })}
            <button {...props} class="crumb-siblings" id="crumb-siblings" aria-label="Other views" title="Other views"
              ><Icon name="chevron-down" size={12} /></button
            >
          {/snippet}
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <DropdownMenu.Content side="bottom" align="start" sideOffset={4} preventScroll={false} aria-label="Views">
            {#snippet child({ props, wrapperProps })}
              <div {...wrapperProps}>
                <div {...props} class="menu crumb-siblings-menu" id="crumb-siblings-menu">
                  {#each siblings as sibling (sibling.view)}
                    <DropdownMenu.Item onSelect={() => navigate(sibling.address)}>
                      {#snippet child({ props: row })}
                        <div {...row} class="crumb-sibling" class:current={sibling.current} data-view={sibling.view}>
                          <Icon name={sibling.icon} size={14} />{sibling.label}
                        </div>
                      {/snippet}
                    </DropdownMenu.Item>
                  {/each}
                </div>
              </div>
            {/snippet}
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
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
  .crumb-siblings {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    cursor: pointer;
    display: inline-flex;
    flex: none;
    margin-left: calc(-1 * var(--space-1));
    padding: var(--space-1);
  }
  .crumb-siblings:hover,
  .crumb-siblings[data-state='open'] {
    background: var(--surface2);
    color: var(--text);
  }
  .crumb-siblings-menu {
    gap: var(--space-1);
    min-width: 180px;
    padding: var(--space-2);
    position: static;
    z-index: 200;
  }
  .crumb-sibling {
    align-items: center;
    border-radius: var(--radius-md);
    cursor: pointer;
    display: flex;
    font-size: var(--text-sm);
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
  }
  .crumb-sibling[data-highlighted] {
    background: var(--surface2);
  }
  .crumb-sibling.current {
    font-weight: 600;
  }
</style>
