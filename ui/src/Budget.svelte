<script lang="ts">
  import { keepLayout, layoutOf, type Layout } from "./layout";
  import Modal from "./Modal.svelte";
  import { keptFolds } from "./folds";
  import TypesPanel from "./TypesPanel.svelte";
  import TemplatesPanel from "./TemplatesPanel.svelte";
  import PlannedDraws from "./PlannedDraws.svelte";
  import BudgetFlow from "./BudgetFlow.svelte";
  import {
    ledger,
    money,
    type AccountView,
    type BucketView,
    type BudgetView,
    type IncomeView,
    type TemplateView,
  } from "./ledger";
  import type { Overview } from "./lib";

  let {
    budget,
    income,
    accounts,
    buckets,
    budgetTypes,
    fixedTypes,
    templates,
    overview,
    onchanged,
  }: {
    budget: BudgetView[];
    income: IncomeView[];
    accounts: AccountView[];
    buckets: BucketView[];
    budgetTypes: string[];
    fixedTypes: string[];
    templates: TemplateView[];
    overview: Overview | null;
    onchanged: () => void;
  } = $props();

  let editing = $state<BudgetView | null>(null);
  let adding = $state(false);
  let busy = $state(false);
  let error = $state("");
  let confirmDelete = $state<BudgetView | null>(null);
  let view = $state<Layout>(layoutOf("budget", "table"));
  let managingTypes = $state(false);
  let managingTemplates = $state(false);
  let drawsFor = $state<string | null>(null);
  const drawsLine = $derived(budget.find((b) => b.id === drawsFor) ?? null);

  let name = $state("");
  let kind = $state("");
  let monthly = $state("");
  // A line is a fixed amount or a share of income: all of it, or the streams
  // picked. The amount a share comes to is worked out in Rust, not here.
  let byPercent = $state(false);
  let percent = $state("");
  let allIncome = $state(true);
  let incomeIds = $state<string[]>([]);
  let accountId = $state("");
  let bucketId = $state("");
  let notes = $state("");

  const open = $derived(adding || editing !== null || confirmDelete !== null);

  function close() {
    editing = null;
    adding = false;
    confirmDelete = null;
    error = "";
  }

  // Sections rolled up by a click on their heading. Held apart from the view,
  // so switching between cards and table leaves them as they were.
  const { set: collapsed, toggle: fold } = keptFolds("budget");

  // Grouped the way a budget is read: by what each line is filed under, in the
  // order the types are listed.
  const grouped = $derived.by(() => {
    const seen = new Map<string, BudgetView[]>();
    for (const item of budget) {
      const list = seen.get(item.kind) ?? [];
      list.push(item);
      seen.set(item.kind, list);
    }
    const order = [...budgetTypes, ...[...seen.keys()].filter((k) => !budgetTypes.includes(k))];
    return order
      .filter((type) => seen.has(type))
      .map((type) => {
        const items = seen.get(type)!;
        const subtotal = items.reduce((sum, i) => sum + Number(i.monthlyAmount), 0);
        return { type, items, subtotal: subtotal.toFixed(2) };
      });
  });

  const unallocated = $derived.by(() => {
    if (!overview) return null;
    return (Number(overview.monthlyIncome) - Number(overview.monthlyBudget)).toFixed(2);
  });

  const leftPercent = $derived.by(() => {
    if (!overview || unallocated === null) return null;
    const income = Number(overview.monthlyIncome);
    if (!Number.isFinite(income) || income <= 0) return null;
    return Math.round((Number(unallocated) / income) * 100);
  });

  const annual = $derived(
    overview ? (Number(overview.monthlyBudget) * 12).toFixed(2) : null,
  );

  /// One pill colour per type, in the order types are listed, so neighbours never share one.
  function pillColour(type: string): string {
    const palette = ["amber", "green", "violet", "blue", "red"];
    const order = grouped.map((g) => g.type);
    const at = order.indexOf(type);
    return palette[(at < 0 ? order.length : at) % palette.length];
  }

  // A line that feeds a bucket is paid from the account that bucket is kept
  // in, so the form takes the account from the bucket instead of asking. A
  // line saved before that may name a different account: it is kept, and
  // shown, until changed here.
  const chosenBucket = $derived(buckets.find((b) => b.id === bucketId) ?? null);
  const fromBucket = $derived(chosenBucket?.accountId ?? "");
  const ownDiffers = $derived(!!chosenBucket && !!accountId && accountId !== fromBucket);

  /** The account a line is paid from: its own, else its bucket's. */
  function paidFrom(item: BudgetView): string {
    if (item.accountName) return item.accountName;
    return buckets.find((b) => b.id === item.bucketId)?.accountName ?? "";
  }

  /** What the bucket a line feeds comes to, or empty when it feeds none. */
  function bucketTotal(item: BudgetView): string {
    const bucket = buckets.find((b) => b.id === item.bucketId);
    return bucket ? `${bucket.name} total ${money(bucket.total)}` : "";
  }

  function edit(item: BudgetView | null) {
    editing = item;
    adding = item === null;
    name = item?.name ?? "";
    kind = item?.kind ?? budgetTypes[0] ?? "Living";
    monthly = item?.monthlyAmount ?? "";
    byPercent = item?.percent != null;
    percent = item?.percent ?? "";
    incomeIds = item?.incomeIds ?? [];
    allIncome = incomeIds.length === 0;
    accountId = item?.accountId ?? "";
    bucketId = item?.bucketId ?? "";
    notes = item?.notes ?? "";
    error = "";
  }

  async function run(action: () => Promise<unknown>) {
    busy = true;
    error = "";
    try {
      await action();
      editing = null;
      adding = false;
      confirmDelete = null;
      onchanged();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function save() {
    run(() =>
      ledger.apply({
        op: "set",
        kind: "budget",
        id: editing?.id ?? "",
        record: {
          name: name.trim(),
          type: kind,
          monthlyAmount: byPercent ? undefined : monthly.trim() || "0",
          percent: byPercent ? percent.trim() || "0" : null,
          incomeIds: byPercent && !allIncome ? incomeIds : [],
          // With a bucket, only an account other than the bucket's is worth keeping.
          accountId: chosenBucket && !ownDiffers ? "" : accountId,
          bucketId,
          notes: notes.trim(),
        },
      }),
    );
  }
</script>

{#if overview}
  <section class="tiles">
    <article class="tile">
      <div class="tile-label">Budgeted</div>
      <div class="tile-figure">{money(overview.monthlyBudget)}</div>
      <div class="tile-note">a month across {budget.length} lines</div>
    </article>
    <article class="tile">
      <div class="tile-label">Income</div>
      <div class="tile-figure">{money(overview.monthlyIncome)}</div>
      <div class="tile-note">a month from every stream</div>
    </article>
    <article class="tile">
      <div class="tile-label">Unallocated</div>
      <div
        class="tile-figure"
        class:pos={unallocated !== null && Number(unallocated) >= 0}
        class:neg={unallocated !== null && Number(unallocated) < 0}
      >
        {money(unallocated)}
      </div>
      <div class="tile-note">
        {leftPercent === null ? "of income" : `${leftPercent}% of income left over`}
      </div>
    </article>
    <article class="tile">
      <div class="tile-label">Annual</div>
      <div class="tile-figure">{money(annual)}</div>
      <div class="tile-note">twelve times the monthly budget</div>
    </article>
  </section>
{/if}

<div class="section-head">
  <h2>Monthly budget</h2>
  <div class="controls">
    <div class="toggle">
      <button class:on={view === "cards"} onclick={() => (view = keepLayout("budget", "cards"))}>Cards</button>
      <button class:on={view === "table"} onclick={() => (view = keepLayout("budget", "table"))}>Table</button>
      <button
        class:on={view === "flow"}
        onclick={() => (view = keepLayout("budget", "flow"))}
        title="Where each month's income goes, as a flow">Flow</button
      >
    </div>
    <button onclick={() => (managingTypes = !managingTypes)}>Types</button>
    <button onclick={() => (managingTemplates = !managingTemplates)}>Templates</button>
    {#if !open}
      <button onclick={() => edit(null)} disabled={busy}>+ Line</button>
    {/if}
  </div>
</div>

{#if error && !open}<p class="error">{error}</p>{/if}
{#if managingTemplates}
  <Modal onclose={() => (managingTemplates = false)} wide>
  <TemplatesPanel
    {templates}
    {budget}
    monthly={overview?.monthlyBudget ?? "0"}
    {onchanged}
    onclose={() => (managingTemplates = false)}
  />
  </Modal>
{/if}
{#if managingTypes}
  <Modal onclose={() => (managingTypes = false)}>
  <TypesPanel
    list="budget"
    types={budgetTypes}
    fixed={fixedTypes}
    {onchanged}
    onclose={() => (managingTypes = false)}
  />
  </Modal>
{/if}

{#if adding || editing}
  <Modal onclose={close}>
  {#if error}<p class="error">{error}</p>{/if}
  <form class="panel" onsubmit={(e) => { e.preventDefault(); save(); }}>
    <h3>{editing ? `Edit ${editing.name}` : "Add a budget line"}</h3>
    <label class="field"><span>Name</span><input bind:value={name} required /></label>
    <label class="field">
      <span>Filed under</span>
      <select bind:value={kind}>
        {#each budgetTypes as type (type)}<option value={type}>{type}</option>{/each}
      </select>
    </label>
    <div class="field">
      <span>Monthly amount</span>
      <div class="toggle">
        <button type="button" class:on={!byPercent} onclick={() => (byPercent = false)}>$ amount</button>
        <button type="button" class:on={byPercent} onclick={() => (byPercent = true)}>% of income</button>
      </div>
    </div>
    {#if byPercent}
      <label class="field">
        <span>Percent</span>
        <input bind:value={percent} inputmode="decimal" placeholder="7" required />
      </label>
      <div class="field">
        <span>Of income from</span>
        <div class="streams">
          <label class="check">
            <input type="checkbox" bind:checked={allIncome} /> Every stream
          </label>
          {#if !allIncome}
            {#each income as stream (stream.id)}
              <label class="check">
                <input type="checkbox" value={stream.id} bind:group={incomeIds} />
                {stream.name} <span class="muted">{money(stream.monthlyTotal)}</span>
              </label>
            {:else}
              <span class="muted">No income streams yet.</span>
            {/each}
          {/if}
        </div>
      </div>
      {#if editing?.percent != null}
        <p class="note">
          Last saved as {editing.percent}% of {money(editing.percentOf)}: {money(editing.monthlyAmount)}
          a month. It follows that income as it changes.
        </p>
      {/if}
    {:else}
      <label class="field">
        <span>Monthly amount</span>
        <input bind:value={monthly} inputmode="decimal" required />
      </label>
    {/if}
    <label class="field">
      <span>Feeds bucket</span>
      <select bind:value={bucketId}>
        <option value="">No bucket</option>
        {#each buckets as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
      </select>
    </label>
    {#if chosenBucket && !ownDiffers}
      <p class="note paid-from">
        Paid from {chosenBucket.accountName || "no account"}, where {chosenBucket.name} is kept.
      </p>
    {:else}
      <label class="field">
        <span>Paid from</span>
        <select bind:value={accountId}>
          <option value="">No account</option>
          {#each accounts as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
        </select>
      </label>
      {#if ownDiffers}
        <p class="note warn-text">
          {chosenBucket?.name} is kept in {chosenBucket?.accountName || "no account"}, but this line
          names another account.
          <button type="button" class="bare" onclick={() => (accountId = "")}>
            Use {chosenBucket?.accountName || "the bucket's"}
          </button>
        </p>
      {/if}
    {/if}
    <label class="field"><span>Notes</span><input bind:value={notes} placeholder="optional" /></label>
    {#if editing && editing.draws > 0}
      <p class="note">
        {editing.draws} planned draw{editing.draws === 1 ? "" : "s"} sit under this line,
        worth {money(editing.drawsMonthly)} a month. Editing here leaves them alone.
      </p>
    {/if}
    <div class="actions">
      <button type="submit" disabled={busy}>{busy ? "Saving…" : "Save"}</button>
      <button type="button" class="bare" onclick={close}>Cancel</button>
    </div>
  </form>
  </Modal>
{/if}

{#if drawsLine}
  <Modal onclose={() => (drawsFor = null)}>
    <PlannedDraws line={drawsLine} {accounts} {onchanged} />
  </Modal>
{/if}

{#if confirmDelete}
  <Modal onclose={close}>
  {#if error}<p class="error">{error}</p>{/if}
  <div class="warn-box">
    <p class="confirm-text">
      Delete <strong>{confirmDelete.name}</strong>?
      {#if confirmDelete.draws > 0}
        Its {confirmDelete.draws} planned draw{confirmDelete.draws === 1 ? "" : "s"} go with it.
      {/if}
    </p>
    <div class="actions">
      <button
        disabled={busy}
        onclick={() =>
          run(() => ledger.apply({ op: "delete", kind: "budget", id: confirmDelete!.id }))}
      >
        Delete
      </button>
      <button class="bare" onclick={close}>Keep it</button>
    </div>
  </div>
  </Modal>
{/if}

{#if view === "flow"}
  <BudgetFlow
    groups={grouped}
    {income}
    {collapsed}
    colourOf={pillColour}
    {bucketTotal}
    onfold={fold}
    onedit={(line) => edit(line)}
  />
  <p class="note">
    Hover a band or a block for its share of income. Click a type, or any band
    of its color, to roll its lines up or open them again, and click a line to edit it.
  </p>
{:else}
{#each grouped as group (group.type)}
  <button
    class="group-head fold"
    onclick={() => fold(group.type)}
    aria-expanded={!collapsed.has(group.type)}
    title={collapsed.has(group.type) ? "Show these lines" : "Roll these lines up"}
  >
    <span class="chevron">{collapsed.has(group.type) ? "▸" : "▾"}</span>
    <span class="pill {pillColour(group.type)}">{group.type}</span>
    <span class="group-count">
      {group.items.length} line{group.items.length === 1 ? "" : "s"}
    </span>
    <span class="group-total {pillColour(group.type)}-text">{money(group.subtotal)}</span>
  </button>
  {#if collapsed.has(group.type)}
    <!-- rolled up: the heading and its subtotal only -->
  {:else if view === "cards"}
    <div class="cards">
      {#each group.items as item (item.id)}
        <article class="card">
          <div class="card-top">
            {#if paidFrom(item)}<span class="muted">{paidFrom(item)}</span>{/if}
            {#if item.bucketName}<span class="card-where">{item.bucketName}</span>{/if}
          </div>
          <div class="card-name">{item.name}</div>
          <div class="card-figure">{money(item.monthlyAmount)}</div>
          {#if item.percent != null}
            <div class="card-note">{item.percent}% of {money(item.percentOf)}</div>
          {/if}
          <div class="card-note">
            {item.split.map((s) => `${s.owner} ${money(s.amount)}`).join(" · ")}
          </div>
          {#if bucketTotal(item)}<div class="card-note" data-bucket-total>{bucketTotal(item)}</div>{/if}
          <div class="card-actions">
            <button class="bare" onclick={() => (drawsFor = item.id)} disabled={busy}
            title="Bills, premiums and subscriptions this line pays for"
            >Draws{item.draws > 0 ? ` (${item.draws})` : ""}</button
          >
          <button class="bare" onclick={() => edit(item)} disabled={busy}>Edit</button>
            <button
              class="bare danger"
              onclick={() => (confirmDelete = item)}
              disabled={busy}
              title="Delete">×</button
            >
          </div>
        </article>
      {/each}
    </div>
  {:else}
  <ul class="rows">
    {#each group.items as item (item.id)}
      <li class="row">
        <div class="row-main">
          <div class="row-name">{item.name}</div>
          <div class="row-meta">
            {#if item.percent != null}{item.percent}% of {money(item.percentOf)} · {/if}
            {#if paidFrom(item)}from {paidFrom(item)} · {/if}
            {#if item.draws > 0}
              {item.draws} planned draw{item.draws === 1 ? "" : "s"}
              {money(item.drawsMonthly)} ·
            {/if}
            {item.split.map((s) => `${s.owner} ${money(s.amount)}`).join(" · ")}
          </div>
        </div>
        <span class="row-amount">
          {money(item.monthlyAmount)}
          {#if bucketTotal(item)}<span class="muted bucket" data-bucket-total>{bucketTotal(item)}</span>{/if}
        </span>
        <div class="row-actions">
          <button class="bare" onclick={() => (drawsFor = item.id)} disabled={busy}
            title="Bills, premiums and subscriptions this line pays for"
            >Draws{item.draws > 0 ? ` (${item.draws})` : ""}</button
          >
          <button class="bare" onclick={() => edit(item)} disabled={busy}>Edit</button>
          <button
            class="bare danger"
            onclick={() => (confirmDelete = item)}
            disabled={busy}
            title="Delete">×</button
          >
        </div>
      </li>
    {/each}
  </ul>
  {/if}
{:else}
  <p class="empty">No budget lines yet.</p>
{/each}
{/if}

<style>
  .controls {
    display: flex;
    gap: 0.6rem;
  }
  /* The subtotal takes its group's colour, the way the plugin does it. */
  .blue-text {
    color: var(--pill-blue);
  }
  .violet-text {
    color: var(--pill-violet);
  }
  .green-text {
    color: var(--pill-green);
  }
  .amber-text {
    color: var(--pill-amber);
  }
  .red-text {
    color: var(--pill-red);
  }
  .bucket {
    font-size: 0.7rem;
    font-weight: 400;
    margin-left: 0.5rem;
  }
  .confirm-text {
    margin: 0 0 0.4rem;
  }
  .streams {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
</style>
