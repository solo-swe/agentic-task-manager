<script lang="ts">
  // The Settings page (ATM-964, docs/settings-page-design.md §3): every setting, its sections down the left under a
  // search, the one chosen (its address's) on the right. Changes apply at once, as before: no Save button
  import { tick } from 'svelte';
  import { inApp } from '../api/http';
  import { settingsPage, settingsSectionOf, withWorkspace, type SettingsSection } from '../address';
  import type { Feature } from '../customization';
  import { navigate } from '../navigation';
  import { SECTION_LABELS, sectionsMatching } from '../settings-sections';
  import { dashboard } from '../state.svelte';
  import type { IconName } from '../ui/Icon.svelte';
  import SidePage from '../ui/SidePage.svelte';
  import AboutSection from './AboutSection.svelte';
  import DocumentsSection from './DocumentsSection.svelte';
  import FeaturesSection from './FeaturesSection.svelte';
  import LookSection from './LookSection.svelte';
  import SidebarSection from './SidebarSection.svelte';
  import ViewSection from './ViewSection.svelte';

  /** The page's address (the layout's, from the router) */
  let { address }: { address: string } = $props();

  let query = $state('');
  const found = $derived(sectionsMatching(query));
  const ICONS: Record<SettingsSection, IconName> = {
    look: 'palette',
    documents: 'file-text',
    tabs: 'columns-2',
    sidebar: 'panel-left',
    features: 'sliders-horizontal',
    general: 'settings',
    about: 'info',
  };
  const items = $derived(found.map((id) => ({ id, label: SECTION_LABELS[id], icon: ICONS[id] })));
  const asked = $derived(settingsSectionOf(address));
  // The section the address names, unless the search left it out: then the first it finds
  const section = $derived<SettingsSection | null>(found.includes(asked) ? asked : (found[0] ?? null));

  // A section replaces the one shown in the history, so Back leaves Settings in one step, as closing the dialog did
  const select = (s: SettingsSection) =>
    navigate(withWorkspace(settingsPage(s), dashboard.workspace), { replace: true });

  /** The feature whose switch to point at once Features shows (the router shows it a moment after the address moves) */
  let pointAt = $state<Feature | null>(null);

  /** "Off in Features" (Tabs, Look's card chips): Features, at the feature's switch, which flashes a moment */
  function toFeature(feature: Feature | null) {
    query = '';
    pointAt = feature;
    select('features');
  }

  $effect(() => {
    if (section !== 'features' || !pointAt) return;
    const feature = pointAt;
    pointAt = null;
    void tick().then(() => {
      const row = document.getElementById(`feature-${feature}`)?.closest<HTMLElement>('.feature-switch');
      if (!row) return;
      row.scrollIntoView({ block: 'center' });
      row.querySelector('input')?.focus();
      row.classList.add('pointed');
      setTimeout(() => row.classList.remove('pointed'), 1500);
    });
  });

  // Like the old popup, the interval only applies on "change" (blur, Enter), not on every keystroke
  function onIntervalChange(e: Event) {
    dashboard.setAutoRefreshSeconds(parseInt((e.currentTarget as HTMLInputElement).value) || 5);
  }
</script>

<SidePage id="settings" title="Settings" {items} selected={section ?? 'look'} onselect={select}>
  {#snippet top()}
    <input
      class="settings-search"
      id="settings-search"
      type="search"
      placeholder="Search settings"
      aria-label="Search settings"
      bind:value={query}
    />
  {/snippet}
  {#if section === null}
    <p class="settings-note" id="settings-none">No setting is called “{query}”.</p>
  {:else if section === 'look'}
    <LookSection onfeature={toFeature} />
  {:else if section === 'documents'}
    <DocumentsSection />
  {:else if section === 'tabs'}
    <ViewSection onfeature={toFeature} />
  {:else if section === 'sidebar'}
    <SidebarSection />
  {:else if section === 'features'}
    <FeaturesSection />
  {:else if section === 'general'}
    <!-- How the page keeps up with the tasks, then how the app tells you of one needing you (Notifications before) -->
    <section class="settings-section" id="settings-general" aria-labelledby="settings-general-title">
      <h1 class="settings-title" id="settings-general-title">General</h1>
      <h2 class="settings-label" id="settings-updates-title">Updates</h2>
      {#if dashboard.live}
        <!-- In the atm app the page follows each change (T-506): nothing to set -->
        <p class="settings-note" id="general-live">The page updates as tasks change.</p>
      {:else}
        <div class="settings-row">
          <label class="auto-refresh-toggle" title="Auto-refresh tasks.json"
            ><input
              type="checkbox"
              id="auto-refresh-check"
              checked={dashboard.autoRefresh}
              onchange={(e) => dashboard.setAutoRefresh(e.currentTarget.checked)}
            /><span class="toggle-track"></span> Auto-refresh</label
          >
          <label class="refresh-interval"
            >every <input
              type="number"
              class="auto-refresh-interval"
              id="auto-refresh-interval"
              value={dashboard.autoRefreshSeconds}
              min="1"
              max="300"
              title="Interval in seconds"
              onchange={onIntervalChange}
            /> s</label
          >
        </div>
      {/if}
      <h2 class="settings-label" id="settings-notifications-title">Notifications</h2>
      {#if inApp}
        <p class="settings-note">When a task starts needing you</p>
        <label class="auto-refresh-toggle" title="The number of tasks that need you, on the app's icon"
          ><input
            type="checkbox"
            id="needs-you-badge-check"
            checked={dashboard.needsYouBadge}
            onchange={(e) => dashboard.setNeedsYouBadge(e.currentTarget.checked)}
          /><span class="toggle-track"></span> The count on the app’s icon</label
        >
        <label class="auto-refresh-toggle" title="A notification when a task in a project starts needing you"
          ><input
            type="checkbox"
            id="needs-you-notify-check"
            checked={dashboard.needsYouNotify}
            onchange={(e) => dashboard.setNeedsYouNotify(e.currentTarget.checked)}
          /><span class="toggle-track"></span> A notification</label
        >
      {:else}
        <p class="settings-note" id="notifications-app-only">
          The atm app tells you when a task starts needing you: a count on its icon, and a notification.
        </p>
      {/if}
    </section>
  {:else}
    <AboutSection />
  {/if}
</SidePage>
