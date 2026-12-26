<script>
  import { getChanges, getSyncToken } from '@sosweetham/tauri-plugin-health-api';

  const METRICS = ['steps', 'heartRate', 'sleep', 'workouts'];
  const STORAGE_KEY = 'sync-token';

  // The token outlives the app, so changes made while it was closed show up.
  let token = $state(localStorage.getItem(STORAGE_KEY));
  let added = $state([]);
  let deleted = $state(0);
  let status = $state('');
  let error = $state('');

  function store(next) {
    token = next;
    localStorage.setItem(STORAGE_KEY, next);
  }

  async function start() {
    error = '';
    try {
      store((await getSyncToken({ metrics: METRICS })).token);
      added = [];
      deleted = 0;
      status = 'Following steps, heart rate, sleep and workouts.';
    } catch (e) {
      error = String(e);
    }
  }

  async function check() {
    error = '';
    try {
      const changes = [];
      let gone = 0;
      let page;
      do {
        page = await getChanges(token);
        changes.push(...page.changes);
        gone += page.deletedIds.length;
        store(page.nextToken);
      } while (page.hasMore);
      added = changes;
      deleted = gone;
      if (page.tokenExpired) {
        status = 'The token had expired. Read everything again, then go on from here.';
      } else {
        status = `${changes.length.toLocaleString()} new, ${gone.toLocaleString()} deleted.`;
      }
    } catch (e) {
      error = String(e);
    }
  }

  function describe(record) {
    if (record.workout) return record.workout.activityType;
    if (record.stages) return record.stages.map((stage) => stage.stage).join(', ');
    return `${Math.round(record.value).toLocaleString()} ${record.unit}`;
  }

  function fmtTime(ms) {
    return new Date(ms).toLocaleString(undefined, {
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    });
  }
</script>

<div class="card">
  <h2>What changed</h2>
  {#if token}
    <button onclick={check}>Check for changes</button>
  {/if}
  <button onclick={start}>{token ? 'Start over' : 'Start following'}</button>
  <p class="muted">
    {status || (token ? 'Continues from the last check.' : 'Fetches only what is new since then.')}
  </p>
  {#each added.slice(-5) as record (record.metric + record.id)}
    <p class="source-row">
      <span>{record.metric}: {describe(record)}</span>
      <span class="muted">{fmtTime(record.start)}</span>
    </p>
  {/each}
  {#if added.length > 5}
    <p class="muted">and {(added.length - 5).toLocaleString()} more</p>
  {/if}
  {#if error}
    <p class="error">{error}</p>
  {/if}
</div>
