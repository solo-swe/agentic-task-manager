<script lang="ts">
  // The chips of a card from a project's summary (the Omniboard's, All Projects' Task List's): `CardChips`' choice
  // (ATM-905, docs/ui-simplification-design.md §5.2) on what a summary carries, its kind, priority and labels, by their
  // IDs (no project's vocabulary here); no components. A label's color is its ID's, as on the project's own cards
  import { shownChips } from '../customization';
  import { customization } from '../customization.svelte';
  import type { BoardCard } from '../load';
  import { priorityStyle, tagColor, typeStyle } from '../theme';
  import { DEFAULT_VOCABULARY, priorityRank } from '../vocab';
  import ChipSwatch from '../ui/ChipSwatch.svelte';

  // `compact`: the Omniboard's cards, one line, the labels past the first two behind a +N
  let { card, compact = false }: { card: BoardCard; compact?: boolean } = $props();
  const LABELS_SHOWN = 2;
  const chips = $derived(shownChips(customization.value.card_chips));
  const labels = $derived(compact ? card.labels.slice(0, LABELS_SHOWN) : card.labels);
</script>

{#each chips as { chip, look } (chip)}
  {#if chip === 'kind' && card.type}
    {@const ts = typeStyle(card.type)}
    {#if look === 'text'}<span class="badge kind-chip" data-kind={card.type} style="background:{ts.bg};color:{ts.color}"
        >{card.type}</span
      >{:else}<ChipSwatch color={ts.color} name="Kind: {card.type}" data-kind={card.type} />{/if}
  {:else if chip === 'priority' && card.priority}
    {@const ps = priorityStyle(priorityRank(DEFAULT_VOCABULARY, card.priority))}
    {#if look === 'text'}<span
        class="badge priority-badge"
        data-priority={card.priority}
        style="background:{ps.bg};color:{ps.color}">{card.priority}</span
      >{:else}<ChipSwatch color={ps.color} name="{card.priority} priority" data-priority={card.priority} />{/if}
  {:else if chip === 'labels' && card.labels.length}
    {#if look === 'text'}<span class="label-chips" class:compact
        >{#each labels as label (label)}<span class="label-chip" data-label={label} title="Label: {label}">{label}</span
          >{/each}{#if card.labels.length > labels.length}<span
            class="label-chip label-more"
            title={card.labels.join(', ')}>+{card.labels.length - labels.length}</span
          >{/if}</span
      >{:else}{#each card.labels as label (label)}<ChipSwatch
          color={tagColor(label)}
          name="Label: {label}"
          data-label={label}
        />{/each}{/if}
  {/if}
{/each}
