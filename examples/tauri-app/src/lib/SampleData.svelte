<script>
  import { fillWithSampleData, removeSampleData, sampleCount } from './sampleData.js';

  let { platform, onchange } = $props();

  let count = $state(sampleCount());
  let busy = $state(false);
  let error = $state('');

  async function run(action) {
    busy = true;
    error = '';
    try {
      await action();
    } catch (e) {
      error = e?.message ?? String(e);
    } finally {
      busy = false;
      count = sampleCount();
      onchange?.();
    }
  }
</script>

<div class="card">
  <h2>Sample data</h2>
  <button disabled={busy} onclick={() => run(() => fillWithSampleData(platform))}>
    Fill with sample data
  </button>
  {#if count > 0}
    <button disabled={busy} onclick={() => run(removeSampleData)}>Remove it</button>
  {/if}
  <p class="muted">
    {#if busy}
      Working…
    {:else if count > 0}
      {count.toLocaleString()} made-up records from this app.
    {:else}
      Writes a month of made-up steps, sleep, workouts and more.
    {/if}
  </p>
  {#if error}
    <p class="error">{error}</p>
  {/if}
</div>
