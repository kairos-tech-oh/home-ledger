<script lang="ts">
  // Shown as each getting-started step is done, pointing to the next one.
  import Modal from "./Modal.svelte";
  import type { Step } from "./setup-steps.svelte";

  let {
    finished,
    next,
    onopen,
    onclose,
  }: {
    finished: Step;
    /** The next step to do, or null when none are left. */
    next: Step | null;
    onopen: (page: string) => void;
    onclose: () => void;
  } = $props();
</script>

<Modal {onclose}>
  <div class="panel">
    <h3>{finished.finished}</h3>
    {#if next}
      <p>
        {next.optional ? "Everything you need is set up. If you like, next:" : "Next:"}
        <strong>{next.title.toLowerCase()}</strong>. {next.hint}
      </p>
      <div class="actions">
        <button onclick={() => onopen(next.page)}>Go to {next.where}</button>
        <button class="bare" onclick={onclose}>Stay on this page</button>
      </div>
    {:else}
      <p>That was the last step. Your ledger is ready to use.</p>
      <div class="actions">
        <button onclick={() => onopen("dashboard")}>Go to Dashboard</button>
        <button class="bare" onclick={onclose}>Stay on this page</button>
      </div>
    {/if}
  </div>
</Modal>

<style>
  p {
    margin: 0.2rem 0 0.4rem;
    font-size: 0.85rem;
  }
</style>
