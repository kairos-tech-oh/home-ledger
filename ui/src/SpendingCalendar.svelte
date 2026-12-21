<script lang="ts">
  import { money, type ChargeView } from "./ledger";

  // A day-by-day grid of spending, one column per week, darker for bigger days.
  // Undated charges have no square, so they are left out.
  let { charges, start, end }: { charges: ChargeView[]; start: string; end: string } = $props();

  const DAY = 86_400_000;
  const gap = 3;
  const left = 30;
  const top = 16;
  const monthNames = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

  type Day = { t: number; iso: string; amount: number; count: number; level: number };

  let hovered = $state<Day | null>(null);
  let scroller = $state<HTMLDivElement | null>(null);
  let room = $state(0);

  // Days as UTC midnights, so daylight saving never shifts a square.
  function parse(iso: string): number | null {
    const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
    return m ? Date.UTC(+m[1], +m[2] - 1, +m[3]) : null;
  }

  function iso(t: number): string {
    return new Date(t).toISOString().slice(0, 10);
  }

  const grid = $derived.by(() => {
    const totals = new Map<number, { amount: number; count: number }>();
    for (const c of charges) {
      const t = parse(c.date);
      if (t === null) continue;
      const day = totals.get(t) ?? { amount: 0, count: 0 };
      day.amount += Number(c.amount) || 0;
      day.count += 1;
      totals.set(t, day);
    }
    const dated = [...totals.keys()];
    // All time has no window of its own; the charges make one.
    const first = parse(start) ?? (dated.length ? Math.min(...dated) : null);
    const last = parse(end) ?? (dated.length ? Math.max(...dated) : null);
    if (first === null || last === null || first > last) return null;

    // Quartiles of the days with spending, so one big purchase does not wash out the rest.
    const amounts = [...totals.values()].map((d) => d.amount).filter((a) => a > 0).sort((a, b) => a - b);
    const cut = (q: number) => amounts[Math.min(amounts.length - 1, Math.floor(q * amounts.length))];
    const bounds = amounts.length ? [cut(0.25), cut(0.5), cut(0.75)] : [];
    const level = (a: number) => (a <= 0 ? 0 : 1 + bounds.filter((b) => a > b).length);

    const gridStart = first - new Date(first).getUTCDay() * DAY;
    const weeks: (Day | null)[][] = [];
    for (let w = gridStart; w <= last; w += 7 * DAY) {
      const week: (Day | null)[] = [];
      for (let d = 0; d < 7; d++) {
        const t = w + d * DAY;
        if (t < first || t > last) {
          week.push(null);
          continue;
        }
        const spent = totals.get(t) ?? { amount: 0, count: 0 };
        week.push({ t, iso: iso(t), ...spent, level: level(spent.amount) });
      }
      weeks.push(week);
    }

    // A month is named over the week its first day falls in; a crowded opening name gives way.
    const named: { x: number; month: number; year: number }[] = [];
    weeks.forEach((week, i) => {
      const day = week.find((d) => d !== null && (i === 0 || new Date(d.t).getUTCDate() === 1));
      if (day) named.push({ x: i, month: new Date(day.t).getUTCMonth(), year: new Date(day.t).getUTCFullYear() });
    });
    if (named.length > 1 && named[1].x - named[0].x < 3) named.shift();
    const months = named.map((m, i) => ({
      x: m.x,
      label: i === 0 || m.month === 0 ? `${monthNames[m.month]} ${m.year}` : monthNames[m.month],
    }));

    const active = [...totals.entries()].filter(([t]) => t >= first && t <= last);
    const busiest = active.reduce<[number, { amount: number }] | null>(
      (best, e) => (best === null || e[1].amount > best[1].amount ? e : best),
      null,
    );
    return { weeks, months, days: active.length, busiest };
  });

  // Short windows grow their squares to use the card's width; long ones scroll.
  const cell = $derived(grid && room ? Math.min(20, Math.max(12, Math.floor((room - left) / grid.weeks.length) - gap)) : 12);
  const step = $derived(cell + gap);

  // Long windows open on their latest weeks, as the newest spending matters most.
  $effect(() => {
    void grid;
    if (scroller) scroller.scrollLeft = scroller.scrollWidth;
  });

  function label(t: number): string {
    return new Date(t).toLocaleDateString(undefined, {
      weekday: "short",
      month: "short",
      day: "numeric",
      year: "numeric",
      timeZone: "UTC",
    });
  }
</script>

<article class="calendar">
  <h3>Daily spending</h3>
  <p class="sub">Darker squares are bigger spending days · purchase or fallback date</p>
  {#if !grid}
    <p class="faint">No dated charges to show</p>
  {:else}
    <div class="scroller" bind:this={scroller} bind:clientWidth={room}>
      <svg
        width={left + grid.weeks.length * step}
        height={top + 7 * step}
        role="img"
        aria-label="Spending per day"
        onmouseleave={() => (hovered = null)}
      >
        {#each grid.months as m (m.x)}
          <text class="axis" x={left + m.x * step} y="10">{m.label}</text>
        {/each}
        {#each [[1, "Mon"], [3, "Wed"], [5, "Fri"]] as [row, name] (row)}
          <text class="axis" x="0" y={top + (row as number) * step + cell / 2 + 3}>{name}</text>
        {/each}
        {#each grid.weeks as week, w (w)}
          {#each week as day, d (d)}
            {#if day}
              <rect
                class="day l{day.level}"
                class:on={hovered?.t === day.t}
                x={left + w * step}
                y={top + d * step}
                width={cell}
                height={cell}
                rx="2"
                role="presentation"
                onmouseenter={() => (hovered = day)}
              />
            {/if}
          {/each}
        {/each}
      </svg>
    </div>
    <div class="foot">
      <span class="readout">
        {#if hovered}
          {label(hovered.t)} ·
          {#if hovered.count}
            <span data-amount>{money(String(hovered.amount))}</span> ·
            {hovered.count} {hovered.count === 1 ? "charge" : "charges"}
          {:else}
            no spending
          {/if}
        {:else}
          {grid.days} {grid.days === 1 ? "day" : "days"} with spending
          {#if grid.busiest}
            · biggest {label(grid.busiest[0])},
            <span data-amount>{money(String(grid.busiest[1].amount))}</span>
          {/if}
        {/if}
      </span>
      <span class="legend" aria-hidden="true">
        Less
        {#each [0, 1, 2, 3, 4] as l (l)}<span class="swatch l{l}"></span>{/each}
        More
      </span>
    </div>
  {/if}
</article>

<style>
  .calendar {
    background: var(--raised);
    border-radius: calc(0.5rem * var(--round, 1));
    padding: 0.75rem 0.9rem;
    margin: 0.75rem 0;
    min-width: 0;
  }
  h3 {
    margin: 0;
    font-size: 0.9rem;
  }
  .sub {
    margin: 0.1rem 0 0.5rem;
    font-size: 0.72rem;
    color: var(--dim);
  }
  .faint {
    color: var(--faint);
    margin: 0;
  }
  .scroller {
    overflow-x: auto;
  }
  svg {
    display: block;
  }
  .axis {
    font-size: 9px;
    fill: var(--dim);
  }
  .day.on {
    stroke: var(--text);
    stroke-width: 1;
  }
  .l0 {
    fill: var(--hairline);
    background: var(--hairline);
  }
  .l1 {
    fill: #9be9a8;
    background: #9be9a8;
  }
  .l2 {
    fill: #40c463;
    background: #40c463;
  }
  .l3 {
    fill: #30a14e;
    background: #30a14e;
  }
  .l4 {
    fill: #216e39;
    background: #216e39;
  }
  .foot {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.4rem;
    font-size: 0.75rem;
    color: var(--dim);
    font-variant-numeric: tabular-nums;
  }
  .legend {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }
  .swatch {
    display: inline-block;
    width: 10px;
    height: 10px;
    border-radius: calc(2px * var(--round, 1));
  }
</style>
