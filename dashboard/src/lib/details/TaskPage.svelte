<script lang="ts">
  // A task's own page (ATM-805, docs/tab-focused-layout-design.md §5.3): /projects/<id>/tasks/<key>, the details
  // panel's content at the page's width, in either layout and on the web. Back returns to where it was opened from
  import { dashboard } from '../state.svelte';
  import TaskDetails from './TaskDetails.svelte';

  let { reference }: { reference: string } = $props();

  // By its key, an earlier key, an alias or its ID, as `?task=` finds one; an archived task too
  const task = $derived(dashboard.loaded ? dashboard.findTask(reference) : undefined);
  const archived = $derived(!!task && !dashboard.taskMap.has(task.id));
  // A reference not among the working tasks may be archived: the archive is asked for, once
  $effect(() => {
    if (dashboard.loaded && !task && dashboard.archivedCount > 0) dashboard.wantArchive();
  });
</script>

<div class="task-page" id="task-page" data-task={task?.id ?? ''}>
  {#if task}
    <div class="detail-panel task-page-panel">
      <TaskDetails {task} {archived} />
    </div>
  {:else if dashboard.loaded}
    <p class="task-page-missing" id="task-page-missing">
      No task <strong>{reference}</strong> in {dashboard.projectName}.
    </p>
  {/if}
</div>
