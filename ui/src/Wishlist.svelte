<script lang="ts">
  import { keptFolds } from "./folds";
  import Modal from "./Modal.svelte";
  import {
    ledger,
    localToday,
    money,
    wholeMoney,
    type BucketView,
    type BudgetView,
    type ClosedWishView,
    type WhenView,
    type WishlistView,
    type WishView,
  } from "./ledger";
  import { largestFirst } from "./order";

  let {
    revision,
    buckets,
    budget,
    onchanged,
  }: {
    revision: number;
    buckets: BucketView[];
    budget: BudgetView[];
    onchanged: () => void;
  } = $props();

  let view = $state<WishlistView | null>(null);
  // One dialog at a time: which, and the wish it is about.
  type Dialog = "edit" | "goal" | "plan" | "buy" | "delete";
  let dialog = $state<Dialog | null>(null);
  let wish = $state<WishView | null>(null);
  let deleting = $state<{ id: string; name: string } | null>(null);
  // Starts closed, so what is kept is that it was opened.
  const opened = keptFolds("wishlist");
  const showClosed = $derived(opened.set.has("closed"));
  let busy = $state(false);
  let error = $state("");

  let name = $state("");
  let price = $state("");
  let link = $state("");
  let priority = $state("medium");
  let bucketId = $state("");
  let notes = $state("");

  let lineId = $state("");
  let date = $state("");

  let paid = $state("");
  let paidFrom = $state("");
  let how = $state<BucketView["whenShort"]>("");
  let coverFrom = $state("");

  const ordered = $derived(largestFirst(buckets));

  // When each could be bought depends on today's date on this machine, so the
  // list is asked for apart from the ledger, and again whenever that changes.
  $effect(() => {
    void revision;
    ledger
      .wishlist()
      .then((v) => (view = v))
      .catch((e) => (error = String(e)));
  });

  const priorities = [
    { value: "high", label: "High", tone: "amber" },
    { value: "medium", label: "Medium", tone: "blue" },
    { value: "low", label: "Low", tone: "muted" },
  ];
  const priorityOf = (value: string) => priorities.find((p) => p.value === value) ?? priorities[1];

  const outcomes: Record<ClosedWishView["status"], { label: string; tone: string }> = {
    bought: { label: "Bought", tone: "green" },
    goal: { label: "Became a goal", tone: "blue" },
    planned: { label: "Planned", tone: "violet" },
    dropped: { label: "Dropped", tone: "muted" },
  };

  function format(iso: string, options: Intl.DateTimeFormatOptions): string {
    const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
    if (!m) return iso;
    return new Date(Date.UTC(+m[1], +m[2] - 1, +m[3])).toLocaleDateString(undefined, {
      ...options,
      timeZone: "UTC",
    });
  }
  const day = (iso: string) => format(iso, { month: "short", day: "numeric", year: "numeric" });

  /** The day itself when it is close; only the month when it is a guess. */
  const around = (when: WhenView) =>
    when.months < 2 ? day(when.date) : format(when.date, { month: "long", year: "numeric" });

  function plural(n: number, one: string, many: string): string {
    return `${n} ${n === 1 ? one : many}`;
  }

  function wait(when: WhenView): string {
    if (when.months < 1) return "in under a month";
    return `in about ${plural(Math.round(when.months), "month", "months")}`;
  }

  function age(days: number | null): string {
    if (days === null) return "";
    if (days === 0) return "added today";
    if (days < 14) return `on the list ${plural(days, "day", "days")}`;
    if (days < 61) return `on the list ${Math.floor(days / 7)} weeks`;
    if (days < 730) return `on the list ${Math.floor(days / 30.4375)} months`;
    return `on the list ${Math.floor(days / 365.25)} years`;
  }

  function alone(w: WishView): string {
    const from = w.bucketName;
    switch (w.alone.status) {
      case "now":
        return `${from} covers this now`;
      case "on":
        return w.spokenFor
          ? `${from} holds enough, but planned draws need it · free ${wait(w.alone)}, around ${around(w.alone)}`
          : `${from} covers this ${wait(w.alone)}, around ${around(w.alone)}`;
      case "not-fed":
        return w.spokenFor
          ? `Planned draws need what ${from} holds, and nothing goes in`
          : `${from} holds less than this, and nothing goes in`;
      case "out-of-reach":
        return `More than 10 years off at what goes into ${from}`;
      case "no-price":
        return "No price yet";
      case "no-bucket":
        return "No bucket to buy it from yet";
    }
  }

  /** What the wishes ahead of it cost this one, when they change anything. */
  function inTurn(w: WishView): string {
    if (w.ahead.length === 0) return "";
    if (w.inTurn.status === w.alone.status && w.inTurn.date === w.alone.date) return "";
    const more = w.ahead.length - 1;
    const first = `If ${w.ahead[0]}${more > 0 ? ` and ${plural(more, "other", "others")}` : ""} ${more > 0 ? "come" : "comes"} first`;
    if (w.inTurn.status === "on") return `${first}: around ${around(w.inTurn)}`;
    if (w.inTurn.status === "not-fed") return `${first}: not without more in ${w.bucketName}`;
    return `${first}: more than 10 years off`;
  }

  function show(which: Dialog, w: WishView | null) {
    dialog = which;
    wish = w;
    error = "";
  }

  function close() {
    dialog = null;
    wish = null;
    deleting = null;
    error = "";
  }

  function edit(w: WishView | null) {
    name = w?.name ?? "";
    price = w?.price ?? "";
    link = w?.link ?? "";
    priority = w?.priority ?? "medium";
    // A wish on a deleted bucket shows as unlinked rather than as a blank choice.
    bucketId = w && w.bucketName ? w.bucketId : "";
    notes = w?.notes ?? "";
    show("edit", w);
  }

  // A draw comes out of the bucket its line feeds, so a wish on a bucket is
  // planned under a line that feeds it, when there is one.
  const feeding = $derived(budget.filter((b) => wish?.bucketName && b.bucketId === wish.bucketId));
  const lines = $derived(feeding.length > 0 ? feeding : budget);
  const line = $derived(budget.find((b) => b.id === lineId) ?? null);

  function plan(w: WishView) {
    show("plan", w);
    lineId = feeding[0]?.id ?? "";
    date = w.alone.date || localToday();
  }

  function buy(w: WishView) {
    paid = w.price ?? "";
    // Nothing moves unless asked: a purchase on a card is taken out of its
    // bucket when the statement settles, and must not be taken twice.
    paidFrom = "";
    how = "";
    coverFrom = "";
    show("buy", w);
  }

  const payer = $derived(buckets.find((b) => b.id === paidFrom) ?? null);
  /** What the price takes beyond what the bucket holds, in cents. */
  const shortCents = $derived.by(() => {
    if (!payer) return 0;
    const asked = Math.round(Math.abs(Number(paid) || 0) * 100);
    return Math.max(0, asked - Math.max(0, Math.round(Number(payer.cash) * 100)));
  });

  function choosePayer() {
    how = payer?.whenShort ?? "";
    coverFrom = payer?.coverBucketId ?? "";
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
        op: "set",
        kind: "wish",
        id: wish?.id ?? "",
        record: {
          name: name.trim(),
          price: price.trim() === "" ? null : price.trim(),
          link: link.trim(),
          priority,
          bucketId,
          notes: notes.trim(),
          ...(wish ? {} : { addedOn: localToday() }),
        },
      }),
    );
  }

  function setStatus(id: string, status: "" | "dropped") {
    run(() =>
      ledger.apply({
        op: "set",
        kind: "wish",
        id,
        record: { status, closedOn: status ? localToday() : "" },
      }),
    );
  }

  function saveBuy() {
    run(() =>
      ledger.apply({
        op: "wish-buy",
        id: wish!.id,
        paid: paid.trim() === "" ? null : paid.trim(),
        bucketId: paidFrom,
        on: localToday(),
        ...(shortCents > 0 && how
          ? { cover: { bucketId: paidFrom, how, fromBucketId: how === "bucket" ? coverFrom : "" } }
          : {}),
      }),
    );
  }

  async function openPage(w: WishView) {
    error = "";
    try {
      await ledger.wishOpen(w.id);
    } catch (e) {
      error = String(e);
    }
  }
</script>

{#if view}
  <section class="tiles">
    <article class="tile">
      <div class="tile-label">On the list</div>
      <div class="tile-figure">{view.wishes.length}</div>
      <div class="tile-note">
        {view.wishes.length === 0 ? "nothing yet" : "none of it counted in your goals"}
      </div>
    </article>
    <article class="tile">
      <div class="tile-label">All of it comes to</div>
      <div class="tile-figure">{money(view.total)}</div>
      <div class="tile-note">
        {view.priced === view.wishes.length
          ? "everything on the list"
          : `across the ${view.priced} with a price`}
      </div>
    </article>
    <article class="tile">
      <div class="tile-label">Covered now</div>
      <div class="tile-figure" class:pos={view.coveredNow > 0}>{view.coveredNow}</div>
      <div class="tile-note">bought one after another, most wanted first</div>
    </article>
  </section>

  <div class="section-head">
    <h2>{plural(view.wishes.length, "wish", "wishes")}</h2>
    {#if !dialog}<button onclick={() => edit(null)} disabled={busy}>+ Wish</button>{/if}
  </div>
{/if}

{#if error && !dialog}<p class="error">{error}</p>{/if}

{#if dialog === "edit"}
  <Modal onclose={close}>
    {#if error}<p class="error">{error}</p>{/if}
    <form class="panel" onsubmit={(e) => { e.preventDefault(); save(); }}>
      <h3>{wish ? `Edit ${wish.name}` : "Add a wish"}</h3>
      <label class="field">
        <span>Name</span>
        <input bind:value={name} required placeholder="Headphones, a standing desk" />
      </label>
      <label class="field">
        <span>Price</span>
        <input bind:value={price} inputmode="decimal" placeholder="optional" />
      </label>
      <label class="field">
        <span>Priority</span>
        <select bind:value={priority}>
          {#each priorities as p (p.value)}<option value={p.value}>{p.label}</option>{/each}
        </select>
      </label>
      <label class="field">
        <span>Buy it from</span>
        <select bind:value={bucketId}>
          <option value="">Not decided yet</option>
          {#each ordered as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
        </select>
      </label>
      <p class="note">
        With a price and a bucket, the list says when that bucket could cover it. Wishes on the same
        bucket go by priority, then by price, highest first.
      </p>
      <label class="field">
        <span>Link</span>
        <input bind:value={link} placeholder="optional" autocapitalize="off" spellcheck="false" />
      </label>
      <label class="field"><span>Notes</span><input bind:value={notes} placeholder="optional" /></label>
      <div class="actions">
        <button type="submit" disabled={busy || name.trim() === ""}>{busy ? "Saving…" : "Save"}</button>
        <button type="button" class="bare" onclick={close}>Cancel</button>
      </div>
    </form>
  </Modal>
{:else if dialog === "goal" && wish}
  {@const w = wish}
  <Modal onclose={close}>
    {#if error}<p class="error">{error}</p>{/if}
    <div class="panel">
      <h3>Make {w.name} a goal</h3>
      <p class="note">
        It leaves the list and joins Goals{w.price ? `, with ${money(w.price)} as its target` : ""}{w.bucketName
          ? `, saved in ${w.bucketName}`
          : ""}. Give it a date there to see what it needs each month.
      </p>
      <div class="actions">
        <button
          disabled={busy}
          onclick={() => run(() => ledger.apply({ op: "wish-goal", id: w.id, on: localToday() }))}
        >
          {busy ? "Working…" : "Create the goal"}
        </button>
        <button class="bare" onclick={close}>Cancel</button>
      </div>
    </div>
  </Modal>
{:else if dialog === "plan" && wish}
  {@const w = wish}
  <Modal onclose={close}>
    {#if error}<p class="error">{error}</p>{/if}
    <form
      class="panel"
      onsubmit={(e) => {
        e.preventDefault();
        run(() =>
          ledger.apply({ op: "wish-draw", id: w.id, budgetId: lineId, date, on: localToday() }),
        );
      }}
    >
      <h3>Plan {w.name}</h3>
      <p class="note">
        It leaves the list and becomes a one-time planned draw of {money(w.price ?? "0")}, which
        Planning and the Calendar count from then on.
      </p>
      <label class="field">
        <span>Budget line</span>
        <select bind:value={lineId} required>
          <option value="" disabled>Choose a line</option>
          {#each lines as b (b.id)}
            <option value={b.id}>{b.name}{b.bucketName ? ` · feeds ${b.bucketName}` : ""}</option>
          {/each}
        </select>
      </label>
      {#if budget.length === 0}
        <p class="note warn-text">A planned draw sits under a budget line. Add one on the Budget page first.</p>
      {:else if line && !line.bucketName}
        <p class="note warn-text">{line.name} feeds no bucket, so Planning has nowhere to take this from.</p>
      {:else if w.bucketName && feeding.length === 0}
        <p class="note warn-text">
          No budget line feeds {w.bucketName}, so this comes out of the bucket the line you choose feeds.
        </p>
      {/if}
      <label class="field">
        <span>Buy it on</span>
        <input type="date" bind:value={date} min={localToday()} required />
      </label>
      <div class="actions">
        <button type="submit" disabled={busy || !lineId}>{busy ? "Working…" : "Plan it"}</button>
        <button type="button" class="bare" onclick={close}>Cancel</button>
      </div>
    </form>
  </Modal>
{:else if dialog === "buy" && wish}
  <Modal onclose={close}>
    {#if error}<p class="error">{error}</p>{/if}
    <form class="panel" onsubmit={(e) => { e.preventDefault(); saveBuy(); }}>
      <h3>Bought {wish.name}</h3>
      <label class="field">
        <span>What it cost</span>
        <input
          bind:value={paid}
          inputmode="decimal"
          required={paidFrom !== ""}
          placeholder={paidFrom ? "" : "optional"}
        />
      </label>
      <label class="field">
        <span>Take it out of</span>
        <select bind:value={paidFrom} onchange={choosePayer}>
          <option value="">No bucket, just mark it bought</option>
          {#each ordered as b (b.id)}<option value={b.id}>{b.name} · {money(b.cash)}</option>{/each}
        </select>
      </label>
      {#if payer && shortCents > 0}
        <label class="field">
          <span>{payer.name} holds {money(payer.cash)}; the other {money((shortCents / 100).toFixed(2))}</span>
          <select bind:value={how} required>
            <option value="" disabled>Choose where it comes from</option>
            <option value="bucket">Comes from another bucket</option>
            <option value="everyday">Was paid from everyday money</option>
            <option value="negative">Leaves this bucket below zero</option>
          </select>
        </label>
        {#if how === "bucket"}
          <label class="field">
            <span>From</span>
            <select bind:value={coverFrom} required>
              <option value="" disabled>Choose a bucket</option>
              {#each ordered.filter((b) => b.id !== paidFrom && !b.locked) as b (b.id)}
                <option value={b.id}>{b.name} · {money(b.cash)}</option>
              {/each}
            </select>
          </label>
        {/if}
      {/if}
      <p class="note">
        {#if !payer}
          No balance changes. Leave it so if you paid by card: settling the statement takes it out of
          its bucket.
        {:else if payer.accountName}
          {payer.accountName} follows its buckets down. If this is on a card statement too, settling
          that would take it out twice.
        {:else}
          {payer.name} doesn't say which account it's kept in, so no account changes.
        {/if}
      </p>
      <div class="actions">
        <button type="submit" disabled={busy}>{busy ? "Working…" : "Mark it bought"}</button>
        <button type="button" class="bare" onclick={close}>Cancel</button>
      </div>
    </form>
  </Modal>
{:else if dialog === "delete" && deleting}
  {@const gone = deleting}
  <Modal onclose={close}>
    {#if error}<p class="error">{error}</p>{/if}
    <div class="warn-box">
      <p>
        Delete <strong>{gone.name}</strong> for good? To keep a record that you decided against
        something, drop it instead.
      </p>
      <div class="actions">
        <button
          disabled={busy}
          onclick={() => run(() => ledger.apply({ op: "delete", kind: "wish", id: gone.id }))}
        >
          Delete
        </button>
        <button class="bare" onclick={close}>Keep it</button>
      </div>
    </div>
  </Modal>
{/if}

{#if view}
  {#if view.wishes.length === 0}
    <div class="empty-state">
      <p><strong>Nothing on the list</strong></p>
      <p class="muted">
        A wish is something you want but have not committed to. Put it here with a price and the
        bucket you would buy it from, and see when you could afford it, and what it would hold up.
      </p>
      <button onclick={() => edit(null)}>Add your first wish</button>
    </div>
  {:else}
    <div class="cards">
      {#each view.wishes as w (w.id)}
        {@const p = priorityOf(w.priority)}
        {@const after = inTurn(w)}
        <article class="card">
          <div class="card-top">
            <span class="pill {p.tone}">{p.label}</span>
            <span class="card-where">{age(w.daysListed)}</span>
          </div>
          <div class="card-name">{w.name}</div>
          <div class="card-figure">{w.price ? money(w.price) : "—"}</div>
          <div class="card-note wraps" class:pos={w.alone.status === "now"} data-when={w.alone.status}>
            {alone(w)}
          </div>
          {#if after}<div class="card-note wraps" data-turn={w.inTurn.status}>{after}</div>{/if}
          {#if w.notes}<div class="card-note wraps">{w.notes}</div>{/if}
          <div class="card-actions ways">
            <button onclick={() => buy(w)} disabled={busy}>Bought</button>
            <button onclick={() => show("goal", w)} disabled={busy}>Make it a goal</button>
            <button
              onclick={() => plan(w)}
              disabled={busy || !w.price}
              title={w.price ? "Plan the day you buy it" : "Give it a price first"}>Plan it</button
            >
          </div>
          <div class="card-actions ways">
            {#if w.link}
              <button class="bare" onclick={() => openPage(w)} title={w.link}>Open page ↗</button>
            {/if}
            <button class="bare" onclick={() => edit(w)} disabled={busy}>Edit</button>
            <button class="bare" onclick={() => setStatus(w.id, "dropped")} disabled={busy}>Drop</button>
            <button
              class="bare danger"
              onclick={() => { show("delete", null); deleting = w; }}
              disabled={busy}
              title="Delete">×</button
            >
          </div>
        </article>
      {/each}
    </div>
  {/if}

  {#if view.closed.length > 0}
    <button class="group-head fold" onclick={() => opened.toggle("closed")} aria-expanded={showClosed}>
      <span class="chevron">{showClosed ? "▾" : "▸"}</span>
      <span>Off the list</span>
      <span class="group-count">{view.closed.length}</span>
    </button>
    {#if showClosed}
      <ul class="rows">
        {#each view.closed as w (w.id)}
          <li class="row">
            <div class="row-main">
              <div class="row-name">{w.name}</div>
              <div class="row-meta">
                <span class="pill {outcomes[w.status].tone}">{outcomes[w.status].label}</span>
                {day(w.closedOn)}{#if w.daysListed !== null}
                  · after {plural(w.daysListed, "day", "days")} on the list{/if}
                {#if w.paid && w.price && w.paid !== w.price} · listed at {wholeMoney(w.price)}{/if}
              </div>
            </div>
            <span class="row-amount">{w.paid ?? w.price ? money((w.paid ?? w.price)!) : ""}</span>
            <div class="row-actions">
              <button
                class="bare"
                onclick={() => setStatus(w.id, "")}
                disabled={busy}
                title={w.status === "dropped"
                  ? "Put it back on the list"
                  : "Put it back on the list; what it became, and any money spent, stays as it is"}
                >Put back</button
              >
              <button
                class="bare danger"
                onclick={() => { show("delete", null); deleting = w; }}
                disabled={busy}
                title="Delete">×</button
              >
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
{/if}

<style>
  .wraps {
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .ways {
    flex-wrap: wrap;
  }
  .empty-state {
    max-width: 26rem;
    margin: 3rem auto;
    text-align: center;
  }
  .empty-state p {
    margin: 0 0 0.5rem;
  }
</style>
