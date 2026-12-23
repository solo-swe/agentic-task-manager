<script lang="ts">
  import { taskLabel, type TaskLabelFields } from '../keys';

  // A task as people read it (ADR-007 §9): its key, plain from creation (ADR-009), else its ID. `label` shows a
  // reference that isn't a loaded task (lib/keys.ts refView).
  let { task, label }: { task?: TaskLabelFields; label?: string } = $props();
  const text = $derived(label ?? (task ? taskLabel(task) : ''));
</script>

{text}
