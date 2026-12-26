<script>
  import { onMount } from 'svelte';
  import {
    disableBackgroundDelivery,
    enableBackgroundDelivery,
    getChanges,
    getSyncToken,
    onHealthDataChanged,
  } from '@sosweetham/tauri-plugin-health-api';

  let { platform, refresh, onchange } = $props();

  const METRICS = ['steps', 'heartRate', 'sleep', 'workouts'];
  const STORAGE_KEY = 'sync-token';
  const BACKGROUND_KEY = 'background-delivery';

  // The token outlives the app, so changes made while it was closed show up.
  let token = $state(localStorage.getItem(STORAGE_KEY));
  let added = $state([]);
  let status = $state('');
  let error = $state('');
  let live = $state(false);
  let background = $state(localStorage.getItem(BACKGROUND_KEY) === 'on');

  /** Checks one after the other, so that no change is handled twice. */
  let queue = Promise.resolve();

  // Listens as soon as the permissions allow it, and tries again when they
  // change.
  $effect(() => {
    refresh;
    if (!live) listen();
  });

  let listener;
  let gone = false;
  onMount(() => () => {
    gone = true;
    listener?.unregister();
  });

  async function listen() {
    try {
      listener = await onHealthDataChanged({ metrics: METRICS }, () => {
        if (token) check();
      });
      live = true;
      if (gone) listener.unregister();
    } catch {
      // Not allowed to read yet.
      live = false;
    }
  }

  async function toggleBackground() {
    error = '';
    try {
      if (background) await disableBackgroundDelivery();
      else await enableBackgroundDelivery({ metrics: METRICS });
      background = !background;
      localStorage.setItem(BACKGROUND_KEY, background ? 'on' : 'off');
    } catch (e) {
      error = String(e);
    }
  }

  function check() {
    queue = queue.then(fetchChanges);
  }

  function store(next) {
    token = next;
    localStorage.setItem(STORAGE_KEY, next);
  }

  async function start() {
    error = '';
    try {
      store((await getSyncToken({ metrics: METRICS })).token);
      added = [];
      status = 'Following steps, heart rate, sleep and workouts.';
    } catch (e) {
      error = String(e);
    }
  }

  async function fetchChanges() {
    error = '';
    try {
      const changes = [];
      let removed = 0;
      let page;
      do {
        page = await getChanges(token);
        changes.push(...page.changes);
        removed += page.deletedIds.length;
        store(page.nextToken);
      } while (page.hasMore);
      // A listener can also be called without news. Keep the last list then.
      if (changes.length + removed === 0 && status) return;
      added = changes;
      if (changes.length + removed > 0) onchange?.();
      if (page.tokenExpired) {
        status = 'The token had expired. Read everything again, then go on from here.';
      } else {
        status = `${changes.length.toLocaleString()} new, ${removed.toLocaleString()} deleted.`;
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
  <h2>
    <span>What changed</span>
    {#if live && token}<span class="chip">live</span>{/if}
  </h2>
  {#if token}
    <button onclick={check}>Check for changes</button>
  {/if}
  <button onclick={start}>{token ? 'Start over' : 'Start following'}</button>
  {#if platform === 'ios'}
    <button onclick={toggleBackground}>
      {background ? 'Stop background updates' : 'Get updates in the background'}
    </button>
  {/if}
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
