<script>
  import { onMount } from 'svelte';
  import {
    isAvailable,
    requestPermissions,
    checkPermissions,
    openSettings,
  } from '@sosweetham/tauri-plugin-health-api';
  import ActivityRings from './lib/ActivityRings.svelte';
  import MetricCard from './lib/MetricCard.svelte';
  import SampleData from './lib/SampleData.svelte';
  import SleepTimeline from './lib/SleepTimeline.svelte';
  import StepsBySource from './lib/StepsBySource.svelte';
  import SyncCard from './lib/SyncCard.svelte';
  import WorkoutsList from './lib/WorkoutsList.svelte';

  const ALL_METRICS = [
    'steps',
    'distance',
    'activeCalories',
    'totalCalories',
    'heartRate',
    'restingHeartRate',
    'heartRateVariability',
    'workouts',
    'sleep',
    'flightsClimbed',
    'exerciseTime',
    'mindfulness',
    'oxygenSaturation',
    'respiratoryRate',
    'activitySummary',
    'workoutRoutes',
  ];

  let availability = $state(null);
  let permissions = $state(null);
  let permissionError = $state('');

  /** 'today' | '7d' | '30d' | '12w' */
  let preset = $state('7d');

  /** Goes up when the permissions change, so every card asks again. */
  let refresh = $state(0);

  const range = $derived.by(() => {
    refresh;
    const todayStart = new Date();
    todayStart.setHours(0, 0, 0, 0);
    const dayMs = 24 * 60 * 60 * 1000;
    const end = Date.now();
    if (preset === 'today') {
      return { start: todayStart.getTime(), end, bucket: 'hour' };
    }
    if (preset === '12w') {
      return { start: todayStart.getTime() - 83 * dayMs, end, bucket: 'week' };
    }
    const days = preset === '7d' ? 7 : 30;
    return { start: todayStart.getTime() - (days - 1) * dayMs, end, bucket: 'day' };
  });

  onMount(async () => {
    try {
      availability = await isAvailable();
      if (availability.available) {
        permissions = await checkPermissions().catch(() => null);
      }
    } catch (e) {
      permissionError = String(e);
    }
  });

  async function askPermissions() {
    permissionError = '';
    try {
      permissions = await requestPermissions({ read: ALL_METRICS, history: true, background: true });
      refresh += 1;
    } catch (e) {
      permissionError = String(e);
    }
  }
</script>

<main>
  <h1>Health Demo</h1>

  {#if availability === null}
    <div class="card muted">Checking availability…</div>
  {:else if !availability.available}
    <div class="card banner warn">
      {#if availability.reason === 'providerUpdateRequired'}
        Health Connect needs an update.
        <button onclick={() => openSettings()}>Open settings</button>
      {:else if availability.platform === 'unsupported'}
        Health data is only available on iOS and Android. ({availability.reason})
      {:else}
        Health data unavailable: {availability.reason ?? 'unknown reason'}
      {/if}
    </div>
  {:else}
    <div class="card banner ok">
      {availability.platform === 'ios' ? 'HealthKit' : 'Health Connect'} ready
    </div>

    <div class="card">
      <h2>Permissions</h2>
      <button onclick={askPermissions}>Allow reading</button>
      <button onclick={() => openSettings()}>Open settings</button>
      {#if permissions}
        <p>
          {#each permissions.granted as metric (metric)}
            <span class="chip">{metric}</span>
          {/each}
          {#if permissions.history}<span class="chip">history</span>{/if}
          {#if permissions.background}<span class="chip">background</span>{/if}
          <span class="chip state">
            {permissions.state === 'exact' ? 'exact' : 'best effort (iOS)'}
          </span>
        </p>
      {/if}
      {#if permissionError}
        <p class="error">{permissionError}</p>
      {/if}
    </div>

    <SampleData platform={availability.platform} onchange={() => (refresh += 1)} />

    <div class="card presets">
      {#each ['today', '7d', '30d', '12w'] as p (p)}
        <button class:active={preset === p} onclick={() => (preset = p)}>
          {p === 'today' ? 'Today' : p}
        </button>
      {/each}
    </div>

    <MetricCard title="Steps" metric="steps" {range} />
    <StepsBySource {range} />
    <MetricCard title="Distance" metric="distance" {range} />
    <MetricCard title="Active calories" metric="activeCalories" {range} />
    <MetricCard title="Total calories" metric="totalCalories" {range} />
    <MetricCard title="Heart rate" metric="heartRate" {range} />
    <MetricCard title="Resting heart rate" metric="restingHeartRate" {range} />
    <MetricCard title="HRV" metric="heartRateVariability" {range} />
    <MetricCard title="Flights climbed" metric="flightsClimbed" {range} />
    <MetricCard title="Exercise time" metric="exerciseTime" {range} />
    <MetricCard title="Mindfulness" metric="mindfulness" {range} />
    <MetricCard title="Oxygen saturation" metric="oxygenSaturation" {range} />
    <MetricCard title="Respiratory rate" metric="respiratoryRate" {range} />
    {#if availability.platform === 'ios'}
      <ActivityRings {range} />
    {/if}
    <SleepTimeline {range} />
    <WorkoutsList {range} />
    <SyncCard platform={availability.platform} {refresh} onchange={() => (refresh += 1)} />
  {/if}
</main>
