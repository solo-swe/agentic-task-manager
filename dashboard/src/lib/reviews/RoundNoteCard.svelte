<script lang="ts">
  import type { TaskLinks } from '../compmd';
  import CompMd from '../documents/CompMd.svelte';
  import type { DocumentRef } from '../documents';
  import Icon from '../ui/Icon.svelte';
  import { noteFirstLine, type RoundNote } from './page';

  // A round's own note (ATM-1115), folded to its first line until opened: in the Overview's list under the description,
  // and under the Diffs bar for the round shown
  let {
    note,
    label,
    facts = '',
    id,
    tasks,
    readText,
    onopen,
  }: {
    note: RoundNote;
    /** What it is, first on its line ("Round 3") */
    label: string;
    /** Who wrote it and when, after the label */
    facts?: string;
    id?: string;
    tasks?: TaskLinks;
    readText?: (path: string) => Promise<string | null>;
    /** A link in it to a document of the project */
    onopen: (ref: DocumentRef) => void;
  } = $props();

  const first = $derived(noteFirstLine(note.note));
</script>

<details class="round-note" {id} data-round={note.round}>
  <summary>
    <span class="round-note-chevron" aria-hidden="true"><Icon name="chevron-right" size={14} /></span>
    <span class="round-note-label">{label}</span>
    {#if facts}<span class="round-note-facts">{facts}</span>{/if}
    <span class="round-note-first">{first}</span>
  </summary>
  <div class="round-note-body"><CompMd text={note.note} {onopen} {tasks} {readText} /></div>
</details>

<style>
  .round-note {
    min-width: 0;
  }
  .round-note summary {
    display: flex;
    align-items: baseline;
    gap: var(--space-4);
    min-width: 0;
    cursor: pointer;
    list-style: none;
  }
  .round-note summary::-webkit-details-marker {
    display: none;
  }
  .round-note-chevron {
    display: inline-flex;
    align-self: center;
    color: var(--text-muted);
  }
  .round-note[open] .round-note-chevron {
    transform: rotate(90deg);
  }
  .round-note-label {
    flex: none;
    font-weight: 600;
  }
  .round-note-facts {
    flex: none;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .round-note-first {
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .round-note[open] .round-note-first {
    display: none;
  }
  .round-note-body {
    padding: var(--space-3) 0 0 var(--space-8);
  }
</style>
