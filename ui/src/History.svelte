<script lang="ts">
  import { actionTone } from "./actions";
  import { ledger, money, when, type HistoryEntry } from "./ledger";
  import RestorePoints from "./RestorePoints.svelte";
  import Modal from "./Modal.svelte";

  let { onchanged = () => {} }: { onchanged?: () => void } = $props();

  let entries = $state<HistoryEntry[]>([]);
  let problems = $state<string[]>([]);
  let untrusted = $state<{ install: string; machine: string }[]>([]);
  // The machine whose history the person is deciding whether to override.
  let overriding = $state<{ install: string; machine: string } | null>(null);
  let overrideBusy = $state(false);
  let overrideError = $state("");
  let shared = $state(true);
  let loading = $state(true);
  let error = $state("");
  let byMachine = $state("");
  let byClient = $state("");

  // An install is told apart by its id, so two machines given the same name
  // are two machines; the name is what is shown.
  const machineKey = (e: HistoryEntry) => e.install || e.actor;
  const machines = $derived(
    [...new Map(entries.map((e) => [machineKey(e), e.actor] as const)).entries()].filter(([k]) => k),
  );
  const clients = $derived([...new Set(entries.map((e) => e.client).filter(Boolean))].sort());
  const shown = $derived(
    entries.filter(
      (e) => (!byMachine || machineKey(e) === byMachine) && (!byClient || e.client === byClient),
    ),
  );

  // A page at a time, of a size kept on this machine.
  const SIZES = [10, 25, 50, 100];
  const SIZE_KEY = "home-ledger.history-page-size";
  function savedSize(): number {
    try {
      const n = Number(localStorage.getItem(SIZE_KEY));
      return SIZES.includes(n) ? n : 25;
    } catch {
      return 25;
    }
  }
  let pageSize = $state(savedSize());
  let page = $state(0);
  const pages = $derived(Math.max(1, Math.ceil(shown.length / pageSize)));
  const onPage = $derived(shown.slice(page * pageSize, (page + 1) * pageSize));

  // Back to the first page whenever what is shown changes.
  $effect(() => {
    void byMachine;
    void byClient;
    void pageSize;
    page = 0;
  });

  function setSize(n: number) {
    pageSize = n;
    try {
      localStorage.setItem(SIZE_KEY, String(n));
    } catch {
      // Not kept past this session; the size still applies.
    }
  }

  // Entries opened to show everything, which the one-line row cuts off.
  let open = $state<Set<string>>(new Set());
  function toggle(id: string) {
    const next = new Set(open);
    if (!next.delete(id)) next.add(id);
    open = next;
  }

  /** Who made it: the machine, then which program, then a script's own label. */
  function who(e: HistoryEntry): string {
    return [e.actor, e.client, e.via].filter(Boolean).join(" · ");
  }

  function load() {
    return ledger
      .history()
      .then((view) => {
        entries = view.entries;
        problems = view.problems;
        untrusted = view.untrusted;
        shared = view.shared;
      })
      .catch((e) => (error = String(e)))
      .finally(() => (loading = false));
  }

  $effect(() => {
    load();
  });

  const machineLabel = (m: { install: string; machine: string }) =>
    m.machine ? `${m.machine} · ${m.install}` : m.install;

  // The entry the person is deciding whether to undo.
  let undoing = $state<HistoryEntry | null>(null);
  let undoBusy = $state(false);
  let undoError = $state("");

  /** What undoing this entry will do, in the words of what it changed. */
  function undoSays(e: HistoryEntry): string {
    switch (e.action) {
      case "Create":
        return `Deletes ${e.name} again.`;
      case "Update":
        return `Puts every field of ${e.name} back as it was before this change.`;
      case "Delete":
        return `Brings ${e.name} back. Anything that pointed at it when it was deleted, such as a budget line, goal or holding, stays unlinked; link it again if you want it.`;
      default:
        return "Moves the money back where it came from.";
    }
  }

  async function undo() {
    if (!undoing) return;
    undoBusy = true;
    undoError = "";
    try {
      await ledger.historyUndo(undoing.id);
      undoing = null;
      await load();
      onchanged();
    } catch (e) {
      undoError = String(e);
    } finally {
      undoBusy = false;
    }
  }

  async function override() {
    if (!overriding) return;
    overrideBusy = true;
    overrideError = "";
    try {
      await ledger.historyTrust(overriding.install);
      overriding = null;
      await load();
    } catch (e) {
      overrideError = String(e);
    } finally {
      overrideBusy = false;
    }
  }
</script>

<div class="section-head">
  <h2>History</h2>
  <span class="muted count">{shown.length} of {entries.length} recorded</span>
</div>

{#if machines.length > 1 || clients.length > 1}
  <div class="filters">
    <label class="field">
      <span>Machine</span>
      <select bind:value={byMachine}>
        <option value="">Every machine</option>
        {#each machines as [key, name] (key)}<option value={key}>{name}</option>{/each}
      </select>
    </label>
    <label class="field">
      <span>Made with</span>
      <select bind:value={byClient}>
        <option value="">Anything</option>
        {#each clients as c (c)}<option value={c}>{c}</option>{/each}
      </select>
    </label>
  </div>
{/if}

<p class="note">
  {#if shared}
    What changed on every machine that uses this ledger, newest first, each
    labeled with the machine that made it.
  {:else}
    What changed on this machine, newest first. This source of truth cannot hold
    shared history, so other machines' changes are not shown.
  {/if}
</p>

{#each problems as problem}<p class="error">{problem}</p>{/each}
{#each untrusted as m (m.install)}
  <div class="error untrusted">
    <span>
      History from one machine ({machineLabel(m)}) was skipped: it is not encrypted, but
      encryption is on, so it was not trusted.
    </span>
    <button class="bare" onclick={() => { overriding = m; overrideError = ""; }}>Override…</button>
  </div>
{/each}

{#if overriding}
  <Modal onclose={() => (overriding = null)}>
    <div class="panel">
      <h3>Trust this machine's history?</h3>
      <p>
        The history published by <strong>{machineLabel(overriding)}</strong> is stored as readable
        text, but your ledger is encrypted. Home Ledger never writes it that way once encryption is
        on, so it was left out rather than believed.
      </p>
      <p>
        <strong>Usually harmless:</strong> that machine has not been opened since encryption was
        turned on. Opening it there and entering the passphrase encrypts it by itself, which is the
        safer fix.
      </p>
      <p class="warn-text">
        <strong>The risk:</strong> anyone able to write to your storage could have put it there, and
        its entries could be made up. Overriding adds its entries to your history as they are, and
        encrypts it in place, so it is trusted from then on.
      </p>
      <p>Override only if you recognize this machine and expect it to have history here.</p>
      {#if overrideError}<p class="error">{overrideError}</p>{/if}
      <div class="actions">
        <button disabled={overrideBusy} onclick={override}>
          {overrideBusy ? "Overriding…" : "I recognize it: override"}
        </button>
        <button class="bare" onclick={() => (overriding = null)}>Cancel</button>
      </div>
    </div>
  </Modal>
{/if}
{#if undoing}
  <Modal onclose={() => (undoing = null)}>
    <div class="panel">
      <h3>Undo this change?</h3>
      <p>
        <strong>{undoing.action} {undoing.subject}: {undoing.name}</strong>, {when(undoing.at)}{#if undoing.actor}
          on {undoing.actor}{/if}.
      </p>
      <p>{undoSays(undoing)}</p>
      <p class="muted">
        The undo is a change of its own: it is saved, synced and listed here like any other, and can
        itself be undone.
      </p>
      {#if undoError}<p class="error">{undoError}</p>{/if}
      <div class="actions">
        <button disabled={undoBusy} onclick={undo}>{undoBusy ? "Undoing…" : "Undo it"}</button>
        <button class="bare" onclick={() => (undoing = null)}>Cancel</button>
      </div>
    </div>
  </Modal>
{/if}
{#if error}<p class="error">{error}</p>{/if}

{#if loading}
  <p class="empty">Reading…</p>
{:else}
  {#snippet pager()}
    <div class="pager">
      <label class="size">
        Show
        <select value={pageSize} onchange={(e) => setSize(Number(e.currentTarget.value))}>
          {#each SIZES as n (n)}<option value={n}>{n}</option>{/each}
        </select>
      </label>
      <button class="bare" disabled={page === 0} onclick={() => (page -= 1)}>‹ Newer</button>
      <span class="muted">Page {page + 1} of {pages}</span>
      <button class="bare" disabled={page >= pages - 1} onclick={() => (page += 1)}>Older ›</button>
    </div>
  {/snippet}

  {#if shown.length > 0}{@render pager()}{/if}

  <ul class="rows">
    {#each onPage as entry (entry.id)}
      {@const expanded = open.has(entry.id)}
      <li>
        <div
          class="row entry"
          class:expanded
          role="button"
          tabindex="0"
          aria-expanded={expanded}
          title={expanded ? "Show less" : "Show everything"}
          onclick={() => toggle(entry.id)}
          onkeydown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              toggle(entry.id);
            }
          }}
        >
          <div class="row-main">
            <div class="head">
              <span class="pill {actionTone(entry.action)}">{entry.action}</span>
              <span class="row-name">{entry.name}</span>
              <span class="muted subject">{entry.subject}</span>
              {#if entry.undoes}<span class="tag">undo</span>{/if}
              {#if entry.undo === "undone"}<span class="tag">undone</span>{/if}
              {#if entry.undo === "redone"}<span class="tag">redone</span>{/if}
            </div>
            {#if expanded}
              <dl class="detail">
                <dt>When</dt>
                <dd>{when(entry.at)}</dd>
                {#if who(entry)}
                  <dt>By</dt>
                  <dd>{who(entry)}{#if entry.version} · version {entry.version}{/if}</dd>
                {/if}
                {#if entry.changes.length > 0}
                  <dt>Changed</dt>
                  <dd>
                    <ul class="changes">
                      {#each entry.changes as change, i (i)}<li>{change}</li>{/each}
                    </ul>
                  </dd>
                {/if}
                {#if entry.undo === "ready"}
                  <dt>Undo</dt>
                  <dd>
                    <button
                      class="bare"
                      onclick={(e) => {
                        e.stopPropagation();
                        undoing = entry;
                        undoError = "";
                      }}>Undo this change…</button
                    >
                  </dd>
                {:else if entry.undo === "changed"}
                  <dt>Undo</dt>
                  <dd class="muted">Not now: {entry.undoBlocked}.</dd>
                {:else if entry.undo === "undone"}
                  <dt>Undo</dt>
                  <dd class="muted">Undone already.</dd>
                {:else if entry.undo === "redone"}
                  <dt>Undo</dt>
                  <dd class="muted">
                    Put back by undoing its undo. To take it back again, undo that newest step.
                  </dd>
                {/if}
              </dl>
            {:else}
              <div class="row-meta">
                {when(entry.at)}{#if who(entry)} · <span title={entry.version ? `version ${entry.version}` : ""}>{who(entry)}</span>{/if}
                {#if entry.changes.length > 0} · {entry.changes.join(" · ")}{/if}
              </div>
            {/if}
          </div>
          <span class="row-amount">{entry.amount ? money(entry.amount) : ""}</span>
          <span class="chevron muted" aria-hidden="true">{expanded ? "▾" : "▸"}</span>
        </div>
      </li>
    {:else}
      <p class="empty">Nothing has been changed yet.</p>
    {/each}
  </ul>

  {#if pages > 1}{@render pager()}{/if}
{/if}

<RestorePoints onrestored={onchanged} />

<style>
  .untrusted {
    display: flex;
    gap: 0.8rem;
    align-items: baseline;
    justify-content: space-between;
  }
  .untrusted button {
    flex: none;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
  }
  .filters {
    display: flex;
    gap: 0.75rem;
    margin-bottom: 0.5rem;
  }
  .filters .field {
    margin: 0;
  }
  .subject,
  .count {
    font-size: 0.7rem;
  }
  .pager {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 0.75rem;
    margin: 0.4rem 0;
    font-size: 0.75rem;
  }
  .size {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    margin-right: auto;
  }
  .entry {
    cursor: pointer;
  }
  .entry.expanded {
    align-items: start;
    border-color: var(--hairline);
  }
  .detail {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.2rem 0.75rem;
    margin: 0.4rem 0 0.1rem;
    font-size: 0.75rem;
  }
  .detail dt {
    color: var(--dim);
  }
  .detail dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .changes {
    margin: 0;
    padding-left: 1rem;
  }
  .chevron {
    font-size: 0.7rem;
  }
  .tag {
    font-size: 0.65rem;
    padding: 0 0.35rem;
    border: var(--line, 1px) solid var(--hairline);
    border-radius: calc(0.25rem * var(--round, 1));
    color: var(--dim);
  }
</style>
