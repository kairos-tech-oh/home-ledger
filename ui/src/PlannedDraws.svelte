<script lang="ts">
  import {
    drawIntervals,
    ledger,
    money,
    type AccountView,
    type BudgetView,
    type PlannedDrawView,
  } from "./ledger";

  let {
    line,
    accounts,
    onchanged,
  }: {
    line: BudgetView;
    accounts: AccountView[];
    onchanged: () => void;
  } = $props();

  let editing = $state<PlannedDrawView | null>(null);
  let adding = $state(false);
  let confirmDelete = $state<PlannedDrawView | null>(null);
  let busy = $state(false);
  let error = $state("");

  let name = $state("");
  let amount = $state("");
  let recurring = $state(true);
  let drawDate = $state("");
  let interval = $state("monthly");
  let endDate = $state("");
  let accountId = $state("");
  let notes = $state("");

  function open(draw: PlannedDrawView | null) {
    editing = draw;
    adding = draw === null;
    confirmDelete = null;
    name = draw?.name ?? "";
    amount = draw?.amount ?? "";
    recurring = draw?.recurring ?? true;
    drawDate = draw?.drawDate ?? "";
    interval = draw?.interval || "monthly";
    endDate = draw?.endDate ?? "";
    accountId = draw ? draw.accountId : line.accountId;
    notes = draw?.notes ?? "";
    error = "";
  }

  function close() {
    editing = null;
    adding = false;
    confirmDelete = null;
    error = "";
  }

  async function run(action: () => Promise<unknown>) {
    busy = true;
    error = "";
    try {
      await action();
      close();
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
        op: "draw-set",
        budgetId: line.id,
        id: editing?.id ?? "",
        record: {
          name: name.trim(),
          amount: amount.trim() || "0",
          recurring,
          drawDate,
          interval: recurring ? interval : "",
          endDate: recurring ? endDate : "",
          accountId,
          notes: notes.trim(),
        },
      }),
    );
  }

  function remove(draw: PlannedDrawView) {
    run(() => ledger.apply({ op: "draw-delete", budgetId: line.id, id: draw.id }));
  }
</script>

<div class="panel draws">
  <h3>Planned draws · {line.name}</h3>
  <p class="note">
    The bills, premiums and subscriptions this line pays for.
    {#if line.bucketName}
      Plans → Planning takes each one out of <strong>{line.bucketName}</strong> when it falls due.
    {:else}
      This line feeds no bucket, so Planning has nowhere to take them from. Choose one under
      Edit → Feeds bucket.
    {/if}
  </p>

  {#if error}<p class="error">{error}</p>{/if}

  {#if adding || editing}
    <form onsubmit={(e) => { e.preventDefault(); save(); }}>
      <h4>{editing ? `Edit ${editing.name}` : "Add a planned draw"}</h4>
      <label class="field"><span>Name</span><input bind:value={name} required placeholder="Car insurance" /></label>
      <label class="field">
        <span>Amount</span>
        <input bind:value={amount} inputmode="decimal" required placeholder="600" />
      </label>
      <div class="field">
        <span>Repeats</span>
        <div class="toggle">
          <button type="button" class:on={!recurring} onclick={() => (recurring = false)}>One-time</button>
          <button type="button" class:on={recurring} onclick={() => (recurring = true)}>Recurring</button>
        </div>
      </div>
      <label class="field">
        <span>{recurring ? "Next due" : "Due"}</span>
        <input type="date" bind:value={drawDate} required />
      </label>
      {#if recurring}
        <label class="field">
          <span>How often</span>
          <select bind:value={interval}>
            {#each drawIntervals as i (i.value)}<option value={i.value}>{i.label}</option>{/each}
          </select>
        </label>
        <label class="field">
          <span>Ends (optional)</span>
          <input type="date" bind:value={endDate} min={drawDate || undefined} />
        </label>
      {/if}
      <label class="field">
        <span>Drawn from</span>
        <select bind:value={accountId}>
          <option value="">No account</option>
          {#each accounts as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
        </select>
      </label>
      <label class="field"><span>Notes</span><input bind:value={notes} placeholder="optional" /></label>
      <div class="actions">
        <button type="submit" disabled={busy}>{busy ? "Saving…" : "Save"}</button>
        <button type="button" class="bare" onclick={close}>Cancel</button>
      </div>
    </form>
  {:else}
    {#if line.planned.length > 0}
      <ul class="rows">
        {#each line.planned as draw (draw.id)}
          <li class="row">
            <div class="row-main">
              <div class="row-name">{draw.name}</div>
              <div class="row-meta">
                {draw.schedule}{draw.accountName ? ` · from ${draw.accountName}` : ""}
              </div>
            </div>
            <span class="row-amount">
              {money(draw.amount)}
              {#if draw.recurring}<span class="muted per">{money(draw.monthly)} a month</span>{/if}
            </span>
            <div class="row-actions">
              {#if confirmDelete?.id === draw.id}
                <button class="bare danger" disabled={busy} onclick={() => remove(draw)}>Delete</button>
                <button class="bare" onclick={() => (confirmDelete = null)}>Keep</button>
              {:else}
                <button class="bare" onclick={() => open(draw)} disabled={busy}>Edit</button>
                <button
                  class="bare danger"
                  onclick={() => (confirmDelete = draw)}
                  disabled={busy}
                  title="Delete">×</button
                >
              {/if}
            </div>
          </li>
        {/each}
      </ul>
      <p class="note">
        Together they come to {money(line.drawsMonthly)} a month, against
        {money(line.monthlyAmount)} budgeted.
      </p>
    {:else}
      <p class="empty">No planned draws yet.</p>
    {/if}
    <div class="actions">
      <button onclick={() => open(null)} disabled={busy}>Add a planned draw</button>
    </div>
  {/if}
</div>

<style>
  /* Never wider than the dialog, whatever a name or schedule runs to. */
  .draws {
    grid-template-columns: minmax(0, 1fr);
  }
  /* Spaced as every other form is, which are panels themselves. */
  form {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: calc(0.45rem * var(--density, 1));
  }
  h4 {
    margin: 0.4rem 0 0;
  }
  form .actions {
    margin-top: 0.3rem;
  }
  /* The one place a draw's whole schedule is shown, so it wraps. */
  .row-meta {
    white-space: normal;
  }
  .row-amount {
    text-align: right;
  }
  .per {
    display: block;
    font-size: 0.7rem;
    font-weight: 400;
  }
</style>
