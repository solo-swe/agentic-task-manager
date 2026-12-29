<script lang="ts">
  import { taskLabel, type TaskLabelFields } from '../keys';

  let { task, label }: { task?: TaskLabelFields; label?: string } = $props();
  const text = $derived(label ?? (task ? taskLabel(task) : ''));
</script>

{text}
