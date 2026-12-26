<script>
  import { requestPermissions } from '@sosweetham/tauri-plugin-health-api';

  let { platform, permissions = $bindable(), onchange } = $props();

  const NAMES = {
    steps: 'Steps',
    distance: 'Distance',
    activeCalories: 'Active calories',
    totalCalories: 'Total calories',
    heartRate: 'Heart rate',
    restingHeartRate: 'Resting heart rate',
    heartRateVariability: 'HRV',
    sleep: 'Sleep',
    workouts: 'Workouts',
    flightsClimbed: 'Flights',
    exerciseTime: 'Exercise time',
    mindfulness: 'Mindfulness',
    oxygenSaturation: 'Oxygen',
    respiratoryRate: 'Breathing',
    activitySummary: 'Rings',
    workoutRoutes: 'Routes',
  };
  /** Android only: data from before the first permission, and reading off screen. */
  const EXTRAS = { history: 'Older data', background: 'In the background' };

  const exact = $derived(permissions?.state === 'exact');
  const has = (id) => permissions?.granted.includes(id) || permissions?.[id] === true;

  let picked = $state(['steps', 'heartRate', 'sleep', 'workouts']);
  let error = $state('');

  const options = $derived(
    Object.entries(platform === 'android' ? { ...NAMES, ...EXTRAS } : NAMES).filter(
      // Android has no rings, and asks for routes one workout at a time.
      ([id]) => platform === 'ios' || !['activitySummary', 'workoutRoutes'].includes(id),
    ),
  );

  function toggle(id) {
    picked = picked.includes(id) ? picked.filter((other) => other !== id) : [...picked, id];
  }

  async function ask() {
    error = '';
    try {
      permissions = await requestPermissions({
        read: picked.filter((id) => id in NAMES),
        history: picked.includes('history'),
        background: picked.includes('background'),
      });
      localStorage.setItem('asked', 'yes');
      onchange?.();
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="card">
  <h2>What this app may read</h2>
  <p class="chips">
    {#each options as [id, name] (id)}
      <button class="chip" class:on={picked.includes(id)} onclick={() => toggle(id)}>
        {name}{#if exact && has(id)}&nbsp;✓{/if}
      </button>
    {/each}
  </p>
  <button class="primary" disabled={picked.length === 0} onclick={ask}>Allow reading</button>
  <button onclick={() => (picked = options.map(([id]) => id))}>Pick all</button>
  <p class="muted">
    {#if exact}
      A tick marks what is allowed.
    {:else}
      iOS doesn't say what was allowed. Data you said no to looks like no data.
    {/if}
  </p>
  {#if error}
    <p class="error">{error}</p>
  {/if}
</div>
