import { invoke } from '@tauri-apps/api/core';
import type {
  Availability,
  Bucket,
  ListSourcesResponse,
  Metric,
  PermissionsResponse,
  QueryActivitySummaryResponse,
  QueryAggregatedResponse,
  QueryHeartRateSamplesResponse,
  QuerySleepResponse,
  QueryWorkoutsResponse,
  WorkoutDetail,
} from './bindings';

// All wire types are generated from the plugin's src/models.rs by typeshare
// (`pnpm generate-types`) — edit the Rust types, not bindings.ts.
export * from './bindings';

/** Metrics usable with {@link queryAggregated}. */
export type AggregatableMetric = Exclude<
  Metric,
  | Metric.Workouts
  | Metric.Sleep
  | Metric.ActivitySummary
  | Metric.WorkoutRoutes
>;

/**
 * Input positions accept either the generated enum member or its literal
 * wire value (`Metric.Steps` or `'steps'`) — both serialize identically.
 */
type Like<T extends string> = T | `${T}`;

/**
 * Reports whether health data is available on this device. Never rejects —
 * desktop resolves `{ available: false, platform: 'unsupported' }`.
 */
export async function isAvailable(): Promise<Availability> {
  return await invoke('plugin:health|is_available');
}

/**
 * Shows the OS permission UI for the requested metrics.
 *
 * - iOS: the HealthKit sheet appears once per type; later calls are no-ops.
 * - Android: launches the Health Connect grant flow.
 *
 * See {@link PermissionsResponse.state} for the accuracy contract.
 */
export async function requestPermissions(options: {
  read: Like<Metric>[];
}): Promise<PermissionsResponse> {
  return await invoke('plugin:health|request_permissions', { options });
}

/** Current grant state — see {@link PermissionsResponse.state}. */
export async function checkPermissions(): Promise<PermissionsResponse> {
  return await invoke('plugin:health|check_permissions');
}

/**
 * Bucketed aggregates for every metric except workouts, sleep and the
 * activity summary. `start` inclusive, `end` exclusive, epoch ms. Buckets
 * align to the device-local calendar (`day`, `week`, `month`), to fixed
 * hours (`hour`), or are any number of minutes long, counted from `start`
 * (`{ minutes: 15 }`, at most 5000 buckets).
 *
 * `sources` keeps only the records of the given apps or devices, see
 * {@link listSources}. `separateBySource` returns one bucket per source
 * instead of letting the platform merge them.
 *
 * Note: Health Connect has no native aggregate for HRV, oxygen saturation,
 * respiratory rate and mindfulness, so on Android the plugin reads the raw
 * records and buckets them itself (same bucket semantics).
 */
export async function queryAggregated(options: {
  metric: Like<AggregatableMetric>;
  start: number;
  end: number;
  bucket: Like<Bucket> | { minutes: number };
  sources?: string[];
  separateBySource?: boolean;
}): Promise<QueryAggregatedResponse> {
  const { bucket, ...rest } = options;
  return await invoke('plugin:health|query_aggregated', {
    options:
      typeof bucket === 'object'
        ? { ...rest, bucket: 'hour', bucketMinutes: bucket.minutes }
        : { ...rest, bucket },
  });
}

/**
 * Apps and devices that wrote records of a metric. Pass their `id`s as
 * `sources` to the query functions.
 *
 * Health Connect has no call for this, so on Android the plugin looks
 * through the records in the range: the last 30 days unless you pass
 * `start`.
 */
export async function listSources(options: {
  metric: Like<Exclude<Metric, Metric.ActivitySummary>>;
  start?: number;
  end?: number;
}): Promise<ListSourcesResponse> {
  return await invoke('plugin:health|list_sources', { options });
}

/**
 * Sleep sessions overlapping the range, with stage timelines.
 *
 * Android returns Health Connect's native sessions. iOS reconstructs
 * sessions from HealthKit samples (grouped per source, split on >60 min
 * gaps) — grouping may differ slightly from the Health app's.
 */
export async function querySleep(options: {
  start: number;
  end: number;
  sources?: string[];
}): Promise<QuerySleepResponse> {
  return await invoke('plugin:health|query_sleep', { options });
}

/** Workouts / exercise sessions in the range. */
export async function queryWorkouts(options: {
  start: number;
  end: number;
  sources?: string[];
}): Promise<QueryWorkoutsResponse> {
  return await invoke('plugin:health|query_workouts', { options });
}

/**
 * Route, laps, segments, pauses and stats of one workout, by the `id` that
 * {@link queryWorkouts} returned. Rejects when there is no such workout.
 *
 * Routes need the `workout-routes` Cargo feature. On iOS, ask for the
 * `workoutRoutes` metric in {@link requestPermissions}. Android has its own
 * screen for routes, which `requestRouteConsent` opens when it is needed.
 */
export async function queryWorkoutDetail(options: {
  id: string;
  requestRouteConsent?: boolean;
}): Promise<WorkoutDetail> {
  return await invoke('plugin:health|query_workout_detail', { options });
}

/**
 * Raw heart-rate samples in the range, chronological. `limit` keeps the
 * most recent N (default 1000).
 */
export async function queryHeartRateSamples(options: {
  start: number;
  end: number;
  limit?: number;
  sources?: string[];
}): Promise<QueryHeartRateSamplesResponse> {
  return await invoke('plugin:health|query_heart_rate_samples', { options });
}

/**
 * iOS only: the move, exercise and stand rings, one entry per day that
 * overlaps the range. Rejects on Android, where nothing like them exists.
 *
 * Needs the `activity-summary` Cargo feature and the `activitySummary`
 * metric in {@link requestPermissions}.
 */
export async function queryActivitySummary(options: {
  start: number;
  end: number;
}): Promise<QueryActivitySummaryResponse> {
  return await invoke('plugin:health|query_activity_summary', { options });
}

/** Opens the Health app (iOS) / Health Connect settings (Android). */
export async function openSettings(): Promise<void> {
  await invoke('plugin:health|open_settings');
}
