<script lang="ts">
  import { DropdownMenu, Popover } from 'bits-ui';
  import { onDestroy, untrack, type Snippet } from 'svelte';
  import { park, unpark } from '../tab-parked';
  import Icon from '../ui/Icon.svelte';
  import { focusOnShow } from './focus';
  import { listeningNotice } from './listening';
  import { turnOf } from './page';
  import type { ReviewPage } from '$generated/api';
  import { DECISIONS } from './types';
  import './review-buttons.css';

  // A review page's title row (ATM-745, from ReviewPage; docs/review-page-design.md §3 and §4, ATM-1136): the way back,
  // its reference and title, whose turn it is in words (a sign only, never a gate), and what this reader may do on it:
  // *Poke the agent*, *Request changes*, *Approve* (or *Submit review* while Approve can't be pressed) with its ▾, the
  // rare ones under *More* (Close review, Skip task), each saying what it ends; *Reopen* in place of them on an ended
  // review. Drawn in place, or where the host wants it (`titleHost`: the app's title bar, ATM-830). The forms it opens
  // are its own, kept for the app's tab they were left open on (ATM-700)
  let {
    page,
    project = null,
    backHref,
    backLabel = 'Code Reviews',
    busy = false,
    pendingDrafts = 0,
    onback,
    onsubmit,
    onclose,
    onpoke,
    onreopen,
    onskip,
    appTab,
    titleHost,
    info,
    updates,
  }: {
    /** What is shown and its tasks (CR-487 c24): in the title row after where the review stands, before the poke */
    info?: Snippet;
    /** Others' updates held (ATM-1140, CR-494 c3): just before the poke */
    updates?: Snippet;
    page: ReviewPage;
    /** The project's short name (its key), for a review of no task */
    project?: string | null;
    /** Where the back button goes (ATM-686) */
    backHref?: string;
    /** That place's name, on the button (ATM-964) */
    backLabel?: string;
    busy?: boolean;
    /** The reader's drafts a decision sends (ATM-612): counted on its button, said in its form */
    pendingDrafts?: number;
    onback?: () => void;
    onsubmit: (decision: 'approve' | 'request_changes' | 'comment', body: string) => void;
    /** The review closed unapproved, the summary its reason (ATM-576); with `rejectTasks`, its tasks in review rejected
     * too (ATM-747) */
    onclose?: (reason: string, rejectTasks: boolean) => void;
    /** A poke sent (ATM-611); why it wasn't, if it wasn't (its box keeps it) */
    onpoke?: (body: string) => Promise<string | null> | void;
    /** An ended review opened again, with why (ATM-1111); why it wasn't, if it wasn't (its box keeps it) */
    onreopen?: (reason: string) => Promise<string | null> | void;
    /** A person's *Skip task* (ATM-1111), the summary the reason */
    onskip?: (reason: string) => void;
    /** The app's tab it is shown on (ATM-700): its forms left open are kept for that tab across a switch */
    appTab?: string;
    /** Draws the title row where the host wants it (ATM-830) */
    titleHost?: Snippet<[Snippet]>;
  } = $props();

  const review = $derived(page.review);
  const view = $derived(page.view);
  /** A decision this reader may make on it (atm's `can`, ATM-723): the decisions' menu shows only then */
  const actionable = $derived(DECISIONS.some((action) => page.can[action]?.ok));
  /** An ended review this reader may open again (ATM-1111): its Reopen shows then, and the poke goes on */
  const reopenable = $derived(!!page.can.reopen?.ok && !!onreopen);
  /** A live review: its working copy followed as it is made (ATM-576) */
  const live = $derived(review.status === 'live');
  /** Sent back to its author: more words are *Publish comments* (ATM-597, CR-2), the button's name only */
  const sentBack = $derived(review.status === 'changes_requested');
  /** Why Approve can't be pressed now, in the review's rules' own words (ATM-601, ATM-633); null when it can */
  const approveBlocked = $derived(page.can.approve.ok ? null : (page.can.approve.why ?? 'not allowed now'));
  /** What a decision sends with it (ATM-612): the user's drafts */
  const pendingLabel = $derived(
    pendingDrafts ? `${pendingDrafts} ${pendingDrafts === 1 ? 'draft' : 'drafts'} will be sent with it` : null,
  );

  // Poke (ATM-611): a nudge with an optional message; the box closes once it is sent, and keeps it with why if not
  let poking = $state(false);
  let pokeText = $state('');
  let pokeRefused = $state<string | null>(null);
  async function poke() {
    pokeRefused = (await onpoke?.(pokeText.trim())) ?? null;
    if (!pokeRefused) {
      poking = false;
      pokeText = '';
    }
  }

  // Reopen (ATM-1111): an ended review opened again, with why; the box closes once it is reopened, and keeps it with why
  // if not
  let reopening = $state(false);
  let reopenText = $state('');
  let reopenRefused = $state<string | null>(null);
  async function reopen() {
    if (!reopenText.trim()) return;
    reopenRefused = (await onreopen?.(reopenText.trim())) ?? null;
    if (!reopenRefused) {
      reopening = false;
      reopenText = '';
    }
  }

  /** Whose turn it is, in words: it changes no control (§1) */
  const turn = $derived(turnOf(page));
  /** No one listening, or not known here (ATM-1157): said beside the actions; it changes no control */
  const notice = $derived(listeningNotice(page.listener, review.reference));
  /** Poke the agent (§4): on every open review the reader may act on and doesn't author, whoever's turn it is */
  const pokeable = $derived(actionable && !!onpoke && review.author !== page.you);
  /** The rare decisions, under More: each one atm allows this reader */
  const closable = $derived(page.can.close.ok && !!onclose);
  const skippable = $derived(!!page.can.skip?.ok && !!onskip);

  // Submit: a summary and a decision. `intent`, what opened the form: Submit review (every decision of a review), or
  // one decision alone (Request changes, Close review, Skip task), its form saying what it ends
  type Intent = 'submit' | 'request_changes' | 'close' | 'skip';
  let intent = $state<Intent>('submit');
  let submitting = $state(false);
  let summary = $state('');
  /** The form opened for one decision (`submit`: every decision), under the decisions */
  function openFor(next: Intent) {
    intent = next;
    submitting = true;
  }
  /** A decision picked under More: its form opens once the menu has closed, as a form opened under the closing menu
   * was never placed */
  let afterMore = $state<Intent | null>(null);
  const FORM_TITLES: Record<Intent, string> = {
    submit: 'Finish your review',
    request_changes: 'Request changes: its author changes it, then asks again',
    close: 'Close review: end it without a decision',
    skip: 'Skip task: not to be done, the review closes with it',
  };
  const placeholder = $derived(
    intent === 'request_changes'
      ? 'What to change (optional)'
      : intent === 'close' || intent === 'skip'
        ? 'Why (needed)'
        : pendingDrafts
          ? 'A summary of your review (optional)'
          : 'A summary of your review (needed to comment)',
  );
  /** Close's option (ATM-747): the review's tasks in review rejected with it. A live review has none in review */
  let rejectTasks = $state(false);
  const rejectable = $derived(!live && review.tasks.length > 0);
  /** A decision of the user's sent and not yet seen back: only then does the summary box start empty */
  let decided = false;
  function submit(decision: 'approve' | 'request_changes' | 'comment') {
    if (decision === 'approve' && approveBlocked) return;
    decided = true;
    onsubmit(decision, summary.trim());
    submitting = false;
  }
  // A question left open belongs to its tab (ATM-700, lib/tab-parked.ts): a switch of tab takes the page away, so the
  // forms are parked for the tab as they are, and taken back when it is shown again
  interface ParkedForms {
    submitting: boolean;
    intent: Intent;
    summary: string;
    poking: boolean;
    pokeText: string;
  }
  const parkedAs = untrack(() => `review-forms:${review.id}`);
  const shownOn = untrack(() => appTab);
  const kept = unpark<ParkedForms>(shownOn, parkedAs);
  if (kept) {
    submitting = kept.submitting;
    intent = kept.intent ?? 'submit';
    summary = kept.summary;
    poking = kept.poking;
    pokeText = kept.pokeText;
  }
  onDestroy(() => {
    if (submitting || poking || summary || pokeText)
      park(shownOn, parkedAs, { submitting, intent, summary, poking, pokeText });
  });

  // The user's decision made (sent, then the review's `updated` moves): the summary box starts empty. Anything else that
  // moves it (an agent's reply, a new round) keeps what is being written (ATM-863)
  let updatedAt = untrack(() => review.updated);
  $effect(() => {
    if (review.updated === updatedAt) return;
    updatedAt = review.updated;
    if (!decided) return;
    decided = false;
    summary = '';
  });
</script>

<!-- Its title and actions, where the host wants them: up in the app's title bar, tab-focused (ATM-830) -->
{#if titleHost}{@render titleHost(titleRow)}{:else}{@render titleRow()}{/if}
{#snippet titleRow()}
  <div class="review-top-row review-title-row">
    {#if backHref || onback}
      <a
        class="review-back"
        href={backHref ?? '#'}
        title="Back to {backLabel}"
        onclick={(e) => {
          if (!onback) return;
          e.preventDefault();
          onback();
        }}><Icon name="arrow-left" size={15} /><span>{backLabel}</span></a
      >
      <span class="review-divider" aria-hidden="true"></span>
    {/if}
    <h1 class="review-title">
      <!-- Its reference and title; its tasks are on the row below. A review of no task names its project -->
      {#if !review.tasks.length && project}<span class="review-project">{project}</span>{/if}
      <!-- An unsaved live view (ATM-628) has no reference yet: its first comment saves it -->
      {#if review.number}<span class="review-ref">{review.reference}</span>{/if}
      <span class="review-name">{review.number ? review.title : `${review.title} (not saved)`}</span>
    </h1>
    <!-- Whose turn it is, in words (§1): where the review stands, nothing more -->
    <span
      class="review-status status-{review.status}"
      id="review-turn"
      data-status={review.status}
      class:yours={page.needs_you}>{turn}</span
    >
    {#if live && view.now}<span
        class="review-following"
        id="review-following"
        title="The working copy as it is being made, against its baseline; a comment follows its line"
        >Following the working copy</span
      >{/if}
    {#if notice}<span
        class="review-listening"
        class:unheard={notice.kind === 'unheard'}
        id="review-listening"
        data-listening={notice.kind}
        title={notice.title}>{notice.text}</span
      >{/if}
    {@render info?.()}
    {@render updates?.()}
    {#if pokeable}
      <!-- A poke (ATM-611): a nudge its agent hears and answers, saying where the review stands -->
      <div class="review-submit-anchor">
        <Popover.Root bind:open={poking}>
          <Popover.Trigger>
            {#snippet child({ props })}
              <button
                {...props}
                class="review-button review-poke-button"
                id="review-poke"
                aria-label="Poke the agent"
                title="Poke the agent: remind it to look at this review, and it answers, saying where the review stands"
                ><Icon name="bell" size={15} /></button
              >
            {/snippet}
          </Popover.Trigger>
          {@render floatingForm(pokeForm)}
        </Popover.Root>
      </div>
    {/if}
    {#if reopenable}
      <!-- Reopen (ATM-1111), where the decision is on a review still open: an approved or closed review waits on
               its reviewers again, its tasks back in review -->
      <div class="review-submit-anchor">
        <Popover.Root bind:open={reopening}>
          <Popover.Trigger>
            {#snippet child({ props })}
              <button
                {...props}
                class="review-button"
                id="review-reopen"
                title="Open it again: it waits on its reviewers, its tasks back in review"
                ><Icon name="rotate-ccw" size={15} /> Reopen</button
              >
            {/snippet}
          </Popover.Trigger>
          {@render floatingForm(reopenForm)}
        </Popover.Root>
      </div>
    {/if}
    {#if !review.number && onclose}
      <!-- An unsaved live view (ATM-628): nothing to decide, nothing to give a reason for; Close leaves it -->
      <button
        class="review-button"
        id="review-close-unsaved"
        title="Leave this live view: nothing was saved"
        onclick={() => onclose('', false)}>Close</button
      >
    {:else if actionable}
      <div class="review-submit-anchor review-decisions">
        {#if page.can.request_changes.ok}
          <!-- Request changes (§4): its own form, under the decisions -->
          <button
            class="review-button"
            id="review-request-changes"
            disabled={busy}
            title="Ask its author to change it: they change it, then ask again"
            onclick={() => openFor('request_changes')}>Request changes</button
          >
        {/if}
        <!-- Its button is Approve's ▾ while Approve may be pressed, else Submit review: a new popover for each
                 (ATM-886). Bits UI's keeps the button it was given and draws its form against it: once a draft blocked
                 Approve, the form opened against the ▾ that was gone, unseen. Request changes and More open the same
                 form, for their decision alone -->
        {#key !!approveBlocked}
          <Popover.Root bind:open={submitting} onOpenChange={(open) => open && (intent = 'submit')}>
            {#if !approveBlocked}
              <div class="review-split-button">
                <button
                  class="review-button primary approve"
                  id="review-approve"
                  disabled={busy}
                  title="Approve it: every comment is resolved"
                  onclick={() => submit('approve')}
                  ><Icon name="check" size={15} /> Approve{#if pendingDrafts}<span
                      class="review-pending"
                      id="review-pending"
                      title="Your drafts, sent with your review">{pendingDrafts}</span
                    >{/if}</button
                >
                <Popover.Trigger>
                  {#snippet child({ props })}
                    <button {...props} class="review-button primary approve more" aria-label="Other decisions"
                      ><Icon name="chevron-down" size={15} /></button
                    >
                  {/snippet}
                </Popover.Trigger>
              </div>
            {:else}
              <Popover.Trigger>
                {#snippet child({ props })}
                  <button {...props} class="review-button primary review-submit-toggle"
                    >{sentBack && pendingDrafts ? 'Publish comments' : 'Submit review'}{#if pendingDrafts}<span
                        class="review-pending"
                        id="review-pending"
                        title="Your drafts, sent with your review">{pendingDrafts}</span
                      >{/if}
                    <Icon name="chevron-down" size={15} /></button
                  >
                {/snippet}
              </Popover.Trigger>
            {/if}
            {@render floatingForm(submitForm)}
          </Popover.Root>
        {/key}
        {#if closable || skippable}
          <!-- The rare decisions (§4), each saying what it ends; picked, its form opens under the decisions -->
          <DropdownMenu.Root
            onOpenChangeComplete={(open) => {
              if (open || !afterMore) return;
              openFor(afterMore);
              afterMore = null;
            }}
          >
            <DropdownMenu.Trigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  class="review-button"
                  id="review-more"
                  title="More decisions: close the review, skip its task"
                  >More <Icon name="chevron-down" size={15} /></button
                >
              {/snippet}
            </DropdownMenu.Trigger>
            <DropdownMenu.Portal>
              <DropdownMenu.Content
                side="bottom"
                align="end"
                sideOffset={6}
                preventScroll={false}
                onCloseAutoFocus={(e) => e.preventDefault()}
              >
                {#snippet child({ props, wrapperProps })}
                  <div {...wrapperProps}>
                    <div {...props} class="review-menu review-more-menu" id="review-more-menu">
                      {#if closable}
                        <DropdownMenu.Item onSelect={() => (afterMore = 'close')}>
                          {#snippet child({ props })}
                            <div {...props} class="review-menu-item" data-more="close">
                              <span class="review-menu-text"
                                ><span>Close review</span><span class="review-menu-note">End it without a decision</span
                                ></span
                              >
                            </div>
                          {/snippet}
                        </DropdownMenu.Item>
                      {/if}
                      {#if skippable}
                        <DropdownMenu.Item onSelect={() => (afterMore = 'skip')}>
                          {#snippet child({ props })}
                            <div {...props} class="review-menu-item" data-more="skip">
                              <span class="review-menu-text"
                                ><span>{review.tasks.length > 1 ? 'Skip tasks' : 'Skip task'}</span><span
                                  class="review-menu-note">Not to be done, the review closes with it</span
                                ></span
                              >
                            </div>
                          {/snippet}
                        </DropdownMenu.Item>
                      {/if}
                    </div>
                  </div>
                {/snippet}
              </DropdownMenu.Content>
            </DropdownMenu.Portal>
          </DropdownMenu.Root>
        {/if}
      </div>
    {/if}
  </div>
{/snippet}
{#snippet submitForm(props: Record<string, unknown>)}
  <section
    {...props}
    class="review-submit floating"
    data-intent={intent}
    aria-label={intent === 'submit' ? 'Submit' : FORM_TITLES[intent]}
  >
    <h2 class="review-submit-title">{FORM_TITLES[intent]}</h2>
    {#if pendingLabel && intent !== 'close' && intent !== 'skip'}<p
        class="review-pending-note"
        id="review-pending-note"
      >
        <Icon name="pencil" size={13} />
        {pendingLabel}
      </p>{/if}
    {#if page.delivery === 'next_push'}<p
        class="review-pending-note"
        id="review-delivery-note"
        title="Several people work on this branch: the others see your decision once it is pushed"
      >
        <Icon name="git-branch" size={13} />
        Pushed with your next pull and push
      </p>{/if}
    <textarea
      id="review-summary-body"
      bind:value={summary}
      rows="4"
      {placeholder}
      aria-label={intent === 'close' || intent === 'skip' ? 'Why' : 'Summary'}
      {@attach focusOnShow}></textarea>
    {#if intent === 'close' && rejectable}
      <label
        class="review-close-option"
        title="They are rejected with it, the summary saying why: then sent back to to do or skipped, as you decide"
      >
        <input type="checkbox" id="review-close-reject" bind:checked={rejectTasks} />
        {review.tasks.length > 1 ? 'Closing, also reject its tasks in review' : 'Closing, also reject its task'}
      </label>
    {/if}
    <div class="review-actions">
      <!-- Each decision as atm's rules allow it (ATM-723): a live review isn't sent back, nor one sent back
                     already (CR-2: more words are published as comments) -->
      {#if intent === 'submit' && page.can.comment.ok}
        <button
          class="review-button"
          data-decision="comment"
          disabled={busy || (!summary.trim() && !pendingDrafts)}
          onclick={() => submit('comment')}>{sentBack ? 'Publish comments' : 'Comment'}</button
        >
      {/if}
      {#if (intent === 'submit' || intent === 'request_changes') && page.can.request_changes.ok}
        <button
          class="review-button danger"
          data-decision="request_changes"
          disabled={busy}
          onclick={() => submit('request_changes')}>Request changes</button
        >
      {/if}
      {#if intent === 'close' && closable && onclose}
        <!-- Closed unapproved, by whoever atm's rules let close it (ATM-747): a live review's reviewer, and an open
             review's author or reviewers -->
        <button
          class="review-button danger"
          data-decision="close"
          disabled={busy || !summary.trim()}
          title={rejectTasks
            ? 'End it without approval, and reject its tasks in review; the summary says why'
            : 'End it without approval; the summary says why'}
          onclick={() => {
            onclose(summary.trim(), rejectable && rejectTasks);
            submitting = false;
          }}>Close review</button
        >
      {/if}
      {#if intent === 'skip' && skippable && onskip}
        <!-- Skip task (ATM-1111): a person's decision on the task, in one step; the review closes with it -->
        <button
          class="review-button danger"
          data-decision="skip"
          disabled={busy || !summary.trim()}
          title="Skip it: not to be done. The summary says why, and the review closes with it"
          onclick={() => {
            onskip(summary.trim());
            submitting = false;
          }}>{review.tasks.length > 1 ? 'Skip tasks' : 'Skip task'}</button
        >
      {/if}
      <!-- Disabled, saying why, while the rules would refuse it (ATM-601): the reason on the wrapper, as a
                     disabled button shows no tooltip in every engine, and as its description for screen readers -->
      {#if intent === 'submit'}
        <span class="review-approve-wrap" title={approveBlocked ?? undefined}>
          <button
            class="review-button primary"
            data-decision="approve"
            disabled={busy || !!approveBlocked}
            aria-describedby={approveBlocked ? 'review-approve-why' : undefined}
            onclick={() => submit('approve')}><Icon name="check" size={14} /> Approve</button
          >
        </span>
      {/if}
    </div>
    {#if approveBlocked && intent === 'submit'}
      <p class="review-approve-why" id="review-approve-why">
        <Icon name="info" size={13} />
        {approveBlocked}
      </p>
    {/if}
  </section>
{/snippet}
{#snippet pokeForm(props: Record<string, unknown>)}
  <form
    {...props}
    class="review-submit review-poke floating"
    aria-label="Poke"
    onsubmit={(e) => {
      e.preventDefault();
      void poke();
    }}
  >
    <textarea
      id="review-poke-body"
      bind:value={pokeText}
      rows="2"
      placeholder="A message (optional)"
      aria-label="Poke message"
      {@attach focusOnShow}></textarea>
    {#if pokeRefused}<p class="review-poke-problem" role="alert">{pokeRefused}</p>{/if}
    <div class="review-actions">
      <button type="button" class="review-button" onclick={() => (poking = false)}>Cancel</button>
      <button type="submit" class="review-button primary" disabled={busy}>Poke</button>
    </div>
  </form>
{/snippet}
{#snippet reopenForm(props: Record<string, unknown>)}
  <form
    {...props}
    class="review-submit review-reopen floating"
    aria-label="Reopen"
    onsubmit={(e) => {
      e.preventDefault();
      void reopen();
    }}
  >
    <textarea
      id="review-reopen-body"
      bind:value={reopenText}
      rows="2"
      placeholder="Why it needs another look (needed)"
      aria-label="Why reopen"
      {@attach focusOnShow}></textarea>
    {#if reopenRefused}<p class="review-poke-problem" role="alert">{reopenRefused}</p>{/if}
    <div class="review-actions">
      <button type="button" class="review-button" onclick={() => (reopening = false)}>Cancel</button>
      <button type="submit" class="review-button primary" disabled={busy || !reopenText.trim()}>Reopen</button>
    </div>
  </form>
{/snippet}
<!-- A decision's form, or a poke's (ATM-863): Bits UI's popover, drawn at the page's top level under its button,
     not inside the bar that holds the button. Tab-focused, that bar is the app's title bar, where the app drew
     none of it though its button said open. It stays until it is used, canceled, or closed with Escape or a
     click outside it -->
{#snippet floatingForm(form: Snippet<[Record<string, unknown>]>)}
  <Popover.Portal>
    <Popover.Content
      side="bottom"
      align="end"
      sideOffset={6}
      preventScroll={false}
      trapFocus={false}
      onOpenAutoFocus={(e) => e.preventDefault()}
    >
      {#snippet child({ props, wrapperProps })}
        <div {...wrapperProps}>{@render form(props)}</div>
      {/snippet}
    </Popover.Content>
  </Popover.Portal>
{/snippet}

<style>
  .review-top-row {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    /* The header's one row (CR-487 c3: its second row went to the panels and the diffs' header) */
    padding: var(--space-5) var(--space-8);
  }
  /* In the app's title bar (ATM-830): on its 40px line, the title cut short with … before the actions give way */
  :global(#app-titlebar-page) .review-title-row {
    flex: 1 1 auto;
    min-width: 0;
    padding: 0 0 0 var(--space-3);
    gap: var(--space-4);
  }
  :global(#app-titlebar-page) .review-title {
    font-size: var(--text-md);
    overflow: hidden;
    white-space: nowrap;
  }
  :global(#app-titlebar-page) .review-ref {
    font-size: var(--text-sm);
  }
  :global(#app-titlebar-page) .review-name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  :global(#app-titlebar-page) .review-divider {
    height: var(--space-6);
  }
  /* The decisions on the bar's 40px line: a little smaller, whole */
  :global(#app-titlebar-page) .review-title-row .review-button {
    padding: var(--space-1) var(--space-5);
    font-size: var(--text-sm);
  }
  :global(#app-titlebar-page) .review-split-button .more {
    padding-left: var(--space-2);
    padding-right: var(--space-2);
  }
  .review-back {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
    border-radius: var(--radius-md);
    color: var(--text-muted);
    font-size: var(--text-sm);
    text-decoration: none;
    white-space: nowrap;
  }
  .review-back:hover {
    color: var(--text);
    background: var(--surface2);
  }
  .review-divider {
    width: 1px;
    height: var(--space-8);
    background: var(--border);
  }
  .review-title {
    display: flex;
    align-items: baseline;
    gap: var(--space-4);
    min-width: 0;
    margin: 0;
    font-size: var(--text-2xl);
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .review-project,
  .review-ref {
    font-family: 'SF Mono', Menlo, Consolas, monospace;
    font-size: var(--text-lg);
    font-weight: 500;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .review-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .review-status {
    padding: var(--space-1) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    font-size: var(--text-xs);
    font-weight: 600;
    white-space: nowrap;
    color: var(--text-muted);
  }
  .review-status.status-approved {
    color: var(--green);
    border-color: color-mix(in srgb, var(--green) 50%, transparent);
    background: color-mix(in srgb, var(--green) 10%, transparent);
  }
  .review-status.status-changes_requested {
    color: var(--red);
    border-color: color-mix(in srgb, var(--red) 50%, transparent);
    background: color-mix(in srgb, var(--red) 10%, transparent);
  }
  .review-status.status-waiting,
  .review-status.status-live {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  /* The reader's turn: in the color the dashboard says *Needs you* in */
  .review-status.yours {
    color: var(--purple);
    border-color: color-mix(in srgb, var(--purple) 50%, transparent);
    background: color-mix(in srgb, var(--purple) 10%, transparent);
  }
  .review-following {
    font-size: var(--text-xs);
    color: var(--text-muted);
    white-space: nowrap;
  }
  /* No one listening (ATM-1157): nothing acts on the review until an agent takes it over */
  .review-listening {
    font-size: var(--text-xs);
    color: var(--text-muted);
    white-space: nowrap;
  }
  .review-listening.unheard {
    padding: var(--space-1) var(--space-5);
    border-radius: var(--radius-pill);
    font-weight: 600;
    color: var(--orange);
    border: 1px solid color-mix(in srgb, var(--orange) 50%, transparent);
  }
  /* The drafts a decision sends (ATM-612): counted on the button, said in its box */
  .review-pending {
    min-width: var(--space-8);
    padding: 0 var(--space-2);
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--on-accent) 25%, transparent);
    font-size: var(--text-xs);
    font-weight: 700;
  }
  .review-pending-note {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .review-close-option {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .review-submit-anchor {
    position: relative;
    margin-left: auto;
  }
  /* The poke, at the right before the decisions: its icon, its words in the tooltip (CR-487 c24) */
  .review-title-row .review-poke-button {
    padding-left: var(--space-3);
    padding-right: var(--space-3);
  }
  /* In the app's title bar (ATM-830): the decisions whole at the row's right end, Poke just left of Approve (only the
     first takes the room before them) */
  :global(#app-titlebar-page) .review-submit-anchor {
    flex: none;
  }
  /* Poke just left of the decisions, both at the row's right end: only the first takes the room before them */
  .review-submit-anchor + .review-submit-anchor {
    margin-left: 0;
  }
  /* Request changes, Approve and More, side by side */
  .review-decisions {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
  .review-split-button {
    display: flex;
  }
  .review-split-button .review-button:first-child {
    border-radius: var(--radius-md) 0 0 var(--radius-md);
  }
  .review-split-button .more {
    padding-left: var(--space-3);
    padding-right: var(--space-3);
    border-left: 1px solid color-mix(in srgb, var(--on-accent) 25%, transparent);
    border-radius: 0 var(--radius-md) var(--radius-md) 0;
  }
  .review-submit {
    position: absolute;
    right: 0;
    top: calc(100% + var(--space-3));
    z-index: 10;
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    width: min(28rem, 90vw);
    padding: var(--space-7);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: 0 12px 36px color-mix(in srgb, var(--overlay) 45%, transparent);
  }
  /* Placed by Bits UI's wrapper under its button, over the app's title bar (z-index 50), which the wrapper takes from
     it (ATM-863) */
  .review-submit.floating {
    position: relative;
    top: auto;
    right: auto;
    z-index: 60;
  }
  .review-submit-title {
    margin: 0;
    font-size: var(--text-xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    resize: vertical;
  }
  textarea:focus {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 20%, transparent);
  }
  .review-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-4);
  }
  .review-approve-wrap {
    display: inline-flex;
  }
  .review-approve-wrap:has(button:disabled) {
    cursor: not-allowed;
  }
  .review-approve-why {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
    margin: var(--space-3) 0 0;
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
</style>
