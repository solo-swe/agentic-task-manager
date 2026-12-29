<script lang="ts">
  import help from 'virtual:atm-help';
  import { helpPage, helpTopicOf, withWorkspace } from '../address';
  import CompMd from '../documents/CompMd.svelte';
  import { helpTopics, topicOf } from '../help-topics';
  import { navigate } from '../navigation';
  import { dashboard } from '../state.svelte';
  import SidePage from '../ui/SidePage.svelte';

  let { address }: { address: string } = $props();

  const topics = helpTopics(help);
  const items = topics.map((t) => ({ id: t.slug, label: t.title }));
  const topic = $derived(topicOf(topics, helpTopicOf(address)));
  const select = (slug: string) => navigate(withWorkspace(helpPage(slug), dashboard.workspace));
</script>

<SidePage id="help" title="Help" {items} selected={topic?.slug ?? ''} onselect={select}>
  {#if topic}
    <article class="help-topic" id="help-topic" data-topic={topic.slug}>
      <h1 class="help-topic-title">{topic.title}</h1>
      {#key topic.slug}<CompMd text={topic.text} />{/key}
    </article>
  {/if}
</SidePage>

<style>
  .help-topic {
    max-width: 760px;
  }
  .help-topic-title {
    font-size: var(--text-2xl);
    margin: 0 0 var(--space-6);
  }
</style>
