<script>
  import { queryAggregated } from '@sosweetham/tauri-plugin-health-api';

  let { title, metric, range } = $props();

  let buckets = $state([]);
  let error = $state('');
  let loading = $state(true);

  $effect(() => {
    const { start, end, bucket } = range;
    error = '';
    queryAggregated({ metric, start, end, bucket })
      .then((response) => (buckets = response.buckets))
      .catch((e) => {
        buckets = [];
        error = String(e);
      })
      .finally(() => (loading = false));
  });

  const UNITS = { count: '', percent: '%', breathsPerMinute: 'a minute', m: 'km' };
  const COLORS = {
    distance: '#2b8a9d',
    activeCalories: '#e07b39',
    totalCalories: '#b98a2f',
    heartRate: '#d8485c',
    restingHeartRate: '#d8485c',
    heartRateVariability: '#7b4b94',
    mindfulness: '#7b4b94',
    oxygenSaturation: '#2b8a9d',
    respiratoryRate: '#2b8a9d',
  };
  // These come back as averages, so adding their buckets up means nothing.
  const AVERAGES = [
    'heartRate',
    'restingHeartRate',
    'heartRateVariability',
    'oxygenSaturation',
    'respiratoryRate',
  ];

  const isAverage = $derived(AVERAGES.includes(metric));
  const total = $derived(buckets.reduce((sum, b) => sum + b.value, 0));
  const unit = $derived(UNITS[buckets[0]?.unit] ?? buckets[0]?.unit ?? '');
  const measure = $derived(buckets[0]?.measure);
  const headline = $derived.by(() => {
    if (isAverage) return `${fmt(total / buckets.length)} ${unit}`;
    if (range.bucket === 'hour') return `${fmt(total)} ${unit}`;
    return `${fmt(total / buckets.length)} ${unit} a ${range.bucket}`;
  });

  // Averages are drawn from the lowest to the highest value, sums from zero.
  const low = $derived(
    isAverage ? Math.min(...buckets.map((b) => b.min ?? b.value)) * 0.9 : 0,
  );
  const high = $derived(Math.max(low + 1, ...buckets.map((b) => b.max ?? b.value)));
  const y = (value) => ((value - low) / (high - low)) * 100;

  function fmt(value) {
    if (buckets[0]?.unit === 'm') return (value / 1000).toFixed(1);
    return value >= 20 ? Math.round(value).toLocaleString() : value.toFixed(1);
  }

  /** A slot for every hour or day, so that empty ones leave a gap. */
  const slots = $derived.by(() => {
    if (range.bucket === 'week') return buckets.map((bucket) => ({ bucket, at: bucket.start }));
    const step = range.bucket === 'hour' ? 3_600_000 : 86_400_000;
    const count = range.bucket === 'hour' ? 24 : Math.ceil((range.end - range.start) / step);
    return Array.from({ length: count }, (_, i) => {
      const at = range.start + i * step;
      return { at, bucket: buckets.find((b) => Math.abs(b.start - at) < step / 2) };
    });
  });

  function label(at, i) {
    const date = new Date(at);
    if (range.bucket === 'hour') return i % 6 === 0 ? `${date.getHours()}:00` : '';
    if (range.bucket === 'week' || slots.length > 7) {
      const every = slots.length > 7 ? 7 : 1;
      return i % every === 0
        ? date.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
        : '';
    }
    return date.toLocaleDateString(undefined, { weekday: 'short' });
  }
</script>

<div class="card" style:--color={COLORS[metric] ?? '#1f7a5c'}>
  <h2>
    <span>{title}{#if measure}<small>{measure.toUpperCase()}</small>{/if}</span>
    {#if buckets.length > 0}<span class="total">{headline}</span>{/if}
  </h2>
  {#if loading}
    <p class="muted">Loading…</p>
  {:else if error}
    <p class="error">{error}</p>
  {:else if buckets.length === 0}
    <p class="muted">No data in this range.</p>
  {:else}
    <div class="bars">
      {#each slots as { at, bucket }, i (at)}
        <div class="slot">
          {#if bucket}
            {@const from = isAverage ? y(bucket.min ?? bucket.value) : 0}
            <div
              class="bar"
              style:bottom={`${from}%`}
              style:height={`${Math.max(2, y(bucket.max ?? bucket.value) - from)}%`}
            ></div>
            {#if isAverage && bucket.max > bucket.min}
              <div class="mean" style:bottom={`${y(bucket.value)}%`}></div>
            {/if}
          {/if}
        </div>
      {/each}
    </div>
    <div class="labels">
      {#each slots as { at }, i (at)}<span><i>{label(at, i)}</i></span>{/each}
    </div>
  {/if}
</div>
