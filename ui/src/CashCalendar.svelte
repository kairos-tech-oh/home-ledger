<script lang="ts">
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

  /** Whether any account ends this day below the floor. */
  function low(offset: number): boolean {
    if (!flow) return false;
    const line = Number(flow.floor);
    return flow.accounts.some((a) => Number(a.balances[offset]) < line);
  }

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

  function sum(date: string, source: "payday" | "draw"): number {
    return (byDate.get(date) ?? []).filter((e) => e.source === source).reduce((s, e) => s + Number(e.amount), 0);
  }

  // The day shown below the calendar: the one picked, else the first warning,
  // else the first day anything lands on.
  const firstWarning = $derived(
    flow?.accounts.map((a) => a.firstBelow).filter((d): d is string => d !== null).sort()[0] ?? null,
  );
  const shownDay = $derived(picked ?? firstWarning ?? flow?.days[0]?.date ?? flow?.from ?? null);
  const shownOffset = $derived(flow && shownDay ? Math.round((utc(shownDay) - utc(flow.from)) / DAY) : 0);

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
              {@const paid = sum(cell.date, "payday")}
              {@const drawn = sum(cell.date, "draw")}
              <button
                class="day"
                class:low={low(cell.offset)}
                class:on={cell.date === shownDay}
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
                {#if paid}<span class="in">+{wholeMoney(String(paid))}</span>{/if}
                {#if drawn}<span class="out">−{wholeMoney(String(-drawn))}</span>{/if}
              </button>
            {:else}
              <span class="day blank" role="gridcell"></span>
            {/if}
          {/each}
        </div>
      {/each}
      <p class="legend">
        <span class="in">+ paydays</span> · <span class="out">− bills and planned draws</span> ·
        <span class="low-key"></span> a balance ends the day below {wholeMoney(flow.floor)}
      </p>
    </div>

    {#if shownDay}
      <section class="detail">
        <h3>{label(shownDay, { weekday: "long", month: "long", day: "numeric" })}</h3>
        {#each byDate.get(shownDay) ?? [] as event, i (i)}
          <div class="event">
            <span>
              {event.label}
              <span class="muted">
                · {event.account || "no account"}{#if event.assumed} (assumed){/if}{#if !event.counted && event.account}, not a cash account{/if}
              </span>
            </span>
            <span class:pos={!event.amount.startsWith("-")} class:neg={event.amount.startsWith("-")}>
              {money(event.amount)}
            </span>
          </div>
        {:else}
          <p class="muted">No paydays or planned draws this day.</p>
        {/each}
        <div class="balances">
          {#each flow.accounts as account (account.id)}
            <span class:neg={Number(account.balances[shownOffset]) < Number(flow.floor)}>
              {account.name} ends the day at {money(account.balances[shownOffset])}
            </span>
          {/each}
        </div>
      </section>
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
  .day.low {
    background: color-mix(in srgb, var(--negative) 14%, var(--raised));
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
  .low-key {
    display: inline-block;
    width: 0.7rem;
    height: 0.7rem;
    vertical-align: middle;
    border-radius: 2px;
    background: color-mix(in srgb, var(--negative) 30%, transparent);
  }
  .detail {
    background: var(--raised);
    border-radius: calc(0.5rem * var(--round, 1));
    padding: 0.6rem 0.9rem;
    margin: 0.75rem 0;
  }
  .detail h3 {
    margin: 0 0 0.4rem;
    font-size: 0.9rem;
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
  .balances {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1.2rem;
    margin-top: 0.5rem;
    font-size: 0.78rem;
    color: var(--dim);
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
