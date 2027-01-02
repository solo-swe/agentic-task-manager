<script lang="ts">
  import { license as compmdLicense, version as compmdVersion } from 'virtual:atm-compmd';
  import {
    license as corridorLicense,
    repository as corridorRepository,
    version as corridorVersion,
  } from 'virtual:atm-corridor';
  import { COMPMD_URL as compmdHomepage } from '../menu-actions';
  import { licenseName, pluginInfo } from '../plugin-info';
  import { dashboard } from '../state.svelte';
  import Logo from '../ui/Logo.svelte';
</script>

<section class="settings-section about" id="settings-about" aria-labelledby="settings-about-title">
  <h1 class="settings-title" id="settings-about-title">About</h1>
  <p class="about-name"><Logo size={28} id="about-logo" />{pluginInfo.fullName} ({pluginInfo.name})</p>
  <p class="about-description">{pluginInfo.description}</p>
  <dl class="about-facts" id="about-facts">
    <dt>Version</dt>
    <dd id="about-version">{pluginInfo.version}</dd>
    {#if dashboard.updates.checkout}
      <dt>Built from</dt>
      <dd id="about-checkout">{dashboard.updates.checkout}</dd>
    {/if}
    <dt>Author</dt>
    <dd>{pluginInfo.author}</dd>
    <dt>License</dt>
    <dd>{licenseName(pluginInfo.license)}</dd>
    <dt>Source</dt>
    <dd><a href={pluginInfo.repository} target="_blank" rel="noopener noreferrer">{pluginInfo.repository}</a></dd>
    <!-- What renders task text, Help and What's new, shipped with atm -->
    <dt>Rendering</dt>
    <dd id="about-compmd">
      <a href={compmdHomepage} target="_blank" rel="noopener noreferrer">CompMD</a>
      {compmdVersion} ({compmdLicense})
    </dd>
    <dt>Remoting</dt>
    <dd id="about-corridor">
      <a href={corridorRepository} target="_blank" rel="noopener noreferrer">corridor</a>
      {corridorVersion} ({corridorLicense})
    </dd>
  </dl>
</section>

<style>
  /* Settings ▸ About (the About dialog before ATM-964). ATM-1144: from app.css */
  .about .about-name {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    font-size: var(--text-xl);
    font-weight: 600;
  }
  .about .about-description {
    font-size: var(--text-lg);
    color: var(--text-muted);
    margin: var(--space-2) 0 var(--space-7);
  }
  .about .about-facts {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-3) var(--space-7);
    font-size: var(--text-md);
  }
  .about dt {
    color: var(--text-muted);
  }
  .about dd {
    overflow-wrap: anywhere;
  }
  .about a {
    color: var(--accent);
  }
</style>
