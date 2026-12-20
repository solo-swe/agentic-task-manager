<script lang="ts">
  // Settings ▸ Features (ATM-964, docs/settings-page-design.md §3.4): the master switch for what the dashboard has.
  // What is always on, as chips; then each part of atm as a card, with a switch for the whole in its head (off, its
  // own switches gray out and keep their setting) and a row for each thing in it, its icon its tab's. Coming ones are
  // listed grayed, *Soon*. Off is what the dashboard shows, never what atm does.
  import { newProjectReview, switchOn, withFeatureSwitched, type Feature } from '../customization';
  import { customization } from '../customization.svelte';
  import type { ReviewMode } from '../review';
  import { FEATURE_GROUPS, featureIcon } from '../settings-sections';
  import { tabEntry } from '../tabs';
  import Icon, { type IconName } from '../ui/Icon.svelte';

  const c = $derived(customization.value);
  const set = (feature: Feature, on: boolean) => void customization.change(withFeatureSwitched(c, feature, on));
  // The review mode new projects start with (ATM-1119): none while Review is off, the choice kept for when it is on
  const mode = $derived(newProjectReview(c));
  const setMode = (m: ReviewMode) => void customization.change({ ...c, new_project_review: m });

  /** What is always on, each with the icon the dashboard shows it with */
  const ALWAYS: { label: string; icon: IconName }[] = [
    { label: 'Kanban', icon: tabEntry('project', 'kanban').icon },
    { label: 'All Projects’ Overview', icon: tabEntry('all', 'projects').icon },
  ];
</script>

{#snippet track(feature: Feature, disabled: boolean, label?: string)}
  <input
    type="checkbox"
    role="switch"
    id="feature-{feature}"
    aria-label={label}
    checked={switchOn(c, feature)}
    {disabled}
    onchange={(e) => set(feature, e.currentTarget.checked)}
  /><span class="toggle-track"></span>
{/snippet}

{#snippet row(icon: IconName, label: string, detail: string)}
  <span class="feature-icon"><Icon name={icon} size={15} /></span>
  <span class="feature-text"><span class="feature-name">{label}</span><span class="feature-detail">{detail}</span></span
  >
{/snippet}

<section class="settings-section" id="settings-features" aria-labelledby="settings-features-title">
  <h1 class="settings-title" id="settings-features-title">Features</h1>
  <p class="settings-note">
    What the dashboard has. Turning one off only hides it: no task, review or note changes, and agents work as before.
  </p>

  <div class="features-always" id="features-always">
    <span class="features-always-label">Always on</span>
    {#each ALWAYS as item (item.label)}
      <span class="features-always-chip"><Icon name={item.icon} size={13} />{item.label}</span>
    {/each}
  </div>

  <div class="feature-cards">
    {#each FEATURE_GROUPS as group (group.id)}
      {@const groupOff = group.switch !== null && !switchOn(c, group.switch)}
      <div class="feature-group" class:off={groupOff} id="features-{group.id}">
        <!-- The group's head: its switch is the whole group's -->
        <svelte:element
          this={group.switch ? 'label' : 'div'}
          class="feature-group-head"
          class:feature-switch={group.switch !== null}
        >
          <span class="feature-group-icon"><Icon name={group.icon} size={16} /></span>
          <span class="feature-text">
            <span class="feature-group-title" role="heading" aria-level="2">{group.title}</span>
            <span class="feature-detail">{group.note}</span>
          </span>
          {#if group.switch}{@render track(group.switch, false, group.title)}{/if}
        </svelte:element>
        {#if group.modes}
          <!-- The review mode new projects start with: none while the group is off -->
          <fieldset class="review-modes" id="new-project-review" disabled={groupOff}>
            <legend class="feature-name">Review mode for new projects</legend>
            {#each group.modes as choice (choice.mode)}
              <label class="review-mode" class:disabled={groupOff}>
                <input
                  type="radio"
                  name="new-project-review"
                  id="new-project-review-{choice.mode}"
                  value={choice.mode}
                  checked={mode === choice.mode}
                  onchange={() => setMode(choice.mode)}
                />
                <span class="feature-text"
                  ><span class="review-mode-name">{choice.label}</span><span class="feature-detail"
                    >{choice.detail}</span
                  ></span
                >
              </label>
            {/each}
            <p class="feature-detail review-modes-note">
              A project you have already keeps its own mode: an agent changes it for you.
            </p>
          </fieldset>
        {/if}
        {#if group.rows.length || group.options?.length || group.coming?.length}
          <ul class="feature-rows">
            {#each group.rows as feature (feature.feature)}
              <li>
                {#if feature.soon}
                  <div class="feature-switch disabled soon" id="feature-{feature.feature}-soon">
                    {@render row(featureIcon(feature), feature.label, feature.detail)}
                    <span class="feature-soon">Soon</span>
                  </div>
                {:else}
                  <label
                    class="feature-switch"
                    class:disabled={groupOff}
                    title={groupOff ? `${group.title} is off` : undefined}
                  >
                    {@render row(featureIcon(feature), feature.label, feature.detail)}
                    {@render track(feature.feature, groupOff)}
                  </label>
                {/if}
              </li>
            {/each}
            {#each group.options ?? [] as option (option.option)}
              <li>
                <label
                  class="feature-switch"
                  class:disabled={groupOff}
                  title={groupOff ? `${group.title} is off` : undefined}
                >
                  {@render row(option.icon, option.label, option.detail)}
                  <input
                    type="checkbox"
                    role="switch"
                    id="customize-timeline-strip"
                    checked={c[option.option]}
                    disabled={groupOff}
                    onchange={(e) => void customization.change({ ...c, [option.option]: e.currentTarget.checked })}
                  /><span class="toggle-track"></span>
                </label>
              </li>
            {/each}
            {#each group.coming ?? [] as coming (coming.label)}
              <li>
                <div class="feature-switch disabled soon">
                  {@render row(coming.icon, coming.label, coming.detail)}
                  <span class="feature-soon">Soon</span>
                </div>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {/each}
  </div>
  {#if customization.problem}
    <p class="customize-problem" role="alert">{customization.problem}</p>
  {/if}
</section>

<style>
  /* What is always on: a line of chips, no switches */
  .features-always {
    align-items: center;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }
  .features-always-label {
    color: var(--text-muted);
    font-size: var(--text-sm);
    margin-right: var(--space-2);
  }
  .features-always-chip {
    align-items: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    color: var(--text);
    display: inline-flex;
    font-size: var(--text-sm);
    gap: var(--space-2);
    padding: var(--space-1) var(--space-4);
  }
  /* The groups, as cards, in as many columns as fit: each card whole in its column */
  .feature-cards {
    column-gap: var(--space-6);
    columns: 2 340px;
  }
  .feature-group {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    break-inside: avoid;
    margin-bottom: var(--space-6);
    overflow: hidden;
  }
  .feature-group-head {
    align-items: center;
    display: flex;
    gap: var(--space-4);
    padding: var(--space-5);
  }
  .feature-group-icon {
    align-items: center;
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    border-radius: var(--radius-md);
    color: var(--accent);
    display: inline-flex;
    flex: none;
    height: 32px;
    justify-content: center;
    width: 32px;
  }
  .feature-group.off .feature-group-icon {
    background: var(--surface2);
    color: var(--text-muted);
  }
  .feature-group-title {
    font-size: var(--text-md);
    font-weight: 600;
    margin: 0;
  }
  .feature-text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }
  .feature-name {
    font-size: var(--text-md);
    font-weight: 500;
  }
  .feature-detail {
    color: var(--text-muted);
    font-size: var(--text-sm);
    line-height: 1.45;
  }
  .feature-rows {
    border-top: 1px solid var(--border);
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .feature-rows > li + li {
    border-top: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
  }
  .feature-switch {
    align-items: center;
    cursor: pointer;
    display: flex;
    gap: var(--space-4);
    padding: var(--space-3) var(--space-5);
  }
  .feature-rows .feature-switch:hover:not(.disabled) {
    background: color-mix(in srgb, var(--surface2) 60%, transparent);
  }
  .feature-group-head.feature-switch {
    padding: var(--space-5);
  }
  .feature-icon {
    color: var(--text-muted);
    display: inline-flex;
    flex: none;
    justify-content: center;
    width: 32px;
  }
  .feature-switch.disabled {
    cursor: default;
  }
  .feature-switch.disabled .feature-name,
  .feature-switch.disabled .feature-icon {
    opacity: 0.55;
  }
  .feature-switch input {
    height: 0;
    opacity: 0;
    position: absolute;
    width: 0;
  }
  .feature-soon {
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    color: var(--text-muted);
    font-size: var(--text-xs);
    padding: 0 var(--space-3);
  }
  /* The review mode new projects start with: one radio row per mode, under the group's head */
  .review-modes {
    border: 0;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: var(--space-3) var(--space-5);
  }
  .review-modes legend {
    float: left;
    padding: 0;
    width: 100%;
  }
  .review-mode {
    align-items: baseline;
    cursor: pointer;
    display: flex;
    gap: var(--space-3);
  }
  .review-mode.disabled {
    cursor: default;
  }
  .review-mode.disabled .review-mode-name {
    opacity: 0.55;
  }
  .review-mode-name {
    font-size: var(--text-sm);
    font-weight: 500;
  }
  .review-modes-note {
    margin: var(--space-1) 0 0;
  }
  /* The flash a switch gets when "Off in Features" leads to it */
  :global(.feature-switch.pointed) {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }
</style>
