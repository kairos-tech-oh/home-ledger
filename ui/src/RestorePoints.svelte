<script lang="ts">
  import { restore, when, type DocumentPreview, type RestorePoints } from "./ledger";

  // Earlier copies of the ledger the source of truth kept, and putting one
  // back. Every figure and every check is Rust's; this lists, previews and
  // asks.
  let { onrestored }: { onrestored: () => void } = $props();

  let open = $state(false);
  let found = $state<RestorePoints | null>(null);
  let loading = $state(false);
  let error = $state("");
  let picked = $state<string | null>(null);
  let preview = $state<DocumentPreview | null>(null);
  let busy = $state(false);
  let done = $state("");

  async function load() {
    loading = true;
    error = "";
    try {
      found = await restore.points();
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function toggle() {
    open = !open;
    if (open && !found) load();
  }

  async function look(id: string) {
    picked = id;
    preview = null;
    done = "";
    error = "";
    try {
      preview = await restore.preview(id);
    } catch (e) {
      error = String(e);
      picked = null;
    }
  }

  async function putBack() {
    if (!picked) return;
    busy = true;
    error = "";
    try {
      await restore.apply(picked);
      done = "That copy is the ledger again. What it replaced is kept as an earlier copy too, where the store keeps them.";
      picked = null;
      preview = null;
      onrestored();
      await load();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  const size = (n: number) => (n >= 1024 * 1024 ? `${(n / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`);
  const earlier = $derived(found?.points.filter((p) => !p.current) ?? []);
  const counts = (p: DocumentPreview) =>
    [
      [p.report.accounts, "account"],
      [p.report.income, "income stream"],
      [p.report.budget, "budget line"],
      [p.report.buckets, "bucket"],
      [p.report.holdings, "holding"],
      [p.report.goals, "goal"],
      [p.report.wishes, "wishlist item"],
      [p.report.reconciliations, "statement"],
    ]
      .filter(([n]) => (n as number) > 0)
      .map(([n, what]) => `${n} ${what}${n === 1 ? "" : "s"}`)
      .join(", ");
</script>

<div class="section-head restore-head">
  <button class="group-head fold" onclick={toggle} aria-expanded={open}>
    <span class="chevron">{open ? "▾" : "▸"}</span>
    <span>Earlier copies</span>
    <span class="group-count">put the ledger back as it was</span>
  </button>
</div>

{#if open}
  {#if error}<p class="error">{error}</p>{/if}
  {#if done}<p class="pos">{done}</p>{/if}
  {#if loading}
    <p class="muted">Asking the source of truth…</p>
  {:else if found}
    <p class="note">
      Copies of the ledger that <strong>{found.store}</strong> kept. Putting one back replaces the
      whole ledger with it, so look at what it holds first.
    </p>
    {#if found.note}<p class="muted">{found.note}</p>{/if}
    {#if earlier.length}
      <ul class="rows">
        {#each earlier as point (point.id)}
          <li class="row" class:picked={picked === point.id}>
            <div class="row-main">
              <span>{when(point.savedAt)}</span>
              <span class="muted">{size(point.size)}</span>
            </div>
            <button class="bare" onclick={() => look(point.id)} disabled={busy}>Look</button>
          </li>
          {#if picked === point.id && preview}
            <li class="preview">
              <p>
                This copy holds {counts(preview) || "nothing this app understands"}.
                {#if preview.replaces > 0}It replaces the {preview.replaces} records the ledger holds now.{/if}
              </p>
              {#if preview.report.skipped.length}
                <p class="warn-text">Rows that would be left out: {preview.report.skipped.join("; ")}</p>
              {/if}
              <div class="actions">
                <button onclick={putBack} disabled={busy}>{busy ? "Putting it back…" : "Put this copy back"}</button>
                <button class="bare" onclick={() => { picked = null; preview = null; }}>Cancel</button>
              </div>
            </li>
          {/if}
        {/each}
      </ul>
    {/if}
  {/if}
{/if}

<style>
  .restore-head {
    margin-top: 1.5rem;
  }
  .restore-head .group-head {
    margin-top: 0;
  }
  li.picked {
    background: var(--raised);
  }
  li.preview {
    list-style: none;
    padding: 0.5rem 0.8rem 0.8rem;
    border-left: 2px solid var(--accent);
    margin-bottom: 0.4rem;
  }
</style>
