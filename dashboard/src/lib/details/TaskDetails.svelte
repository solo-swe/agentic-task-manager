<script lang="ts">
  // A task's details (ATM-805): its header, its chips, the sections and their rail. Shown over the page by the details
  // panel (`DetailPanel`, `?task=`) and at the page's width by the task's own page (`TaskPage`,
  // `/projects/<id>/tasks/<key>`, docs/tab-focused-layout-design.md §5.3); the ids are the same in both, and only one
  // shows at a time
  import { tick } from 'svelte';
  import { dashboard } from '../state.svelte';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import { kindStyle, phaseColor, typeStyle } from '../theme';
  import { DEFAULT_REVIEW, effectiveReview, REVIEW_STATE_LABELS } from '../review';
  import { effectiveRelease } from '../sprints';
  import { RESOLUTION_LABELS, relationsOf, resolutionOf } from '../relations';
  import { kindOf, statusLabel, taskKind } from '../vocab';
  import { actorsLine, earlierAttempts } from '../actors';
  import { noteKindLabel, shortSha, taskNotes } from '../notes';
  import { waitLine } from '../waiting';
  import { formatDateTime } from '../format';
  import { taskTimes } from '../work';
  import { commitRef } from '../repo';
  import { workPlaceOf } from '../work-place';
  import { referenceTo, type DocumentRef } from '../documents';
  import { cutOff, scrollBehavior } from '../scroll';
  import RepoRef from '../ui/RepoRef.svelte';
  import ReviewLink from './ReviewLink.svelte';
  import BranchChip from '../ui/BranchChip.svelte';
  import ClashPanel from './ClashPanel.svelte';
  import ComponentChips from '../ui/ComponentChips.svelte';
  import LabelChips from '../ui/LabelChips.svelte';
  import CompMd from '../documents/CompMd.svelte';
  import PriorityBadge from '../ui/PriorityBadge.svelte';
  import StageChip from '../ui/StageChip.svelte';
  import Icon from '../ui/Icon.svelte';
  import TaskKey from '../ui/TaskKey.svelte';
  import TaskEditor from './TaskEditor.svelte';
  import { editable } from '../task-edit';
  import { CONVERSATION_MARKS, conversationMark, threadsOf } from '../conversation';
  import ItemMoves from '../inbox/ItemMoves.svelte';
  import TaskConversation from './TaskConversation.svelte';
  import TaskChanges from './TaskChanges.svelte';
  import { movedFrom, parseRef, refView, shortId, taskLabel, type RefView } from '../keys';
  import { inApp, v1FileUrl } from '../api/http';
  import { projectText } from '../project-documents';
  import { currentAddress, navigate } from '../navigation';
  import { withTask } from '../routes';
  import { followInPlace } from '../new-tab-clicks';
  import { withView } from '../tabs';
  import { tabActions, wantsNewTab } from '../tab-actions';
  import type { IconName } from '../ui/Icon.svelte';
  import type { Snippet } from 'svelte';
  import type { Task } from '../types';
  import type { TaskLink } from '$generated/api';

  let {
    task,
    archived,
    linked = new Map(),
    onclose,
    actions,
    titleHost,
  }: {
    task: Task;
    /** Whether it is the archive's (listed with "Include archived") */
    archived: boolean;
    /** The tasks of this project it links, by ID, as atm answered with it (ATM-1222): the details read no other task */
    linked?: ReadonlyMap<string, TaskLink>;
    /** The panel's ×: none on the task's page, which Back leaves */
    onclose?: () => void;
    /** More in the header, before the × (the panel's link to the task's page) */
    actions?: Snippet;
    /** Draws the header (given) where the host wants it: the app's title bar, tab-focused (ATM-830) */
    titleHost?: Snippet<[Snippet]>;
  } = $props();

  /** A link in a task's text to a document of the project opens the document viewer */
  const openDocument = (ref: DocumentRef) => dashboard.openDocument(ref);
  /** A relative image in a task's text loads from the project's working copy, resolved from its root as its links are
   * (ATM-898) */
  const imageUrl = (path: string): string | null => (dashboard.projectId ? v1FileUrl(dashboard.projectId, path) : null);
  /** The project's files a task's text names in its own frontmatter (its data, the documents it imports), from the
   * working copy, resolved from its root (ATM-1102) */
  const readText = async (path: string): Promise<string | null> =>
    dashboard.projectId ? projectText(dashboard.projectId, path) : null;

  // Another project's task opens in its project (T-549): in the app in a new tab, as the details stay here; in the
  // browser in this tab, or another for ⌘-click, Ctrl-click or a middle click, as any link
  const tabs = tabActions();
  function openForeign(e: MouseEvent, address: string) {
    if (!inApp && wantsNewTab(e)) return;
    e.preventDefault();
    e.stopPropagation();
    if (inApp) tabs.open(address);
    else navigate(address);
  }

  /** How a task it links reads: this project's by its key, as atm answered with it, else in short; another project's
   * as the server found it there (`derived.foreign`, T-549) or as far as the page knows its project */
  const labelOf = (id: string): string => {
    if (parseRef(id).project) return refOf(id).label;
    const other = linked.get(id);
    return other ? taskLabel(other) : shortId(id);
  };
  const refOf = (id: string): RefView =>
    refView(
      id,
      () => undefined,
      dashboard.otherProjects,
      (r) => task.derived?.foreign?.[r],
      dashboard.workspace,
    );
  const claim = $derived(taskKind(task) === 'active' ? dashboard.claims.get(task.id) : undefined);
  const statusStyle = (status: string) => kindStyle(kindOf(dashboard.vocab, status));
  // Who it waits on, as atm says it (ATM-717)
  const wait = $derived(waitLine(task, dashboard.loadedAt));
  const notes = $derived(taskNotes(task));
  // Its sprint (or the backlog), its release (its own, else its sprint's), and the sprints it was carried through
  // (SR-7.6, SR-4.5): shown when it was in more than one; flagged once carried twice or more
  const sprint = $derived(dashboard.sprints.sprintOf(task));
  const release = $derived(effectiveRelease(task));
  const history = $derived(
    (Array.isArray(task.sprint_history) ? task.sprint_history : []).flatMap((e) =>
      e.from ? [{ ...e, from: e.from }] : [],
    ),
  );
  // How many sprints it was carried through, as atm counts it (ATM-720)
  const carried = $derived(task.derived?.carried ?? 0);
  const reviewMode = $derived(effectiveReview(task));
  // Its code reviews (ATM-585: `code_reviews`, oldest first): the one it waits on to open, as atm says it (ATM-717),
  // the others after it, latest first, in the project shown
  // (a link without its UUID or reference, one atm never writes, isn't shown)
  const wholeLink = (link: { id?: string; ref?: string } | undefined) =>
    link?.id && link.ref ? [{ id: link.id, ref: link.ref }] : [];
  const codeReviews = $derived((task.code_reviews ?? []).flatMap(wholeLink));
  const latestReview = $derived(wholeLink(task.derived?.review)[0] ?? codeReviews.at(-1) ?? null);
  const earlierReviews = $derived(codeReviews.filter((r) => r.id !== latestReview?.id).reverse());
  /** Where a review of the task stands, as its view from atm says (ATM-621) */
  const reviewStatusOf = (id: string) => task.derived?.review_statuses?.[id];
  // With Review off (ATM-1119) its review links aren't shown; why it waits still is
  const reviewProject = $derived(featureOn(customization.value, 'reviews') ? dashboard.projectId : null);
  const actors = $derived(actorsLine(task));
  const attempts = $derived(earlierAttempts(task));
  // The tasks that depend on it, as atm finds them (ATM-719: `derived.required_by`), as atm answered with it
  const requiredBy = $derived((task.derived?.required_by ?? []).flatMap((id) => linked.get(id) ?? []));
  // How it ended, when not done, and its links that don't block, both ways (SR-2.8, SR-7.6), as atm says them
  const resolution = $derived(resolutionOf(task));
  const relations = $derived(relationsOf(task));
  const anyLinks = $derived(
    (task.dependencies ?? []).length ||
      requiredBy.length ||
      relations.related.length ||
      relations.duplicateOf ||
      relations.duplicatedBy.length,
  );
  // Created, started, sent for review, finished, how long the work took, last updated
  const times = $derived(taskTimes(task, dashboard.loadedAt));
  // Where its work is (ATM-1217), as atm reads git now
  const workPlace = $derived(workPlaceOf(task));
  // Its conversation (ATM-1172): shown once it has one, or once the user starts one (the header's Comment), so a short
  // task still fits the panel; written in while it is a working task
  let starting = $state<string | null>(null);
  const talkable = $derived(threadsOf(task).length > 0 || (!archived && starting === task.id));
  const mark = $derived(conversationMark(task));
  // An inbox item's tasks (`derived.made_into`), as they are now
  const made = $derived(task.derived?.made_into ?? []);
  // What the collection's policy shows of a task (an inbox item has no type, priority, sprint or review)
  const typed = $derived(dashboard.has('types_and_priorities'));
  const inSprints = $derived(dashboard.has('sprints'));
  const reviewed = $derived(dashboard.has('reviews'));

  /** Whether its history and undo show anything (ATM-1246): what atm answers for it, read by the section itself */
  let changesShown = $state(false);

  // The sections in groups, one rail entry each (T-280); only the groups the task has
  const groups = $derived.by(() => {
    const list: { id: string; label: string; icon: IconName }[] = [{ id: 'info', label: 'Info', icon: 'file-text' }];
    if (anyLinks) list.push({ id: 'dependencies', label: 'Dependencies', icon: 'network' });
    if (notes.length) list.push({ id: 'notes', label: 'Notes', icon: 'message-square' });
    if (talkable) list.push({ id: 'conversation', label: 'Conversation', icon: 'reply' });
    if (changesShown && !archived) list.push({ id: 'changes', label: 'History', icon: 'rotate-ccw' });
    if (claim || actors || attempts.length || task.commit || times.length)
      list.push({ id: 'activity', label: 'Activity', icon: 'history' });
    list.push({ id: 'ref', label: 'Ref', icon: 'paperclip' });
    return list;
  });

  // The sections scroll without a scrollbar, like the Kanban columns: a fade at a cut-off edge, and the rail
  // highlights the group in view
  let body = $state<HTMLElement>();
  let active = $state('info');
  // Sections at least partly cut off above and below, for "▲ N more" / "▼ N more" (as in the Kanban columns)
  let above = $state(0);
  let below = $state(0);
  // A rail click puts its group at the top, with empty space below the last section when the content is too short
  // for that. The space only shrinks: scrolling back up takes away what is no longer needed, and the wheel or a hint
  // never adds any.
  let spacer = $state(0);
  let jumpTo: number | null = null;
  function update() {
    if (!body) return;
    const top = body.scrollTop;
    const bottom = top + body.clientHeight;
    const content = body.scrollHeight - spacer;
    // Arrived (scrollend does it too, where the browser has it); not before, or the space would shrink under it
    if (jumpTo !== null && Math.abs(top - jumpTo) < 0.5) jumpTo = null;
    if (jumpTo === null && spacer > 0) spacer = Math.min(spacer, Math.max(0, Math.ceil(bottom - content)));
    const cutBottom = bottom < content - 1;
    ({ above, below } = cutOff(top, body.clientHeight, body.querySelectorAll<HTMLElement>('.detail-section')));
    const sections = [...body.querySelectorAll<HTMLElement>('[data-group]')];
    // At the bottom, the last group is the one in view even when it's too short to reach the top (unless a rail click
    // made room to bring its group up)
    if (jumpTo !== null) return;
    let current = sections[0]?.dataset.group ?? 'info';
    if (top > 0 && !cutBottom && !spacer && sections.length) current = sections[sections.length - 1].dataset.group!;
    else for (const s of sections) if (s.offsetTop <= top + HINT_HEIGHT + 4) current = s.dataset.group!;
    active = current;
  }
  // The wheel, a touch or a hint takes over from a rail click still under way
  const manual = () => (jumpTo = null);
  $effect(() => {
    if (!body) return;
    update();
    const resize = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(update);
    resize?.observe(body);
    const mutation = new MutationObserver(update);
    mutation.observe(body, { childList: true, subtree: true });
    return () => {
      resize?.disconnect();
      mutation.disconnect();
    };
  });
  function page(direction: 1 | -1) {
    manual();
    body?.scrollBy({ top: direction * body.clientHeight * 0.85, behavior: scrollBehavior() });
  }
  // A group scrolled to sits just below the "▲ N more" hint, which covers the top of the sections (.kanban-more.top)
  const HINT_HEIGHT = 28;
  async function jump(id: string) {
    const target = body?.querySelector<HTMLElement>(`[data-group="${id}"]`);
    if (!body || !target) return;
    // Measured, not offsetTop, which is rounded to whole pixels
    const at = target.getBoundingClientRect().top - body.getBoundingClientRect().top + body.scrollTop;
    const top = at > 1 ? Math.round(at - HINT_HEIGHT) : 0;
    const content = body.scrollHeight - spacer;
    spacer = Math.max(spacer, Math.ceil(top + body.clientHeight - content));
    jumpTo = top;
    active = id;
    await tick();
    body.scrollTo({ top, behavior: scrollBehavior() });
  }

  // The Edit mode (ATM-1171): the sections give way to the form; another task shown leaves it
  const collection = $derived(dashboard.collection);
  const canEdit = $derived(editable(task, archived, collection));
  // An inbox item's moves, Discard and Restore: the inbox's own (its routes), on a working item
  const moves = $derived(collection === 'inbox' && !archived);
  let editing = $state(false);

  // Another task opens at its top; the same task re-rendered (auto-refresh, a reload) keeps its scroll position
  let shownId: string | undefined;
  $effect(() => {
    const id = task.id;
    if (id !== shownId) {
      shownId = id;
      spacer = 0;
      jumpTo = null;
      editing = false;
      if (body) body.scrollTop = 0;
    }
  });

  const ts = $derived(typeStyle(task.type));
  const ss = $derived(statusStyle(task.status));
  const sprintIndex = $derived(dashboard.sprints.sprints.findIndex((s) => s.id === sprint));
  const pc = $derived(sprintIndex < 0 ? 'var(--text-muted)' : phaseColor(sprintIndex));
  const was = $derived(movedFrom(task, typeof dashboard.meta?.key === 'string' ? dashboard.meta.key : undefined));
</script>

<!-- Its header, where the host wants it: a task's own page, tab-focused, has it up in the app's title bar (ATM-830) -->
{#snippet head()}
  <div class="detail-head">
    <h3 class="detail-title">
      <span class="detail-muted" id="detail-key"><TaskKey {task} /></span>
      {task.name}{#if archived}<span class="archived-tag" id="detail-archived"> · archived</span>{/if}
    </h3>
    {#if actions || onclose || canEdit || moves || !archived}
      <div class="detail-head-actions">
        {#if moves && !editing}<ItemMoves {task} />{/if}
        {#if !archived && !editing && !talkable}<button
            class="detail-edit"
            id="detail-comment"
            title="Start a thread in its conversation"
            onclick={() => (starting = task.id)}>Comment</button
          >{/if}
        {#if canEdit && !editing}
          <button class="detail-edit" id="detail-edit" title="Edit the task" onclick={() => (editing = true)}>
            <Icon name="pencil" size={14} /><span>Edit</span>
          </button>
        {/if}
        {@render actions?.()}
        {#if onclose}<button class="detail-close" aria-label="Close" onclick={onclose}>&times;</button>{/if}
      </div>
    {/if}
  </div>
{/snippet}
{#if titleHost}{@render titleHost(head)}{:else}{@render head()}{/if}
{#if was.length}
  <!-- Its number moved when two branches gave the same one (ADR-009): its old key still finds it -->
  <p class="detail-moved" id="detail-moved" title="Two branches gave this number; the merge moved this task">
    was {was.join(', ')}
  </p>
{/if}
{#if task.derived?.problems?.length}
  <!-- A malformed task, shown as far as atm could read it (T-377) -->
  <ul class="archive-notice" id="detail-problems" aria-label="What atm check finds wrong with this task">
    {#each task.derived.problems as problem (problem)}<li>{problem}</li>{/each}
  </ul>
{/if}
<div class="task-meta detail-meta">
  {#if typed}<span class="badge" style="background:{ts.bg};color:{ts.color}">{task.type}</span>{/if}
  <span class="badge" style="background:{ss.bg};color:{ss.color}">{statusLabel(dashboard.vocab, task.status)}</span>
  {#if inSprints}
    <span
      class="phase-badge"
      id="detail-sprint"
      title={sprint ? `Sprint ${sprint}` : 'In no sprint: the backlog'}
      style="background:color-mix(in srgb, {pc} 12.5%, transparent);color:{pc}">{sprint ?? 'Backlog'}</span
    >
    {#if release}<span class="badge detail-release" id="detail-release" title="Release {release}"
        >release {release}</span
      >{/if}
  {/if}
  {#if reviewed}
    {#if reviewMode !== DEFAULT_REVIEW}<span
        class="badge component-chip"
        id="detail-review-mode"
        title="How it is reviewed">review: {reviewMode}</span
      >{/if}
    {#if task.review_state}<span class="badge review-state-chip" data-review-state={task.review_state}
        >{REVIEW_STATE_LABELS[task.review_state] ?? task.review_state}</span
      >{/if}
    {#if task.sprint_review === 'pending'}<span class="badge review-state-chip" id="detail-sprint-review"
        >waits for the sprint review</span
      >{/if}
  {/if}
  {#if mark}<span class="badge conversation-mark" id="detail-conversation-mark" data-mark={mark}
      >{CONVERSATION_MARKS[mark]}</span
    >{/if}
  {#if task.from_project}<span
      class="badge component-chip"
      id="detail-from-project"
      title="Left here by another project">from {task.from_project}</span
    >{/if}
  {#if task.with === 'user'}<span class="badge with-user-chip" id="detail-with-user">with you</span>{/if}
  {#if resolution && resolution !== 'done'}<span
      class="badge resolution-chip"
      id="detail-resolution"
      data-resolution={resolution}
      title="How it ended">{RESOLUTION_LABELS[resolution] ?? resolution}</span
    >{/if}
  <ComponentChips {task} />
  {#if typed}<PriorityBadge {task} />{/if}
  <StageChip {task} />
  <BranchChip {task} />
  <LabelChips {task} />
</div>
<ClashPanel {task} />
{#if editing}
  <TaskEditor
    {task}
    {collection}
    refLabel={labelOf}
    onsaved={() => (editing = false)}
    oncancel={() => (editing = false)}
  />
{:else}
  <div class="detail-main">
    <nav class="detail-rail" id="detail-rail" aria-label="Sections">
      {#each groups as g (g.id)}
        <button
          class="detail-rail-item"
          class:active={active === g.id}
          data-group={g.id}
          aria-label={g.label}
          aria-current={active === g.id ? 'true' : undefined}
          title={g.label}
          onclick={() => jump(g.id)}
        >
          <span class="detail-rail-label">{g.label}</span>
          <Icon name={g.icon} size={14} />
        </button>
      {/each}
    </nav>
    <div class="detail-scroll">
      {#if above}
        <button class="kanban-more top" aria-label="Scroll up: {above} more" onclick={() => page(-1)}
          >▲ {above} more</button
        >
      {/if}
      <!-- svelte-ignore a11y_no_static_element_interactions (a touch only takes over from a rail click's scroll) -->
      <div
        class="detail-body"
        id="detail-body"
        bind:this={body}
        onscroll={update}
        onscrollend={() => {
          manual();
          update();
        }}
        onwheel={manual}
        ontouchstart={manual}
      >
        {@render sections(task)}
        {#if spacer}<div class="detail-spacer" style="height:{spacer}px"></div>{/if}
      </div>
      {#if below}
        <button class="kanban-more bottom" aria-label="Scroll down: {below} more" onclick={() => page(1)}
          >▼ {below} more</button
        >
      {/if}
    </div>
  </div>
{/if}

{#snippet sections(task: Task)}
  <div class="detail-group" data-group="info">
    {@render waiting(task)}
    <div class="detail-section">
      <div class="label">Description</div>
      <!-- CompMD (docs/compmd-rendering-design.md), with the task's own data as md.data.task -->
      <div class="value detail-description" id="detail-description">
        <CompMd text={task.description ?? ''} {task} {imageUrl} {readText} onopen={openDocument} />
      </div>
    </div>
    {#if made.length}
      <div class="detail-section" id="detail-made">
        <div class="label">Became</div>
        <div class="detail-deps">
          <!-- The project's tasks, another collection than the item's: each opens on the Kanban, its details over it -->
          {#each made as now (now.key)}
            <div class="detail-dep-item" data-made={now.key} data-kind={now.found ? (now.kind ?? '') : 'missing'}>
              <span class="detail-dep-arrow">→</span>
              {#if now.found && !now.project}
                {@const href = withTask(withView(currentAddress(), 'kanban'), now.key)}
                <a {href} onclick={(e) => followInPlace(e, () => navigate(href))}><strong>{now.key}</strong></a>
              {:else}<strong>{now.key}</strong>{/if}
              <span class="detail-muted"
                >· {now.found
                  ? `${now.name ?? ''} · ${now.archived ? 'archived' : (now.status ?? '')}`
                  : 'atm can’t find this task'}</span
              >
            </div>
          {/each}
        </div>
      </div>
    {/if}
    {#if history.length > 1}
      <div class="detail-section" id="detail-sprint-history">
        <div class="label">
          Sprint history{#if carried >= 2}<span class="detail-carried" title="Carried over {carried} times"
              >&nbsp;· carried {carried} times</span
            >{/if}
        </div>
        <ol class="detail-sprint-history">
          {#each history as entry, i (i)}
            <li>
              <strong>{entry.sprint}</strong>
              <span class="muted"
                >{new Date(entry.from).toLocaleDateString()}{entry.to
                  ? ` – ${new Date(entry.to).toLocaleDateString()}`
                  : ' – now'}</span
              >
            </li>
          {/each}
        </ol>
      </div>
    {/if}
  </div>
  {#if anyLinks}
    <div class="detail-group" data-group="dependencies">
      {#if (task.dependencies ?? []).length}
        <div class="detail-section">
          <div class="label">Depends On</div>
          <div class="detail-deps">
            {#each task.dependencies ?? [] as depId (depId)}
              {@const dep = linked.get(depId)}
              {#if parseRef(depId).project}
                {@render foreignItem('←', depId)}
              {:else if dep?.archived}
                <div class="detail-dep-item archived" data-archived={depId} title={dep.name}>
                  <span class="detail-dep-arrow">←</span>
                  <strong><TaskKey task={dep} /></strong>
                  <span class="detail-muted"
                    >· archived, {statusLabel(dashboard.vocab, dep.status ?? '').toLowerCase()}</span
                  >
                </div>
              {:else if dep}
                {@render depItem('←', depId, dep.name, dep.status)}
              {:else}
                <!-- In neither the working tasks nor the archive, as atm answered: shown, not linked -->
                <div class="detail-dep-item archived" data-missing={depId}>
                  <span class="detail-dep-arrow">←</span>
                  <strong><TaskKey label={labelOf(depId)} /></strong>
                  <span class="detail-muted">· not found</span>
                </div>
              {/if}
            {/each}
          </div>
        </div>
      {/if}
      {#if requiredBy.length}
        <div class="detail-section">
          <div class="label">Required By</div>
          <div class="detail-deps">
            {#each requiredBy as dep (dep.id)}
              {@render depItem('→', dep.id, dep.name, dep.status)}
            {/each}
          </div>
        </div>
      {/if}
      {#if relations.duplicateOf}
        <div class="detail-section" id="detail-duplicate-of">
          <div class="label">Duplicate Of</div>
          <div class="detail-deps">{@render linkItem('=', relations.duplicateOf)}</div>
        </div>
      {/if}
      {#if relations.duplicatedBy.length}
        <div class="detail-section" id="detail-duplicated-by">
          <div class="label">Duplicated By</div>
          <div class="detail-deps">
            {#each relations.duplicatedBy as id (id)}{@render linkItem('=', id)}{/each}
          </div>
        </div>
      {/if}
      {#if relations.related.length}
        <div class="detail-section" id="detail-related">
          <div class="label">Related</div>
          <div class="detail-deps">
            {#each relations.related as id (id)}{@render linkItem('~', id)}{/each}
          </div>
        </div>
      {/if}
    </div>
  {/if}
  {#if notes.length}
    <div class="detail-group" data-group="notes">
      <div class="detail-section" id="detail-notes">
        <div class="label">Notes</div>
        <ul class="detail-notes">
          {#each notes as note, i (i)}
            <li class="detail-note note-{note.kind}" data-kind={note.kind}>
              <div class="note-head">
                <span class="note-kind">{noteKindLabel(note.kind)}</span>
                <span class="note-meta">{note.by ? `${note.by} · ` : ''}{formatDateTime(note.at)}</span>
              </div>
              <div class="note-text">
                <CompMd text={note.text} {task} {imageUrl} {readText} onopen={openDocument} />
              </div>
            </li>
          {/each}
        </ul>
      </div>
    </div>
  {/if}
  {#if talkable}
    <div class="detail-group" data-group="conversation">
      <div class="detail-section" id="detail-conversation-section">
        <div class="label">Conversation</div>
        <TaskConversation {task} writable={!archived} />
      </div>
    </div>
  {/if}
  {#if !archived}
    <!-- Always mounted, as it reads what it shows; a group (and a rail entry) only once it shows something -->
    <div class:detail-group={changesShown} data-group={changesShown ? 'changes' : undefined}>
      <TaskChanges {task} {collection} onshown={(shown) => (changesShown = shown)} />
    </div>
  {/if}
  {#if claim || actors || attempts.length || task.commit || times.length}
    <div class="detail-group" data-group="activity">
      {#if claim}
        {@const since = formatDateTime(claim.claimed_at)}
        {@const until = new Date(claim.lease_expires_at).toLocaleTimeString()}
        <div class="detail-section" id="detail-claim">
          <div class="label">Claimed by</div>
          <div class="value detail-small">
            <div><strong>{claim.agent}</strong>{claim.branch ? ` on ${claim.branch}` : ''}</div>
            <div class="detail-muted">Since {since} · lease until {until}</div>
            {#if claim.worktree}<div class="detail-muted">{claim.worktree}</div>{/if}
          </div>
        </div>
      {/if}
      {#if actors || attempts.length}
        <div class="detail-section" id="detail-actors">
          <div class="label">Who</div>
          <div class="value detail-small">
            {#if actors}<div>{actors}</div>{/if}
            {#if attempts.length}
              <div class="detail-muted">Earlier attempts: {attempts.join(', ')}</div>
            {/if}
          </div>
        </div>
      {/if}
      {#if times.length}
        <div class="detail-section" id="detail-times">
          <div class="label">Timestamps</div>
          <div class="value detail-small detail-muted">
            {#each times as row, i (row.label)}{#if i}<br />{/if}{row.label}:
              {row.at ? formatDateTime(row.at) : row.text}{/each}
          </div>
        </div>
      {/if}
      {#if task.commit}
        {@const ref = commitRef(dashboard.meta, task.commit)}
        <div class="detail-section" id="detail-commit">
          <div class="label">Commit</div>
          <div class="value">
            <RepoRef {ref} title={task.commit}><code>{shortSha(task.commit)}</code></RepoRef>
            <!-- The dashboard doesn't know whether the commit was pushed: a task in a PR or merged was -->
            {#if ref.kind === 'link' && !task.pr && !task.merged_at}
              <span class="commit-unpushed" id="detail-commit-note">The link works once the commit is pushed</span>
            {/if}
            <!-- Where its work is (ATM-1217): its release, the base branch, or the branch holding it, as git has it now -->
            {#if workPlace}
              <div class="detail-work-place" id="detail-work-place" data-place={workPlace.kind}>
                {workPlace.sentence}
              </div>
            {/if}
          </div>
        </div>
      {/if}
    </div>
  {/if}
  <div class="detail-group" data-group="ref">
    {@render references('Use Cases', task.use_cases ?? [])}
    {@render references('Requirements', task.requirements ?? [])}
    <div class="detail-section">
      <div class="label">Files</div>
      <div class="detail-files">
        <!-- Each file opens in the document viewer (V1b); a folder (a trailing /) or a path leaving the project is text -->
        {#each task.files ?? [] as file (file)}{@const ref = file.endsWith('/') ? null : referenceTo(file)}
          <div>
            {#if ref}<button class="link-button file-link" onclick={() => dashboard.openDocument(ref)}>{file}</button
              >{:else}{file}{/if}
          </div>{:else}<span class="detail-muted">None specified</span>{/each}
      </div>
    </div>
  </div>
{/snippet}

<!-- Why the task waits, if it does: above the description, the first thing to read -->
{#snippet waiting(task: Task)}
  {#if wait?.kind === 'review'}
    <div class="detail-section" id="detail-review">
      <div class="label">In review</div>
      <div class="value detail-small">
        <div><strong>{wait.text}</strong></div>
        {#if latestReview && reviewProject}
          <!-- Its code review, the latest it names, to open (ATM-585); the earlier ones after it -->
          <div class="detail-review-links">
            <ReviewLink
              project={reviewProject}
              reference={latestReview.ref}
              status={reviewStatusOf(latestReview.id)}
              prominent
            />
            {#each earlierReviews as r (r.id)}<ReviewLink
                project={reviewProject}
                reference={r.ref}
                status={reviewStatusOf(r.id)}
              />{/each}
          </div>
        {/if}
        {#if task.derived?.waiting?.since}
          <div class="detail-muted">Since {formatDateTime(task.derived.waiting.since)}</div>
        {/if}
        {#if wait.note}<div class="review-note">
            <CompMd text={wait.note.text ?? ''} {task} {imageUrl} {readText} onopen={openDocument} />
          </div>{/if}
      </div>
    </div>
  {:else if latestReview && reviewProject}
    <!-- Not in review (done, sent back, …): its code reviews still, less prominently (ATM-585) -->
    <div class="detail-section" id="detail-code-reviews">
      <div class="label">Code reviews</div>
      <div class="value detail-review-links">
        {#each [...earlierReviews, latestReview] as r (r.id)}<ReviewLink
            project={reviewProject}
            reference={r.ref}
            status={reviewStatusOf(r.id)}
          />{/each}
      </div>
    </div>
  {/if}
  {#if wait?.kind === 'block'}
    <div class="detail-section" id="detail-blocked">
      <div class="label">Blocked</div>
      <div class="value detail-small">
        <div><strong>{wait.text}</strong></div>
        {#if task.derived?.waiting?.since}
          <div class="detail-muted">Since {formatDateTime(task.derived.waiting.since)}</div>
        {/if}
        {#if wait.questions.length}
          <ol class="block-questions">
            {#each wait.questions as question, i (i)}<li>
                <CompMd text={question} {task} {imageUrl} {readText} inline onopen={openDocument} />
              </li>{/each}
          </ol>
          <div class="detail-muted">
            Answer with <code>atm task state {taskLabel(task)} todo --answer '…'</code>, one per question.
          </div>
        {/if}
      </div>
    </div>
  {/if}
{/snippet}

{#snippet references(label: string, items: string[])}
  <div class="detail-section">
    <div class="label">{label}</div>
    <!-- One entry a line, as Files (T-403). An entry written as a link (`[SR-2.1](docs/x.md#:~:text=SR%2D2.1)`,
         T-391) renders with CompMD, so it opens the document at the text; a bare ID stays text -->
    <div class="detail-refs">
      {#each items as item (item)}
        <div class="detail-ref">
          {#if /\]\(/.test(item)}<CompMd
              text={item}
              {task}
              {imageUrl}
              {readText}
              inline
              onopen={openDocument}
            />{:else}{item}{/if}
        </div>{:else}<span class="detail-muted">None</span>{/each}
    </div>
  </div>
{/snippet}

<!-- A linked task by ID, as atm answered with it: a working task (a link that opens it), archived (shown, not linked)
     or gone -->
{#snippet linkItem(arrow: string, id: string)}
  {@const other = linked.get(id)}
  {#if parseRef(id).project}
    {@render foreignItem(arrow, id)}
  {:else if other && !other.archived}
    {@render depItem(arrow, id, other.name, other.status)}
  {:else}
    <div class="detail-dep-item archived" data-archived={id} title={other?.name ?? ''}>
      <span class="detail-dep-arrow">{arrow}</span>
      <strong><TaskKey label={labelOf(id)} /></strong>
      <span class="detail-muted">· {other ? 'archived' : 'not found'}</span>
    </div>
  {/if}
{/snippet}

<!-- Another project's task (ADR-007 §7): as the server found it there (T-549), by its key, with its status and a link
     that opens it in its own project (in the app, in a new tab); one it can't find says why, without a link. From a
     server without that, by its key when its project's tasks are loaded (the overview's), else in short, saying so -->
{#snippet foreignItem(arrow: string, id: string)}
  {@const ref = refOf(id)}
  {#if ref.found && ref.address}
    <a
      class="detail-dep-item foreign"
      data-foreign={id}
      href={ref.address}
      title="{ref.tip} — opens in its project"
      onclick={(e) => openForeign(e, ref.address!)}
    >
      <span class="detail-dep-arrow">{arrow}</span>
      <strong><TaskKey label={ref.label} /></strong>
      <span class="detail-dep-name">{ref.found.name}</span>
      {@render foreignStatus(ref.found)}
    </a>
  {:else}
    <div class="detail-dep-item foreign" data-foreign={id} title={ref.tip}>
      <span class="detail-dep-arrow">{arrow}</span>
      <strong><TaskKey label={ref.label} /></strong>
      {#if ref.found}
        <span class="detail-dep-name">{ref.found.name}</span>
        {@render foreignStatus(ref.found)}
      {:else if ref.missing}
        <span class="detail-foreign-missing detail-muted">· {ref.missing}</span>
      {:else if ref.task}
        <span class="detail-dep-name">{ref.task.name}</span>
      {:else}
        <span class="detail-muted">· another project's, not loaded here</span>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet foreignStatus(found: NonNullable<RefView['found']>)}
  {#if found.status}
    {@const ds = kindStyle(found.kind)}
    <span class="badge detail-dep-status" style="background:{ds.bg};color:{ds.color}"
      >{found.status.replace(/_/g, ' ')}</span
    >
  {/if}
{/snippet}

{#snippet depItem(arrow: string, id: string, name: string, status: string | undefined)}
  <button type="button" class="detail-dep-item" onclick={() => dashboard.showDetail(labelOf(id))} title={name}>
    <span class="detail-dep-arrow">{arrow}</span>
    <strong><TaskKey label={labelOf(id)} /></strong>
    <span class="detail-dep-name">{name}</span>
    {#if status !== undefined}
      {@const ds = statusStyle(status)}
      <span class="badge detail-dep-status" style="background:{ds.bg};color:{ds.color}"
        >{statusLabel(dashboard.vocab, status)}</span
      >
    {/if}
  </button>
{/snippet}

<style>
  /* Next to a commit link that may not work yet: nothing says the commit was pushed (ATM-1144: from app.css) */
  .commit-unpushed {
    margin-left: var(--space-4);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  /* Where its work is (ATM-1217), under the commit: muted on a branch, green once the base or a release has it */
  .detail-work-place {
    margin-top: var(--space-2);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .detail-work-place:is([data-place='merged'], [data-place='released']) {
    color: var(--green);
  }
  /* The title and the close button on one line; a long title wraps beside it */
  .detail-head {
    display: flex;
    align-items: flex-start;
    gap: var(--space-6);
    margin-bottom: var(--space-5);
  }
  /* Its size and spacing whole here: h3.detail-title outranks the panels' rule for a heading in the details
     (DetailPanel's, TaskPage's) */
  .detail-head h3.detail-title {
    flex: 1 1 auto;
    margin-bottom: 0;
    padding-right: 0;
    font-size: var(--text-2xl);
    line-height: 1.3;
  }
  /* The header's buttons: the task's page (ATM-805), then the × */
  .detail-head-actions {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  /* Edit (ATM-1171): a quiet button beside the header's others */
  .detail-edit {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .detail-edit:hover {
    color: var(--text);
    border-color: color-mix(in srgb, var(--text-muted) 60%, var(--border));
  }
  .detail-close {
    flex: none;
    padding: 0;
    background: none;
    border: none;
    color: var(--text-muted);
    font-size: var(--text-3xl);
    line-height: 1;
    cursor: pointer;
  }
  .detail-close:hover {
    color: var(--text);
  }
  /* Tab-focused, a task's page has its header up in the app's title bar (ATM-830): on one line */
  :global(#app-titlebar-page) .detail-head {
    flex: 1 1 auto;
    align-items: center;
    min-width: 0;
    margin: 0;
    padding-left: var(--space-3);
  }
  :global(#app-titlebar-page) .detail-head h3 {
    overflow: hidden;
    font-size: var(--text-md);
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  /* The keys a task had before its number moved at a merge (ATM-637, ADR-009) */
  .detail-moved {
    margin: calc(-1 * var(--space-3)) 0 var(--space-5);
    color: var(--text-muted);
    font-size: var(--text-sm);
  }

  /* T-280: the title and badges stay; below, the section rail and the sections, scrolling without a scrollbar */
  .detail-main {
    display: flex;
    gap: var(--space-5);
    flex: 1 1 auto;
    min-height: 0;
  }
  .detail-rail {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding-right: var(--space-2);
    border-right: 1px solid var(--border);
  }
  .detail-rail-item {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-5) var(--space-2);
    background: none;
    border: none;
    border-radius: var(--radius-md);
    font: inherit;
    font-size: var(--text-xs);
    letter-spacing: 0.5px;
    text-transform: uppercase;
    color: var(--text-muted);
    cursor: pointer;
  }
  .detail-rail-item:hover {
    color: var(--text);
    background: var(--surface2);
  }
  .detail-rail-item.active {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  /* Bottom to top: vertical writing, turned half a circle; the icon below it stays upright */
  .detail-rail-label {
    writing-mode: vertical-rl;
    transform: rotate(180deg);
  }
  .detail-scroll {
    position: relative;
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .detail-body {
    position: relative;
    overflow-y: auto;
    min-height: 0;
    scrollbar-width: none;
  }
  .detail-body::-webkit-scrollbar {
    display: none;
  }
  /* "▲ N more" / "▼ N more", the Kanban columns' hints; the panel's bottom corners aren't the hint's. The top one is
     28px tall: a rail click puts its group just below it (HINT_HEIGHT above) */
  .detail-scroll .kanban-more {
    box-sizing: border-box;
    height: 28px;
  }
  .detail-scroll .kanban-more.bottom {
    border-radius: 0;
  }

  .detail-section {
    margin-bottom: var(--space-7);
  }
  .detail-section .label {
    font-size: var(--text-sm);
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    margin-bottom: var(--space-2);
  }
  .detail-section .value {
    font-size: var(--text-lg);
  }
  .detail-section .value.detail-small {
    font-size: var(--text-md);
  }
  .detail-muted {
    color: var(--text-muted);
  }
  .detail-meta {
    margin-bottom: var(--space-6);
  }

  /* The description: Markdown in a box of its own, so its headings don't read as the panel's sections. The page
     background sets it apart from the panel and keeps code blocks (surface2) visible inside it */
  .detail-description {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: var(--space-6) var(--space-6);
    min-width: 0;
  }
  /* Headings stay below the panel's section labels: smaller, and the lower levels muted */
  .detail-description :global(.compmd-page h1) {
    font-size: var(--text-lg);
    margin-top: var(--space-6);
  }
  .detail-description :global(.compmd-page h2) {
    font-size: var(--text-md);
    margin-top: var(--space-6);
  }
  .detail-description :global(.compmd-page :is(h3, h4, h5, h6)) {
    font-size: var(--text-sm);
    margin-top: var(--space-5);
  }

  /* The sprints a task was in (SR-4.5): flagged once carried over twice */
  .detail-sprint-history {
    margin: 0;
    padding-left: var(--space-7);
    font-size: var(--text-md);
  }
  .detail-sprint-history li {
    display: flex;
    gap: var(--space-4);
  }
  .detail-carried {
    color: var(--orange);
    text-transform: none;
  }

  .detail-deps {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  /* A dependency: a row that looks like one, a button or a link (T-434) */
  .detail-dep-item {
    appearance: none;
    display: flex;
    width: 100%;
    align-items: center;
    gap: var(--space-4);
    margin: 0;
    padding: var(--space-3) var(--space-5);
    background: var(--surface2);
    border: 0;
    border-radius: var(--radius-md);
    font: inherit;
    font-size: var(--text-md);
    color: inherit;
    text-align: start;
    cursor: pointer;
  }
  .detail-dep-item:hover {
    background: color-mix(in srgb, var(--text) 10%, transparent);
  }
  /* Another project's task, a link to it there (T-549): it reads as the other dependencies */
  a.detail-dep-item {
    text-decoration: none;
  }
  /* A dependency on an archived task (D-5.3) */
  .detail-dep-item.archived {
    opacity: 0.7;
    cursor: default;
  }
  .detail-dep-arrow {
    color: var(--accent);
  }
  /* A dependency's status, at the row's end */
  .detail-dep-status {
    margin-left: auto;
  }
  /* One line per dependency: the ID and the status stay whole, a long name ends in "…" (the full name is the title) */
  .detail-dep-item > :not(.detail-dep-name) {
    flex: none;
    white-space: nowrap;
  }
  .detail-dep-name {
    flex: 1 1 auto;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Files, and the use cases and requirements above them (T-403): one entry a line */
  .detail-files,
  .detail-refs {
    font-family: 'SF Mono', 'Fira Code', monospace;
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .detail-files div,
  .detail-refs .detail-ref {
    margin-bottom: var(--space-1);
  }
  /* A file, or a reference written as a link, opens in the document viewer */
  .detail-files .file-link,
  .detail-refs :global(a) {
    padding: 0;
    font: inherit;
    color: var(--accent);
    text-decoration: none;
    background: none;
    border: none;
    cursor: pointer;
    text-align: left;
  }
  .detail-files .file-link:hover,
  .detail-refs :global(a:hover) {
    text-decoration: underline;
  }

  /* A task's code reviews (ATM-585): the latest first, larger, the earlier ones after it */
  .detail-review-links {
    align-items: center;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
    margin-top: var(--space-3);
  }

  /* Notes (D-4.1), newest first */
  .detail-notes {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
  .detail-note {
    border-left: 2px solid var(--border);
    padding: var(--space-1) 0 var(--space-1) var(--space-5);
    font-size: var(--text-md);
  }
  .detail-note.note-failure,
  .detail-note.note-rejection {
    border-left-color: var(--red);
  }
  .detail-note.note-outcome {
    border-left-color: var(--green);
  }
  .detail-note.note-review,
  .detail-note.note-answer {
    border-left-color: var(--yellow);
  }
</style>
