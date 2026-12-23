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
  // A browser tab whose atm now speaks another change API (ATM-1196) says so instead of offering: its changes wait for
  // the reload, so that line has no ×.
  import { PAGE_CHANGES_HELD } from '../api-version';
  import { dashboard } from '../state.svelte';
  import { pluginInfo } from '../plugin-info';
  import { dashboardVersion } from '../release-notes';
  import Icon from '../ui/Icon.svelte';

  const updates = dashboard.updates;
  const MB = 1024 * 1024;
  const mb = (bytes: number) => (bytes / MB).toFixed(1);
  const download = $derived(updates.updateDownload);
  const step = $derived.by(() => {
    switch (updates.updateStep) {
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
  const app = $derived(updates.appUpdate);
  const busy = $derived(updates.installingUpdate);
  const installed = $derived(updates.updateStep === 'installed');
  const answer = $derived(updates.updateAnswer);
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
      {#if updates.updateStep === 'downloading'}
        <progress
          class="app-update-progress"
          aria-label="Downloading the update"
          max={download?.total ?? undefined}
          value={download?.total ? download.downloaded : undefined}
        ></progress>
      {/if}
    {:else if updates.updateError}
      <span class="app-update-error" role="alert">Couldn’t install it: {updates.updateError}</span>
    {/if}
    {#if installed}
      <button class="update-pill" id="app-update-restart" onclick={() => updates.restartApp()}>Restart now</button>
    {:else if !step}
      <button
        class="update-pill"
        id="app-update-install"
        title="Install atm {app.version} and restart"
        disabled={busy}
        onclick={() => updates.installAppUpdate()}>{updates.updateError ? 'Try again' : 'Update'}</button
      >
    {/if}
    {#if !step}{@render whatsNew(app.version, app.notes ?? null)}{/if}
    <button
      class="update-dismiss"
      aria-label="Not now"
      title="Not now"
      disabled={busy}
      onclick={() => updates.dismissAppUpdate()}><Icon name="x" size={14} /></button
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
    <button class="update-dismiss" aria-label="Close" title="Close" onclick={() => updates.dismissUpdateAnswer()}
      ><Icon name="x" size={14} /></button
    >
  </div>
{:else if updates.changesHeld}
  <!-- ATM-1196: atm speaks another change API than this page; reading goes on, changes wait for the reload -->
  <div class="update-notice changes-held" id="changes-held" role="alert">
    <span class="update-message">{PAGE_CHANGES_HELD}</span>
    <button class="update-pill" id="changes-held-reload" onclick={() => location.reload()}>Reload</button>
  </div>
{:else if updates.newVersionReady}
  <div class="update-notice" id="update-notice" role="status">
    <span class="update-message" title={dashboardVersion() ? `You have ${dashboardVersion()}` : undefined}>
      {updates.newVersion ? `atm ${updates.newVersion} is ready` : 'A new version of the dashboard is ready'}
    </span>
    <button
      class="update-pill"
      id="update-reload"
      title="Reload with the new dashboard"
      onclick={() => location.reload()}>Update</button
    >
    {@render whatsNew(updates.newVersion, null)}
    <button class="update-dismiss" aria-label="Not now" title="Not now" onclick={() => updates.dismissNewVersion()}
      ><Icon name="x" size={14} /></button
    >
  </div>
{/if}

<style>
  /* ATM-1144: from app.css; the Update pill is shared with Try minimal and stays there. One line at the window's
     bottom (ATM-891), centered over the footer and the status bar, in the theme's colors: the message, the Update pill,
     What's new and ×. Fixed, so it never pushes the page; over the title and footer bars (40), under menus (50) and
     dialogs (100). At phone width it wraps, two lines at most. */
  .update-notice {
    position: fixed;
    left: 50%;
    bottom: 36px;
    transform: translateX(-50%);
    z-index: 45;
    max-width: calc(100vw - 32px);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--space-2) var(--space-4);
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-5);
    border: 1px solid color-mix(in srgb, var(--accent) 40%, var(--border));
    border-radius: var(--radius-pill);
    /* Opaque: it floats over cards */
    background: color-mix(in srgb, var(--accent) 8%, var(--surface));
    box-shadow: 0 4px 14px color-mix(in srgb, var(--overlay) 35%, transparent);
    color: var(--text);
    font-size: var(--text-sm);
    line-height: 1.4;
    white-space: nowrap;
  }
  .update-message {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* What's new, a link (the app's notes, or the release page) */
  .update-whats-new {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }
  .update-dismiss {
    display: inline-flex;
    padding: var(--space-1);
    border: none;
    border-radius: var(--radius-pill);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }
  .update-dismiss:hover {
    background: var(--surface2);
    color: var(--text);
  }
  .update-dismiss:disabled {
    opacity: 0.6;
    cursor: progress;
  }
  /* The app's notes, opened by What's new: a panel above the line, its width */
  .update-notes {
    position: absolute;
    left: 0;
    right: 0;
    bottom: calc(100% + var(--space-2));
    max-height: 40vh;
    overflow: auto;
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: 0 4px 14px color-mix(in srgb, var(--overlay) 35%, transparent);
    font-size: var(--text-sm);
    white-space: pre-wrap;
  }
  /* Why an install failed, on the line (T-483) */
  .app-update-error {
    color: var(--red);
    white-space: normal;
  }
  /* The install's step and the download's thin bar, on the line (T-526) */
  .app-update-step {
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  .app-update-progress {
    width: 120px;
    height: 4px;
    accent-color: var(--accent);
  }
  @media (max-width: 600px) {
    /* Two lines at most: the message and the progress on one, the rest on the next */
    .update-notice {
      border-radius: var(--radius-lg);
      white-space: normal;
    }
  }
</style>
