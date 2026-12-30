<script lang="ts">
  import { tick } from 'svelte';
  import { settingsPage, settingsSectionOf, withWorkspace, type SettingsSection } from '../address';
  import type { Feature } from '../customization';
  import { navigate } from '../navigation';
  import { getPref, setPref } from '../prefs';
  import { SECTION_LABELS, sectionsMatching } from '../settings-sections';
  import { dashboard } from '../state.svelte';
  import type { IconName } from '../ui/Icon.svelte';
  import SidePage from '../ui/SidePage.svelte';
  import AboutSection from './AboutSection.svelte';
  import DocumentsSection from './DocumentsSection.svelte';
  import FeaturesSection from './FeaturesSection.svelte';
  import KeysSection from './KeysSection.svelte';
  import LookSection from './LookSection.svelte';
  import NotificationsSettings from './NotificationsSettings.svelte';
  import QuickAddSettings from './QuickAddSettings.svelte';
  import SidebarSection from './SidebarSection.svelte';
  import ViewSection from './ViewSection.svelte';

  let { address }: { address: string } = $props();

  let query = $state('');
  const found = $derived(sectionsMatching(query));
  const ICONS: Record<SettingsSection, IconName> = {
    look: 'palette',
    documents: 'file-text',
    tabs: 'columns-2',
    sidebar: 'panel-left',
    features: 'sliders-horizontal',
    keys: 'keyboard',
    general: 'settings',
    about: 'info',
  };
  const items = $derived(found.map((id) => ({ id, label: SECTION_LABELS[id], icon: ICONS[id] })));
  const asked = $derived(settingsSectionOf(address));
  const section = $derived<SettingsSection | null>(found.includes(asked) ? asked : (found[0] ?? null));

  const select = (s: SettingsSection) =>
    navigate(withWorkspace(settingsPage(s), dashboard.workspace), { replace: true });

  let pointAt = $state<Feature | null>(null);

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

  let aboutFirstOpen = $state(getPref('reviewAboutFirstOpen', true));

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
  {:else if section === 'keys'}
    <KeysSection />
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
          <label class="auto-refresh-toggle" title="Auto-refresh the tasks"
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
      <NotificationsSettings />
      <QuickAddSettings />
      <h2 class="settings-label" id="settings-reviews-title">Code reviews</h2>
      <div class="settings-row">
        <label class="auto-refresh-toggle" title="A review’s About opens by itself the first time you open the review"
          ><input
            type="checkbox"
            id="review-about-first-open-check"
            checked={aboutFirstOpen}
            onchange={(e) => {
              aboutFirstOpen = e.currentTarget.checked;
              setPref('reviewAboutFirstOpen', aboutFirstOpen);
            }}
          /><span class="toggle-track"></span> Open a review’s About the first time it opens</label
        >
      </div>
    </section>
  {:else}
    <AboutSection />
  {/if}
</SidePage>
