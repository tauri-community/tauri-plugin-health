<script>
  import { queryAggregated } from '@sosweetham/tauri-plugin-health-api';

  let { title, metric, range } = $props();

  let buckets = $state([]);
  let error = $state('');
  let loading = $state(false);

  $effect(() => {
    const { start, end, bucket } = range;
    loading = true;
    error = '';
    queryAggregated({ metric, start, end, bucket })
      .then((response) => (buckets = response.buckets))
      .catch((e) => {
        buckets = [];
        error = String(e);
      })
      .finally(() => (loading = false));
  });

  const total = $derived(buckets.reduce((sum, b) => sum + b.value, 0));
  const max = $derived(Math.max(1, ...buckets.map((b) => b.value)));
  const UNIT_LABELS = { count: '', percent: '%', breathsPerMinute: 'breaths/min' };
  const unit = $derived(UNIT_LABELS[buckets[0]?.unit] ?? buckets[0]?.unit ?? '');
  // These come back as averages, so adding their buckets up means nothing.
  const isAvg = $derived(
    [
      'heartRate',
      'restingHeartRate',
      'heartRateVariability',
      'oxygenSaturation',
      'respiratoryRate',
    ].includes(metric),
  );
  const measure = $derived(buckets[0]?.measure);

  function fmt(value) {
    return value >= 100 ? Math.round(value).toLocaleString() : value.toFixed(1);
  }
</script>

<div class="card">
  <h2>
    <span>{title}{#if measure}<span class="muted"> ({measure.toUpperCase()})</span>{/if}</span>
    <span class="total">
      {#if buckets.length > 0}
        {isAvg
          ? `${fmt(total / buckets.length)} avg ${unit}`
          : `${fmt(total)} ${unit}`}
      {/if}
    </span>
  </h2>
  {#if loading}
    <p class="muted">Loading…</p>
  {:else if error}
    <p class="error">{error}</p>
  {:else if buckets.length === 0}
    <p class="muted">No data in range.</p>
  {:else}
    <div class="bars">
      {#each buckets as bucket (bucket.start)}
        <div
          class="bar"
          style:height={`${(bucket.value / max) * 100}%`}
          title={`${new Date(bucket.start).toLocaleString()}: ${fmt(bucket.value)} ${bucket.unit}`}
        ></div>
      {/each}
    </div>
  {/if}
</div>
