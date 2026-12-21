<script lang="ts">
  import { ai, type AiStatus } from "./ledger";

  let status = $state<AiStatus | null>(null);
  let provider = $state("");
  let model = $state("");
  let endpoint = $state("");
  let prompt = $state("");
  let key = $state("");
  let models = $state<string[]>([]);
  let busy = $state(false);
  let error = $state("");
  let said = $state("");

  const KEY_FROM: Record<string, string> = {
    anthropic: "console.anthropic.com",
    openai: "platform.openai.com",
    google: "aistudio.google.com",
  };

  const chosen = $derived(status?.providers.find((p) => p.id === provider) ?? null);
  const promptIsOwn = $derived(
    status !== null && prompt.trim() !== "" && prompt.trim() !== status.defaultBasePrompt.trim(),
  );

  function adopt(next: AiStatus) {
    status = next;
    provider = next.provider || "anthropic";
    model = next.model || (provider === "anthropic" ? next.defaultModel : "");
    endpoint = next.endpoint || next.defaultEndpoint;
    prompt = next.basePrompt || next.defaultBasePrompt;
  }

  $effect(() => {
    ai.status().then(adopt).catch((e) => (error = String(e)));
  });

  function pick(next: string) {
    provider = next;
    models = [];
    if (!status) return;
    if (next === status.provider && status.model) model = status.model;
    else model = next === "anthropic" ? status.defaultModel : "";
  }

  async function run(action: () => Promise<AiStatus | void>, done: string) {
    busy = true;
    error = "";
    said = "";
    try {
      const next = await action();
      if (next) status = next;
      said = done;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  const save = () =>
    run(async () => {
      const next = await ai.saveSettings(provider, model, endpoint, prompt);
      adopt(next);
      return next;
    }, "Saved.");

  const saveKey = () =>
    run(async () => {
      const next = await ai.saveKey(provider, key);
      key = "";
      return next;
    }, "Key saved.");

  const listModels = () =>
    run(async () => {
      models = await ai.models(provider, endpoint);
      if (models.length === 0) throw new Error("no models were offered");
    }, "Models listed — pick one in the model box.");
</script>

<div class="section-head">
  <h2>AI review</h2>
</div>

{#if error}<p class="error">{error}</p>{/if}
{#if said}<p class="ok">{said}</p>{/if}

{#if status}
  <div class="panel">
    <p class="note">
      An AI reads your ledger and gives it a Financial Literacy score out of 100, with changes
      that would raise it. Names of people, institutions, accounts and payees are replaced
      before anything is sent, and you can see exactly what goes before the first review.
    </p>
    <p class="note">
      ChatGPT, Claude and Gemini subscriptions cannot be used by other apps. Cloud providers
      need an API key from their developer site, billed per use (a review usually costs a few
      cents). A local model needs no key, and your ledger never leaves this computer.
    </p>

    <label class="field">
      <span>Provider</span>
      <select value={provider} onchange={(e) => pick(e.currentTarget.value)}>
        {#each status.providers as p (p.id)}
          <option value={p.id}>{p.label}</option>
        {/each}
      </select>
    </label>

    {#if provider === "local"}
      <label class="field">
        <span>Server address</span>
        <input bind:value={endpoint} placeholder={status.defaultEndpoint} autocomplete="off" />
      </label>
      <p class="note">
        Any server that speaks the OpenAI chat API: Ollama is at
        <code>http://localhost:11434/v1</code>, LM Studio at <code>http://localhost:1234/v1</code>.
        A larger model gives a much better review.
      </p>
    {/if}

    <label class="field">
      <span>Model</span>
      <input bind:value={model} list="ai-models" autocomplete="off" placeholder="choose or type a model" />
      <datalist id="ai-models">
        {#each models as m (m)}<option value={m}></option>{/each}
      </datalist>
    </label>
    <div class="actions">
      <button
        class="bare"
        onclick={listModels}
        disabled={busy || (chosen?.needsKey === true && !chosen.hasKey)}
        title={chosen?.needsKey && !chosen.hasKey ? "Save a key first" : ""}
      >
        List available models
      </button>
    </div>

    <label class="field">
      <span>Base prompt</span>
      <textarea bind:value={prompt} rows="9"></textarea>
    </label>
    <p class="note">
      The scoring rubric and answer format are always added after this, so every review is
      scored the same way.
      {#if promptIsOwn}
        <button class="bare" onclick={() => (prompt = status!.defaultBasePrompt)}>
          Use the built-in prompt
        </button>
      {/if}
    </p>
    <details>
      <summary>What is added after the base prompt</summary>
      <pre class="fixed">{status.fixedPrompt}</pre>
    </details>

    <div class="actions">
      <button onclick={save} disabled={busy}>{busy ? "Saving…" : "Save"}</button>
    </div>
  </div>

  {#if chosen && provider !== "local"}
    <div class="panel">
      <p class="note">
        {#if chosen.hasKey}
          Your {chosen.label} key is stored in this computer's keychain.
        {:else}
          No {chosen.label} key yet. Create one at {KEY_FROM[provider]}.
        {/if}
      </p>
      {#if chosen.hasKey}
        <div class="actions">
          <button onclick={() => run(() => ai.forgetKey(provider), "Key removed.")} disabled={busy}>
            Forget the key
          </button>
        </div>
      {/if}
      <label class="field">
        <span>{chosen.hasKey ? "Replace key" : "API key"}</span>
        <input type="password" bind:value={key} autocomplete="off" />
      </label>
      <div class="actions">
        <button onclick={saveKey} disabled={busy || key.trim() === ""}>Save key</button>
      </div>
    </div>
  {:else if chosen && provider === "local"}
    <details class="panel">
      <summary>The server needs a key</summary>
      <p class="note">Most local servers don't. If yours does, it is kept in the keychain.</p>
      <label class="field">
        <span>{chosen.hasKey ? "Replace key" : "Key"}</span>
        <input type="password" bind:value={key} autocomplete="off" />
      </label>
      <div class="actions">
        <button onclick={saveKey} disabled={busy || key.trim() === ""}>Save key</button>
        {#if chosen.hasKey}
          <button onclick={() => run(() => ai.forgetKey(provider), "Key removed.")} disabled={busy}>
            Forget the key
          </button>
        {/if}
      </div>
    </details>
  {/if}
{/if}

<style>
  textarea {
    width: 100%;
    box-sizing: border-box;
    min-width: 0;
    resize: vertical;
    line-height: 1.45;
  }
  details summary {
    cursor: pointer;
    color: var(--dim);
  }
  .fixed {
    white-space: pre-wrap;
    font-size: 0.85em;
    color: var(--dim);
    max-height: 18rem;
    overflow: auto;
  }
  code {
    font-size: 0.9em;
  }
</style>
