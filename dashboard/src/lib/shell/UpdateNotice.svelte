<script lang="ts">
  // After a plugin update the server restarts with the new dashboard; this page is still the old one. Offer a reload,
  // never reload by itself (docs/multi-project-dashboard-proposal.md 3.3). In the atm app, a newer version of the app
  // is offered the same way (T-483): installed only on the click, after the app has checked its signature.
  // The install shows how it goes (T-526): the download's progress, then installing and restarting; if the app is
  // still here after the restart, the update is installed and Restart Now tries again.
  //
  // One line at the window's bottom, in the theme's colors (ATM-891): the message, an Update pill, What's new and ×.
  // While it updates, the step, a thin bar and an error stay on the same line. At phone width it wraps, two lines at
  // most. Check for Updates always answers on the same line (ATM-908): the update, or up to date, or why it couldn't.
  import { dashboard } from '../state.svelte';
  import { pluginInfo } from '../plugin-info';
  import { dashboardVersion } from '../release-notes';
  import Icon from '../ui/Icon.svelte';

  const MB = 1024 * 1024;
  const mb = (bytes: number) => (bytes / MB).toFixed(1);
  const download = $derived(dashboard.updateDownload);
  const step = $derived.by(() => {
    switch (dashboard.updateStep) {
      case 'downloading':
        if (!download) return 'Downloading…';
        return download.total
          ? `Downloading… ${mb(download.downloaded)} of ${mb(download.total)} MB`
          : `Downloading… ${mb(download.downloaded)} MB`;
      case 'installing':
        return 'Installing…';
      case 'restarting':
        return 'Restarting…';
      default:
        return null;
    }
  });

  /** The version's release page, where its notes are when the page can't show them (the new dashboard's) */
  const releasePage = (version: string | null) =>
    version && pluginInfo.repository ? `${pluginInfo.repository.replace(/\/$/, '')}/releases/tag/v${version}` : null;
  let notesOpen = $state(false);
  const app = $derived(dashboard.appUpdate);
  const busy = $derived(dashboard.installingUpdate);
  const installed = $derived(dashboard.updateStep === 'installed');
  const answer = $derived(dashboard.updateAnswer);
</script>

{#snippet whatsNew(version: string | null, notes: string | null)}
  {#if notes}
    <button
      class="update-whats-new"
      id="update-whats-new"
      aria-expanded={notesOpen}
      aria-controls="update-notes"
      onclick={() => (notesOpen = !notesOpen)}>What’s new</button
    >
  {:else if releasePage(version)}
    <a
      class="update-whats-new"
      id="update-whats-new"
      href={releasePage(version)}
      target="_blank"
      rel="noopener noreferrer">What’s new</a
    >
  {/if}
{/snippet}

{#if app}
  <div class="update-notice app-update" id="app-update" role="status">
    {#if notesOpen && app.notes}
      <div class="update-notes" id="update-notes">{app.notes}</div>
    {/if}
    <span class="update-message" title="You have {app.current_version}">
      {installed ? `atm ${app.version} is installed` : `atm ${app.version} is ready`}
    </span>
    {#if step}
      <span class="app-update-step" id="app-update-step">{step}</span>
      {#if dashboard.updateStep === 'downloading'}
        <progress
          class="app-update-progress"
          aria-label="Downloading the update"
          max={download?.total ?? undefined}
          value={download?.total ? download.downloaded : undefined}
        ></progress>
      {/if}
    {:else if dashboard.updateError}
      <span class="app-update-error" role="alert">Couldn’t install it: {dashboard.updateError}</span>
    {/if}
    {#if installed}
      <button class="update-pill" id="app-update-restart" onclick={() => dashboard.restartApp()}>Restart now</button>
    {:else if !step}
      <button
        class="update-pill"
        id="app-update-install"
        title="Install atm {app.version} and restart"
        disabled={busy}
        onclick={() => dashboard.installAppUpdate()}>{dashboard.updateError ? 'Try again' : 'Update'}</button
      >
    {/if}
    {#if !step}{@render whatsNew(app.version, app.notes ?? null)}{/if}
    <button
      class="update-dismiss"
      aria-label="Not now"
      title="Not now"
      disabled={busy}
      onclick={() => dashboard.dismissAppUpdate()}><Icon name="x" size={14} /></button
    >
  </div>
{:else if answer}
  <div class="update-notice update-answer" id="update-answer" role="status">
    {#if answer.status === 'unknown'}
      <span class="update-message app-update-error">Couldn’t check for updates: {answer.error}</span>
    {:else if answer.status === 'up_to_date'}
      <span class="update-message">atm {answer.current_version} is up to date</span>
    {:else}
      <span class="update-message">This build of atm {answer.current_version} doesn’t update itself</span>
    {/if}
    <button class="update-dismiss" aria-label="Close" title="Close" onclick={() => dashboard.dismissUpdateAnswer()}
      ><Icon name="x" size={14} /></button
    >
  </div>
{:else if dashboard.newVersionReady}
  <div class="update-notice" id="update-notice" role="status">
    <span class="update-message" title={dashboardVersion() ? `You have ${dashboardVersion()}` : undefined}>
      {dashboard.newVersion ? `atm ${dashboard.newVersion} is ready` : 'A new version of the dashboard is ready'}
    </span>
    <button
      class="update-pill"
      id="update-reload"
      title="Reload with the new dashboard"
      onclick={() => location.reload()}>Update</button
    >
    {@render whatsNew(dashboard.newVersion, null)}
    <button class="update-dismiss" aria-label="Not now" title="Not now" onclick={() => dashboard.dismissNewVersion()}
      ><Icon name="x" size={14} /></button
    >
  </div>
{/if}
