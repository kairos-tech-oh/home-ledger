<script lang="ts">
  import Modal from "./Modal.svelte";
  import { ledger, localToday, money, wholeMoney, type CashFlowView } from "./ledger";

  // Re-read whenever the ledger changes underneath, so an edit elsewhere shows.
  let { revision, onopen }: { revision: number; onopen?: (tab: "income" | "budget") => void } =
    $props();

  const DAY = 86_400_000;
  const windows = [30, 60, 90];
  const FLOOR_KEY = "home-ledger.cash-floor";
  const WINDOW_KEY = "home-ledger.cash-window";

  function kept(key: string, fallback: string): string {
    try {
      return localStorage.getItem(key) ?? fallback;
    } catch {
      return fallback;
    }
  }
  function keep(key: string, value: string) {
    try {
      localStorage.setItem(key, value);
    } catch {
      // Not kept past this session; it still applies.
    }
  }

  let days = $state(Number(kept(WINDOW_KEY, "60")) || 60);
  let floor = $state(kept(FLOOR_KEY, "0"));
  let flow = $state<CashFlowView | null>(null);
  let error = $state("");
  let picked = $state<string | null>(null);

  function utc(iso: string): number {
    const [y, m, d] = iso.split("-").map(Number);
    return Date.UTC(y, m - 1, d);
  }
  const iso = (t: number) => new Date(t).toISOString().slice(0, 10);
  const label = (date: string, opts: Intl.DateTimeFormatOptions) =>
    new Date(utc(date)).toLocaleDateString(undefined, { ...opts, timeZone: "UTC" });

  const floorOk = $derived(/^-?\d+(\.\d{1,2})?$/.test(floor.trim()));

  $effect(() => {
    void revision;
    const span = days;
    const warnAt = floorOk ? floor.trim() : "0";
    const to = iso(utc(localToday()) + (span - 1) * DAY);
    ledger
      .cashFlow(to, warnAt)
      .then((f) => {
        if (span === days) {
          flow = f;
          error = "";
        }
      })
      .catch((e) => (error = String(e)));
  });

  function setWindow(n: number) {
    days = n;
    keep(WINDOW_KEY, String(n));
  }
  function setFloor(value: string) {
    floor = value;
    if (floorOk) keep(FLOOR_KEY, value.trim());
  }

  const byDate = $derived(new Map((flow?.days ?? []).map((d) => [d.date, d.events])));

  const grid = $derived.by(() => {
    if (!flow) return [];
    const first = utc(flow.from);
    const last = utc(flow.to);
    const start = first - new Date(first).getUTCDay() * DAY;
    const weeks: ({ date: string; offset: number } | null)[][] = [];
    for (let w = start; w <= last; w += 7 * DAY) {
      const week: ({ date: string; offset: number } | null)[] = [];
      for (let d = 0; d < 7; d++) {
        const t = w + d * DAY;
        week.push(t < first || t > last ? null : { date: iso(t), offset: Math.round((t - first) / DAY) });
      }
      weeks.push(week);
    }
    return weeks;
  });

  /** What lands on a day: paid in, paid out (as a positive figure) and the difference. */
  function totals(date: string): { paidIn: number; paidOut: number; net: number } {
    let paidIn = 0;
    let paidOut = 0;
    for (const e of byDate.get(date) ?? []) {
      const n = Number(e.amount);
      if (n >= 0) paidIn += n;
      else paidOut -= n;
    }
    return { paidIn, paidOut, net: paidIn - paidOut };
  }

  const pickedOffset = $derived(flow && picked ? Math.round((utc(picked) - utc(flow.from)) / DAY) : 0);
  const pickedTotals = $derived(picked ? totals(picked) : null);

  /** A whole-dollar figure with its sign: +$1,200 or −$300. */
  const signed = (n: number) => `${n < 0 ? "−" : "+"}${wholeMoney(String(Math.abs(n)))}`;

  const why = {
    "pay-date": "no payday set",
    account: "no account to come from or go into",
    "draw-date": "no date set",
  } as const;
</script>

<div class="bar-controls">
  <div class="presets">
    {#each windows as n (n)}
      <button class:on={days === n} onclick={() => setWindow(n)}>{n} days</button>
    {/each}
  </div>
  <label class="field">
    <span>Warn below</span>
    <input
      value={floor}
      oninput={(e) => setFloor(e.currentTarget.value)}
      inputmode="decimal"
      class:invalid={!floorOk}
    />
  </label>
</div>

{#if error}<p class="error">{error}</p>{/if}

{#if flow}
  {#if flow.accounts.length === 0}
    <p class="empty">
      No checking or savings account yet, so there is no balance to follow. Add one on the Accounts
      page.
    </p>
  {:else}
    <section class="tiles">
      {#each flow.accounts as account (account.id)}
        <article class="tile" class:warn={account.firstBelow !== null} data-account={account.name}>
          <div class="tile-label">{account.name}</div>
          <div class="tile-figure" class:neg={account.lowest.startsWith("-")}>
            {money(account.lowest)}
          </div>
          <div class="tile-note">
            lowest, {label(account.lowestOn, { month: "short", day: "numeric" })} · now {wholeMoney(account.start)},
            {wholeMoney(account.end)} by {label(flow.to, { month: "short", day: "numeric" })}
          </div>
          {#if account.firstBelow}
            <div class="tile-note warn-text">
              Falls below {wholeMoney(flow.floor)} on {label(account.firstBelow, { weekday: "short", month: "short", day: "numeric" })}
            </div>
          {/if}
        </article>
      {/each}
    </section>

    <div class="calendar" role="grid" aria-label="Cash flow by day">
      <div class="weekdays" role="row">
        {#each ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as d (d)}<span role="columnheader">{d}</span>{/each}
      </div>
      {#each grid as week, w (w)}
        <div class="week" role="row">
          {#each week as cell, d (d)}
            {#if cell}
              {@const day = totals(cell.date)}
              {@const busy = (byDate.get(cell.date) ?? []).length > 0}
              <button
                class="day"
                class:on={cell.date === picked}
                class:today={cell.offset === 0}
                role="gridcell"
                onclick={() => (picked = cell.date)}
                title={label(cell.date, { weekday: "long", month: "long", day: "numeric" })}
              >
                <span class="num">
                  {cell.offset === 0 || cell.date.endsWith("-01")
                    ? label(cell.date, { month: "short", day: "numeric" })
                    : Number(cell.date.slice(8))}
                </span>
                {#if busy}
                  <span class="in" title="Paid in">+{wholeMoney(String(day.paidIn))}</span>
                  <span class="out" title="Paid out">−{wholeMoney(String(day.paidOut))}</span>
                  <span class="net" title="In less out">{signed(day.net)}</span>
                {/if}
              </button>
            {:else}
              <span class="day blank" role="gridcell"></span>
            {/if}
          {/each}
        </div>
      {/each}
      <p class="legend">
        Each day: <span class="in">paid in</span>, <span class="out">paid out</span>, and the
        difference. Click a day for everything on it.
      </p>
    </div>

    {#if picked && pickedTotals}
      <Modal onclose={() => (picked = null)} lightDismiss>
        <div class="panel day-detail">
          <h3>{label(picked, { weekday: "long", month: "long", day: "numeric", year: "numeric" })}</h3>
          <div class="sums">
            <span>In <strong class="in">+{money(String(pickedTotals.paidIn))}</strong></span>
            <span>Out <strong class="out">−{money(String(pickedTotals.paidOut))}</strong></span>
            <span>Difference <strong>{signed(pickedTotals.net)}</strong></span>
          </div>
          {#each byDate.get(picked) ?? [] as event, i (i)}
            <div class="event">
              <span>
                {event.label}
                <span class="muted">
                  · {event.account || "no account"}{#if event.assumed} (assumed){/if}{#if !event.counted && event.account}, not a cash account{/if}
                </span>
              </span>
              <span class:in={!event.amount.startsWith("-")} class:out={event.amount.startsWith("-")}>
                {money(event.amount)}
              </span>
            </div>
          {:else}
            <p class="muted">No paydays or planned draws this day.</p>
          {/each}
          <h4>Balances at the end of the day</h4>
          {#each flow.accounts as account (account.id)}
            <div class="event">
              <span>{account.name}</span>
              <span class:warn-text={Number(account.balances[pickedOffset]) < Number(flow.floor)}>
                {money(account.balances[pickedOffset])}
              </span>
            </div>
          {/each}
          {#if flow.accounts.some((a) => Number(a.balances[pickedOffset]) < Number(flow!.floor))}
            <p class="warn-text small">Below the {wholeMoney(flow.floor)} you asked to be warned about.</p>
          {/if}
          {#if flow.accounts.some((a) => Number(a.dailySpending) > 0)}
            <p class="muted small">Balances also take out the day's share of everyday spending.</p>
          {/if}
        </div>
      </Modal>
    {/if}

    <p class="note">
      Balances start from each account's balance now. Paydays come from each income stream's
      payday and frequency, and bills from the planned draws on budget lines. The rest of a budget
      line, the part not set aside in a bucket or planned as a dated draw, is spent evenly each day.
      Money moved between your own accounts is not included.
      {#if flow.assumed}
        Anything that names no account is taken from <strong>{flow.assumed}</strong>, where most
        pay lands.
      {/if}
    </p>
  {/if}

  {#if flow.unplaced.length > 0}
    <section class="unplaced">
      <h3>Not on the calendar</h3>
      <ul>
        {#each flow.unplaced as item, i (i)}
          <li>
            {item.label} <span class="muted">· {why[item.missing]}</span>
            {#if onopen}
              <button class="bare" onclick={() => onopen?.(item.missing === "pay-date" ? "income" : "budget")}>
                {item.missing === "pay-date" ? "Open Income" : "Open Budget"}
              </button>
            {/if}
          </li>
        {/each}
      </ul>
    </section>
  {/if}
{/if}

<style>
  .bar-controls {
    display: flex;
    align-items: flex-end;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin: 0.75rem 0;
  }
  .bar-controls .field {
    margin: 0;
    max-width: 9rem;
  }
  .presets {
    display: flex;
    gap: 0.25rem;
  }
  .presets button.on {
    border-color: var(--accent);
    color: var(--accent);
  }
  .invalid {
    border-color: var(--negative);
  }
  .tile.warn {
    outline: var(--line, 1px) solid var(--negative);
  }
  .warn-text {
    color: var(--negative);
  }
  .calendar {
    margin: 0.75rem 0;
  }
  .weekdays,
  .week {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 3px;
  }
  .weekdays span {
    font-size: 0.7rem;
    color: var(--dim);
    padding: 0 0.3rem 0.2rem;
  }
  .week {
    margin-bottom: 3px;
  }
  .day {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.1rem;
    min-height: 3.6rem;
    padding: 0.25rem 0.35rem;
    border: var(--line, 1px) solid var(--hairline);
    border-radius: calc(0.3rem * var(--round, 1));
    background: var(--raised);
    font-size: 0.72rem;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    font-variant-numeric: tabular-nums;
  }
  .day.blank {
    background: transparent;
    border-color: transparent;
  }
  .day.today .num {
    font-weight: 700;
  }
  .day.on {
    border-color: var(--accent);
  }
  .num {
    color: var(--dim);
  }
  .in {
    color: var(--positive);
  }
  .out {
    color: var(--negative);
  }
  .legend {
    font-size: 0.72rem;
    color: var(--dim);
    margin: 0.3rem 0 0;
  }
  .net {
    font-weight: 600;
  }
  .day-detail h3 {
    margin: 0 0 0.5rem;
  }
  .day-detail h4 {
    margin: 0.9rem 0 0.2rem;
    font-size: 0.8rem;
    color: var(--dim);
  }
  .sums {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1.2rem;
    margin-bottom: 0.5rem;
    font-size: 0.85rem;
    font-variant-numeric: tabular-nums;
  }
  .event {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.2rem 0;
    border-bottom: var(--line, 1px) solid var(--hairline);
    font-size: 0.82rem;
    font-variant-numeric: tabular-nums;
  }
  .small {
    font-size: 0.75rem;
    margin: 0.5rem 0 0;
  }
  .unplaced h3 {
    font-size: 0.9rem;
    margin: 1rem 0 0.3rem;
  }
  .unplaced ul {
    margin: 0;
    padding-left: 1rem;
    font-size: 0.82rem;
  }
</style>
