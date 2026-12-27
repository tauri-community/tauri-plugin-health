<script>
  import { querySamples } from '@sosweetham/tauri-plugin-health-api';

  let { range } = $props();

  let samples = $state([]);
  let error = $state('');

  $effect(() => {
    const { start, end } = range;
    error = '';
    querySamples({ metric: 'oxygenSaturation', start, end, limit: 5 })
      .then((response) => (samples = response.samples.reverse()))
      .catch((e) => {
        samples = [];
        error = String(e);
      });
  });

  const when = (ms) =>
    new Date(ms).toLocaleString(undefined, {
      month: 'short',
      day: 'numeric',
      hour: 'numeric',
      minute: '2-digit',
    });
</script>

<div class="card">
  <h2>Latest oxygen readings</h2>
  {#if error}
    <p class="error">{error}</p>
  {:else if samples.length === 0}
    <p class="muted">No readings in this range.</p>
  {:else}
    {#each samples as { id, start, value } (id)}
      <p class="row">
        <span>{when(start)}</span>
        <span>{value.toFixed(1)}%</span>
      </p>
    {/each}
  {/if}
</div>
