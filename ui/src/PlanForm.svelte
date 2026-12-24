<script lang="ts">
  import { untrack } from "svelte";
  import { assetClasses, money, type RetirementView } from "./ledger";

  let {
    account,
    onsave,
    oncancel,
    busy = false,
  }: {
    account: RetirementView;
    onsave: (fields: Record<string, unknown>) => void;
    oncancel: () => void;
    busy?: boolean;
  } = $props();

  const was = untrack(() => account);
  let contribution = $state(was.contribution ?? "");
  let autoContribute = $state(was.autoContribute);
  let sleeves = $state(
    was.sleeves.map((s) => ({
      id: s.id,
      name: s.name,
      percent: s.percent,
      assetClass: s.assetClass,
      holdingId: s.holdingId,
    })),
  );

  // The job behind the account, each as typed; blank means none.
  let terms = $state({
    salary: was.salary ?? "",
    raisePercent: was.raisePercent ?? "",
    bonusPercent: was.bonusPercent ?? "",
    matchPercent: was.matchPercent ?? "",
    matchLimitPercent: was.matchLimitPercent ?? "",
    basePercent: was.basePercent ?? "",
    baseSalaryCap: was.baseSalaryCap ?? "",
    baseYearly: was.baseYearly ?? "",
  });

  // Only a hint while typing; the writer is what refuses over 100%.
  const spread = $derived(sleeves.reduce((t, s) => t + (Number(s.percent) || 0), 0));
  const buying = $derived(
    sleeves.filter((s) => s.holdingId).reduce((t, s) => t + (Number(s.percent) || 0), 0),
  );
  const unused = $derived(
    account.holdingChoices.filter((h) => !sleeves.some((s) => s.holdingId === h.id)),
  );

  // A first-year estimate as typed, so the figures can be checked before
  // saving; the projection itself is worked out by the ledger.
  const firstYear = $derived.by(() => {
    const n = (t: string) => Number(t) || 0;
    const salary = n(terms.salary);
    const yours = n(contribution) * 12;
    const matchable = terms.matchLimitPercent.trim() === "" || salary === 0
      ? yours
      : Math.min(yours, (salary * n(terms.matchLimitPercent)) / 100);
    const match = (matchable * n(terms.matchPercent)) / 100;
    const counted = terms.baseSalaryCap.trim() === "" ? salary : Math.min(salary, n(terms.baseSalaryCap));
    const base = (counted * n(terms.basePercent)) / 100 + n(terms.baseYearly);
    return { match, base, total: match + base };
  });

  const blankIsNone = (text: string) => (text.trim() === "" ? null : text.trim());

  function pick(sleeve: (typeof sleeves)[number]) {
    const chosen = account.holdingChoices.find((h) => h.id === sleeve.holdingId);
    if (chosen && !sleeve.name.trim()) sleeve.name = chosen.name;
  }

  /** A weight for every holding on the account that has none yet. */
  function addHoldings() {
    for (const h of unused)
      sleeves.push({ id: "", name: h.name, percent: "", assetClass: "", holdingId: h.id });
  }

  function submit() {
    onsave({
      monthlyContribution: blankIsNone(contribution),
      autoContribute,
      ...Object.fromEntries(Object.entries(terms).map(([k, v]) => [k, blankIsNone(v)])),
      sleeves: sleeves.map((s) => ({ ...s, name: s.name.trim(), percent: s.percent.trim() })),
    });
  }
</script>

<form class="panel" onsubmit={(e) => { e.preventDefault(); submit(); }}>
  <h3>Plan for {account.name}</h3>

  <label class="field">
    <span>Contribution a month</span>
    <input bind:value={contribution} inputmode="decimal" placeholder="leave blank for none" />
  </label>
  <label class="field check">
    <input type="checkbox" bind:checked={autoContribute} />
    <span>
      Top up automatically — add the contribution, and what the employer adds, for each month
      that goes by
    </span>
  </label>
  {#if Number(account.fromBudget) > 0}
    <p class="note">
      {account.name} also gets {money(account.fromBudget)} a month through the budget. Leave that out
      of the figure above, or it is counted twice.
    </p>
  {/if}

  <fieldset class="terms">
    <legend>Pay and what the employer adds <span class="muted">(optional)</span></legend>
    <p class="note">
      The projection grows your pay and contribution by the raise each year, and adds the bonus and
      the employer's share.
    </p>

    <h4>Your pay</h4>
    <div class="grid">
      <label class="stack">
        <span>Salary a year, $</span>
        <input bind:value={terms.salary} inputmode="decimal" placeholder="before tax" />
      </label>
      <label class="stack">
        <span>Raise each year, %</span>
        <input bind:value={terms.raisePercent} inputmode="decimal" placeholder="e.g. 3" />
      </label>
      <label class="stack">
        <span>Bonus a year, % of salary</span>
        <input bind:value={terms.bonusPercent} inputmode="decimal" placeholder="e.g. 10" />
      </label>
    </div>

    <h4>Employer match</h4>
    <p class="note">For each dollar you put in, the employer adds a share, up to a part of your salary.</p>
    <div class="grid">
      <label class="stack">
        <span>Matches, % of what you put in</span>
        <input bind:value={terms.matchPercent} inputmode="decimal" placeholder="e.g. 100" />
      </label>
      <label class="stack">
        <span>On up to, % of salary</span>
        <input bind:value={terms.matchLimitPercent} inputmode="decimal" placeholder="e.g. 5" />
      </label>
    </div>

    <h4>Employer contribution</h4>
    <p class="note">Paid whether or not you put anything in.</p>
    <div class="grid">
      <label class="stack">
        <span>Adds, % of salary</span>
        <input bind:value={terms.basePercent} inputmode="decimal" placeholder="e.g. 3" />
      </label>
      <label class="stack">
        <span>Counting salary up to, $</span>
        <input bind:value={terms.baseSalaryCap} inputmode="decimal" placeholder="no limit" />
      </label>
      <label class="stack">
        <span>Plus a fixed sum a year, $</span>
        <input bind:value={terms.baseYearly} inputmode="decimal" placeholder="none" />
      </label>
    </div>

    {#if firstYear.total > 0}
      <p class="sum">
        In the first year the employer adds about <strong>{money(firstYear.total.toFixed(2))}</strong>:
        {money(firstYear.match.toFixed(2))} match and {money(firstYear.base.toFixed(2))} contribution,
        before any bonus.
      </p>
    {/if}
  </fieldset>

  <div class="weights-head">
    <span class="muted">Target weights</span>
    <span class:neg={spread > 100} class="muted">{spread.toFixed(2)}%</span>
    <button
      type="button"
      class="bare"
      onclick={() => sleeves.push({ id: "", name: "", percent: "", assetClass: "", holdingId: "" })}
    >
      + Fund
    </button>
    {#if unused.length > 0}
      <button type="button" class="bare" onclick={addHoldings}>+ This account's holdings</button>
    {/if}
  </div>
  {#each sleeves as sleeve, i (i)}
    <div class="sleeve">
      <input bind:value={sleeve.name} placeholder="Fund name" aria-label="Fund name" title={sleeve.name} />
      <input bind:value={sleeve.percent} inputmode="decimal" placeholder="%" aria-label="Weight" />
      <select bind:value={sleeve.assetClass} aria-label="Asset class">
        {#each assetClasses as option (option.value)}
          <option value={option.value}>{option.label}</option>
        {/each}
      </select>
      <select bind:value={sleeve.holdingId} onchange={() => pick(sleeve)} aria-label="Buys">
        <option value="">Kept as cash</option>
        {#each account.holdingChoices as h (h.id)}
          <option value={h.id} disabled={!h.priced}>
            Buys {h.ticker || h.name}{h.priced ? "" : " (no price)"}
          </option>
        {/each}
      </select>
      <button
        type="button"
        class="bare"
        title="Remove this fund"
        aria-label="Remove this fund"
        onclick={() => sleeves.splice(i, 1)}>×</button
      >
    </div>
  {:else}
    <p class="note">Optional. How the account is split between funds, from your statement.</p>
  {/each}
  {#if sleeves.length > 0}
    <p class="note">
      {#if account.holdingChoices.length === 0}
        Add this account's funds on the Holdings page, and each weight can buy its share of every
        top-up.
      {:else if buying > 0}
        Each automatic top-up buys {buying.toFixed(2)}% into the holdings named, at their price;
        the rest stays cash on the account.
      {:else}
        Choose what a weight buys, and that share of each automatic top-up goes into it.
      {/if}
    </p>
  {/if}
  {#if spread > 100}<p class="error">The weights come to more than 100%.</p>{/if}

  <div class="actions">
    <button type="submit" disabled={busy || spread > 100}>{busy ? "Saving…" : "Save"}</button>
    <button type="button" class="bare" onclick={oncancel}>Cancel</button>
  </div>
</form>

<style>
  .terms {
    border: var(--line, 1px) solid var(--hairline);
    border-radius: calc(0.3rem * var(--round, 1));
    padding: 0.5rem 0.7rem 0.6rem;
    margin: 0.4rem 0;
    display: grid;
    gap: 0.4rem;
  }
  .terms legend {
    font-size: 0.78rem;
    font-weight: 600;
    padding: 0 0.3rem;
  }
  .terms legend .muted {
    font-weight: 400;
  }
  .terms .note {
    margin: 0;
  }
  .terms h4 {
    margin: 0.5rem 0 0;
    font-size: 0.75rem;
    font-weight: 600;
  }
  /* Three even columns, each label above its box, so nothing overlaps. */
  .grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.4rem 0.8rem;
  }
  .stack {
    display: grid;
    gap: 0.2rem;
    align-content: start;
    min-width: 0;
  }
  .stack > span {
    font-size: 0.72rem;
    color: var(--dim);
  }
  .stack > input {
    width: 100%;
    min-width: 0;
    box-sizing: border-box;
  }
  .sum {
    margin: 0.4rem 0 0;
    font-size: 0.78rem;
  }
  @media (max-width: 36rem) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .weights-head {
    display: flex;
    gap: 0.6rem;
    align-items: center;
    font-size: 0.75rem;
  }
  /* Opened in a wide pop-up, so a fund's full name fits beside its weight. */
  .sleeve {
    display: grid;
    grid-template-columns: minmax(10rem, 1fr) 5rem minmax(8rem, 11rem) minmax(8rem, 12rem) 1.6rem;
    gap: 0.4rem;
    align-items: center;
  }
  .sleeve > :global(*) {
    min-width: 0;
  }
  /* A narrow window: the name takes a row of its own. */
  @media (max-width: 40rem) {
    .sleeve {
      grid-template-columns: 5rem minmax(0, 1fr) minmax(0, 1fr) 1.6rem;
    }
    .sleeve > :first-child {
      grid-column: 1 / -1;
    }
  }
</style>
