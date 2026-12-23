<script lang="ts">
  // Connect your agents (T-458): in the atm app, a button per harness atm knows (a folder agent tools read skills
  // from: Claude Code's, the one Codex, Copilot, Cursor, OpenCode and Gemini CLI share, Antigravity's; T-413) that
  // puts this version's skills where it reads the user's, the same code as `atm agents install`, and says what it wrote
  // where, and what it left alone. It runs only when clicked: opening the dialog only reads the status. In the browser
  // (atm serve never writes into the user's folders) it gives the command to run instead.
  import type { FolderSkills, SkillInstallReport } from '$generated/api';
  import { agentsStatus, connectAgents, connected } from '../api/agents';
  import { inApp } from '../api/http';
  import { dashboard } from '../state.svelte';
  import Dialog from '../ui/Dialog.svelte';

  const open = $derived(dashboard.dialog === 'agents');
  let harnesses = $state.raw<FolderSkills[] | null>(null);
  let error = $state<string | null>(null);
  let busy = $state<string | null>(null);
  let result = $state.raw<{ harness: string; connected: SkillInstallReport } | null>(null);

  const message = (e: unknown) => (e && typeof e === 'object' && 'message' in e ? String(e.message) : String(e));

  async function refresh() {
    try {
      harnesses = await agentsStatus();
      error = null;
    } catch (e) {
      error = message(e);
    }
  }

  // Opening it reads the status; nothing is written until a click
  $effect(() => {
    if (open && inApp) void refresh();
  });

  async function connect(harness: string) {
    busy = harness;
    try {
      result = { harness, connected: await connectAgents(harness) };
      error = null;
      await refresh();
    } catch (e) {
      error = message(e);
    } finally {
      busy = null;
    }
  }

  const count = (status: FolderSkills, state: string) => status.skills.filter((s) => s.state === state).length;
  /** The tools found here that read a folder several share (a single tool's folder is named after it already) */
  const readers = (status: FolderSkills) =>
    status.tools.length > 1 ? status.tools.filter((t) => t.detected).map((t) => t.label) : [];
</script>

<Dialog id="agents" title="Connect your agents" {open} onclose={() => dashboard.closeDialog()}>
  {#if !inApp}
    <p class="agents-intro">
      Let your AI agents use Agentic Task Manager: run <code>atm agents install</code> in a terminal. It puts its skills
      where your agent harnesses read them (Claude Code: <code>~/.claude/skills</code>; Codex, Copilot, Cursor, OpenCode
      and Gemini CLI: <code>~/.agents/skills</code>; Antigravity: <code>~/.gemini/config/skills</code>);
      <code>atm agents status</code> shows what is installed.
    </p>
  {:else}
    <p class="agents-intro">
      Its skills let your AI agents use Agentic Task Manager. Connecting a harness puts this version's skills where it
      reads yours, as
      <code>atm agents install</code> does; nothing happens until you click.
    </p>
    {#if error}<p class="agents-error" id="agents-error" role="alert">{error}</p>{/if}
    {#if harnesses}
      <ul class="agents-list" id="agents-list">
        {#each harnesses as status (status.harness)}
          <li class="agents-harness" data-harness={status.harness}>
            <div class="agents-harness-head">
              <span class="agents-harness-name">{status.label}</span>
              <span class="agents-harness-state" data-state={connected(status) ? 'connected' : 'not-connected'}>
                {#if connected(status)}Connected{:else if !status.detected}Not found on this Mac{:else}Not connected{/if}
              </span>
            </div>
            <p class="agents-harness-detail">
              {status.skills.length} skills in <code>{status.folder}</code>{#if count(status, 'stale')}, {count(
                  status,
                  'stale',
                )} from another version{/if}{#if count(status, "not atm's")}, {count(status, "not atm's")} not atm's{/if}
            </p>
            {#if readers(status).length}
              <p class="agents-harness-tools">Found here: {readers(status).join(', ')}</p>
            {/if}
            {#if status.duplicates.length}
              <p class="agents-harness-twice">
                {status.duplicates.join(', ')} also reads another folder atm is in, so it lists atm's skills twice.
              </p>
            {/if}
            <button
              class="agents-connect"
              data-harness={status.harness}
              disabled={busy !== null}
              onclick={() => connect(status.harness)}
              >{busy === status.harness
                ? 'Connecting…'
                : connected(status)
                  ? `Connect ${status.label} again`
                  : `Connect ${status.label}`}</button
            >
          </li>
        {/each}
      </ul>
    {/if}
    {#if result}
      <div class="agents-result" id="agents-result">
        <p>Wrote {result.connected.written.length} skill{result.connected.written.length === 1 ? '' : 's'}:</p>
        <ul>
          {#each result.connected.written as w (w.path)}
            <li><code>{w.path}</code> ({w.action}, {w.how === 'link' ? 'linked' : 'copied'})</li>
          {/each}
        </ul>
        {#if result.connected.refused.length}
          <p>Left alone (atm didn't put them there):</p>
          <ul class="agents-refused">
            {#each result.connected.refused as r (r.path)}<li><code>{r.path}</code>: {r.reason}</li>{/each}
          </ul>
        {/if}
      </div>
    {/if}
  {/if}
</Dialog>

<style>
  /* Connect your agents (T-458). ATM-1144: from app.css */
  .agents-intro,
  .agents-harness-detail,
  .agents-harness-tools,
  .agents-harness-twice,
  .agents-result {
    font-size: var(--text-md);
    color: var(--text-muted);
  }
  /* A tool listing atm's skills twice (T-413) */
  .agents-harness-twice {
    color: var(--orange);
  }
  code {
    overflow-wrap: anywhere;
  }
  .agents-error {
    color: var(--red);
  }
  .agents-list {
    list-style: none;
    margin: var(--space-6) 0 0;
    padding: 0;
  }
  .agents-harness {
    padding: var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }
  .agents-harness-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-4);
  }
  .agents-harness-name {
    font-weight: 600;
  }
  .agents-harness-state {
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .agents-harness-state[data-state='connected'] {
    color: var(--green);
  }
  .agents-connect {
    padding: var(--space-3) var(--space-5);
    border: 1px solid var(--accent);
    border-radius: var(--radius-md);
    background: var(--accent);
    color: var(--bg);
    font: inherit;
    cursor: pointer;
  }
  .agents-connect:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .agents-result ul {
    margin: var(--space-3) 0 0;
    padding-left: var(--space-7);
  }
</style>
