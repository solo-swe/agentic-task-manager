<script lang="ts">
  // Settings ▸ General ▸ Notifications (ATM-1094): what counts as needing you (tasks in review, code reviews, blocked
  // tasks, work to do with you), in which scope (every sprint, or the active one only), and where the count shows (the
  // app's icon, the title bar, a project's row in the sidebar) and whether the app notifies. The icon and the
  // notification are the app's: the browser has neither (lib/needs-you-choice.ts)
  import { inApp } from '../api/http';
  import { NEEDS_YOU_KINDS } from '../needs-you-choice';
  import { dashboard } from '../state.svelte';

  const SCOPES = [
    { sprintOnly: false, id: 'all', label: 'All sprints' },
    { sprintOnly: true, id: 'active', label: 'Active sprint only' },
  ];
</script>

<h2 class="settings-label" id="settings-notifications-title">Notifications</h2>
<div class="notify-settings" id="settings-notifications">
  <p class="settings-note" id="notify-what-title">What to notify of</p>
  <div class="notify-group" role="group" aria-labelledby="notify-what-title">
    {#each NEEDS_YOU_KINDS as { kind, label } (kind)}
      <label class="auto-refresh-toggle"
        ><input
          type="checkbox"
          id="notify-kind-{kind}"
          checked={dashboard.needsYouChoice[kind]}
          onchange={(e) => dashboard.setNeedsYouChoice({ [kind]: e.currentTarget.checked })}
        /><span class="toggle-track"></span>
        {label}</label
      >
    {/each}
  </div>
  <div class="mode-switch" role="radiogroup" aria-label="In which sprints" id="notify-scope">
    {#each SCOPES as scope (scope.id)}
      {@const on = dashboard.needsYouChoice.active_sprint_only === scope.sprintOnly}
      <button
        class="mode-btn"
        class:active={on}
        id="notify-scope-{scope.id}"
        role="radio"
        aria-checked={on}
        onclick={() => dashboard.setNeedsYouChoice({ active_sprint_only: scope.sprintOnly })}>{scope.label}</button
      >
    {/each}
  </div>
  <p class="settings-note">A project without an active sprint counts all of its tasks.</p>

  <p class="settings-note" id="notify-where-title">Where to show it</p>
  <div class="notify-group" role="group" aria-labelledby="notify-where-title">
    {#if inApp}
      <label class="auto-refresh-toggle" title="The number of things that need you, on the app’s icon"
        ><input
          type="checkbox"
          id="needs-you-badge-check"
          checked={dashboard.needsYouBadge}
          onchange={(e) => dashboard.setNeedsYouBadge(e.currentTarget.checked)}
        /><span class="toggle-track"></span> The count on the app’s icon</label
      >
    {/if}
    <label class="auto-refresh-toggle" title="The workspace’s count, on the title bar and in the window’s title"
      ><input
        type="checkbox"
        id="needs-you-title-check"
        checked={dashboard.needsYouTitle}
        onchange={(e) => dashboard.setNeedsYouTitle(e.currentTarget.checked)}
      /><span class="toggle-track"></span> The count on the title bar</label
    >
    <label class="auto-refresh-toggle" title="Each project’s count, on its row in the sidebar"
      ><input
        type="checkbox"
        id="needs-you-tab-check"
        checked={dashboard.needsYouTab}
        onchange={(e) => dashboard.setNeedsYouTab(e.currentTarget.checked)}
      /><span class="toggle-track"></span> The count on a project’s tab</label
    >
    {#if inApp}
      <label class="auto-refresh-toggle" title="A notification when a project’s count goes up"
        ><input
          type="checkbox"
          id="needs-you-notify-check"
          checked={dashboard.needsYouNotify}
          onchange={(e) => dashboard.setNeedsYouNotify(e.currentTarget.checked)}
        /><span class="toggle-track"></span> A notification</label
      >
    {/if}
  </div>
  {#if !inApp}
    <p class="settings-note" id="notifications-app-only">
      The atm app can also show the count on its icon, and notify you when it goes up.
    </p>
  {/if}
</div>

<style>
  .notify-settings,
  .notify-group {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .notify-settings .mode-switch {
    align-self: flex-start;
  }
  .notify-settings :global(.mode-btn) {
    white-space: nowrap;
  }
</style>
