<script lang="ts">
  // The chips a task card shows of what describes the task (ATM-905, docs/ui-simplification-design.md §5.2): those the
  // user's customization shows, in its order, each as text (its badge) or as color (`ChipSwatch`). Kanban's cards and
  // the Task List's alike; the chips saying where a task stands are the card's own
  import { componentLabel, taskComponents } from '../components';
  import { availableChips, shownChips } from '../customization';
  import { customization } from '../customization.svelte';
  import { dashboard } from '../state.svelte';
  import { priorityStyle, tagColor, typeStyle } from '../theme';
  import type { Task } from '../types';
  import { labelsOf, labelText, priorityLabel, priorityOf, priorityRank, typeLabel } from '../vocab';
  import ChipSwatch from './ChipSwatch.svelte';
  import ComponentChips from './ComponentChips.svelte';
  import LabelChips from './LabelChips.svelte';
  import PriorityBadge from './PriorityBadge.svelte';

  // `compact`: Kanban's cards, one line, the labels past the first two behind a +N. `typed`: the task's collection has
  // a priority and a kind (ATM-1172: an inbox item has neither)
  let { task, compact = false, typed = true }: { task: Task; compact?: boolean; typed?: boolean } = $props();
  // The components' chip only with Components on (ATM-964); the priority and the kind only where the task has them
  const chips = $derived(
    shownChips(availableChips(customization.value)).filter(
      ({ chip }) => typed || (chip !== 'priority' && chip !== 'kind'),
    ),
  );
  const priority = $derived(priorityOf(dashboard.vocab, task));
  const kind = $derived(typeStyle(task.type));
</script>

{#each chips as { chip, look } (chip)}
  {#if chip === 'priority'}
    {#if look === 'text'}<PriorityBadge {task} />{:else}<ChipSwatch
        color={priorityStyle(priorityRank(dashboard.vocab, priority)).color}
        name="{priority} {priorityLabel(dashboard.vocab, priority)} priority"
        data-priority={priority}
      />{/if}
  {:else if chip === 'kind'}
    {#if look === 'text'}<span
        class="badge kind-chip"
        data-kind={task.type}
        style="background:{kind.bg};color:{kind.color}"
        title={typeLabel(dashboard.vocab, task.type)}>{task.type}</span
      >{:else}<ChipSwatch
        color={kind.color}
        name="Kind: {typeLabel(dashboard.vocab, task.type)}"
        data-kind={task.type}
      />{/if}
  {:else if chip === 'labels'}
    {#if look === 'text'}<LabelChips
        {task}
        {compact}
      />{:else}{#each labelsOf(dashboard.vocab, task) as label (label)}<ChipSwatch
          color={tagColor(label)}
          name="Label: {labelText(dashboard.vocab, label)}"
          data-label={label}
        />{/each}{/if}
  {:else if look === 'text'}<ComponentChips
      {task}
    />{:else}{#each taskComponents(task, dashboard.components) as id (id)}<ChipSwatch
        color={tagColor(id)}
        name="Component: {componentLabel(dashboard.components, id)}"
        data-component={id}
      />{/each}{/if}
{/each}
