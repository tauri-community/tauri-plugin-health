<script>
  import { querySleep } from '@sosweetham/tauri-plugin-health-api';

  let { range } = $props();

  let sessions = $state([]);
  let error = $state('');

  // From top to bottom in the chart. The rest only shows up when it is there.
  const STAGES = {
    awake: { name: 'Awake', color: '#e9a23b', row: 0 },
    rem: { name: 'REM', color: '#9a7fd1', row: 1 },
    light: { name: 'Light', color: '#6fa8dc', row: 2 },
    deep: { name: 'Deep', color: '#2f55a4', row: 3 },
    asleep: { name: 'Asleep', color: '#6fa8dc', row: 2 },
    inBed: { name: 'In bed', color: '#b9c2c9', row: 0 },
    outOfBed: { name: 'Out of bed', color: '#d8485c', row: 0 },
    unknown: { name: 'Unknown', color: '#b9c2c9', row: 0 },
  };
  const ROWS = ['Awake', 'REM', 'Light', 'Deep'];

  $effect(() => {
    // From the evening before, because a night starts the day before it ends.
    const start = range.start - 6 * 3_600_000;
    error = '';
    querySleep({ start, end: range.end })
      .then((response) => (sessions = response.sessions))
      .catch((e) => {
        sessions = [];
        error = String(e);
      });
  });

  const nights = $derived([...sessions].reverse());

  const time = (ms) =>
    new Date(ms).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
  const day = (ms) =>
    new Date(ms).toLocaleDateString(undefined, { weekday: 'long', month: 'short', day: 'numeric' });
  function duration(ms) {
    const minutes = Math.round(ms / 60_000);
    return minutes >= 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min` : `${minutes} min`;
  }
  const at = (session, ms) => ((ms - session.start) / (session.end - session.start)) * 100;

  /** Time in each stage, in the order of STAGES. */
  function sums(session) {
    return Object.entries(STAGES)
      .map(([id, stage]) => ({
        ...stage,
        ms: session.stages
          .filter((s) => s.stage === id)
          .reduce((sum, s) => sum + s.end - s.start, 0),
      }))
      .filter(({ ms }) => ms > 0);
  }
</script>

{#if error}
  <p class="card error">{error}</p>
{:else if nights.length === 0}
  <p class="card muted">No sleep in this range.</p>
{/if}
{#each nights as night, n (night.id ?? night.start)}
  <div class="card">
    <h2>
      <span>{n === 0 ? 'Last night' : day(night.end)}</span>
      <span class="total">{duration(night.end - night.start)}</span>
    </h2>
    {#if n === 0}
      <div class="hypnogram">
        {#each ROWS as row (row)}<span class="muted">{row}</span>{/each}
        <div>
          {#each night.stages as stage (stage.id ?? stage.start)}
            <i
              style:left={`${at(night, stage.start)}%`}
              style:width={`${at(night, stage.end) - at(night, stage.start)}%`}
              style:top={`${STAGES[stage.stage].row * 25 + 3}%`}
              style:background={STAGES[stage.stage].color}
            ></i>
          {/each}
        </div>
      </div>
    {:else}
      <div class="track">
        {#each night.stages as stage (stage.id ?? stage.start)}
          <i
            style:left={`${at(night, stage.start)}%`}
            style:width={`${at(night, stage.end) - at(night, stage.start)}%`}
            style:background={STAGES[stage.stage].color}
          ></i>
        {/each}
      </div>
    {/if}
    <p class="muted ends"><span>{time(night.start)}</span><span>{time(night.end)}</span></p>
    {#if n === 0}
      {#each sums(night) as { name, color, ms } (name)}
        <p class="row">
          <span><b class="dot" style:background={color}></b>{name}</span>
          <span>{duration(ms)}</span>
        </p>
      {/each}
    {/if}
  </div>
{/each}
