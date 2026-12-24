<script lang="ts">
  import { keepLayout, layoutOf, type Layout } from "./layout";
  import Modal from "./Modal.svelte";
  import {
    frequencies,
    frequencyLabel,
    ledger,
    paychecksPerYear,
    money,
    type AccountView,
    type EarnerView,
    type IncomeView,
  } from "./ledger";
  import type { Overview } from "./lib";

  let {
    income,
    accounts,
    earners,
    split = [],
    splitInUse = false,
    overview,
    onchanged,
  }: {
    income: IncomeView[];
    accounts: AccountView[];
    earners: EarnerView[];
    split?: { owner: string; percent: string }[];
    splitInUse?: boolean;
    overview: Overview | null;
    onchanged: () => void;
  } = $props();

  // How the household's costs are split between earners: by income, or by
  // shares chosen here. Edited in a pop-up; each earner starts on the share
  // already chosen, or else on what they earn.
  let splitting = $state(false);
  let splitMode = $state<"income" | "custom">("income");
  let shares = $state<{ owner: string; percent: string }[]>([]);
  const splitSum = $derived(shares.reduce((t, s) => t + (Number(s.percent) || 0), 0));
  const splitReady = $derived(splitMode === "income" || Math.abs(splitSum - 100) < 0.005);
  // A split was chosen but no longer names everyone who earns.
  const splitStale = $derived(split.length > 0 && !splitInUse);

  function editSplit() {
    splitMode = splitInUse ? "custom" : "income";
    shares = earners.map((e) => {
      const chosen = split.find((s) => s.owner === e.owner);
      return {
        owner: e.owner,
        percent: (chosen ? Number(chosen.percent) : e.incomePercent).toFixed(2),
      };
    });
    // Rounding each to two places can leave the total a cent off 100.
    const off = 100 - shares.reduce((t, s) => t + Number(s.percent), 0);
    if (shares.length > 0 && Math.abs(off) > 0 && Math.abs(off) < 0.05)
      shares[0].percent = (Number(shares[0].percent) + off).toFixed(2);
    splitting = true;
    error = "";
  }

  function saveSplit() {
    run(async () => {
      try {
        await ledger.apply({
          op: "income-split-set",
          shares:
            splitMode === "income"
              ? []
              : shares.map((s) => ({ owner: s.owner, percent: s.percent.trim() || "0" })),
        });
      } catch (e) {
        // Choosing what is already stored changes nothing; that is fine here.
        if (!String(e).includes("already the split")) throw e;
      }
      splitting = false;
    });
  }


  let editing = $state<IncomeView | null>(null);
  let adding = $state(false);
  let busy = $state(false);
  let error = $state("");
  let confirmDelete = $state<IncomeView | null>(null);
  let view = $state<Layout>(layoutOf("income", "table"));

  const open = $derived(adding || editing !== null || confirmDelete !== null || splitting);

  function close() {
    splitting = false;
    editing = null;
    adding = false;
    confirmDelete = null;
    error = "";
  }
  const annual = $derived(
    overview ? (Number(overview.monthlyIncome) * 12).toFixed(2) : null,
  );

  let name = $state("");
  let owner = $state("");
  let monthly = $state("");
  let frequency = $state("biweekly");
  // Most people know their paycheck rather than a monthly average, and every
  // two weeks is 26 paychecks a year, not 24; so the amount is typed per
  // paycheck by default and the monthly total worked out from it.
  let perPaycheck = $state("");
  let entry = $state<"paycheck" | "month">("paycheck");

  // What the stream had when opened, so saving it unchanged keeps its monthly
  // total to the cent rather than rebuilding it from a rounded paycheck.
  let was = { monthly: "", paycheck: "", frequency: "" };

  const workedOut = $derived.by(() => {
    const typed = Number((entry === "paycheck" ? perPaycheck : monthly).trim());
    if (!Number.isFinite(typed)) return null;
    if (entry === "paycheck" && frequency === was.frequency && perPaycheck.trim() === was.paycheck)
      return { monthly: was.monthly, paycheck: was.paycheck };
    const perYear = paychecksPerYear(frequency);
    return entry === "paycheck"
      ? { monthly: ((typed * perYear) / 12).toFixed(2), paycheck: typed.toFixed(2) }
      : { monthly: typed.toFixed(2), paycheck: ((typed * 12) / perYear).toFixed(2) };
  });
  let accountId = $state("");
  let notes = $state("");
  let payDate = $state("");

  function edit(stream: IncomeView | null) {
    editing = stream;
    adding = stream === null;
    name = stream?.name ?? "";
    owner = stream?.owner ?? "";
    monthly = stream?.monthlyTotal ?? "";
    frequency = stream?.frequency ?? "biweekly";
    perPaycheck = stream?.perPaycheck ?? "";
    entry = "paycheck";
    was = {
      monthly: stream?.monthlyTotal ?? "",
      paycheck: stream?.perPaycheck ?? "",
      frequency: stream?.frequency ?? "",
    };
    accountId = stream?.accountId ?? "";
    notes = stream?.notes ?? "";
    payDate = stream?.payDate ?? "";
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
        kind: "income",
        id: editing?.id ?? "",
        record: {
          name: name.trim(),
          owner: owner.trim(),
          monthlyTotal: workedOut?.monthly ?? "0",
          frequency,
          accountId,
          notes: notes.trim(),
          payDate,
        },
      }),
    );
  }
</script>

{#if overview}
  <section class="tiles">
    <article class="tile">
      <div class="tile-label">Monthly</div>
      <div class="tile-figure pos">{money(overview.monthlyIncome)}</div>
      <div class="tile-note">across {income.length} stream{income.length === 1 ? "" : "s"}</div>
    </article>
    <article class="tile">
      <div class="tile-label">Annual</div>
      <div class="tile-figure">{money(annual)}</div>
      <div class="tile-note">twelve times the monthly</div>
    </article>
    {#each earners.slice(0, 2) as earner (earner.owner)}
      <article class="tile">
        <div class="tile-label">{earner.owner}</div>
        <div class="tile-figure">{money(earner.monthly)}</div>
        <div class="tile-note">
          {earner.incomePercent.toFixed(1)}% of income · {earner.paychecksPerMonth.toFixed(2)} paychecks
          a month
        </div>
      </article>
    {/each}
  </section>
{/if}

{#if earners.length > 1}
  <div class="split">
    <span class="muted">Costs are split</span>
    <span>{splitInUse ? "as chosen" : "by income"}:</span>
    {#each earners as earner (earner.owner)}
      <span class="share">
        {earner.owner} <strong>{earner.percent.toFixed(1)}%</strong>
        {#if splitInUse}<span class="muted">(earns {earner.incomePercent.toFixed(1)}%)</span>{/if}
      </span>
    {/each}
    <button class="bare" onclick={editSplit} disabled={busy}>Change split</button>
  </div>
  {#if splitStale}
    <p class="warn-text note">
      The split you chose doesn't name everyone who earns now, so costs follow income until it is
      chosen again.
    </p>
  {/if}
{/if}

{#if splitting}
  <Modal onclose={close}>
    {#if error}<p class="error">{error}</p>{/if}
    <form class="panel" onsubmit={(e) => { e.preventDefault(); saveSplit(); }}>
      <h3>Split the household's costs</h3>
      <p class="note">
        Each earner's share of every budget line, and of what goes into each bucket on their payday.
      </p>
      <label class="field check">
        <input type="radio" bind:group={splitMode} value="income" />
        <span>By income — each pays in proportion to what they earn</span>
      </label>
      <label class="field check">
        <input type="radio" bind:group={splitMode} value="custom" />
        <span>Custom — choose each earner's share</span>
      </label>
      {#if splitMode === "custom"}
        {#each shares as share (share.owner)}
          <label class="field">
            <span>{share.owner}, %</span>
            <input bind:value={share.percent} inputmode="decimal" required />
          </label>
        {/each}
        <p class="note" class:neg={!splitReady}>
          {splitSum.toFixed(2)}% of 100%{splitReady ? "" : " — the shares must add up to 100%"}
        </p>
      {/if}
      <div class="actions">
        <button type="submit" disabled={busy || !splitReady}>{busy ? "Saving…" : "Save"}</button>
        <button type="button" class="bare" onclick={close}>Cancel</button>
      </div>
    </form>
  </Modal>
{/if}

<div class="section-head">
  <h2>{income.length} streams</h2>
  <div class="controls">
    <div class="toggle">
      <button class:on={view === "cards"} onclick={() => (view = keepLayout("income", "cards"))}>Cards</button>
      <button class:on={view === "table"} onclick={() => (view = keepLayout("income", "table"))}>Table</button>
    </div>
    {#if !open}
      <button onclick={() => edit(null)} disabled={busy}>+ Stream</button>
    {/if}
  </div>
</div>

<p class="note">
  Earners come from who the streams name, and every budget line splits in these
  proportions.
</p>

{#if error && !open}<p class="error">{error}</p>{/if}

{#if adding || editing}
  <Modal onclose={close}>
  {#if error}<p class="error">{error}</p>{/if}
  <form class="panel" onsubmit={(e) => { e.preventDefault(); save(); }}>
    <h3>{editing ? `Edit ${editing.name}` : "Add an income stream"}</h3>
    <label class="field"><span>Name</span><input bind:value={name} required /></label>
    <label class="field">
      <span>Who earns it</span>
      <input bind:value={owner} placeholder="leave blank for unassigned" />
    </label>
    <label class="field">
      <span>Paid</span>
      <select bind:value={frequency}>
        {#each frequencies as option (option.value)}
          <option value={option.value}>{option.label}</option>
        {/each}
      </select>
    </label>
    <div class="entry toggle">
      <button type="button" class:on={entry === "paycheck"} onclick={() => {
        if (workedOut) perPaycheck = workedOut.paycheck;
        entry = "paycheck";
      }}>Per paycheck</button>
      <button type="button" class:on={entry === "month"} onclick={() => {
        if (workedOut) monthly = workedOut.monthly;
        entry = "month";
      }}>A month</button>
    </div>
    {#if entry === "paycheck"}
      <label class="field">
        <span>Each paycheck</span>
        <input bind:value={perPaycheck} inputmode="decimal" required />
      </label>
    {:else}
      <label class="field">
        <span>Monthly total</span>
        <input bind:value={monthly} inputmode="decimal" required />
      </label>
    {/if}
    {#if workedOut && Number(workedOut.monthly) > 0}
      <p class="note">
        {paychecksPerYear(frequency)} paycheck{paychecksPerYear(frequency) === 1 ? "" : "s"} a year:
        {money(workedOut.paycheck)} each is {money(workedOut.monthly)} a month on average.
      </p>
    {/if}
    <label class="field">
      <span>Into</span>
      <select bind:value={accountId}>
        <option value="">No account</option>
        {#each accounts as account (account.id)}
          <option value={account.id}>{account.name}</option>
        {/each}
      </select>
    </label>
    <label class="field">
      <span>A payday</span>
      <input type="date" bind:value={payDate} />
    </label>
    <p class="note">
      Any one payday, past or coming: the others follow from how often it is paid. It puts this
      stream's paychecks on the cash-flow calendar.
    </p>
    <label class="field">
      <span>Notes</span><input bind:value={notes} placeholder="optional" />
    </label>
    <div class="actions">
      <button type="submit" disabled={busy}>{busy ? "Saving…" : "Save"}</button>
      <button type="button" class="bare" onclick={close}>Cancel</button>
    </div>
  </form>
  </Modal>
{/if}

{#if confirmDelete}
  <Modal onclose={close}>
  {#if error}<p class="error">{error}</p>{/if}
  <div class="warn-box">
    <p class="confirm-text">
      Delete <strong>{confirmDelete.name}</strong>? Every earner share and budget split
      is worked out from income, so removing this changes them.
    </p>
    <div class="actions">
      <button
        disabled={busy}
        onclick={() =>
          run(() => ledger.apply({ op: "delete", kind: "income", id: confirmDelete!.id }))}
      >
        Delete
      </button>
      <button class="bare" onclick={close}>Keep it</button>
    </div>
  </div>
  </Modal>
{/if}

{#if view === "cards"}
  <div class="cards">
    {#each income as stream (stream.id)}
      <article class="card">
        <div class="card-top">
          <span class="pill blue">{stream.owner || "Unassigned"}</span>
          <span class="card-where">{frequencyLabel(stream.frequency)}</span>
        </div>
        <div class="card-name">{stream.name}</div>
        <div class="card-figure">{money(stream.monthlyTotal)}</div>
        <div class="card-note">
          {money(stream.perPaycheck)} per paycheck
          {#if stream.accountName} · into {stream.accountName}{/if}
        </div>
        <div class="card-actions">
          <button class="bare" onclick={() => edit(stream)} disabled={busy}>Edit</button>
          <button
            class="bare danger"
            onclick={() => (confirmDelete = stream)}
            disabled={busy}
            title="Delete">×</button
          >
        </div>
      </article>
    {:else}
      <p class="empty">No income streams yet.</p>
    {/each}
  </div>
{:else}
<ul class="rows">
  {#each income as stream (stream.id)}
    <li class="row">
      <div class="row-main">
        <div class="head">
          <span class="row-name">{stream.name}</span>
          <span class="pill blue">{stream.owner || "Unassigned"}</span>
        </div>
        <div class="row-meta">
          {frequencyLabel(stream.frequency)} · {money(stream.perPaycheck)} per paycheck
          {#if stream.accountName} · into {stream.accountName}{/if}
        </div>
      </div>
      <span class="row-amount">{money(stream.monthlyTotal)}</span>
      <div class="row-actions">
        <button class="bare" onclick={() => edit(stream)} disabled={busy}>Edit</button>
        <button
          class="bare danger"
          onclick={() => (confirmDelete = stream)}
          disabled={busy}
          title="Delete">×</button
        >
      </div>
    </li>
  {:else}
    <p class="empty">No income streams yet.</p>
  {/each}
</ul>
{/if}

<style>
  .entry {
    justify-self: start;
  }
  .split {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.4rem 0.9rem;
    margin: 0.75rem 0 0.25rem;
  }
  .share strong {
    font-variant-numeric: tabular-nums;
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
  .confirm-text {
    margin: 0 0 0.4rem;
  }
</style>
