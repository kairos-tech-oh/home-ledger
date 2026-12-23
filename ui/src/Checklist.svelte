<script lang="ts">
  // What is left to set up, on the dashboard until it is done or hidden.
  import type { Step } from "./setup-steps.svelte";

  let {
    steps,
    onopen,
    onhide,
  }: { steps: Step[]; onopen: (page: string) => void; onhide: () => void } = $props();

  const required = $derived(steps.filter((s) => !s.optional));
  const done = $derived(required.filter((s) => s.done).length);
</script>

<section class="panel" aria-label="Getting started">
  <div class="top">
    <h3>Getting started</h3>
    <span class="muted">
      {done === required.length ? "Ready to use" : `${done} of ${required.length} done`}
    </span>
  </div>
  <ul>
    {#each steps as step (step.page)}
      <li class:done={step.done}>
        <span class="mark" class:pos={step.done} role="img" aria-label={step.done ? "Done" : "To do"}>
          {step.done ? "✓" : "○"}
        </span>
        <span class="what">
          <span class="name">{step.title}</span>
          {#if step.optional}<span class="pill muted">Optional</span>{/if}
          {#if !step.done}<span class="hint">{step.hint}</span>{/if}
        </span>
        {#if !step.done}
          <button class="bare" onclick={() => onopen(step.page)}>Go to {step.where}</button>
        {/if}
      </li>
    {/each}
  </ul>
  <div class="actions foot">
    <button class="bare" onclick={onhide}>Hide this checklist</button>
    <span class="muted">You can turn it back on in Settings.</span>
  </div>
</section>

<style>
  .top,
  li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .top {
    justify-content: space-between;
    font-size: 0.75rem;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.3rem;
  }
  li {
    min-height: 1.9rem;
    font-size: 0.82rem;
  }
  .mark {
    width: 1rem;
    text-align: center;
  }
  .what {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.1rem 0.5rem;
  }
  .done .name,
  .hint {
    color: var(--dim);
  }
  .hint {
    font-size: 0.75rem;
  }
  .foot {
    align-items: center;
    font-size: 0.75rem;
  }
</style>
