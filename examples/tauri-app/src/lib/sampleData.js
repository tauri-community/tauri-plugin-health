// Made-up health data for a person called Ham, written with the plugin's own
// write API. Every day is computed from its date, so the same day always
// looks the same, on both platforms.
import {
  deleteRecords,
  requestPermissions,
  writeSamples,
  writeSleepSession,
  writeWorkout,
} from '@sosweetham/tauri-plugin-health-api';

export const WRITE_METRICS = [
  'steps',
  'distance',
  'activeCalories',
  'totalCalories',
  'heartRate',
  'restingHeartRate',
  'heartRateVariability',
  'flightsClimbed',
  'mindfulness',
  'oxygenSaturation',
  'respiratoryRate',
  'sleep',
  'workouts',
];

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const STORAGE_KEY = 'sample-records';
const MAX_PER_CALL = 1000;

/** Share of the day's steps per hour, from 7:00 on. */
const HOURS = [3, 9, 6, 3, 3, 8, 7, 3, 3, 4, 9, 12, 8, 4, 2];
const HOURS_TOTAL = HOURS.reduce((a, b) => a + b);

const WORKOUTS = [
  { activityType: 'running', minutes: 34, calories: 340, distanceMeters: 5600, bpm: 148 },
  { activityType: 'strength', minutes: 45, calories: 210, bpm: 112 },
  { activityType: 'cycling', minutes: 52, calories: 410, distanceMeters: 17400, bpm: 136 },
  { activityType: 'yoga', minutes: 30, calories: 95, bpm: 84 },
];

/** Minutes of one sleep cycle. */
const CYCLES = [
  [['light', 22], ['deep', 44], ['light', 16], ['rem', 10]],
  [['light', 26], ['deep', 34], ['light', 18], ['rem', 17], ['awake', 4]],
  [['light', 34], ['deep', 16], ['light', 20], ['rem', 25]],
  [['light', 40], ['rem', 31], ['awake', 5], ['light', 14]],
  [['light', 24], ['rem', 22], ['light', 11]],
];

/** 0 to 1, always the same for the same day and salt. */
function noise(day, salt) {
  const x = Math.sin(day * 127.1 + salt * 311.7) * 43758.5453;
  return x - Math.floor(x);
}

function midnight(daysAgo) {
  const date = new Date();
  date.setHours(0, 0, 0, 0);
  date.setDate(date.getDate() - daysAgo);
  return date;
}

function dayOf(daysAgo, hrvMeasure) {
  const date = midnight(daysAgo);
  const start = date.getTime();
  const day = Math.round(start / (24 * HOUR));
  const at = (hour, minute = 0) => start + hour * HOUR + minute * MINUTE;
  const samples = [];
  const add = (metric, value, from, to) => samples.push({ metric, value, start: from, end: to });

  // The evening workout, on two days out of three.
  const plan = day % 3 === 0 ? null : WORKOUTS[day % WORKOUTS.length];
  const workout = plan && {
    activityType: plan.activityType,
    start: at(18, 10),
    end: at(18, 10 + plan.minutes),
    calories: plan.calories,
    distanceMeters: plan.distanceMeters,
    recordingMethod: 'activelyRecorded',
  };

  const weekend = [0, 6].includes(date.getDay());
  const steps = (weekend ? 6200 : 8400) + noise(day, 1) * 4200;
  HOURS.forEach((share, i) => {
    const hour = 7 + i;
    const count = Math.round((steps * share * (0.8 + noise(day, 10 + i) * 0.4)) / HOURS_TOTAL);
    const [from, to] = [at(hour, 5), at(hour, 50)];
    add('steps', count, from, to);
    // The workout brings its own calories and distance.
    if (!(workout && hour === 18)) {
      add('distance', Math.round(count * 0.74), from, to);
      add('activeCalories', Math.round(count * 0.042), from, to);
    }
  });
  for (let hour = 0; hour < 24; hour += 1) {
    add('totalCalories', 68 + Math.round(noise(day, 40 + hour) * 30), at(hour), at(hour, 59));
  }

  const resting = 55 + Math.round(noise(day, 2) * 5);
  for (let slot = 0; slot < 72; slot += 1) {
    const time = at(0, slot * 20);
    const hour = slot / 3;
    let bpm = resting + 2 + noise(day, 100 + slot) * 6;
    if (hour >= 7 && hour < 23) bpm += 12 + noise(day, 200 + slot) * 16;
    if (workout && time >= workout.start && time <= workout.end) bpm = plan.bpm;
    add('heartRate', Math.round(bpm), time);
  }
  add('restingHeartRate', resting, at(7));
  samples.push({
    metric: 'heartRateVariability',
    value: Math.round(46 + noise(day, 3) * 18),
    measure: hrvMeasure,
    start: at(6, 30),
  });
  add('oxygenSaturation', Math.round(96 + noise(day, 4) * 3), at(6, 35));
  add('respiratoryRate', Math.round((13.4 + noise(day, 5) * 2) * 10) / 10, at(6, 40));
  add('flightsClimbed', 3 + Math.round(noise(day, 6) * 7), at(9, 10), at(9, 30));
  if (day % 2 === 0) samples.push({ metric: 'mindfulness', start: at(21), end: at(21, 12) });

  // The night before: from about 23:00 to about 6:30.
  const stages = [];
  let time = at(-1, Math.round(noise(day, 7) * 40));
  const sleepStart = time;
  for (const [stage, minutes] of CYCLES.flat()) {
    const end = time + Math.round(minutes * (0.85 + noise(day, 60 + stages.length) * 0.3)) * MINUTE;
    stages.push({ stage, start: time, end });
    time = end;
  }

  return { samples, workout, sleep: { start: sleepStart, end: time, stages } };
}

function load() {
  return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]');
}

/** How many records the last fill left behind. */
export function sampleCount() {
  return load().length;
}

export async function removeSampleData() {
  let records = load();
  while (records.length > 0) {
    await deleteRecords({ records: records.slice(0, MAX_PER_CALL) });
    records = records.slice(MAX_PER_CALL);
    localStorage.setItem(STORAGE_KEY, JSON.stringify(records));
  }
}

/** Replaces what an earlier fill wrote. Resolves with the number of records. */
export async function fillWithSampleData(platform, days = 30) {
  const { write } = await requestPermissions({ write: WRITE_METRICS });
  const allowed = new Set(write);
  if (allowed.size === 0) throw new Error('Allow this app to write to add sample data.');
  await removeSampleData();

  const records = [];
  // Saved after every call, so that nothing is orphaned when one fails.
  const keep = (response) => {
    records.push(...response.records);
    localStorage.setItem(STORAGE_KEY, JSON.stringify(records));
  };
  const past = (item) => (item.end ?? item.start) <= Date.now();
  const all = Array.from({ length: days }, (_, i) =>
    dayOf(i, platform === 'ios' ? 'sdnn' : 'rmssd'),
  );

  const samples = all.flatMap((day) => day.samples).filter((s) => allowed.has(s.metric) && past(s));
  for (let i = 0; i < samples.length; i += MAX_PER_CALL) {
    keep(await writeSamples({ samples: samples.slice(i, i + MAX_PER_CALL) }));
  }
  for (const { sleep, workout } of all) {
    if (allowed.has('sleep') && past(sleep)) keep(await writeSleepSession(sleep));
    if (allowed.has('workouts') && workout && past(workout)) {
      keep(
        await writeWorkout({
          ...workout,
          calories: allowed.has('activeCalories') ? workout.calories : undefined,
          distanceMeters: allowed.has('distance') ? workout.distanceMeters : undefined,
        }),
      );
    }
  }
  return records.length;
}
