<script>
  import { onMount } from 'svelte';
  import {
    isAvailable,
    checkPermissions,
    openSettings,
  } from '@sosweetham/tauri-plugin-health-api';
  import Access from './lib/Access.svelte';
  import ActivityRings from './lib/ActivityRings.svelte';
  import LatestReadings from './lib/LatestReadings.svelte';
  import MetricCard from './lib/MetricCard.svelte';
  import SampleData from './lib/SampleData.svelte';
  import SleepTimeline from './lib/SleepTimeline.svelte';
  import StepsBySource from './lib/StepsBySource.svelte';
  import SyncCard from './lib/SyncCard.svelte';
  import WorkoutsList from './lib/WorkoutsList.svelte';

  const TABS = [
    { id: 'activity', name: 'Activity', icon: 'M4 20V11M10 20V4M16 20v-7M22 20V8' },
    {
      id: 'heart',
      name: 'Heart',
      icon: 'M13 21C6 15.5 3 12.2 3 8.7A4.8 4.8 0 0 1 13 7a4.8 4.8 0 0 1 10 1.7C23 12.2 20 15.5 13 21z',
    },
    { id: 'sleep', name: 'Sleep', icon: 'M21 14.5A8.5 8.5 0 0 1 11.5 5 8.5 8.5 0 1 0 21 14.5z' },
    { id: 'workouts', name: 'Workouts', icon: 'M3 10v6M7 7v12M19 7v12M23 10v6M7 13h12' },
    { id: 'more', name: 'More', icon: 'M5 13h.01M13 13h.01M21 13h.01' },
  ];
  const PRESETS = { today: 'Today', '7d': '7 days', '30d': '30 days' };

  let availability = $state(null);
  let permissions = $state(null);
  let error = $state('');

  let tab = $state('activity');
  let showAccess = $state(false);
  /** 'today' | '7d' | '30d' */
  let preset = $state('7d');
  /** Goes up when the permissions change, so every card asks again. */
  let refresh = $state(0);

  function lastDays(days, bucket) {
    const midnight = new Date();
    midnight.setHours(0, 0, 0, 0);
    // Not a number of hours: a day has 23 or 25 of them when the clocks change.
    midnight.setDate(midnight.getDate() - (days - 1));
    return { start: midnight.getTime(), end: Date.now(), bucket };
  }

  const range = $derived.by(() => {
    refresh;
    if (preset === 'today') return lastDays(1, 'hour');
    return lastDays(preset === '7d' ? 7 : 30, 'day');
  });
  const weeks = $derived.by(() => {
    refresh;
    return lastDays(28, 'week');
  });

  onMount(async () => {
    try {
      availability = await isAvailable();
      if (!availability.available) return;
      permissions = await checkPermissions().catch(() => null);
      // Android says what is allowed. iOS does not, so remember that we asked.
      showAccess =
        permissions?.state === 'exact'
          ? permissions.granted.length === 0
          : !localStorage.getItem('asked');
    } catch (e) {
      error = String(e);
    }
  });

  function open(id) {
    tab = id;
    showAccess = false;
    scrollTo(0, 0);
  }
</script>

<main>
  <header>
    <h1>{showAccess ? 'Access' : TABS.find((t) => t.id === tab).name}</h1>
    {#if availability?.available}
      <button class="access" class:active={showAccess} onclick={() => (showAccess = !showAccess)}>
        {showAccess ? 'Done' : 'Access'}
      </button>
    {/if}
  </header>

  {#if error}
    <p class="card error">{error}</p>
  {:else if availability === null}
    <p class="card muted">Checking availability…</p>
  {:else if !availability.available}
    <div class="card">
      {#if availability.reason === 'providerUpdateRequired'}
        <h2>Health Connect is missing</h2>
        <p>This phone needs the Health Connect app, or a newer version of it.</p>
      {:else if availability.platform === 'unsupported'}
        <h2>No health data here</h2>
        <p>Health data is only available on iOS and Android.</p>
      {:else}
        <h2>No health data here</h2>
        <p>This device has none to offer ({availability.reason ?? 'unknown reason'}).</p>
      {/if}
    </div>
  {:else if showAccess}
    <Access
      platform={availability.platform}
      bind:permissions
      onchange={() => (refresh += 1)}
    />
    <SampleData platform={availability.platform} onchange={() => (refresh += 1)} />
    <div class="card">
      <h2>Change your mind</h2>
      <p class="muted">What an app may read is the user's to change, in the system's own screens.</p>
      <button onclick={() => openSettings()}>
        {availability.platform === 'ios' ? 'Open the Health app' : 'Open Health Connect'}
      </button>
    </div>
  {:else}
    {#if tab !== 'more'}
      <div class="presets">
        {#each Object.entries(PRESETS) as [id, name] (id)}
          <button class:active={preset === id} onclick={() => (preset = id)}>{name}</button>
        {/each}
      </div>
    {/if}

    {#if tab === 'activity'}
      <MetricCard title="Steps" metric="steps" {range} />
      <MetricCard title="Distance" metric="distance" {range} />
      <MetricCard title="Active calories" metric="activeCalories" {range} />
      <MetricCard title="Total calories" metric="totalCalories" {range} />
    {:else if tab === 'heart'}
      <MetricCard title="Heart rate" metric="heartRate" {range} />
      <MetricCard title="Resting heart rate" metric="restingHeartRate" {range} />
      <MetricCard title="Heart rate variability" metric="heartRateVariability" {range} />
    {:else if tab === 'sleep'}
      <SleepTimeline {range} />
    {:else if tab === 'workouts'}
      <WorkoutsList {range} />
    {:else}
      <SyncCard platform={availability.platform} {refresh} onchange={() => (refresh += 1)} />
      <MetricCard title="Steps by week" metric="steps" range={weeks} />
      <StepsBySource {range} />
      {#if availability.platform === 'ios'}
        <ActivityRings {range} />
      {/if}
      <MetricCard title="Flights climbed" metric="flightsClimbed" {range} />
      <MetricCard title="Exercise time" metric="exerciseTime" {range} />
      <MetricCard title="Mindfulness" metric="mindfulness" {range} />
      <MetricCard title="Oxygen saturation" metric="oxygenSaturation" {range} />
      <MetricCard title="Respiratory rate" metric="respiratoryRate" {range} />
      <LatestReadings {range} />
    {/if}
  {/if}
</main>

{#if availability?.available}
  <nav>
    {#each TABS as { id, name, icon } (id)}
      <button class:active={!showAccess && tab === id} onclick={() => open(id)}>
        <svg viewBox="0 0 26 26" aria-hidden="true"><path d={icon} /></svg>
        {name}
      </button>
    {/each}
  </nav>
{/if}
