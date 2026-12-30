<script lang="ts">
  import { untrack } from 'svelte';
  import { asksToAddProject, placeAddress } from '../../address';
  import { navigate } from '../../navigation';
  import type { ProjectEntry } from '../../load';
  import { orderProjects } from '../../projects';
  import ProjectLogo from '../../ui/ProjectLogo.svelte';
  import RemoteStatus from '../../machines/RemoteStatus.svelte';
  import { absentWhy, homeOf, type AbsentMachine } from '../../remote-projects';
  import { rovingFocus } from '../../roving-focus';
  import { dashboard } from '../../state.svelte';
  import { tabActions, wantsNewTab } from '../../tab-actions';
  import Icon from '../../ui/Icon.svelte';
  import { workspaceName } from '../../ui/WorkspaceMark.svelte';
  import WorkspaceEditor from '../../workspaces/WorkspaceEditor.svelte';
  import { zoomTo } from './zoom';

  let { workspace }: { workspace: string } = $props();

  const CARDS = '.workspace-level-card:not(.waiting)';
  const tabs = tabActions();
  const entry = $derived(dashboard.workspaces.find((w) => w.id === workspace) ?? null);
  const projects = $derived(orderProjects(dashboard.present));
  const allProjects = $derived(placeAddress({ level: 'project', workspace, scope: { kind: 'all' } }));
  let editing = $state<'edit' | 'add' | null>(untrack(() => (asksToAddProject(dashboard.address) ? 'add' : null)));

  $effect(() => {
    if (!asksToAddProject(dashboard.address)) return;
    editing = 'add';
    untrack(() => navigate(placeAddress({ level: 'workspace', workspace }), { replace: true }));
  });

  const noProjects = $derived(dashboard.projectsLoaded && !dashboard.projects.length);
  const waiting = $derived(
    dashboard.absent.flatMap((absent) =>
      dashboard.projects.filter((p) => homeOf(p)?.machine === absent.machine).map((project) => ({ project, absent })),
    ),
  );

  let absentBefore: AbsentMachine[] = [];
  $effect(() => {
    const now = dashboard.absent;
    const before = absentBefore;
    absentBefore = now;
    untrack(() => void dashboard.loader.machinesChanged(before));
  });

  const onlyProject = $derived(
    dashboard.workspaces.length === 1 && dashboard.projects.length === 1 ? dashboard.projects[0].id : null,
  );

  let none = untrack(() => dashboard.projectsLoaded && !projects.length);
  $effect(() => {
    if (!dashboard.projectsLoaded) return;
    if (none && projects.length === 1) {
      const scope = { kind: 'project', id: projects[0].id } as const;
      untrack(() => navigate(placeAddress({ level: 'view', workspace, scope, view: 'kanban' })));
    } else if (onlyProject !== null && !editing) {
      const only = onlyProject;
      untrack(() => navigate(projectLevel(only), { replace: true }));
    }
    none = !projects.length;
  });

  function projectLevel(id: string): string {
    return placeAddress({ level: 'project', workspace, scope: { kind: 'project', id } });
  }

  function projectLine(project: ProjectEntry): string {
    const s = project.summary;
    if (project.missing) return 'Folder not found';
    if (!s) return 'Loading…';
    if (s.active_sprint) return `Sprint: ${s.active_sprint.id}`;
    return `${s.done} of ${s.total - s.skipped} done`;
  }

  function follow(e: MouseEvent, href: string) {
    e.preventDefault();
    if (wantsNewTab(e)) tabs.open(href);
    else zoomTo(href, 'in', e.currentTarget as Element);
  }
</script>

<!-- A workspace's level in the zoom shell (ATM-1394, docs/zoom-shell-design.md §2, §4): its projects as simple cards,
     All projects first and Add a project last, the rich cards being All projects' Overview's; the workspace edited
     here, in place. A first user meets none of it (ATM-1411): with no project only Add your first project, with one
     project its own page in this one's place, New workspace once there are two -->
<section class="workspace-level" id="workspace-level">
  <header class="workspace-level-head">
    <h2 class="workspace-level-name">{entry ? workspaceName(entry) : workspace}</h2>
    {#if !noProjects || editing}
      <button
        class="workspace-level-button"
        id="workspace-level-edit"
        onclick={() => (editing = editing ? null : 'edit')}>{editing ? 'Done' : 'Edit workspace'}</button
      >
    {/if}
    {#if dashboard.workspaces.length === 1 && dashboard.projects.length > 1}
      <button
        class="workspace-level-button"
        id="workspace-level-new"
        onclick={() => navigate(dashboard.workspacesScreen({ draft: true }))}
        ><Icon name="plus" size={14} /> New workspace</button
      >
    {/if}
  </header>
  {#if editing && entry}
    {#key entry.id}<WorkspaceEditor workspace={entry} adding={editing === 'add'} />{/key}
  {:else if noProjects}
    <div class="workspace-level-first" id="workspace-level-first">
      <h3>Add your first project</h3>
      <p>A project is a folder atm keeps tasks for: your agents work through them, and you see them here.</p>
      <button class="workspace-level-button" id="workspace-level-first-add" onclick={() => (editing = 'add')}
        ><Icon name="plus" size={14} /> Add a project</button
      >
    </div>
  {:else}
    {#each dashboard.absent as absent (absent.machine)}
      <div class="workspace-level-absent" data-absent={absent.machine}>
        <RemoteStatus machine={absent} />
      </div>
    {/each}
    <div class="workspace-level-grid" id="workspace-level-grid" {@attach rovingFocus(CARDS, CARDS)}>
      <a
        class="workspace-level-card"
        id="workspace-level-all"
        href={allProjects}
        onclick={(e) => follow(e, allProjects)}
        ><span class="workspace-level-card-mark"><Icon name="layout-grid" size={20} /></span><span
          class="workspace-level-card-text"
          ><span class="workspace-level-card-name">All projects</span><span class="workspace-level-card-line"
            >{projects.length} project{projects.length === 1 ? '' : 's'}</span
          ></span
        ></a
      >
      {#each projects as project (project.id)}
        {@const href = projectLevel(project.id)}
        <a
          class="workspace-level-card project"
          data-id={project.id}
          data-project-menu={project.id}
          {href}
          title={[project.name, project.summary?.description].filter(Boolean).join('\n')}
          onclick={(e) => follow(e, href)}
          ><span class="workspace-level-card-mark"><ProjectLogo {project} size={24} /></span><span
            class="workspace-level-card-text"
            ><span class="workspace-level-card-name">{dashboard.nameOf(project.id) ?? project.name}</span><span
              class="workspace-level-card-line">{projectLine(project)}</span
            ></span
          ></a
        >
      {/each}
      {#each waiting as { project, absent } (project.id)}
        <div
          class="workspace-level-card waiting"
          data-project={project.id}
          aria-disabled="true"
          title="{absent.machineName}: {absentWhy(absent)}"
        >
          <span class="workspace-level-card-mark"><ProjectLogo {project} size={24} /></span><span
            class="workspace-level-card-text"
            ><span class="workspace-level-card-name">{project.name}</span><span class="workspace-level-card-line"
              >Not available: {absentWhy(absent)}</span
            ></span
          >
        </div>
      {/each}
      <button class="workspace-level-card add" id="workspace-level-add" onclick={() => (editing = 'add')}
        ><Icon name="plus" size={16} /> Add a project</button
      >
    </div>
  {/if}
</section>

<style>
  .workspace-level {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    padding: var(--space-6) 0;
  }
  .workspace-level-head {
    align-items: center;
    display: flex;
    gap: var(--space-4);
  }
  .workspace-level-absent :global(.remote-status) {
    margin: 0;
  }
  .workspace-level-card.waiting {
    border-style: dashed;
    cursor: default;
    opacity: 0.6;
  }
  .workspace-level-card.waiting:hover {
    border-color: var(--border);
  }
  .workspace-level-name {
    font-size: var(--text-lg);
    margin: 0 auto 0 0;
  }
  .workspace-level-button {
    align-items: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text);
    display: inline-flex;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
  }
  .workspace-level-first {
    align-items: flex-start;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    max-width: 480px;
  }
  .workspace-level-first h3,
  .workspace-level-first p {
    margin: 0;
  }
  .workspace-level-first p {
    color: var(--text-muted);
  }
  .workspace-level-grid {
    display: grid;
    gap: var(--space-6);
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
  }
  .workspace-level-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    align-items: center;
    color: var(--text);
    display: flex;
    gap: var(--space-4);
    padding: var(--space-6);
    text-decoration: none;
  }
  .workspace-level-card.add {
    border-style: dashed;
    color: var(--text-muted);
    gap: var(--space-2);
    justify-content: center;
  }
  .workspace-level-card:hover {
    border-color: var(--text-muted);
  }
  .workspace-level-card-mark {
    align-items: center;
    color: var(--text-muted);
    display: inline-flex;
    flex: none;
    justify-content: center;
    width: 32px;
  }
  .workspace-level-card-text {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }
  .workspace-level-card-name {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .workspace-level-card-line {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
</style>
