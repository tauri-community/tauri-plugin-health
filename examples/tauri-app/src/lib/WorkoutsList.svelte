<script>
  import { queryWorkouts } from '@sosweetham/tauri-plugin-health-api';

  import WorkoutDetail from './WorkoutDetail.svelte';

  let { range } = $props();

  let openId = $state(null);
  let workouts = $state([]);
  let error = $state('');

  $effect(() => {
    const { start, end } = range;
    error = '';
    queryWorkouts({ start, end })
      .then((response) => (workouts = response.workouts.reverse()))
      .catch((e) => {
        workouts = [];
        error = String(e);
      });
  });

  const NAMES = { hiit: 'HIIT', crossTraining: 'Cross training', strength: 'Strength training' };
  const name = (type) => NAMES[type] ?? type[0].toUpperCase() + type.slice(1);
  const when = (ms) =>
    new Date(ms).toLocaleString(undefined, {
      weekday: 'short',
      month: 'short',
      day: 'numeric',
      hour: 'numeric',
      minute: '2-digit',
    });
  function duration(sec) {
    const minutes = Math.round(sec / 60);
    return minutes >= 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min` : `${minutes} min`;
  }
</script>

{#if error}
  <p class="card error">{error}</p>
{:else if workouts.length === 0}
  <p class="card muted">No workouts in this range.</p>
{/if}
{#each workouts as workout (workout.id ?? workout.start)}
  {@const open = openId === workout.id}
  <div class="card">
    <button
      class="workout"
      aria-expanded={open}
      onclick={() => (openId = open ? null : workout.id)}
    >
      <b>{name(workout.activityType)}</b>
      <span class="muted">{when(workout.start)}</span>
    </button>
    <p class="facts">
      <span>{duration(workout.durationSec)}</span>
      {#if workout.distanceMeters}<span>{(workout.distanceMeters / 1000).toFixed(1)} km</span>{/if}
      {#if workout.calories}<span>{Math.round(workout.calories)} kcal</span>{/if}
    </p>
    {#if open}
      <WorkoutDetail id={workout.id} {workout} />
    {/if}
  </div>
{/each}
