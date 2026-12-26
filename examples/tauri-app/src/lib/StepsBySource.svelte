<script>
  import { listSources, queryAggregated } from '@sosweetham/tauri-plugin-health-api';

  let { range } = $props();

  let rows = $state([]);
  let error = $state('');

  $effect(() => {
    const { start, end, bucket } = range;
    error = '';
    Promise.all([
      listSources({ metric: 'steps', start, end }),
      queryAggregated({ metric: 'steps', start, end, bucket, separateBySource: true }),
    ])
      .then(([{ sources }, { buckets }]) => {
        rows = sources
          .map(({ id, name }) => ({
            id,
            name: name ?? id,
            steps: buckets
              .filter((bucket) => bucket.sourceId === id)
              .reduce((sum, bucket) => sum + bucket.value, 0),
          }))
          .sort((a, b) => b.steps - a.steps);
      })
      .catch((e) => {
        rows = [];
        error = String(e);
      });
  });
</script>

<div class="card">
  <h2>Steps by source</h2>
  {#if error}
    <p class="error">{error}</p>
  {:else if rows.length === 0}
    <p class="muted">Nothing recorded steps in this range.</p>
  {:else}
    {#each rows as row (row.id)}
      <p class="row">
        <span>{row.name}</span>
        <span>{Math.round(row.steps).toLocaleString()}</span>
      </p>
    {/each}
    <p class="muted">
      Sources can overlap, so these can add up to more than the total.
    </p>
  {/if}
</div>
