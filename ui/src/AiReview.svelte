<script lang="ts">
  import LineChart from "./LineChart.svelte";
  import Modal from "./Modal.svelte";
  import { ai, ledger, type AiPreview, type AiReview, type AiStatus, type Series } from "./ledger";

  let { revision, onsetup }: { revision: number; onsetup: () => void } = $props();

  let status = $state<AiStatus | null>(null);
  let reviews = $state<AiReview[]>([]);
  let shownId = $state<string | null>(null);
  let preview = $state<AiPreview | null>(null);
  let confirmDelete = $state<AiReview | null>(null);
  let running = $state(false);
  let busy = $state(false);
  let error = $state("");

  $effect(() => {
    void revision;
    load();
  });

  async function load() {
    try {
      [status, reviews] = await Promise.all([ai.status(), ai.reviews()]);
    } catch (e) {
      error = String(e);
    }
  }

  const newestFirst = $derived([...reviews].reverse());
  const shown = $derived(newestFirst.find((r) => r.id === shownId) ?? newestFirst[0] ?? null);
  const providerLabel = $derived(
    status?.providers.find((p) => p.id === status?.provider)?.label ?? "the AI",
  );
  const local = $derived(status?.provider === "local");

  const IMPACT_ORDER = { high: 0, medium: 1, low: 2 } as const;
  const improvements = $derived(
    shown ? [...shown.improvements].sort((a, b) => IMPACT_ORDER[a.impact] - IMPACT_ORDER[b.impact]) : [],
  );
  const areaName = $derived(new Map((shown?.areas ?? []).map((a) => [a.key, a.name])));

  const series = $derived.by((): Series[] => {
    if (reviews.length < 2) return [];
    const points = reviews
      .map((r): [number, number] => [Date.parse(r.at), r.score])
      .filter(([x]) => !Number.isNaN(x));
    return [{ label: "Score", colour: "var(--accent)", points, fill: true }];
  });

  function band(score: number): [string, string] {
    if (score >= 80) return ["Strong", "pos"];
    if (score >= 60) return ["Solid", "pos"];
    if (score >= 40) return ["Building", "warn-text"];
    return ["Getting started", "neg"];
  }

  function when(iso: string): string {
    const d = new Date(iso);
    return Number.isNaN(d.getTime())
      ? iso
      : d.toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
  }

  async function showPreview() {
    busy = true;
    error = "";
    try {
      preview = await ai.preview();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function review() {
    if (!status) return;
    if (!status.previewed) {
      await showPreview();
      return;
    }
    running = true;
    error = "";
    try {
      const made = await ai.run();
      await load();
      shownId = made.id;
    } catch (e) {
      error = String(e);
    } finally {
      running = false;
    }
  }

  async function acceptAndRun() {
    try {
      status = await ai.acceptPreview();
      preview = null;
      await review();
    } catch (e) {
      error = String(e);
    }
  }

  async function remove(r: AiReview) {
    busy = true;
    try {
      await ledger.apply({ op: "review-delete", id: r.id });
      confirmDelete = null;
      if (shownId === r.id) shownId = null;
      await load();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="section-head">
  <h2>AI Review</h2>
  {#if status?.ready}
    <div class="actions">
      <button class="bare" onclick={showPreview} disabled={busy || running}>What is sent</button>
      <button onclick={review} disabled={busy || running}>
        {running ? "Reviewing…" : reviews.length ? "Review again" : "Run a review"}
      </button>
    </div>
  {/if}
</div>

{#if error}<p class="error">{error}</p>{/if}

{#if status && !status.ready}
  <div class="panel">
    <p>
      Connect an AI to get a Financial Literacy score out of 100 for your ledger, and the changes
      that would raise it.
    </p>
    <p class="note">
      Use your own Anthropic, OpenAI or Google API key, or a model running on this computer.
      Names are replaced before anything is sent.
    </p>
    <div class="actions">
      <button onclick={onsetup}>Set up AI review</button>
    </div>
  </div>
{/if}

{#if running}
  <p class="note">
    {providerLabel} is reading your ledger. This usually takes under a minute{local
      ? ", though a local model can take several"
      : ""}.
  </p>
{/if}

{#if status?.ready && !shown && !running}
  <p class="empty">
    No reviews yet. Run one to see your score{status.previewed
      ? "."
      : " — you'll see exactly what is sent first."}
  </p>
{/if}

{#if shown}
  {@const [label, tone] = band(shown.score)}
  <div class="panel top">
    <div class="score">
      <span class="number {tone}">{shown.score}</span>
      <span class="out-of">/ 100</span>
      <span class="band {tone}">{label}</span>
    </div>
    <div class="summary">
      <p>{shown.summary}</p>
      <p class="muted small">
        {when(shown.at)} · {shown.model}{shown.id !== newestFirst[0]?.id ? " · an earlier review" : ""}
      </p>
    </div>
  </div>

  <div class="columns">
    <section class="panel">
      <h3>By area</h3>
      {#each shown.areas as area (area.key)}
        <div class="area">
          <div class="area-head">
            <span>{area.name}</span>
            <span class="muted">{area.score} / {area.max}</span>
          </div>
          <div class="meter" role="meter" aria-valuemin="0" aria-valuemax={area.max} aria-valuenow={area.score} aria-label={area.name}>
            <span style="width: {area.max ? (area.score / area.max) * 100 : 0}%"></span>
          </div>
          {#if area.note}<p class="muted small">{area.note}</p>{/if}
        </div>
      {/each}
    </section>

    <section class="panel">
      <h3>What would raise it</h3>
      {#each improvements as item, i (i)}
        <div class="improvement">
          <div class="area-head">
            <strong>{item.title}</strong>
            <span class="pill {item.impact === 'high' ? 'green' : item.impact === 'medium' ? 'blue' : 'muted'}">
              {item.impact} impact
            </span>
          </div>
          {#if item.detail}<p>{item.detail}</p>{/if}
          {#if item.area}<p class="muted small">{areaName.get(item.area)}</p>{/if}
        </div>
      {:else}
        <p class="empty">No changes suggested.</p>
      {/each}

      {#if shown.strengths.length}
        <h3>Doing well</h3>
        <ul>
          {#each shown.strengths as s, i (i)}<li>{s}</li>{/each}
        </ul>
      {/if}
    </section>
  </div>

  {#if shown.figures.length}
    <section class="panel">
      <h3>The figures it was scored on</h3>
      <dl class="figures">
        {#each shown.figures as f (f.label)}
          <div><dt class="muted">{f.label}</dt><dd>{f.value}</dd></div>
        {/each}
      </dl>
    </section>
  {/if}

  <p class="muted small">
    An AI's reading of your own figures, for learning — not financial, tax or investment advice.
  </p>
{/if}

{#if reviews.length > 1}
  <section class="panel">
    <h3>Score over time</h3>
    {#if series.length}
      <LineChart
        {series}
        height={180}
        yFormat={(v) => String(Math.round(v))}
        xFormat={(v) => new Date(v).toLocaleDateString(undefined, { month: "short", year: "2-digit" })}
      />
    {/if}
    <table>
      <tbody>
        {#each newestFirst as r (r.id)}
          <tr class:on={r.id === shown?.id}>
            <td><button class="bare" onclick={() => (shownId = r.id)}>{when(r.at)}</button></td>
            <td>{r.score}</td>
            <td class="muted">{r.model}</td>
            <td><button class="bare danger" onclick={() => (confirmDelete = r)} aria-label="Delete this review">Delete</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
{:else if reviews.length === 1 && shown}
  <div class="actions">
    <button class="bare danger" onclick={() => (confirmDelete = shown)}>Delete this review</button>
  </div>
{/if}

{#if preview}
  <Modal onclose={() => (preview = null)} wide>
    <h3>What a review sends to {preview.destination}</h3>
    <p class="note">
      People, institutions, account names, payees and notes are replaced or left out. Budget,
      bucket and goal names are sent, since they are what the advice is about. Nothing is sent
      until you choose to.
    </p>
    <details open>
      <summary>Your ledger, as sent</summary>
      <pre>{preview.message}</pre>
    </details>
    <details>
      <summary>The instructions</summary>
      <pre>{preview.system}</pre>
    </details>
    <div class="actions">
      {#if status && !status.previewed}
        <button onclick={acceptAndRun} disabled={running}>Send to {providerLabel} and review</button>
      {/if}
      <button class="bare" onclick={() => (preview = null)}>Close</button>
    </div>
  </Modal>
{/if}

{#if confirmDelete}
  <Modal onclose={() => (confirmDelete = null)}>
    <p>Delete the review from {when(confirmDelete.at)} (score {confirmDelete.score})?</p>
    <div class="actions">
      <button class="danger" onclick={() => remove(confirmDelete!)} disabled={busy}>Delete</button>
      <button class="bare" onclick={() => (confirmDelete = null)}>Keep it</button>
    </div>
  </Modal>
{/if}

<style>
  .top {
    display: flex;
    gap: calc(1.5rem * var(--density, 1));
    align-items: center;
    flex-wrap: wrap;
  }
  .score {
    display: grid;
    grid-template-columns: auto auto;
    align-items: baseline;
    column-gap: 0.35rem;
  }
  .number {
    font-size: 3.2rem;
    font-weight: 700;
    line-height: 1;
  }
  .out-of {
    color: var(--dim);
  }
  .band {
    grid-column: 1 / -1;
    font-weight: 600;
  }
  .summary {
    flex: 1 1 20rem;
  }
  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(20rem, 1fr));
    gap: calc(1rem * var(--density, 1));
  }
  .area,
  .improvement {
    margin-bottom: calc(0.9rem * var(--density, 1));
  }
  .area-head {
    display: flex;
    justify-content: space-between;
    gap: 0.5rem;
    align-items: baseline;
  }
  .meter {
    height: 0.45rem;
    border-radius: calc(0.3rem * var(--round, 1));
    background: var(--raised-strong);
    overflow: hidden;
    margin: 0.3rem 0;
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .figures {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr));
    gap: calc(0.6rem * var(--density, 1));
    margin: 0;
  }
  .figures dd {
    margin: 0;
    font-weight: 600;
  }
  .small {
    font-size: 0.85em;
  }
  pre {
    white-space: pre-wrap;
    font-size: 0.8em;
    max-height: 22rem;
    overflow: auto;
  }
  details summary {
    cursor: pointer;
    color: var(--dim);
  }
  tr.on td {
    font-weight: 600;
  }
</style>
