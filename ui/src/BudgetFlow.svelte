<script lang="ts">
  // The budget as a flow: income streams into one total, out to each type, then to its lines.
  // Drawn by hand as SVG; every figure comes from the views the Budget page already has.
  import { money, type BudgetView, type IncomeView } from "./ledger";

  type Group = { type: string; items: BudgetView[]; subtotal: string };
  type Node = {
    id: string;
    col: number;
    name: string;
    value: number;
    colour: string;
    note: string;
    type?: string;
    line?: BudgetView;
    y: number;
    h: number;
  };
  type Link = { from: Node; to: Node; value: number; sy: number; ty: number; w: number };

  let {
    groups,
    income,
    collapsed,
    colourOf,
    bucketTotal,
    onfold,
    onedit,
  }: {
    groups: Group[];
    income: IncomeView[];
    collapsed: ReadonlySet<string>;
    colourOf: (type: string) => string;
    /** What the bucket a line feeds comes to; empty when it feeds none. */
    bucketTotal: (line: BudgetView) => string;
    onfold: (type: string) => void;
    onedit: (line: BudgetView) => void;
  } = $props();

  let width = $state(900);
  let hover = $state<{ x: number; y: number; title: string; lines: string[]; ids: string[] } | null>(
    null,
  );

  const NODE = 12;
  const SLOT = 18; // the least room a node takes, so its label never meets the next one
  const GAP = 8;
  const LEFT = 170;
  const RIGHT = 210;

  const totalIn = $derived(income.reduce((s, i) => s + Math.max(0, Number(i.monthlyTotal) || 0), 0));
  const totalOut = $derived(groups.reduce((s, g) => s + Math.max(0, Number(g.subtotal) || 0), 0));

  function share(v: number): string {
    return totalIn > 0 ? `${Math.round((v / totalIn) * 100)}% of income` : "";
  }

  const chart = $derived.by(() => {
    const cols: Node[][] = [[], [], [], []];
    const add = (n: Omit<Node, "y" | "h">) => {
      const node = { ...n, y: 0, h: 0 };
      cols[n.col].push(node);
      return node;
    };
    const links: Omit<Link, "sy" | "ty" | "w">[] = [];
    const top = Math.max(totalIn, totalOut);
    const hub = add({ id: "hub", col: 1, name: "Income", value: top, colour: "var(--accent)", note: "" });
    for (const s of income) {
      const v = Number(s.monthlyTotal) || 0;
      if (v <= 0) continue;
      const n = add({ id: `in:${s.id}`, col: 0, name: s.name, value: v, colour: "var(--accent)", note: share(v) });
      links.push({ from: n, to: hub, value: v });
    }
    if (totalOut > totalIn) {
      const v = totalOut - totalIn;
      const n = add({
        id: "short",
        col: 0,
        name: "Shortfall",
        value: v,
        colour: "var(--negative)",
        note: "budgeted beyond income",
      });
      links.push({ from: n, to: hub, value: v });
    }
    for (const g of groups) {
      const v = Number(g.subtotal) || 0;
      if (v <= 0) continue;
      const colour = `var(--pill-${colourOf(g.type)})`;
      const folded = collapsed.has(g.type);
      const t = add({
        id: `type:${g.type}`,
        col: 2,
        name: g.type,
        value: v,
        colour,
        note: `${share(v)} · ${g.items.length} line${g.items.length === 1 ? "" : "s"}${folded ? " · click to open" : " · click to roll up"}`,
        type: g.type,
      });
      links.push({ from: hub, to: t, value: v });
      if (folded) continue;
      for (const item of g.items) {
        const iv = Number(item.monthlyAmount) || 0;
        if (iv <= 0) continue;
        const n = add({
          id: `line:${item.id}`,
          col: 3,
          name: item.name,
          value: iv,
          colour,
          note: [share(iv), item.bucketName && `feeds ${item.bucketName}`, bucketTotal(item), "click to edit"]
            .filter(Boolean)
            .join(" · "),
          line: item,
        });
        links.push({ from: t, to: n, value: iv });
      }
    }
    if (totalIn > totalOut) {
      const v = totalIn - totalOut;
      const n = add({
        id: "left",
        col: 2,
        name: "Unallocated",
        value: v,
        colour: "var(--faint)",
        note: `${share(v)} not yet given a job`,
      });
      links.push({ from: hub, to: n, value: v });
    }

    // The tallest column sets the height; then the largest scale at which every column fits.
    const most = Math.max(...cols.map((c) => c.length));
    const height = Math.max(320, most * (SLOT + GAP) + 80);
    const fits = (k: number) =>
      cols.every((c) => c.reduce((s, n) => s + Math.max(n.value * k, SLOT), 0) + GAP * (c.length - 1) <= height);
    let lo = 0;
    let hi = top > 0 ? height / top : 0;
    for (let i = 0; i < 40; i++) {
      const mid = (lo + hi) / 2;
      if (fits(mid)) lo = mid;
      else hi = mid;
    }
    const k = lo;
    for (const c of cols) {
      const used = c.reduce((s, n) => s + Math.max(n.value * k, SLOT), 0) + GAP * Math.max(0, c.length - 1);
      let y = (height - used) / 2;
      for (const n of c) {
        const slot = Math.max(n.value * k, SLOT);
        n.h = Math.max(n.value * k, 2);
        n.y = y + (slot - n.h) / 2;
        y += slot + GAP;
      }
    }

    // Bands leave a node in the order of what they reach, and arrive in the order they came from.
    const out = new Map<Node, number>();
    const inn = new Map<Node, number>();
    const order = [...links].sort((a, b) => a.from.y - b.from.y || a.to.y - b.to.y);
    const placed: Link[] = [];
    for (const l of [...links].sort((a, b) => a.to.y - b.to.y)) {
      const w = l.value * k;
      const sy = l.from.y + (out.get(l.from) ?? 0);
      out.set(l.from, (out.get(l.from) ?? 0) + w);
      placed.push({ ...l, sy, ty: 0, w });
    }
    for (const l of order) {
      const p = placed.find((q) => q.from === l.from && q.to === l.to)!;
      p.ty = l.to.y + (inn.get(l.to) ?? 0);
      inn.set(l.to, (inn.get(l.to) ?? 0) + p.w);
    }
    return { nodes: cols.flat(), links: placed, height };
  });

  const x = $derived.by(() => {
    const span = Math.max(width - LEFT - RIGHT - NODE, 240);
    return [0, 1, 2, 3].map((c) => LEFT + (span * c) / 3);
  });

  function band(l: Link): string {
    const x0 = x[l.from.col] + NODE;
    const x1 = x[l.to.col];
    const m = (x0 + x1) / 2;
    const w = Math.max(l.w, 1);
    return `M${x0},${l.sy}C${m},${l.sy} ${m},${l.ty} ${x1},${l.ty}L${x1},${l.ty + w}C${m},${l.ty + w} ${m},${l.sy + w} ${x0},${l.sy + w}Z`;
  }

  const whole = (v: number) =>
    v.toLocaleString(undefined, { style: "currency", currency: "USD", maximumFractionDigits: 0 });

  function cut(name: string, max: number): string {
    return name.length > max ? `${name.slice(0, max - 1)}…` : name;
  }

  function show(e: PointerEvent, title: string, lines: string[], ids: string[]) {
    const box = (e.currentTarget as Element).closest(".flow")!.getBoundingClientRect();
    hover = { x: e.clientX - box.left, y: e.clientY - box.top, title, lines, ids };
  }

  function act(n: Node) {
    if (n.type) onfold(n.type);
    else if (n.line) onedit(n.line);
  }

  /** The type a band belongs to: the one it runs into, or out of to a line. */
  const typeOf = (l: Link) => l.to.type ?? l.from.type;

  /** How far a block's label reaches, so the whole of it takes the click and
   * not just the strokes of its letters. */
  const labelRoom = (n: Node) => (n.col === 3 ? RIGHT - NODE : Math.min(180, x[3] - x[2] - NODE));

  const lit = (id: string) => !hover || hover.ids.includes(id);
</script>

<div class="flow" bind:clientWidth={width}>
  {#if totalIn <= 0 && totalOut <= 0}
    <p class="empty">Add income and budget lines to see where the money goes.</p>
  {:else}
    <svg width={Math.max(width, LEFT + RIGHT + 300)} height={chart.height} role="img"
      aria-label="Monthly income flowing into budget types and lines">
      {#each chart.links as l (l.from.id + l.to.id)}
        {@const type = typeOf(l)}
        <!-- The block it leads to does the same from the keyboard. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <path
          class="band"
          class:clickable={!!type}
          onclick={() => type && onfold(type)}
          d={band(l)}
          fill={l.to.id === "hub" ? l.from.colour : l.to.colour}
          opacity={lit(l.from.id) && lit(l.to.id) ? (hover ? 0.6 : 0.32) : 0.1}
          role="presentation"
          onpointermove={(e) =>
            show(e, `${l.from.name} → ${l.to.name}`, [`${money(l.value.toFixed(2))} a month`, [share(l.value), type && `click to ${collapsed.has(type) ? "open" : "roll up"} ${type}`].filter(Boolean).join(" · ")], [l.from.id, l.to.id])}
          onpointerleave={() => (hover = null)}
        />
      {/each}
      {#each chart.nodes as n (n.id)}
        {@const clickable = !!(n.type || n.line)}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <g
          class="node"
          class:clickable
          role={clickable ? "button" : "presentation"}
          tabindex={clickable ? 0 : undefined}
          aria-label={clickable ? `${n.name}, ${money(n.value.toFixed(2))} a month` : undefined}
          onclick={() => act(n)}
          onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), act(n))}
          onpointermove={(e) => {
            const ids = [n.id, ...chart.links.filter((l) => l.from === n || l.to === n).flatMap((l) => [l.from.id, l.to.id])];
            show(e, n.name, [`${money(n.value.toFixed(2))} a month`, n.note].filter(Boolean), ids);
          }}
          onpointerleave={() => (hover = null)}
        >
          <rect x={x[n.col] - 4} y={n.y - 3} width={NODE + 8} height={n.h + 6} fill="transparent" />
          {#if clickable}
            <rect x={x[n.col]} y={n.y + n.h / 2 - SLOT / 2} width={NODE + labelRoom(n)} height={SLOT} fill="transparent" />
          {/if}
          <rect x={x[n.col]} y={n.y} width={NODE} height={n.h} rx="2" fill={n.colour} />
          {#if n.col === 0}
            <text x={x[0] - 8} y={n.y + n.h / 2} text-anchor="end" dominant-baseline="middle">
              {cut(n.name, 18)}<tspan class="amt" dx="6">{whole(n.value)}</tspan>
            </text>
          {:else if n.col === 3 || (n.col === 2 && n.id === "left")}
            <text x={x[n.col] + NODE + 8} y={n.y + n.h / 2} dominant-baseline="middle">
              {cut(n.name, 22)}<tspan class="amt" dx="6">{whole(n.value)}</tspan>
            </text>
          {:else}
            <text class="halo" x={x[n.col] + NODE + 6} y={n.y + n.h / 2} dominant-baseline="middle">
              {cut(n.name, 16)}<tspan class="amt" dx="6">{whole(n.value)}</tspan>
            </text>
          {/if}
        </g>
      {/each}
    </svg>
    {#if hover}
      <div class="tip" style:left="{Math.min(hover.x + 14, width - 220)}px" style:top="{hover.y + 14}px">
        <strong>{hover.title}</strong>
        {#each hover.lines as line (line)}<div>{line}</div>{/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .flow {
    position: relative;
    overflow-x: auto;
    margin: 0.6rem 0;
    padding: 0.6rem 0;
    border: var(--line, 1px) solid var(--hairline);
    border-radius: calc(0.5rem * var(--round, 1));
    background: var(--surface);
  }
  svg {
    display: block;
  }
  text {
    font-size: 0.78rem;
    fill: var(--text);
  }
  .amt {
    fill: var(--dim);
    font-variant-numeric: tabular-nums;
  }
  .halo {
    paint-order: stroke;
    stroke: rgb(var(--ground));
    stroke-width: 4px;
    stroke-linejoin: round;
  }
  .band {
    transition: opacity 0.12s;
  }
  .clickable {
    cursor: pointer;
  }
  /* Marked on the block itself; a box around the group would cross the bands. */
  .node:focus {
    outline: none;
  }
  .clickable:focus-visible rect:last-of-type {
    stroke: var(--text);
    stroke-width: 2px;
  }
  .tip {
    position: absolute;
    pointer-events: none;
    background: var(--menu);
    border: var(--line, 1px) solid var(--hairline);
    border-radius: calc(0.35rem * var(--round, 1));
    padding: 0.35rem 0.55rem;
    font-size: 0.75rem;
    color: var(--text);
    max-width: 220px;
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.18);
    z-index: 2;
  }
  .tip div {
    color: var(--dim);
  }
  .empty {
    padding: 0 0.8rem;
  }
</style>
