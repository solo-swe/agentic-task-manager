<script lang="ts">
  import { dashboard } from '../state.svelte';
  import { priorityStyle } from '../theme';
  import type { Task } from '../types';
  import { priorityLabel, priorityOf, priorityRank } from '../vocab';

  let { task }: { task: Task } = $props();
  const id = $derived(priorityOf(dashboard.vocab, task));
  const style = $derived(priorityStyle(priorityRank(dashboard.vocab, id)));
</script>

<span
  class="badge priority-badge"
  data-priority={id}
  style="background:{style.bg};color:{style.color}"
  title="{id} {priorityLabel(dashboard.vocab, id)} priority{task.priority === id ? '' : ' (the default)'}">{id}</span
>
