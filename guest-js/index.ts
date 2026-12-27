import { Channel, invoke } from '@tauri-apps/api/core';
import type {
  ActivityType,
  Availability,
  Bucket,
  GetChangesResponse,
  GetSyncTokenResponse,
  HealthDataChanged,
  HrvMeasure,
  ListSourcesResponse,
  Metric,
  PermissionsResponse,
  QueryActivitySummaryResponse,
  QueryAggregatedResponse,
  QueryHeartRateSamplesResponse,
  QuerySamplesResponse,
  QuerySleepResponse,
  QueryWorkoutsResponse,
  RecordingMethod,
  RecordRef,
  SleepStage,
  WatchRef,
  WorkoutDetail,
  WriteResponse,
} from './bindings';

// All wire types are generated from the plugin's src/models.rs by typeshare
// (`pnpm generate-types`) — edit the Rust types, not bindings.ts.
export * from './bindings';

/** Metrics usable with {@link queryAggregated} and {@link querySamples}. */
export type AggregatableMetric = Exclude<
  Metric,
  | Metric.Workouts
  | Metric.Sleep
  | Metric.ActivitySummary
  | Metric.WorkoutRoutes
>;

/** Metrics whose changes can be followed, see {@link getSyncToken}. */
export type RecordedMetric = Exclude<
  Metric,
  Metric.ActivitySummary | Metric.WorkoutRoutes
>;

/** Metrics an app can write, see {@link requestPermissions}. */
export type WritableMetric = Exclude<
  Metric,
  Metric.ExerciseTime | Metric.ActivitySummary | Metric.WorkoutRoutes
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
 *
 * `write` is for apps that save data. Every metric in it needs its `write-*`
 * Cargo feature, and on iOS the app needs an
 * `NSHealthUpdateUsageDescription`. The metrics the user allowed are in
 * {@link PermissionsResponse.write}.
 *
 * `history` and `background` are extra switches on Android: read data from
 * more than 30 days before the first permission, and read while the app is in
 * the background. Each needs the Cargo feature of the same name. iOS does not
 * ask for either, and always reports them as true.
 */
export async function requestPermissions(options: {
  read?: Like<Metric>[];
  write?: Like<WritableMetric>[];
  history?: boolean;
  background?: boolean;
}): Promise<PermissionsResponse> {
  return await invoke('plugin:health|request_permissions', {
    options: { ...options, read: options.read ?? [] },
  });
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
 * Sleep sessions with stage timelines. Start the range on the evening before.
 *
 * Android returns Health Connect's native sessions, those that start inside
 * the range. iOS takes the stages inside the range and reconstructs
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

/**
 * Workouts / exercise sessions in the range. On Android only the last 100 of
 * them come with `calories` and `distanceMeters`, {@link queryWorkoutDetail}
 * has those of the others.
 */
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
 * The stored samples of a metric, one by one, oldest first. Takes every metric
 * that {@link queryAggregated} takes. A sample belongs to the range when it
 * starts inside it. `limit` keeps the most recent N (default 1000).
 *
 * Phone and watch can both record the same steps, distance and calories, and
 * these samples have not been merged: use {@link queryAggregated} for totals.
 * `totalCalories` on iOS returns the active and the basal samples, which are
 * parts of the total.
 */
export async function querySamples(options: {
  metric: Like<AggregatableMetric>;
  start: number;
  end: number;
  limit?: number;
  sources?: string[];
}): Promise<QuerySamplesResponse> {
  return await invoke('plugin:health|query_samples', { options });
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

/**
 * A token that marks this moment, for {@link getChanges}. It is a string that
 * you can store: it survives an app restart, but belongs to this device.
 *
 * To start following a user's data, get the token first and then read the
 * range you need, so that nothing falls in between.
 */
export async function getSyncToken(options: {
  metrics: Like<RecordedMetric>[];
}): Promise<GetSyncTokenResponse> {
  return await invoke('plugin:health|get_sync_token', { options });
}

/**
 * Everything that was added, edited or deleted since the token. Call it again
 * with `nextToken` while `hasMore` is true, and keep the last `nextToken` for
 * the next time. See {@link GetChangesResponse.tokenExpired} for tokens that
 * were left unused for 30 days on Android.
 */
export async function getChanges(token: string): Promise<GetChangesResponse> {
  return await invoke('plugin:health|get_changes', { options: { token } });
}

/**
 * Calls `handler` when records of the metrics may have been added, edited or
 * deleted. The event says which metrics, {@link getChanges} says what.
 *
 * - iOS: HealthKit calls right after you start, and then on every change. In
 *   the background it needs {@link enableBackgroundDelivery}.
 * - Android: Health Connect does not notify apps, so the plugin looks for
 *   changes when the app comes to the front, and every 15 seconds while it is
 *   there.
 */
export async function onHealthDataChanged(
  options: { metrics: Like<RecordedMetric>[] },
  handler: (event: HealthDataChanged) => void,
): Promise<{ unregister: () => Promise<void> }> {
  const channel = new Channel<HealthDataChanged>(handler);
  const watch: WatchRef = await invoke('plugin:health|start_watching', {
    options,
    channel,
  });
  return {
    unregister: async () => {
      await invoke('plugin:health|stop_watching', { options: watch });
    },
  };
}

/**
 * iOS only: lets HealthKit wake or start your app in the background when
 * something changes. This is remembered until you turn it off, and calling it
 * again replaces the metrics. Register {@link onHealthDataChanged} every time
 * your page loads, it is called for these wake-ups too. The app gets about 20
 * seconds.
 *
 * Needs the `background` Cargo feature and the HealthKit background delivery
 * entitlement. Rejects without the entitlement, and always on Android, where
 * nothing can wake the app.
 */
export async function enableBackgroundDelivery(options: {
  metrics: Like<RecordedMetric>[];
}): Promise<void> {
  await invoke('plugin:health|enable_background_delivery', { options });
}

/** iOS only: turns {@link enableBackgroundDelivery} off. */
export async function disableBackgroundDelivery(): Promise<void> {
  await invoke('plugin:health|disable_background_delivery');
}

/**
 * Saves a workout. `calories` (active kcal) and `distanceMeters` become
 * records of their own, so they also need write access to `activeCalories`
 * and `distance`.
 *
 * Needs the `write-workouts` Cargo feature.
 */
export async function writeWorkout(options: {
  activityType: Like<ActivityType>;
  start: number;
  end: number;
  calories?: number;
  distanceMeters?: number;
  recordingMethod?: Like<RecordingMethod>;
}): Promise<WriteResponse> {
  return await invoke('plugin:health|write_workout', { options });
}

/**
 * Saves a night or a nap. Stages must be in order, inside the session and
 * without overlaps.
 *
 * HealthKit has no session record. On iOS every stage is saved as a sample,
 * so the session reads back from the first stage to the last one, and the
 * response lists one record per stage.
 *
 * Needs the `write-sleep` Cargo feature.
 */
export async function writeSleepSession(options: {
  start: number;
  end: number;
  stages?: {
    stage: Exclude<Like<SleepStage>, SleepStage.Unknown | 'unknown'>;
    start: number;
    end: number;
  }[];
  recordingMethod?: Like<RecordingMethod>;
}): Promise<WriteResponse> {
  return await invoke('plugin:health|write_sleep_session', { options });
}

/** A value for {@link writeSample} and {@link writeSamples}. */
export type SampleToWrite = {
  start: number;
  recordingMethod?: Like<RecordingMethod>;
} & (
  | {
      metric: Like<
        | Metric.Steps
        | Metric.Distance
        | Metric.ActiveCalories
        | Metric.TotalCalories
        | Metric.FlightsClimbed
      >;
      value: number;
      end: number;
    }
  | {
      metric: Like<
        | Metric.HeartRate
        | Metric.RestingHeartRate
        | Metric.OxygenSaturation
        | Metric.RespiratoryRate
      >;
      value: number;
      end?: number;
    }
  | {
      metric: Like<Metric.HeartRateVariability>;
      value: number;
      end?: number;
      /** HealthKit only takes `sdnn`, Health Connect only `rmssd`. */
      measure: Like<HrvMeasure>;
    }
  | { metric: Like<Metric.Mindfulness>; end: number }
);

/**
 * Saves one value, in the unit that {@link queryAggregated} reports for the
 * metric. `totalCalories` is Android only.
 *
 * Needs the metric's `write-*` Cargo feature.
 */
export async function writeSample(
  sample: SampleToWrite,
): Promise<WriteResponse> {
  return await writeSamples({ samples: [sample] });
}

/** Saves up to 1000 values at once, all of them or none. */
export async function writeSamples(options: {
  samples: SampleToWrite[];
}): Promise<WriteResponse> {
  return await invoke('plugin:health|write_samples', { options });
}

/**
 * Deletes records that your app wrote, for example the `records` that a write
 * returned. Records that no longer exist are skipped. Neither platform lets
 * an app delete what another app wrote.
 */
export async function deleteRecords(options: {
  records: (Omit<RecordRef, 'metric'> & { metric: Like<WritableMetric> })[];
}): Promise<void> {
  await invoke('plugin:health|delete_records', { options });
}

/** Opens the Health app (iOS) / Health Connect settings (Android). */
export async function openSettings(): Promise<void> {
  await invoke('plugin:health|open_settings');
}
