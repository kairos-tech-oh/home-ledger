<script lang="ts">
  import { keepLayout, layoutOf, type Layout } from "./layout";
  import { SvelteSet } from "svelte/reactivity";
  import AccountForm from "./AccountForm.svelte";
  import { accountKinds, kindLabel, ledger, money, type AccountView } from "./ledger";
  import type { Overview } from "./lib";
  import Modal from "./Modal.svelte";
  import { sectionOrder, sections } from "./order";

  let {
    accounts,
    order = [],
    overview,
    onchanged,
  }: {
    accounts: AccountView[];
    /** The section order as arranged, kept in the ledger; empty for the default. */
    order?: string[];
    overview: Overview | null;
    onchanged: () => void;
  } = $props();

  let arranging = $state(false);

  let editing = $state<AccountView | null>(null);
  let adding = $state(false);
  let busy = $state(false);
  let error = $state("");
  let confirmDelete = $state<AccountView | null>(null);
  let view = $state<Layout>(layoutOf("accounts", "cards"));

  const open = $derived(adding || editing !== null);

  const collapsed = new SvelteSet<string>();

  function fold(kind: string) {
    if (!collapsed.delete(kind)) collapsed.add(kind);
  }

  function close() {
    adding = false;
    editing = null;
    confirmDelete = null;
    error = "";
  }

  // One section per kind of account: as arranged, or the sections with the
  // most accounts first, so single-account sections sit at the bottom.
  const counts = $derived(
    accounts.reduce<Record<string, number>>((c, a) => ((c[a.kind] = (c[a.kind] ?? 0) + 1), c), {}),
  );
  const shown = $derived(sectionOrder(counts, order, accountKinds.map((k) => k.value)));
  const grouped = $derived(
    sections(accounts, (a) => a.kind, shown).map((s) => ({
      ...s,
      net: s.items.reduce((t, a) => t + Number(a.net), 0).toFixed(2),
    })),
  );

  /// A home or a car: what it is worth, not cash in it.
  function isAsset(kind: string): boolean {
    return kind === "property" || kind === "vehicle";
  }

  /// The plugin colours a badge by what kind of thing the account is.
  function pillColour(kind: string): string {
    if (kind.startsWith("retirement")) return "violet";
    if (kind === "credit" || kind === "heloc") return "red";
    if (kind === "loan") return "amber";
    if (kind === "investment") return "blue";
    return "green";
  }

  /** Saves the order with one section moved; the page follows on reload. */
  function move(kind: string, delta: -1 | 1) {
    const next = [...shown];
    const at = next.indexOf(kind);
    const to = at + delta;
    if (at < 0 || to < 0 || to >= next.length) return;
    [next[at], next[to]] = [next[to], next[at]];
    arrange(next);
  }

  function arrange(next: string[]) {
    run(() => ledger.apply({ op: "account-order-set", order: next }));
  }

  const debtRatio = $derived.by(() => {
    if (!overview) return null;
    const assets = Number(overview.assets);
    const debts = Number(overview.debts);
    if (!Number.isFinite(assets) || assets <= 0) return null;
    return Math.round((debts / assets) * 100);
  });

  async function run(action: () => Promise<unknown>) {
    busy = true;
    error = "";
    try {
      await action();
      adding = false;
      editing = null;
      confirmDelete = null;
      onchanged();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if overview}
  <section class="tiles">
    <article class="tile">
      <div class="tile-label">Assets</div>
      <div class="tile-figure pos">{money(overview.assets)}</div>
      <div class="tile-note">held across these accounts</div>
    </article>
    <article class="tile">
      <div class="tile-label">Debts</div>
      <div class="tile-figure neg">{money(overview.debts)}</div>
      <div class="tile-note">cards, loans and mortgages</div>
    </article>
    <article class="tile">
      <div class="tile-label">Net worth</div>
      <div
        class="tile-figure"
        class:neg={overview.net.startsWith("-")}
        class:pos={!overview.net.startsWith("-")}
      >
        {money(overview.net)}
      </div>
      <div class="tile-note">assets less debts</div>
    </article>
    <article class="tile">
      <div class="tile-label">Debt ratio</div>
      <div class="tile-figure">{debtRatio === null ? "—" : `${debtRatio}%`}</div>
      <div class="tile-note">of what you hold is owed</div>
    </article>
  </section>
{/if}

<div class="section-head">
  <h2>{accounts.length} accounts</h2>
  <div class="controls">
    <div class="toggle">
      <button class:on={view === "cards"} onclick={() => (view = keepLayout("accounts", "cards"))}>Cards</button>
      <button class:on={view === "table"} onclick={() => (view = keepLayout("accounts", "table"))}>Table</button>
    </div>
    <button class:on={arranging} onclick={() => (arranging = !arranging)}>
      {arranging ? "Done arranging" : "Arrange"}
    </button>
    {#if !open}
      <button onclick={() => (adding = true)} disabled={busy}>+ Account</button>
    {/if}
  </div>
</div>

{#if arranging}
  <section class="panel arrange">
    <p class="note">
      The order the sections appear in. It is kept in the ledger, so it stays through updates
      and restarts and is the same on every machine.
    </p>
    <ol>
      {#each shown as kind, i (kind)}
        <li>
          <span class="pill {pillColour(kind)}">{kindLabel(kind)}</span>
          <span class="muted">{counts[kind]} account{counts[kind] === 1 ? "" : "s"}</span>
          <span class="moves">
            <button class="bare" title="Move up" disabled={busy || i === 0} onclick={() => move(kind, -1)}>▲</button>
            <button
              class="bare"
              title="Move down"
              disabled={busy || i === shown.length - 1}
              onclick={() => move(kind, 1)}>▼</button
            >
          </span>
        </li>
      {/each}
    </ol>
    <div class="actions">
      <button class="bare" disabled={busy || order.length === 0} onclick={() => arrange([])}>
        Most accounts first
      </button>
      <span class="muted">{order.length === 0 ? "Showing the default order." : "Showing your order."}</span>
    </div>
  </section>
{/if}

{#if error && !open && !confirmDelete}<p class="error">{error}</p>{/if}

{#if open}
  <Modal onclose={close}>
    {#if error}<p class="error">{error}</p>{/if}
    {#if editing}
      <AccountForm
        existing={editing}
        {accounts}
        onsave={(f) =>
          run(() => ledger.apply({ op: "set", kind: "account", id: editing!.id, record: f }))}
        oncancel={close}
        {busy}
      />
    {:else}
      <AccountForm
        {accounts}
        onsave={(f) => run(() => ledger.apply({ op: "set", kind: "account", id: "", record: f }))}
        oncancel={close}
        {busy}
      />
    {/if}
  </Modal>
{/if}

{#if confirmDelete}
  <Modal onclose={close}>
  {#if error}<p class="error">{error}</p>{/if}
  <div class="warn-box">
    <p class="confirm-text">
      Delete <strong>{confirmDelete.name}</strong>? Anything pointing at it — income,
      budget lines, holdings — keeps its figures but stops pointing anywhere.
    </p>
    <div class="actions">
      <button
        disabled={busy}
        onclick={() =>
          run(() => ledger.apply({ op: "delete", kind: "account", id: confirmDelete!.id }))}
      >
        Delete
      </button>
      <button class="bare" onclick={close}>Keep it</button>
    </div>
  </div>
  </Modal>
{/if}

{#each grouped as group (group.key)}
  <button
    class="group-head fold"
    onclick={() => fold(group.key)}
    aria-expanded={!collapsed.has(group.key)}
    title={collapsed.has(group.key) ? "Show these accounts" : "Hide these accounts"}
  >
    <span class="chevron">{collapsed.has(group.key) ? "▸" : "▾"}</span>
    <span class="pill {pillColour(group.key)}">{kindLabel(group.key)}</span>
    <span class="group-count">
      {group.items.length} account{group.items.length === 1 ? "" : "s"}
    </span>
    <span class="group-total" class:neg={group.net.startsWith("-")}>{money(group.net)}</span>
  </button>

  {#if collapsed.has(group.key)}
    <!-- hidden: the heading and its subtotal only -->
  {:else if view === "cards"}
    <div class="cards">
      {#each group.items as account (account.id)}
        <article class="card">
          {#if account.institution}
            <div class="card-top"><span class="card-where">{account.institution}</span></div>
          {/if}
          <div class="card-name">{account.name}</div>
          <div class="card-figure" class:neg={account.liability} class:pos={!account.liability}>
            {money(account.net)}
          </div>
          <div class="card-note">
            {account.liability ? "owed" : isAsset(account.kind) ? "value" : "cash"}
            {money(account.total)}
            {#if account.equity !== null}
              · {money(account.owedAgainst)} owed on {account.loanName} ·
              <span class:neg={account.equity.startsWith("-")}>{money(account.equity)} equity</span>
            {/if}
            {#if account.secures} · secured against {account.secures}{/if}
            {#if account.holdingCount > 0}
              · {account.holdingCount} holding{account.holdingCount === 1 ? "" : "s"}
            {/if}
            {#if account.availableCredit !== null} · {money(account.availableCredit)} available{/if}
          </div>
          <div class="card-actions">
            <button class="bare" onclick={() => (editing = account)} disabled={busy}>Edit</button>
            <button
              class="bare danger"
              onclick={() => (confirmDelete = account)}
              disabled={busy}
              title="Delete">×</button
            >
          </div>
        </article>
      {/each}
    </div>
  {:else}
    <ul class="rows">
      {#each group.items as account (account.id)}
        <li class="row">
          <div class="row-main">
            <div class="head">
              <span class="row-name">{account.name}</span>
              {#if account.institution}<span class="muted where">{account.institution}</span>{/if}
            </div>
            <div class="row-meta">
              {account.liability ? "owed" : isAsset(account.kind) ? "value" : "cash"}
              {money(account.total)}
              {#if account.equity !== null}
                · {money(account.owedAgainst)} owed on {account.loanName} ·
                <span class:neg={account.equity.startsWith("-")}>{money(account.equity)} equity</span>
              {/if}
              {#if account.secures} · secured against {account.secures}{/if}
              {#if account.holdingCount > 0}
                · {account.holdingCount} holding{account.holdingCount === 1 ? "" : "s"}
                {money(account.holdings)}
              {/if}
              {#if account.debtCount > 0}
                · {account.debtCount} debt{account.debtCount === 1 ? "" : "s"}
                {money(account.debts)}
              {/if}
              {#if account.availableCredit !== null}
                · {money(account.availableCredit)} available
              {/if}
            </div>
          </div>

          <span class="row-amount" class:neg={account.liability} class:pos={!account.liability}>
            {money(account.net)}
          </span>

          <div class="row-actions">
            <button class="bare" onclick={() => (editing = account)} disabled={busy}>Edit</button>
            <button
              class="bare danger"
              onclick={() => (confirmDelete = account)}
              disabled={busy}
              title="Delete">×</button
            >
          </div>
        </li>
      {/each}
    </ul>
  {/if}
{:else}
  <p class="empty">No accounts yet.</p>
{/each}

<style>
  .controls {
    display: flex;
    gap: 0.6rem;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
    min-width: 0;
  }
  .where {
    font-size: 0.7rem;
  }
  .confirm-text {
    margin: 0 0 0.4rem;
  }
  .arrange ol {
    list-style: none;
    margin: 0.4rem 0;
    padding: 0;
    max-width: 28rem;
  }
  .arrange li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.15rem 0;
  }
  .moves {
    margin-left: auto;
    display: flex;
  }
  .controls button.on {
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
