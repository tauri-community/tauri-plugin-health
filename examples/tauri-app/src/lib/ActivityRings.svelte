<script>
  import { queryActivitySummary } from '@sosweetham/tauri-plugin-health-api';

  let { range } = $props();

  let summaries = $state([]);
  let error = $state('');

  $effect(() => {
    const { start, end } = range;
    error = '';
    queryActivitySummary({ start, end })
      .then((response) => (summaries = response.summaries))
      .catch((e) => {
        summaries = [];
        error = String(e);
      });
  });

  const day = $derived(summaries.at(-1));
  const rings = $derived(
    day
      ? [
          {
            name: 'Move',
            color: '#fa114f',
            radius: 40,
            value: day.moveMinutes ?? day.activeCalories,
            goal: day.moveMinutesGoal ?? day.activeCaloriesGoal,
            unit: day.moveMinutes === undefined ? 'kcal' : 'min',
          },
          {
            name: 'Exercise',
            color: '#6fc70f',
            radius: 29,
            value: day.exerciseMinutes,
            goal: day.exerciseMinutesGoal,
            unit: 'min',
          },
          {
            name: 'Stand',
            color: '#10b8c4',
            radius: 18,
            value: day.standHours,
            goal: day.standHoursGoal,
            unit: 'h',
          },
        ]
      : [],
  );

  const share = (ring) => (ring.goal ? Math.min(1, ring.value / ring.goal) : 0);
</script>

<div class="card">
  <h2>Activity rings</h2>
  {#if error}
    <p class="error">{error}</p>
  {:else if !day}
    <p class="muted">No activity summary in range.</p>
  {:else}
    <div class="rings">
      <svg viewBox="0 0 100 100" width="96" height="96" aria-hidden="true">
        {#each rings as ring (ring.name)}
          <circle
            cx="50" cy="50" r={ring.radius} fill="none"
            stroke={ring.color} stroke-width="9" opacity="0.2"
          />
          {#if share(ring) > 0}
            <circle
              cx="50" cy="50" r={ring.radius} fill="none"
              stroke={ring.color} stroke-width="9" stroke-linecap="round"
              pathLength="100" stroke-dasharray={`${share(ring) * 100} 100`}
              transform="rotate(-90 50 50)"
            />
          {/if}
        {/each}
      </svg>
      <div>
        <p class="muted">{new Date(day.start).toLocaleDateString()}</p>
        {#each rings as ring (ring.name)}
          <p class="ring-row">
            <span class="swatch" style:background={ring.color}></span>
            {ring.name} {Math.round(ring.value)}{#if ring.goal}/{Math.round(ring.goal)}{/if}
            {ring.unit}
          </p>
        {/each}
      </div>
    </div>
  {/if}
</div>
