//! Wire types for the plugin — the single source of truth for every shape
//! that crosses a language boundary (Kotlin/Swift → Rust → TypeScript).
//!
//! The TypeScript, Swift and Kotlin copies of these types are GENERATED with
//! typeshare — do not edit them by hand. After changing anything here, run:
//!
//! ```sh
//! pnpm generate-types
//! ```
//!
//! Doc comments on `#[typeshare]` items are carried into the generated code,
//! so consumer-facing documentation lives here too.

use serde::{Deserialize, Serialize};
use typeshare::typeshare;

/// A readable health metric.
///
/// `heartRateVariability` is method-specific per platform — SDNN on iOS,
/// RMSSD on Android (both in ms). The two are NOT comparable; only compare
/// HRV against the same user's own baseline on the same device.
#[typeshare(swift = "CaseIterable")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Metric {
    Steps,
    Distance,
    ActiveCalories,
    TotalCalories,
    HeartRate,
    RestingHeartRate,
    HeartRateVariability,
    Workouts,
    Sleep,
    /// Floors climbed.
    FlightsClimbed,
    /// Minutes of exercise. iOS reads Apple exercise minutes, Android sums
    /// the length of the exercise sessions without their pauses, so expect
    /// different numbers.
    ExerciseTime,
    /// Minutes of mindfulness sessions. On Android this needs a Health
    /// Connect version that knows mindfulness sessions.
    Mindfulness,
    /// Blood oxygen, in percent (0 to 100).
    OxygenSaturation,
    RespiratoryRate,
    /// iOS only: the activity rings, read with `queryActivitySummary`.
    ActivitySummary,
    /// GPS routes of workouts, read with `queryWorkoutDetail`. Health
    /// Connect has no switch for this in its permission screen: there it is
    /// granted once the user picks "Allow all routes" on the screen that
    /// `requestRouteConsent` opens.
    WorkoutRoutes,
}

impl Metric {
    /// Metrics usable with `query_aggregated`.
    pub fn is_aggregatable(self) -> bool {
        !matches!(
            self,
            Metric::Workouts | Metric::Sleep | Metric::ActivitySummary | Metric::WorkoutRoutes
        )
    }
}

/// Bucket size for aggregated queries (device-local calendar alignment).
#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Bucket {
    Day,
    Hour,
    /// Calendar weeks, starting on the first weekday of the device's region.
    Week,
    /// Calendar months.
    Month,
}

/// Unit of an aggregated value.
#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HealthUnit {
    Count,
    /// Meters.
    M,
    Kcal,
    Bpm,
    /// Milliseconds (HRV).
    Ms,
    /// Minutes.
    Min,
    /// 0 to 100.
    Percent,
    BreathsPerMinute,
}

/// How a heart-rate-variability value was computed.
#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HrvMeasure {
    /// Standard deviation of NN intervals (iOS / HealthKit).
    Sdnn,
    /// Root mean square of successive differences (Android / Health Connect).
    Rmssd,
}

#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HealthPlatform {
    Ios,
    Android,
    Unsupported,
}

/// Why health data is unavailable on this device.
#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AvailabilityReason {
    /// Android: the Health Connect app needs an update — offer `openSettings`.
    ProviderUpdateRequired,
    /// Android: the device has no Health Connect provider.
    ProviderUnavailable,
    /// iOS: HealthKit reports no health data (e.g. old iPads).
    HealthDataUnavailable,
    /// Desktop: health data is only available on iOS and Android.
    UnsupportedPlatform,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Availability {
    pub available: bool,
    pub platform: HealthPlatform,
    /// Present when `available` is false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<AvailabilityReason>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestPermissionsOptions {
    pub read: Vec<Metric>,
}

/// Whether `granted` reflects real per-metric grants.
#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PermissionAccuracy {
    /// Android: the actual granted set from Health Connect.
    Exact,
    /// iOS: HealthKit hides read grants by design; `granted` echoes the
    /// requested metrics and denied ones silently return empty data. Treat
    /// "no data" as possibly-denied and surface `openSettings`.
    Unknown,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionsResponse {
    pub granted: Vec<Metric>,
    pub state: PermissionAccuracy,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryAggregatedOptions {
    /// Must be an aggregatable metric (not `workouts` / `sleep` /
    /// `activitySummary`).
    pub metric: Metric,
    /// Epoch milliseconds, inclusive start.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch milliseconds, exclusive end.
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    pub bucket: Bucket,
}

/// Everything `query_aggregated` understands. A plain
/// [`QueryAggregatedOptions`] converts into it.
#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AggregatedQuery {
    /// Must be an aggregatable metric (not `workouts` / `sleep` /
    /// `activitySummary`).
    pub metric: Metric,
    /// Epoch milliseconds, inclusive start.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch milliseconds, exclusive end.
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    pub bucket: Bucket,
    /// Fixed buckets of this many minutes, counted from `start`. Replaces
    /// `bucket` when set.
    #[typeshare(serialized_as = "I54")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bucket_minutes: Option<u32>,
    /// Only count records from these sources (`HealthSource::id`). Leave
    /// out, or empty, for all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<String>>,
    /// One bucket per source instead of one merged bucket. Buckets then
    /// carry `source` and `sourceId`, and a source without data in a bucket
    /// is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separate_by_source: Option<bool>,
}

impl From<QueryAggregatedOptions> for AggregatedQuery {
    fn from(options: QueryAggregatedOptions) -> Self {
        Self {
            metric: options.metric,
            start: options.start,
            end: options.end,
            bucket: options.bucket,
            bucket_minutes: None,
            sources: None,
            separate_by_source: None,
        }
    }
}

#[cfg(feature = "aggregated")]
impl AggregatedQuery {
    /// Health Connect refuses more groups than this in one request.
    const MAX_MINUTE_BUCKETS: i64 = 5000;

    /// Checks shared by both platforms, run before the native bridge.
    pub(crate) fn validate(&self) -> crate::Result<()> {
        if !self.metric.is_aggregatable() {
            return Err(crate::Error::InvalidArgs(format!(
                "{:?} is not an aggregatable metric — use querySleep / queryWorkouts / queryActivitySummary",
                self.metric
            )));
        }
        if let Some(minutes) = self.bucket_minutes {
            if minutes == 0 {
                return Err(crate::Error::InvalidArgs(
                    "a bucket needs at least 1 minute".into(),
                ));
            }
            let buckets = self.end.saturating_sub(self.start) / (i64::from(minutes) * 60_000);
            if buckets > Self::MAX_MINUTE_BUCKETS {
                return Err(crate::Error::InvalidArgs(format!(
                    "{buckets} buckets of {minutes} min are too many (max {}) — use a shorter range or larger buckets",
                    Self::MAX_MINUTE_BUCKETS
                )));
            }
        }
        Ok(())
    }
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AggregatedBucket {
    /// Epoch ms, device-local bucket bounds.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// steps: count; distance: meters; calories: kcal; heartRate /
    /// restingHeartRate: avg bpm; heartRateVariability: avg ms (SDNN on
    /// iOS, RMSSD on Android — baseline-relative comparisons only);
    /// flightsClimbed: count; exerciseTime / mindfulness: minutes;
    /// oxygenSaturation: avg percent; respiratoryRate: avg breaths per
    /// minute.
    pub value: f64,
    pub unit: HealthUnit,
    /// Averaged metrics only (heartRate / restingHeartRate /
    /// heartRateVariability / oxygenSaturation / respiratoryRate).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// `heartRateVariability` only: which HRV measure `value` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<HrvMeasure>,
    /// `separateBySource` only: app or device name (iOS) or package
    /// (Android).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// `separateBySource` only: see `HealthSource::id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryAggregatedResponse {
    pub buckets: Vec<AggregatedBucket>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryRangeOptions {
    /// Epoch milliseconds, inclusive start.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch milliseconds, exclusive end.
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
}

/// Everything `query_sleep` and `query_workouts` understand. A plain
/// [`QueryRangeOptions`] converts into it.
#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordsQuery {
    /// Epoch milliseconds, inclusive start.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch milliseconds, exclusive end.
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// Only return records from these sources (`HealthSource::id`). Leave
    /// out, or empty, for all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<String>>,
}

impl From<QueryRangeOptions> for RecordsQuery {
    fn from(options: QueryRangeOptions) -> Self {
        Self {
            start: options.start,
            end: options.end,
            sources: None,
        }
    }
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSourcesOptions {
    pub metric: Metric,
    /// Epoch milliseconds. Default: no lower bound on iOS, 30 days before
    /// `end` on Android.
    #[typeshare(serialized_as = "I54")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<i64>,
    /// Epoch milliseconds. Default: now.
    #[typeshare(serialized_as = "I54")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<i64>,
}

/// An app or device that wrote health records.
#[typeshare]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthSource {
    /// Bundle id (iOS) or package (Android). This is what `sources` takes.
    pub id: String,
    /// Display name. On Android only when your app is allowed to see the
    /// other app (package visibility).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSourcesResponse {
    pub sources: Vec<HealthSource>,
}

/// How a record came to be.
#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecordingMethod {
    /// Typed in by the user.
    Manual,
    /// Android only: recorded passively by a device or app.
    Automatic,
    /// Android only: recorded while the user had a session running.
    ActivelyRecorded,
    /// Not stated. On iOS this is every record the user did not type in,
    /// because HealthKit only marks manual entries.
    Unknown,
}

/// Android only: what sort of device made a record.
#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceKind {
    Watch,
    Phone,
    Scale,
    Ring,
    HeadMounted,
    FitnessBand,
    ChestStrap,
    SmartDisplay,
    Unknown,
}

/// The device that made a record, as far as the platform knows it.
#[typeshare]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthDevice {
    /// iOS only, e.g. "Apple Watch".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Android only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<DeviceKind>,
}

#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SleepStage {
    Awake,
    Light,
    Deep,
    Rem,
    InBed,
    /// Platform reported sleep without a stage.
    Asleep,
    OutOfBed,
    Unknown,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SleepStageSample {
    pub stage: SleepStage,
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// iOS only: HealthKit stores every stage as its own record. On Android
    /// stages belong to the session record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SleepSession {
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// Recording app/device name (iOS) or package (Android).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Record id. Health Connect's session id on Android. HealthKit has no
    /// session record, so on iOS this is the id of the first stage sample,
    /// and each stage carries its own id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Stable id of the source app: bundle id (iOS) or package (Android).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    /// The recording device, when the platform knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<HealthDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_method: Option<RecordingMethod>,
    pub stages: Vec<SleepStageSample>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuerySleepResponse {
    pub sessions: Vec<SleepSession>,
}

/// Cross-platform workout activity name. Platform exercise types without a
/// common mapping report `other`; the platform-native value is always
/// available in `Workout::raw_activity_type`.
#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActivityType {
    Running,
    Walking,
    Cycling,
    Swimming,
    Strength,
    Hiit,
    Yoga,
    Hiking,
    Elliptical,
    Rowing,
    Tennis,
    Basketball,
    Soccer,
    Dance,
    Pilates,
    Stairs,
    Golf,
    Core,
    /// iOS only — HealthKit `.crossTraining` has no Health Connect analog.
    CrossTraining,
    Other,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workout {
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    pub activity_type: ActivityType,
    /// Platform-native enum value (HKWorkoutActivityType rawValue on iOS,
    /// ExerciseSessionRecord.EXERCISE_TYPE_* on Android), for exact-type
    /// needs.
    #[typeshare(serialized_as = "I54")]
    pub raw_activity_type: i64,
    pub duration_sec: f64,
    /// kcal
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calories: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_meters: Option<f64>,
    /// Recording app/device name (iOS) or package (Android).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Record id: `HKWorkout.uuid` (iOS) or `metadata.id` (Android).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Stable id of the source app: bundle id (iOS) or package (Android).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    /// The recording device, when the platform knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<HealthDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_method: Option<RecordingMethod>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryWorkoutsResponse {
    pub workouts: Vec<Workout>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryHeartRateSamplesOptions {
    /// Epoch milliseconds, inclusive start.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch milliseconds, exclusive end.
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// Max samples returned (most recent kept). Default 1000.
    // I54 keeps the Kotlin type a plain Long — jackson-module-kotlin cannot
    // construct data classes with value-class (UInt) constructor params.
    #[typeshare(serialized_as = "I54")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Everything `query_heart_rate_samples` understands. A plain
/// [`QueryHeartRateSamplesOptions`] converts into it.
#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeartRateSamplesQuery {
    /// Epoch milliseconds, inclusive start.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch milliseconds, exclusive end.
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// Max samples returned (most recent kept). Default 1000.
    #[typeshare(serialized_as = "I54")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Only return samples from these sources (`HealthSource::id`). Leave
    /// out, or empty, for all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<String>>,
}

impl From<QueryHeartRateSamplesOptions> for HeartRateSamplesQuery {
    fn from(options: QueryHeartRateSamplesOptions) -> Self {
        Self {
            start: options.start,
            end: options.end,
            limit: options.limit,
            sources: None,
        }
    }
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeartRateSample {
    #[typeshare(serialized_as = "I54")]
    pub timestamp: i64,
    pub bpm: f64,
    /// Recording app/device name (iOS) or package (Android).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Record id. On Android one Health Connect record holds a series of
    /// samples, so neighbouring samples can share an id: use `id` together
    /// with `timestamp` to identify one sample.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Stable id of the source app: bundle id (iOS) or package (Android).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    /// The recording device, when the platform knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<HealthDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_method: Option<RecordingMethod>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryHeartRateSamplesResponse {
    pub samples: Vec<HeartRateSample>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryWorkoutDetailOptions {
    /// `Workout::id` from `queryWorkouts`.
    pub id: String,
    /// Android only: when your app may not read the route yet, open Health
    /// Connect's screen that asks for it. Without this, `routeStatus` is
    /// `consentRequired`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_route_consent: Option<bool>,
}

/// Why `route` is there or not.
#[typeshare]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RouteStatus {
    Available,
    /// The workout has no route. On iOS this can also mean that the user
    /// said no, HealthKit does not tell the two apart.
    None,
    /// There may be a route, but the user has not allowed your app to read
    /// it. On iOS request the `workoutRoutes` metric, on Android pass
    /// `requestRouteConsent`.
    ConsentRequired,
}

#[typeshare]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutePoint {
    pub lat: f64,
    pub lng: f64,
    /// Epoch ms.
    #[typeshare(serialized_as = "I54")]
    pub t: i64,
    /// Meters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub altitude: Option<f64>,
    /// Meters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizontal_accuracy: Option<f64>,
    /// Meters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_accuracy: Option<f64>,
}

#[typeshare]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkoutLap {
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// On iOS this is the pool length of a swim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_meters: Option<f64>,
}

#[typeshare]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkoutSegment {
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// Android only: ExerciseSegment.EXERCISE_SEGMENT_TYPE_*.
    #[typeshare(serialized_as = "I54")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_segment_type: Option<i64>,
    /// Android only, for strength exercises.
    #[typeshare(serialized_as = "I54")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repetitions: Option<i64>,
}

#[typeshare]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkoutPause {
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
}

/// Totals and averages over the workout. A value is absent when there is no
/// data for it, or when the app may not read that metric.
#[typeshare]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkoutStats {
    /// kcal
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_calories: Option<f64>,
    /// kcal
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_calories: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_meters: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flights_climbed: Option<f64>,
    /// bpm
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avg_heart_rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_heart_rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_heart_rate: Option<f64>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkoutDetail {
    pub id: String,
    /// Present when `routeStatus` is `available`, in recorded order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<Vec<RoutePoint>>,
    pub route_status: RouteStatus,
    pub laps: Vec<WorkoutLap>,
    /// Without the pauses, which have their own list.
    pub segments: Vec<WorkoutSegment>,
    pub pauses: Vec<WorkoutPause>,
    pub stats: WorkoutStats,
}

/// One day of activity rings (iOS only).
#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivitySummary {
    /// Epoch ms, device-local day bounds.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// Move ring, in kcal.
    pub active_calories: f64,
    pub active_calories_goal: f64,
    /// Move ring in minutes, set instead of the calories when the user's
    /// move goal is a time (the default for children).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub move_minutes: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub move_minutes_goal: Option<f64>,
    /// Exercise ring.
    pub exercise_minutes: f64,
    /// Absent when the user has no exercise goal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exercise_minutes_goal: Option<f64>,
    /// Stand ring.
    pub stand_hours: f64,
    /// Absent when the user has no stand goal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stand_hours_goal: Option<f64>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryActivitySummaryResponse {
    pub summaries: Vec<ActivitySummary>,
}

#[cfg(all(test, feature = "aggregated"))]
mod tests {
    use super::*;

    #[test]
    fn only_bucketed_metrics_are_aggregatable() {
        for metric in [
            Metric::FlightsClimbed,
            Metric::ExerciseTime,
            Metric::Mindfulness,
            Metric::OxygenSaturation,
            Metric::RespiratoryRate,
        ] {
            assert!(metric.is_aggregatable(), "{metric:?}");
        }
        for metric in [
            Metric::Workouts,
            Metric::Sleep,
            Metric::ActivitySummary,
            Metric::WorkoutRoutes,
        ] {
            assert!(!metric.is_aggregatable(), "{metric:?}");
        }
    }

    fn steps(end: i64) -> AggregatedQuery {
        QueryAggregatedOptions {
            metric: Metric::Steps,
            start: 0,
            end,
            bucket: Bucket::Day,
        }
        .into()
    }

    #[test]
    fn plain_options_stay_valid() {
        let query = steps(86_400_000);
        assert!(query.validate().is_ok());
        assert_eq!(
            (
                query.bucket_minutes,
                query.sources,
                query.separate_by_source
            ),
            (None, None, None)
        );
    }

    #[test]
    fn minute_buckets_are_bounded() {
        let minutes = |minutes, end| {
            let mut query = steps(end);
            query.bucket_minutes = Some(minutes);
            query.validate()
        };
        assert!(minutes(15, 86_400_000).is_ok());
        assert!(minutes(1, 5000 * 60_000).is_ok());
        assert!(minutes(0, 86_400_000).is_err());
        assert!(minutes(1, 30 * 86_400_000).is_err());
    }

    #[test]
    fn records_are_not_aggregatable() {
        let mut query = steps(1);
        query.metric = Metric::Sleep;
        assert!(query.validate().is_err());
    }
}
