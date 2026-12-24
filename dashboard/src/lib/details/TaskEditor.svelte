<script lang="ts">
  // The details' Edit mode (docs/inbox-as-tasks-design.md §5, ATM-1171): a task's name, description (written, or
  // previewed as CompMD renders it), type and priority where its collection has them, labels, dependencies, related
  // tasks and files. Saved as the user through `PATCH …/tasks/<key>` (the app's `edit_task`), with only what changed,
  // as `atm task edit` takes it; atm decides what it takes (the collection's policy, the rules of `atm task edit`) and
  // says why it refuses.
  import { untrack } from 'svelte';
  import { dashboard } from '../state.svelte';
  import { editTask } from '../api/task-edits';
  import type { Collection } from '../collections';
  import { draftOf, draftProblem, hasTypes, isEmpty, requestOf, type TaskDraft } from '../task-edit';
  import { taskLabel } from '../keys';
  import CompMd from '../documents/CompMd.svelte';
  import type { Task } from '../types';

  let {
    task,
    collection = 'tasks',
    refLabel,
    onsaved,
    oncancel,
  }: {
    task: Task;
    /** The task's collection, whose policy says which fields it has */
    collection?: Collection;
    /** How a task it links reads (its key), as the details show it (ATM-1222: from atm's answer for the task) */
    refLabel: (id: string) => string;
    /** Saved: atm took the edit (or there was nothing to save) */
    onsaved: () => void;
    oncancel: () => void;
  } = $props();

  // The draft starts from the task as it was when Edit was pressed; what changed is measured against that, so a
  // refresh meanwhile doesn't move the form under the user
  const before: TaskDraft = untrack(() => draftOf(task, refLabel));
  let draft = $state<TaskDraft>({ ...before });
  let preview = $state(false);
  let saving = $state(false);
  let error = $state<string | null>(null);

  const types = $derived(dashboard.vocab.types);
  const priorities = $derived(dashboard.vocab.priorities);
  const problem = $derived(draftProblem(draft));

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (problem || saving) return;
    const edit = requestOf(before, draft, collection);
    if (isEmpty(edit)) {
      onsaved();
      return;
    }
    const project = dashboard.projectId;
    if (!project) {
      error = 'No project is open.';
      return;
    }
    saving = true;
    error = null;
    const result = await editTask(project, taskLabel(task), edit);
    saving = false;
    if (!result.ok) {
      error = result.message;
      return;
    }
    void dashboard.loader.reload();
    onsaved();
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && !saving) {
      e.stopPropagation();
      oncancel();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (Escape leaves the form, as a dialog's would) -->
<form class="task-editor" id="task-editor" onsubmit={save} onkeydown={keydown} aria-label="Edit {taskLabel(task)}">
  <label class="editor-field">
    <span class="editor-label">Name</span>
    <!-- svelte-ignore a11y_autofocus (the form opens on the user's Edit, to type in) -->
    <input id="edit-name" type="text" bind:value={draft.name} autofocus required />
  </label>

  <div class="editor-field">
    <div class="editor-label-row">
      <span class="editor-label" id="edit-description-label">Description</span>
      <div class="editor-tabs" role="tablist" aria-label="Description">
        <button
          type="button"
          role="tab"
          id="edit-description-write"
          aria-selected={!preview}
          class:active={!preview}
          onclick={() => (preview = false)}>Write</button
        >
        <button
          type="button"
          role="tab"
          id="edit-description-preview"
          aria-selected={preview}
          class:active={preview}
          onclick={() => (preview = true)}>Preview</button
        >
      </div>
    </div>
    {#if preview}
      <div class="editor-preview" id="edit-description-shown">
        <CompMd text={draft.description} {task} />
      </div>
    {:else}
      <textarea
        id="edit-description"
        aria-labelledby="edit-description-label"
        rows="12"
        bind:value={draft.description}
        placeholder="Markdown"></textarea>
    {/if}
  </div>

  {#if hasTypes(collection)}
    <div class="editor-row">
      <label class="editor-field">
        <span class="editor-label">Type</span>
        <select id="edit-type" bind:value={draft.type}>
          {#if draft.type && !types.some((t) => t.id === draft.type)}<option value={draft.type}>{draft.type}</option
            >{/if}
          {#each types as t (t.id)}<option value={t.id}>{t.label}</option>{/each}
        </select>
      </label>
      <label class="editor-field">
        <span class="editor-label">Priority</span>
        <select id="edit-priority" bind:value={draft.priority}>
          {#if !draft.priority}<option value="">Default ({dashboard.vocab.defaultPriority})</option>{/if}
          {#each priorities as p (p.id)}<option value={p.id}>{p.id} · {p.label}</option>{/each}
        </select>
      </label>
    </div>
  {/if}

  <label class="editor-field">
    <span class="editor-label">Labels <span class="editor-hint">separated by commas</span></span>
    <input id="edit-labels" type="text" bind:value={draft.labels} />
  </label>

  <div class="editor-row">
    <label class="editor-field">
      <span class="editor-label">Depends on <span class="editor-hint">a task’s key a line</span></span>
      <textarea id="edit-dependencies" rows="3" bind:value={draft.dependencies}></textarea>
    </label>
    <label class="editor-field">
      <span class="editor-label">Related <span class="editor-hint">a task’s key a line</span></span>
      <textarea id="edit-related" rows="3" bind:value={draft.related}></textarea>
    </label>
  </div>

  <label class="editor-field">
    <span class="editor-label">Files <span class="editor-hint">a path from the project’s root a line</span></span>
    <textarea id="edit-files" rows="3" bind:value={draft.files}></textarea>
  </label>

  {#if error}<p class="editor-error" id="edit-error" role="alert">{error}</p>{/if}
  <div class="editor-actions">
    <button type="button" class="editor-button" id="edit-cancel" onclick={oncancel} disabled={saving}>Cancel</button>
    <button
      type="submit"
      class="editor-button primary"
      id="edit-save"
      disabled={!!problem || saving}
      title={problem ?? undefined}>{saving ? 'Saving…' : 'Save'}</button
    >
  </div>
</form>

<style>
  /* In the details' place: it fills what the sections did, and scrolls */
  .task-editor {
    flex: 1 1 auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    overflow-y: auto;
    min-height: 0;
  }
  .editor-field {
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }
  .editor-row {
    display: flex;
    gap: var(--space-6);
  }
  .editor-label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .editor-label {
    font-size: var(--text-sm);
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }
  .editor-hint {
    text-transform: none;
    letter-spacing: 0;
    opacity: 0.8;
  }
  .task-editor :is(input, textarea, select) {
    box-sizing: border-box;
    width: 100%;
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    font-size: var(--text-md);
  }
  .task-editor textarea {
    resize: vertical;
    font-family: 'SF Mono', 'Fira Code', monospace;
    font-size: var(--text-sm);
  }
  .task-editor :is(input, textarea, select):focus {
    outline: none;
    border-color: var(--accent);
  }
  .editor-preview {
    min-height: 120px;
    padding: var(--space-6);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg);
  }
  .editor-tabs {
    display: flex;
    gap: var(--space-1);
  }
  .editor-tabs button {
    padding: var(--space-1) var(--space-4);
    border: none;
    border-radius: var(--radius-md);
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .editor-tabs button.active {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .editor-error {
    margin: 0;
    color: var(--red);
    font-size: var(--text-md);
  }
  .editor-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-4);
  }
  .editor-button {
    padding: var(--space-3) var(--space-6);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface2);
    color: var(--text);
    font: inherit;
    font-size: var(--text-md);
    font-weight: 500;
    cursor: pointer;
  }
  .editor-button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .editor-button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
