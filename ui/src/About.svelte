<script lang="ts">
  import { updates, type UpdateInfo } from "./updates";
  import { supporters } from "./supporters";

  let version = $state("");
  let found = $state<UpdateInfo | null | undefined>(undefined);
  let busy = $state(false);
  let error = $state("");

  $effect(() => {
    updates
      .version()
      .then((v) => (version = v))
      .catch(() => {});
  });

  async function check() {
    busy = true;
    error = "";
    try {
      found = await updates.check();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function install() {
    busy = true;
    error = "";
    try {
      await updates.install();
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }
</script>

<div class="section-head">
  <h2>About</h2>
</div>

{#if error}<p class="error">{error}</p>{/if}

<div class="panel">
  <p>Home Ledger {version}</p>
  <p class="note">
    Updates come from the project's GitHub releases. Each one is signed, and this app checks
    the signature before installing anything.
  </p>
  <div class="actions">
    <button onclick={check} disabled={busy}>{busy && found === undefined ? "Checking…" : "Check for updates"}</button>
    {#if found}
      <span>{found.version} is available.</span>
      <button onclick={install} disabled={busy}>Install and restart</button>
    {:else if found === null}
      <span class="muted">This is the latest version.</span>
    {/if}
  </div>
</div>

<div class="panel">
  <p>Support Home Ledger</p>
  <p class="note">
    Home Ledger is free, with no ads and no account to sign up for. If it helps your household,
    a donation helps keep it going. It opens in your browser.
  </p>
  <div class="actions">
    <button onclick={() => updates.sponsor().catch((e) => (error = String(e)))}>♥ Sponsor</button>
  </div>
  {#if supporters.patrons.length > 0 || supporters.supporters.length > 0}
    <div class="thanks">
      {#if supporters.patrons.length > 0}
        <h4>Patrons</h4>
        <ul class="names">
          {#each supporters.patrons as name, i (i)}<li>{name}</li>{/each}
        </ul>
      {/if}
      {#if supporters.supporters.length > 0}
        <h4>Supporters</h4>
        <ul class="names">
          {#each supporters.supporters as name, i (i)}<li>{name}</li>{/each}
        </ul>
      {/if}
      <p class="note">Thank you, every one of you.</p>
    </div>
  {/if}
</div>

<style>
  .thanks {
    margin-top: 0.8rem;
    padding-top: 0.6rem;
    border-top: var(--line, 1px) solid var(--hairline);
  }
  .thanks h4 {
    margin: 0.4rem 0 0.3rem;
    font-size: 0.78rem;
    color: var(--dim);
    font-weight: 600;
  }
  .names {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem 1rem;
    list-style: none;
    padding: 0;
    margin: 0;
  }
</style>
