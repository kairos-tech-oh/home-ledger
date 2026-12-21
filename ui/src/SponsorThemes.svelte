<script lang="ts">
  // The sponsor theme packs, in Settings → Appearance: sign in with GitHub
  // once, then check for new themes the way About checks for a new version.
  import { onDestroy } from "svelte";
  import { sponsorThemes, type Checked, type SignIn, type SponsorStatus } from "./sponsorThemes";
  import { updates } from "./updates";
  import { privacy } from "./privacy.svelte";

  let { onchanged }: { onchanged: () => void } = $props();

  let status = $state<SponsorStatus | null>(null);
  let signing = $state<SignIn | null>(null);
  let busy = $state(false);
  let error = $state("");
  let result = $state<Checked | null>(null);
  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | null = null;

  async function load() {
    try {
      status = await sponsorThemes.status();
    } catch (e) {
      error = String(e);
    }
  }

  $effect(() => {
    load();
  });

  function stopWaiting() {
    if (timer) clearTimeout(timer);
    timer = null;
    signing = null;
  }
  onDestroy(stopWaiting);

  async function signIn() {
    error = "";
    result = null;
    busy = true;
    try {
      signing = await sponsorThemes.signIn();
      wait(signing.interval);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  // GitHub says how long to wait between looks; never sooner.
  function wait(seconds: number) {
    timer = setTimeout(look, Math.max(seconds, 5) * 1000);
  }

  async function look() {
    if (!signing) return;
    try {
      const got = await sponsorThemes.signInCheck(signing.deviceCode);
      if (got.state === "waiting") return wait(got.interval);
      stopWaiting();
      if (got.state === "done") {
        await load();
        await check();
      } else {
        error =
          got.state === "expired"
            ? "The code ran out before it was entered. Sign in again for a new one."
            : "The sign-in was turned down on GitHub.";
      }
    } catch (e) {
      stopWaiting();
      error = String(e);
    }
  }

  async function copyCode() {
    if (!signing) return;
    try {
      await navigator.clipboard.writeText(signing.userCode);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      // The code is on screen to type instead.
    }
  }

  async function check() {
    error = "";
    result = null;
    busy = true;
    try {
      result = await sponsorThemes.check();
      if (result.added.length || result.updated.length) onchanged();
    } catch (e) {
      error = String(e);
      await load();
    } finally {
      busy = false;
    }
  }

  async function signOut() {
    error = "";
    result = null;
    try {
      await sponsorThemes.signOut();
      await load();
    } catch (e) {
      error = String(e);
    }
  }

  const noAccess = $derived(error.includes("does not have the sponsor themes"));
</script>

{#if status?.available}
  <div class="panel settings-card">
    <div class="setting">
      <div class="setting-text">
        <span class="setting-name">Sponsor themes</span>
        <p class="note">
          Colour themes for people who sponsor Home Ledger, and a pack that grows. New and
          changed ones come in when you check; your own themes are never touched. To change
          one of these, use Copy as new, since a check puts the pack's colours back.
        </p>
      </div>
    </div>

    {#if privacy.demo}
      <p class="note">Turn demo mode off to bring in sponsor themes.</p>
    {:else if signing}
      <div class="code-box">
        <p>
          Enter this code on the GitHub page that just opened, then come back. This page
          notices on its own.
        </p>
        <div class="code-row">
          <code class="code">{signing.userCode}</code>
          <button class="bare" onclick={copyCode}>{copied ? "Copied" : "Copy"}</button>
        </div>
        <p class="note">
          No page? Open <strong>{signing.verificationUri}</strong> in your browser.
        </p>
        <div class="actions">
          <span class="muted">Waiting for GitHub…</span>
          <button class="bare" onclick={stopWaiting}>Cancel</button>
        </div>
      </div>
    {:else if status.signedIn}
      <div class="actions">
        <button onclick={check} disabled={busy}>
          {busy ? "Checking…" : "Check for new sponsor themes"}
        </button>
        <span class="muted">
          Signed in{status.login ? ` as ${status.login}` : ""}.
        </span>
        <button class="bare" onclick={signOut} disabled={busy}>Sign out</button>
      </div>
    {:else}
      <div class="actions">
        <button onclick={signIn} disabled={busy}>Sign in with GitHub</button>
        <span class="muted">With the GitHub account you sponsor from.</span>
      </div>
    {/if}

    {#if result}
      <p class="ok theme-msg">
        {#if result.added.length}Added {result.added.join(", ")}.{/if}
        {#if result.updated.length}Updated {result.updated.join(", ")}.{/if}
        {#if !result.added.length && !result.updated.length}
          You have every sponsor theme ({result.unchanged}).
        {/if}
        {#if result.added.length}Choose one under Colours above.{/if}
      </p>
      {#if result.skipped.length}
        <p class="note">Not themes this version can read: {result.skipped.join(", ")}.</p>
      {/if}
    {/if}
    {#if error}
      <p class="error theme-msg">{error}</p>
      {#if noAccess}
        <div class="actions">
          <button onclick={() => updates.sponsor().catch((e) => (error = String(e)))}>
            ♥ Sponsor
          </button>
        </div>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .code-box {
    padding: 0.4rem 0;
  }
  .code-box p {
    margin: 0.2rem 0;
  }
  .code-row {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    margin: 0.5rem 0;
  }
  .code {
    font-size: 1.4rem;
    letter-spacing: 0.15em;
    font-weight: 600;
    padding: 0.2rem 0.6rem;
    border: 1px solid var(--hairline);
    border-radius: 6px;
  }
</style>
