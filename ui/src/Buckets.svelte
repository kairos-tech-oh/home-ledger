<script lang="ts">
  import { keepLayout, layoutOf, type Layout } from "./layout";
  import BucketDetail from "./BucketDetail.svelte";
  import {
    ledger,
    money,
    type AccountView,
    type BucketView,
    type BudgetView,
    type GoalView,
    type HoldingView,
    type PaydayView,
    type ReconciliationView,
  } from "./ledger";
  import Modal from "./Modal.svelte";
  import { largestFirst } from "./order";
  import { SvelteSet } from "svelte/reactivity";

  let {
    buckets,
    accounts = [],
    paydays = [],
    holdings = [],
    budget = [],
    goals = [],
    reconciliations = [],
    onchanged,
  }: {
    buckets: BucketView[];
    accounts?: AccountView[];
    paydays?: PaydayView[];
    holdings?: HoldingView[];
    budget?: BudgetView[];
    goals?: GoalView[];
    reconciliations?: ReconciliationView[];
    onchanged: () => void;
  } = $props();

  // The bucket open in detail, by id, so it follows the ledger as it reloads
  // and closes by itself when the bucket is deleted.
  let showingId = $state<string | null>(null);
  const showing = $derived(buckets.find((b) => b.id === showingId) ?? null);

  /** A click anywhere on a card or row opens it, except on its own buttons. */
  function reveal(e: MouseEvent, bucket: BucketView) {
    if ((e.target as Element).closest("button, a, input, select")) return;
    showingId = bucket.id;
  }

  // Where a bucket's money can be kept: anywhere money is held, not a debt
  // and not a home or car.
  const homes = $derived(
    accounts
      .filter((a) => !a.liability && a.kind !== "property" && a.kind !== "vehicle")
      .slice()
      .sort((a, b) => a.name.localeCompare(b.name)),
  );
  const unlinked = $derived(buckets.filter((b) => !b.accountId));
  let linkTo = $state("");

  function linkUnlinked() {
    run(() =>
      ledger.apply({ op: "buckets-link", ids: unlinked.map((b) => b.id), accountId: linkTo }),
    );
  }

  // A payday adds one paycheck's worth to every bucket that earner funds, as
  // one edit: it stands for the transfer into savings. Each bucket's account
  // follows its buckets, and the undo takes the same amounts back out.
  function payday(day: PaydayView, undo: boolean) {
    run(() =>
      ledger.apply({
        op: "bucket-deposit",
        adjustments: day.adjustments.map((a) => ({ id: a.id, delta: undo ? `-${a.delta}` : a.delta })),
        label: `${undo ? "Undo " : ""}${day.owner}'s payday`,
      }),
    );
  }

  let adding = $state(false);
  let editing = $state<BucketView | null>(null);
  let moving = $state<{ bucket: BucketView; mode: "add" | "spend" | "set" | "move" } | null>(
    null,
  );
  let amount = $state("");
  let label = $state("");
  let toBucket = $state("");
  // A spend larger than the bucket: how the rest is covered, starting on the
  // bucket's own "when short".
  let spendHow = $state<BucketView["whenShort"]>("");
  let spendFrom = $state("");
  let confirmDelete = $state<BucketView | null>(null);
  let busy = $state(false);
  let error = $state("");
  let view = $state<Layout>(layoutOf("buckets", "cards"));

  let name = $state("");
  let target = $state("");
  let notes = $state("");
  let locked = $state(false);
  let whenShort = $state<BucketView["whenShort"]>("");
  let coverBucketId = $state("");
  let accountId = $state("");

  const open = $derived(adding || editing !== null || moving !== null || confirmDelete !== null);

  /** Closes whichever form is open, leaving the detail behind it open. */
  function close() {
    moving = null;
    editing = null;
    adding = false;
    confirmDelete = null;
    error = "";
  }
  const ordered = $derived(largestFirst(buckets));

  // One section per account the money is kept in, the largest first; buckets
  // that name no account come last, so they stand out until one is chosen.
  const grouped = $derived.by(() => {
    const byAccount = new Map<string, BucketView[]>();
    for (const bucket of ordered) {
      const key = bucket.accountId;
      byAccount.set(key, [...(byAccount.get(key) ?? []), bucket]);
    }
    return [...byAccount.entries()]
      .map(([key, items]) => ({
        key,
        name: items[0].accountName || "No account",
        items,
        total: items.reduce((t, b) => t + Number(b.total), 0).toFixed(2),
      }))
      .sort(
        (a, b) =>
          Number(!a.key) - Number(!b.key) ||
          Number(b.total) - Number(a.total) ||
          a.name.localeCompare(b.name),
      );
  });

  // Accounts folded down to their heading and total. Kept on this machine, by
  // account id, so a long list stays tidy from one visit to the next.
  const FOLDED_KEY = "home-ledger.buckets-folded";
  const collapsed = new SvelteSet<string>(readFolded());

  function readFolded(): string[] {
    try {
      const saved = JSON.parse(localStorage.getItem(FOLDED_KEY) ?? "[]");
      return Array.isArray(saved) ? saved.filter((n) => typeof n === "string") : [];
    } catch {
      return [];
    }
  }

  function keepFolded() {
    try {
      localStorage.setItem(FOLDED_KEY, JSON.stringify([...collapsed]));
    } catch {
      // Storage refused: folding still works for this visit.
    }
  }

  function fold(key: string) {
    if (!collapsed.delete(key)) collapsed.add(key);
    keepFolded();
  }

  const allFolded = $derived(grouped.length > 0 && grouped.every((g) => collapsed.has(g.key)));

  function foldAll() {
    if (allFolded) for (const g of grouped) collapsed.delete(g.key);
    else for (const g of grouped) collapsed.add(g.key);
    keepFolded();
  }

  const totals = $derived.by(() => {
    const sum = (pick: (b: BucketView) => string) =>
      buckets.reduce((t, b) => t + Number(pick(b)), 0).toFixed(2);
    return {
      total: sum((b) => b.total),
      cash: sum((b) => b.cash),
      invested: sum((b) => b.invested),
      funded: sum((b) => b.fundedMonthly),
    };
  });

  // Why a bucket cannot be deleted yet, or "" when it can. Its account holds
  // exactly what its buckets hold, so one with money in it would take that
  // money out of the account unrecorded; the ledger refuses both cases too.
  // Money still in it is moved to another bucket as part of the delete.
  function cannotDelete(bucket: BucketView): string {
    if (Number(bucket.cash) < 0) return `Holds ${money(bucket.cash)}; set its balance first`;
    if (Number(bucket.cash) > 0 && buckets.length < 2)
      return `Holds ${money(bucket.cash)}; add another bucket to move it to first`;
    if (bucket.committed !== "0.00") return "Has charges on an open statement";
    return "";
  }

  // Where the money of a bucket being deleted can go: the other buckets in
  // the same account first, since moving there leaves every account as it is.
  let deleteTo = $state("");
  const heirs = $derived.by(() => {
    const gone = confirmDelete;
    if (!gone) return [];
    return ordered
      .filter((b) => b.id !== gone.id)
      .sort((a, b) => Number(b.accountId === gone.accountId) - Number(a.accountId === gone.accountId));
  });
  const heir = $derived(heirs.find((b) => b.id === deleteTo));

  function remove(bucket: BucketView) {
    moving = null;
    editing = null;
    adding = false;
    confirmDelete = bucket;
    deleteTo = "";
    error = "";
  }

  /** Unlocks it if need be, moves what it holds, then deletes it: each step
   * its own entry in the history, so each can be undone. */
  function deleteBucket(bucket: BucketView) {
    run(async () => {
      if (Number(bucket.cash) > 0) {
        if (!deleteTo) throw new Error("Choose the bucket its money moves to.");
        if (bucket.locked)
          await ledger.apply({ op: "set", kind: "bucket", id: bucket.id, record: { locked: false } });
        await ledger.apply({ op: "bucket-move", fromId: bucket.id, toId: deleteTo, amount: bucket.cash });
      }
      await ledger.apply({ op: "delete", kind: "bucket", id: bucket.id });
    });
  }

  function edit(bucket: BucketView | null) {
    editing = bucket;
    adding = bucket === null;
    moving = null;
    confirmDelete = null;
    name = bucket?.name ?? "";
    target = bucket?.target ?? "";
    notes = bucket?.notes ?? "";
    locked = bucket?.locked ?? false;
    whenShort = bucket?.whenShort ?? "";
    coverBucketId = bucket?.coverBucketId ?? "";
    accountId = bucket?.accountId ?? (homes.length === 1 ? homes[0].id : "");
    error = "";
  }

  function start(bucket: BucketView, mode: "add" | "spend" | "set" | "move") {
    moving = { bucket, mode };
    editing = null;
    adding = false;
    confirmDelete = null;
    amount = mode === "set" ? bucket.cash : "";
    label = "";
    toBucket = "";
    spendHow = bucket.whenShort;
    spendFrom = bucket.coverBucketId;
    error = "";
  }

  /// What a spend takes beyond what its bucket holds, in cents.
  const shortCents = $derived.by(() => {
    if (moving?.mode !== "spend") return 0;
    const asked = Math.round(Math.abs(Number(amount) || 0) * 100);
    const held = Math.max(0, Math.round(Number(moving.bucket.cash) * 100));
    return Math.max(0, asked - held);
  });

  async function run(action: () => Promise<unknown>) {
    busy = true;
    error = "";
    try {
      await action();
      moving = null;
      editing = null;
      adding = false;
      confirmDelete = null;
      amount = "";
      label = "";
      onchanged();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function saveBucket() {
    run(() =>
      ledger.apply({
        op: "set",
        kind: "bucket",
        id: editing?.id ?? "",
        record: {
          name: name.trim(),
          targetAmount: target.trim() === "" ? null : target.trim(),
          notes: notes.trim(),
          locked,
          whenShort: whenShort === "bucket" && !coverBucketId ? "" : whenShort,
          coverBucketId: whenShort === "bucket" ? coverBucketId : "",
          linkedAccountId: accountId,
        },
      }),
    );
  }

  function applyMoney() {
    const bucket = moving!.bucket;
    const value = amount.trim();
    if (!value) return;

    switch (moving!.mode) {
      case "add":
        return run(() =>
          ledger.apply({
            op: "bucket-adjust",
            adjustments: [{ id: bucket.id, delta: value }],
            label: label.trim() || "Added",
          }),
        );
      case "spend":
        return run(() =>
          ledger.apply({
            op: "bucket-spend",
            id: bucket.id,
            amount: value.replace(/^-/, ""),
            label: label.trim(),
            ...(shortCents > 0 && spendHow
              ? { cover: { how: spendHow, fromBucketId: spendHow === "bucket" ? spendFrom : "" } }
              : {}),
          }),
        );
      case "set":
        return run(() => ledger.apply({ op: "bucket-total", id: bucket.id, amount: value }));
      case "move":
        return run(() =>
          ledger.apply({ op: "bucket-move", fromId: bucket.id, toId: toBucket, amount: value }),
        );
    }
  }

  const verb = $derived(
    moving?.mode === "add"
      ? "Add to"
      : moving?.mode === "spend"
        ? "Spend from"
        : moving?.mode === "set"
          ? "Set the balance of"
          : "Move out of",
  );
</script>

<section class="tiles">
  <article class="tile">
    <div class="tile-label">Saved</div>
    <div class="tile-figure pos">{money(totals.total)}</div>
    <div class="tile-note">across {buckets.length} buckets</div>
  </article>
  <article class="tile">
    <div class="tile-label">Cash</div>
    <div class="tile-figure">{money(totals.cash)}</div>
    <div class="tile-note">sitting in the buckets</div>
  </article>
  <article class="tile">
    <div class="tile-label">Invested</div>
    <div class="tile-figure">{money(totals.invested)}</div>
    <div class="tile-note">held in a bucket's name</div>
  </article>
  <article class="tile">
    <div class="tile-label">Funded</div>
    <div class="tile-figure">{money(totals.funded)}</div>
    <div class="tile-note">a month from the budget</div>
  </article>
</section>

{#if paydays.length > 0}
  <div class="paydays">
    <span class="muted">Payday, one paycheck each:</span>
    {#each paydays as day (day.owner)}
      <span class="payday">
        <button
          onclick={() => payday(day, false)}
          disabled={busy}
          title="Add {money(day.total)} across the {day.adjustments.length} buckets {day.owner} funds, and into the accounts they're kept in"
        >
          Add all · {day.owner} {money(day.total)}
        </button>
        <button
          class="bare"
          onclick={() => payday(day, true)}
          disabled={busy}
          title="Take {day.owner}'s payday back out of those buckets">Undo</button
        >
      </span>
    {/each}
  </div>
{/if}

<div class="section-head">
  <h2>{buckets.length} buckets</h2>
  <div class="controls">
    <div class="toggle">
      <button class:on={view === "cards"} onclick={() => (view = keepLayout("buckets", "cards"))}>Cards</button>
      <button class:on={view === "table"} onclick={() => (view = keepLayout("buckets", "table"))}>Table</button>
    </div>
    {#if grouped.length > 1}
      <button onclick={foldAll} title={allFolded ? "Show every account's buckets" : "Show only each account's total"}>
        {allFolded ? "Expand all" : "Collapse all"}
      </button>
    {/if}
    <button onclick={() => edit(null)} disabled={busy}>+ Bucket</button>
  </div>
</div>

{#if error && !open}<p class="error">{error}</p>{/if}

{#if unlinked.length > 0}
  <div class="warn-box link-all">
    <p>
      {unlinked.length === buckets.length ? "No bucket says" : `${unlinked.length} bucket${unlinked.length === 1 ? " doesn't say" : "s don't say"}`}
      which account its money is in, so spending from {unlinked.length === 1 ? "it" : "them"} changes
      no account. Choose where they're kept; any one can be changed later with Edit.
    </p>
    <div class="actions">
      <select bind:value={linkTo} aria-label="Account for the buckets">
        <option value="" disabled>Choose an account</option>
        {#each homes as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
      </select>
      <button onclick={linkUnlinked} disabled={busy || !linkTo}>
        Keep {unlinked.length === 1 ? "it" : `all ${unlinked.length}`} there
      </button>
    </div>
  </div>
{/if}

{#if adding || editing}
  <Modal onclose={close}>
  {#if error}<p class="error">{error}</p>{/if}
  <form class="panel" onsubmit={(e) => { e.preventDefault(); saveBucket(); }}>
    <h3>{editing ? `Edit ${editing.name}` : "Add a bucket"}</h3>
    <label class="field"><span>Name</span><input bind:value={name} required /></label>
    <label class="field">
      <span>Kept in</span>
      <select bind:value={accountId} required>
        <option value="" disabled>Choose the account its money is in</option>
        {#each homes as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
      </select>
    </label>
    <label class="field">
      <span>Target</span>
      <input bind:value={target} inputmode="decimal" placeholder="optional" />
    </label>
    <label class="field">
      <span>Notes</span><input bind:value={notes} placeholder="optional" />
    </label>
    <label class="field check">
      <input type="checkbox" bind:checked={locked} />
      <span>Locked — funds cannot be moved out of this bucket</span>
    </label>
    <label class="field">
      <span>When a statement or a spend needs more than it holds</span>
      <select bind:value={whenShort}>
        <option value="">Ask when settling</option>
        <option value="bucket">Take the rest from another bucket</option>
        <option value="everyday">Charge the rest to everyday spending</option>
        <option value="negative">Let it go below zero</option>
      </select>
    </label>
    {#if whenShort === "bucket"}
      <label class="field">
        <span>The rest comes from</span>
        <select bind:value={coverBucketId}>
          <option value="" disabled>Choose a bucket</option>
          {#each ordered.filter((b) => b.id !== editing?.id && !b.locked) as other (other.id)}
            <option value={other.id}>{other.name}</option>
          {/each}
        </select>
      </label>
    {/if}
    <div class="actions">
      <button type="submit" disabled={busy}>{busy ? "Saving…" : "Save"}</button>
      <button type="button" class="bare" onclick={close}>Cancel</button>
    </div>
  </form>
  </Modal>
{/if}

{#if moving}
  <Modal onclose={close}>
  {#if error}<p class="error">{error}</p>{/if}
  <form class="panel" onsubmit={(e) => { e.preventDefault(); applyMoney(); }}>
    <h3>{verb} {moving.bucket.name}</h3>
    <label class="field">
      <span>Amount</span>
      <input bind:value={amount} inputmode="decimal" required />
    </label>
    {#if moving.mode === "move"}
      <label class="field">
        <span>Into</span>
        <select bind:value={toBucket} required>
          <option value="" disabled>Choose a bucket</option>
          {#each ordered.filter((b) => b.id !== moving!.bucket.id) as other (other.id)}
            <option value={other.id}>{other.name}</option>
          {/each}
        </select>
      </label>
    {:else if moving.mode !== "set"}
      <label class="field">
        <span>What for</span>
        <input bind:value={label} placeholder="optional" />
      </label>
    {/if}
    {#if moving.mode === "spend" && shortCents > 0}
      <label class="field">
        <span>{moving.bucket.name} holds {money(moving.bucket.cash)}; the other {money((shortCents / 100).toFixed(2))}</span>
        <select bind:value={spendHow} required>
          <option value="" disabled>Choose where it comes from</option>
          <option value="bucket">Comes from another bucket</option>
          <option value="everyday">Was paid from everyday money</option>
          <option value="negative">Leaves this bucket below zero</option>
        </select>
      </label>
      {#if spendHow === "bucket"}
        <label class="field">
          <span>From</span>
          <select bind:value={spendFrom} required>
            <option value="" disabled>Choose a bucket</option>
            {#each ordered.filter((b) => b.id !== moving!.bucket.id && !b.locked) as other (other.id)}
              <option value={other.id}>{other.name} · {money(other.cash)}</option>
            {/each}
          </select>
        </label>
      {/if}
    {/if}
    {#if moving.mode === "spend"}
      <p class="note" class:warn-text={!moving.bucket.accountId}>
        {#if moving.bucket.accountId}
          {moving.bucket.accountName} follows its buckets down.
        {:else}
          {moving.bucket.name} doesn't say which account it's kept in, so no account changes. Choose
          one with Edit.
        {/if}
      </p>
    {:else if moving.mode === "move" && toBucket}
      {@const into = buckets.find((b) => b.id === toBucket)}
      {#if into && moving.bucket.accountId && into.accountId && into.accountId !== moving.bucket.accountId}
        <p class="note">
          {moving.bucket.accountName} and {into.accountName} follow their buckets, so the money moves between them too.
        </p>
      {/if}
    {/if}
    <div class="actions">
      <button type="submit" disabled={busy}>{busy ? "Working…" : "Confirm"}</button>
      <button type="button" class="bare" onclick={close}>Cancel</button>
    </div>
  </form>
  </Modal>
{/if}

{#if confirmDelete}
  <Modal onclose={close}>
  {#if error}<p class="error">{error}</p>{/if}
  <div class="warn-box">
    {#if Number(confirmDelete.cash) > 0}
      <p>
        Delete <strong>{confirmDelete.name}</strong>? It holds {money(confirmDelete.cash)}, which
        moves to another bucket first.
      </p>
      <label class="field">
        <span>Move {money(confirmDelete.cash)} to</span>
        <select bind:value={deleteTo}>
          <option value="" disabled>Choose a bucket</option>
          {#each heirs as b (b.id)}
            <option value={b.id}>{b.name}{b.accountName ? ` (${b.accountName})` : ""}</option>
          {/each}
        </select>
      </label>
      {#if heir && heir.accountId !== confirmDelete.accountId}
        <p class="note">
          {heir.name} is kept in {heir.accountName || "no account"}, so the money moves from
          {confirmDelete.accountName || "no account"} to it as well.
        </p>
      {/if}
      {#if confirmDelete.locked}
        <p class="note">It is locked; deleting unlocks it to move the money out.</p>
      {/if}
    {:else}
      <p>Delete <strong>{confirmDelete.name}</strong>? It holds nothing, so no account changes.</p>
    {/if}
    <p>
      Goals and budget lines that fill it are left without a bucket, and settled statements that
      drew on it can no longer be undone.
    </p>
    <div class="actions">
      <button
        disabled={busy || (Number(confirmDelete.cash) > 0 && !deleteTo)}
        onclick={() => deleteBucket(confirmDelete!)}
      >
        {Number(confirmDelete.cash) > 0 ? "Move and delete" : "Delete"}
      </button>
      <button class="bare" onclick={close}>Keep it</button>
    </div>
  </div>
  </Modal>
{/if}

{#if showing}
  <BucketDetail
    bucket={showing}
    {holdings}
    {budget}
    {goals}
    {reconciliations}
    canMove={!showing.locked && buckets.length > 1}
    cannotDelete={cannotDelete(showing)}
    {busy}
    onaction={(mode) => start(showing!, mode)}
    onedit={() => edit(showing)}
    ondelete={() => remove(showing!)}
    onclose={() => (showingId = null)}
  />
{/if}

{#each grouped as group (group.key)}
  <button
    class="group-head fold"
    onclick={() => fold(group.key)}
    aria-expanded={!collapsed.has(group.key)}
    title={collapsed.has(group.key) ? "Show these buckets" : "Hide these buckets"}
  >
    <span class="chevron">{collapsed.has(group.key) ? "▸" : "▾"}</span>
    <span class="pill" class:green={!!group.key} class:amber={!group.key}>{group.name}</span>
    <span class="group-count">
      {group.items.length} bucket{group.items.length === 1 ? "" : "s"}
    </span>
    <span class="group-total" class:neg={group.total.startsWith("-")}>{money(group.total)}</span>
  </button>

  {#if collapsed.has(group.key)}
    <!-- hidden: the heading and its total only -->
  {:else if view === "cards"}
    <div class="cards">
      {#each group.items as bucket (bucket.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <article class="card openable" onclick={(e) => reveal(e, bucket)}>
          <div class="card-top">
            {#if bucket.locked}<span class="pill muted">locked</span>{/if}
            {#if bucket.target}<span class="card-where">of {money(bucket.target)}</span>{/if}
          </div>
          <button class="reveal card-name" onclick={() => (showingId = bucket.id)} title="Show {bucket.name} in detail">
            {bucket.name}
          </button>
          <div class="card-figure" class:pos={!bucket.total.startsWith("-")} class:neg={bucket.total.startsWith("-")}>{money(bucket.total)}</div>
          {#if bucket.progress !== null && bucket.target}
            <span class="bar" title="{bucket.progress.toFixed(0)}% of {money(bucket.target)}">
              <span class="fill" style:width="{Math.min(bucket.progress, 100)}%"></span>
            </span>
          {/if}
          {#if bucket.committed !== "0.00"}
            <div class="card-note" class:warn-text={bucket.committedShort !== null}>
              {money(bucket.committed)} on open statements{#if bucket.committedShort !== null}
                · {money(bucket.committedShort)} short{/if}
            </div>
          {/if}
          <div class="card-note">
            cash {money(bucket.cash)}
            {#if bucket.invested !== "0.00"} · invested {money(bucket.invested)}{/if}
            {#if bucket.fundedBy.length > 0} · {money(bucket.fundedMonthly)}/mo{/if}
          </div>
          <div class="card-actions">
            <button class="bare" onclick={() => start(bucket, "add")} disabled={busy} title="Add">
              +
            </button>
            <button
              class="bare"
              onclick={() => start(bucket, "spend")}
              disabled={busy}
              title="Spend">−</button
            >
            <button
              class="bare"
              onclick={() => start(bucket, "move")}
              disabled={busy || bucket.locked || buckets.length < 2}
              title={bucket.locked ? "This bucket is locked" : "Move"}>→</button
            >
            <button
              class="bare"
              onclick={() => start(bucket, "set")}
              disabled={busy}
              title="Set balance">=</button
            >
            <button class="bare" onclick={() => edit(bucket)} disabled={busy}>Edit</button>
            <button
              class="bare danger"
              onclick={() => remove(bucket)}
              disabled={busy || cannotDelete(bucket) !== ""}
              title={cannotDelete(bucket) || "Delete"}>×</button
            >
          </div>
        </article>
      {/each}
    </div>
  {:else}
    <ul class="rows">
      {#each group.items as bucket (bucket.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <li class="row openable" onclick={(e) => reveal(e, bucket)}>
          <div class="row-main">
            <div class="head">
              <button class="reveal row-name" onclick={() => (showingId = bucket.id)} title="Show {bucket.name} in detail">
                {bucket.name}
              </button>
              {#if bucket.locked}<span class="pill muted">locked</span>{/if}
              {#if bucket.progress !== null && bucket.target}
                <span class="bar" title="{bucket.progress.toFixed(0)}% of {money(bucket.target)}">
                  <span class="fill" style:width="{Math.min(bucket.progress, 100)}%"></span>
                </span>
              {/if}
            </div>
            <div class="row-meta">
              cash {money(bucket.cash)}
              {#if bucket.invested !== "0.00"} · invested {money(bucket.invested)}{/if}
              {#if bucket.contributions !== "0.00"} · contributions {money(bucket.contributions)}{/if}
              {#if bucket.target} · of {money(bucket.target)}{/if}
              {#if bucket.fundedBy.length > 0}
                · {money(bucket.fundedMonthly)}/mo from {bucket.fundedBy.length} line{bucket
                  .fundedBy.length === 1
                  ? ""
                  : "s"}
              {/if}
            </div>
          </div>

          <span class="row-amount" class:pos={!bucket.total.startsWith("-")} class:neg={bucket.total.startsWith("-")}>{money(bucket.total)}</span>

          <div class="row-actions">
            <button class="bare" onclick={() => start(bucket, "add")} disabled={busy} title="Add">
              +
            </button>
            <button class="bare" onclick={() => start(bucket, "spend")} disabled={busy} title="Spend">
              −
            </button>
            <button
              class="bare"
              onclick={() => start(bucket, "move")}
              disabled={busy || bucket.locked || buckets.length < 2}
              title={bucket.locked ? "This bucket is locked" : "Move"}>→</button
            >
            <button
              class="bare"
              onclick={() => start(bucket, "set")}
              disabled={busy}
              title="Set balance">=</button
            >
            <button class="bare" onclick={() => edit(bucket)} disabled={busy}>Edit</button>
            <button
              class="bare danger"
              onclick={() => remove(bucket)}
              disabled={busy || cannotDelete(bucket) !== ""}
              title={cannotDelete(bucket) || "Delete"}>×</button
            >
          </div>
        </li>
      {/each}
    </ul>
  {/if}
{:else}
  <p class="empty">No savings buckets yet.</p>
{/each}

<style>
  .openable {
    cursor: pointer;
  }
  .card.openable:hover {
    border-color: color-mix(in srgb, var(--text) 25%, var(--hairline));
  }
  .reveal {
    border: none;
    background: none;
    padding: 0;
    font: inherit;
    font-weight: 600;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .reveal:hover {
    text-decoration: underline;
    background: none;
  }
  .link-all .actions select {
    max-width: 16rem;
  }
  .controls {
    display: flex;
    gap: 0.6rem;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
  }
  .bar {
    display: inline-block;
    width: 6rem;
    height: 3px;
    border-radius: calc(2px * var(--round, 1));
    background: var(--hairline);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--positive);
  }
  .paydays {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 0.9rem;
    margin: 0.75rem 0 0.25rem;
  }
  .payday {
    display: inline-flex;
    gap: 0.15rem;
  }
</style>
