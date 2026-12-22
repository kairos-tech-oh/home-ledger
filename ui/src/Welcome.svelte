<script lang="ts">
  // The first-run guide: income, accounts, a budget, and the cash in each
  // account put into buckets, in that order, each step using the same screen
  // the app uses afterwards. The rest is optional and listed at the end.
  import Income from "./Income.svelte";
  import Accounts from "./Accounts.svelte";
  import Budget from "./Budget.svelte";
  import Buckets from "./Buckets.svelte";
  import BankPanel from "./BankPanel.svelte";
  import { ledger, money, type AccountView, type LedgerView } from "./ledger";
  import type { Overview } from "./lib";

  let {
    view,
    overview,
    onchanged,
    onfinish,
  }: {
    view: LedgerView;
    overview: Overview | null;
    onchanged: () => void;
    /** Called with the page to open next, or nothing for the dashboard. */
    onfinish: (page?: string) => void;
  } = $props();

  const steps = [
    { title: "Income", hint: "What comes in each month, stream by stream." },
    { title: "Accounts", hint: "Where your money is now, and what you owe." },
    { title: "Budget", hint: "What goes out each month, line by line." },
    { title: "Allocate", hint: "The cash in each account, put into buckets." },
    { title: "The rest", hint: "Optional, and all of it can wait." },
  ];
  let step = $state(0);
  let busy = $state(false);
  let error = $state("");
  let connecting = $state(false);
  let skipping = $state(false);

  // Cash accounts with a balance not yet in any bucket. Once an account keeps
  // buckets its balance is theirs, so its money goes into one first and is
  // moved out from there: nothing typed in is lost on the way.
  const unallocated = $derived(
    view.accounts.filter(
      (a) => a.holdsCash && a.bucketCount === 0 && a.total !== null && Number(a.total) !== 0,
    ),
  );

  const ready = $derived(
    [
      view.income.length > 0,
      view.accounts.length > 0,
      view.budget.length > 0,
      unallocated.length === 0,
      true,
    ][step],
  );

  const waitingFor = $derived(
    [
      "Add at least one income stream to go on.",
      "Add at least one account to go on.",
      "Add at least one budget line to go on.",
      "Put each account's cash into buckets to go on.",
      "",
    ][step],
  );

  async function startBuckets(account: AccountView) {
    busy = true;
    error = "";
    try {
      await ledger.apply({
        op: "set",
        kind: "bucket",
        id: "",
        record: {
          name: `${account.name} unallocated`,
          currentTotal: account.total,
          linkedAccountId: account.id,
          notes: "What is left of this account's balance after the other buckets.",
        },
      });
      onchanged();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="guide">
  <h2>Let's set up your ledger</h2>
  <ol class="steps">
    {#each steps as s, i (s.title)}
      <li class:now={i === step} class:past={i < step}>
        <span class="num">{i + 1}</span>
        {s.title}
      </li>
    {/each}
  </ol>
  <p class="note">{steps[step].hint}</p>

  {#if error}<p class="error">{error}</p>{/if}

  {#if step === 0}
    <p class="lead">
      Add each paycheck or other regular income, with what it comes to a month. A budget
      line can later be set as a share of these.
    </p>
    <Income
      income={view.income}
      accounts={view.accounts}
      earners={view.earners}
      {overview}
      {onchanged}
    />
  {:else if step === 1}
    <p class="lead">
      Add your checking and savings accounts with today's balances, and any cards or
      loans. You can type them in, or connect a bank to bring them in.
    </p>
    <div class="connect">
      <button class="bare" onclick={() => (connecting = !connecting)}>
        {connecting ? "Hide bank connection" : "Connect a bank instead"}
      </button>
    </div>
    {#if connecting}
      <div class="panel"><BankPanel /></div>
    {/if}
    <Accounts
      accounts={view.accounts}
      order={view.accountOrder}
      {overview}
      {onchanged}
    />
  {:else if step === 2}
    <p class="lead">
      Add a line for each kind of spending: food, bills, a student loan. Give each an
      amount or a percent of income, which income it comes out of, and the account it
      is paid from.
    </p>
    <Budget
      budget={view.budget}
      income={view.income}
      accounts={view.accounts}
      buckets={view.buckets}
      budgetTypes={view.budgetTypes}
      fixedTypes={view.fixedTypes.budget}
      templates={view.templates}
      {overview}
      {onchanged}
    />
  {:else if step === 3}
    <p class="lead">
      Buckets say what the money in an account is for. Each account's balance starts in
      one bucket of its own; add buckets and move money into them from there.
    </p>
    {#each unallocated as account (account.id)}
      <div class="warn-box start">
        <span>
          <strong>{account.name}</strong> holds {money(account.total)} that is in no bucket yet.
        </span>
        <button onclick={() => startBuckets(account)} disabled={busy}>Put it in buckets</button>
      </div>
    {/each}
    <Buckets
      buckets={view.buckets}
      accounts={view.accounts}
      paydays={view.paydays}
      holdings={view.holdings}
      budget={view.budget}
      goals={view.goals}
      reconciliations={view.reconciliations}
      {onchanged}
    />
  {:else}
    <p class="lead">That's the part every ledger needs. These can wait until you want them:</p>
    <ul class="later">
      <li>
        <button class="bare" onclick={() => onfinish("retirement")}>Retirement</button>
        — accounts that top themselves up each month
      </li>
      <li>
        <button class="bare" onclick={() => onfinish("savings")}>Buckets</button>
        — targets for the buckets you made
      </li>
      <li>
        <button class="bare" onclick={() => onfinish("goals")}>Goals</button>
        — what you are saving towards, and by when
      </li>
      <li>
        <button class="bare" onclick={() => onfinish("planning")}>Planning</button>
        — what the months ahead look like
      </li>
    </ul>
  {/if}

  <div class="nav actions">
    {#if step > 0}
      <button class="bare" onclick={() => (step -= 1)}>Back</button>
    {/if}
    {#if step < steps.length - 1}
      <button onclick={() => (step += 1)} disabled={!ready}>Next</button>
      {#if !ready}<span class="muted">{waitingFor}</span>{/if}
    {:else}
      <button onclick={() => onfinish()}>Finish</button>
    {/if}
    <span class="spacer"></span>
    {#if step < steps.length - 1}
      {#if skipping}
        <span class="muted">Skip the guide for good on this computer?</span>
        <button class="bare danger" onclick={() => onfinish()}>Skip it</button>
        <button class="bare" onclick={() => (skipping = false)}>Keep going</button>
      {:else}
        <button class="bare" onclick={() => (skipping = true)}
          title="For a ledger you are bringing in, or setting up your own way">
          Skip the guide
        </button>
      {/if}
    {/if}
  </div>
</section>

<style>
  .guide h2 {
    margin: 0 0 0.6rem;
  }
  .steps {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1rem;
    list-style: none;
    padding: 0;
    margin: 0 0 0.6rem;
    font-size: 0.8rem;
    color: var(--dim);
  }
  .steps li {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }
  .steps .now {
    color: inherit;
    font-weight: 600;
  }
  .num {
    display: inline-grid;
    place-items: center;
    width: 1.3rem;
    height: 1.3rem;
    border-radius: 50%;
    border: var(--line, 1px) solid var(--hairline);
    font-size: 0.7rem;
  }
  .now .num {
    border-color: currentColor;
  }
  .past .num {
    opacity: 0.6;
  }
  .lead {
    margin: 0.2rem 0 0.8rem;
  }
  .connect {
    margin-bottom: 0.6rem;
  }
  .start {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 0.6rem;
  }
  .later {
    line-height: 1.9;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin-top: 1.2rem;
    padding-top: 0.8rem;
    border-top: var(--line, 1px) solid var(--hairline);
  }
  .spacer {
    flex: 1;
  }
</style>
