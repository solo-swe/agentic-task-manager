<script lang="ts">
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

  let { task, compact = false, typed = true }: { task: Task; compact?: boolean; typed?: boolean } = $props();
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
