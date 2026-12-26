<script>
  import { queryWorkoutDetail } from '@sosweetham/tauri-plugin-health-api';

  let { id, workout } = $props();

  let detail = $state(null);
  let error = $state('');

  $effect(() => {
    load(id, false);
  });

  async function load(id, requestRouteConsent) {
    error = '';
    try {
      detail = await queryWorkoutDetail({ id, requestRouteConsent });
    } catch (e) {
      detail = null;
      error = String(e);
    }
  }

  const stats = $derived(
    detail
      ? [
          ['Average heart rate', detail.stats.avgHeartRate, 'bpm'],
          ['Highest heart rate', detail.stats.maxHeartRate, 'bpm'],
          ['Steps', detail.stats.steps, ''],
          ['Flights climbed', detail.stats.flightsClimbed, ''],
          ['Laps', detail.laps.length || undefined, ''],
          ['Segments', detail.segments.length || undefined, ''],
          ['Pauses', detail.pauses.length || undefined, ''],
        ].filter(([, value]) => value !== undefined)
      : [],
  );

  const device = $derived(workout.device?.name ?? workout.device?.model);

  /** The route as an SVG path. Longitude shrinks with the latitude. */
  const path = $derived.by(() => {
    const route = detail?.route;
    if (!route?.length) return null;
    const shrink = Math.cos((route[0].lat * Math.PI) / 180);
    const xs = route.map((p) => p.lng * shrink);
    const ys = route.map((p) => -p.lat);
    const [left, top] = [Math.min(...xs), Math.min(...ys)];
    const width = Math.max(...xs) - left || 1e-6;
    const height = Math.max(...ys) - top || 1e-6;
    const scale = Math.min(280 / width, 120 / height);
    const points = xs.map(
      (x, i) =>
        `${((x - left) * scale + (300 - width * scale) / 2).toFixed(1)},` +
        `${((ys[i] - top) * scale + (140 - height * scale) / 2).toFixed(1)}`,
    );
    return { points: points.join(' '), start: points[0].split(',') };
  });
</script>

{#if error}
  <p class="error">{error}</p>
{:else if detail}
  {#if path}
    <svg class="route" viewBox="0 0 300 140" role="img" aria-label="Route of the workout">
      <polyline points={path.points} />
      <circle cx={path.start[0]} cy={path.start[1]} r="4" />
    </svg>
  {:else if detail.routeStatus === 'consentRequired'}
    <button onclick={() => load(id, true)}>Ask for the route</button>
  {/if}
  {#each stats as [name, value, unit] (name)}
    <p class="row">
      <span class="muted">{name}</span>
      <span>{Math.round(value).toLocaleString()} {unit}</span>
    </p>
  {/each}
  <p class="row"><span class="muted">Recorded by</span><span>{workout.source}</span></p>
  {#if device}<p class="row"><span class="muted">Device</span><span>{device}</span></p>{/if}
  {#if workout.recordingMethod === 'manual'}<p class="muted">Added by hand</p>{/if}
{/if}
