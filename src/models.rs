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

    /// The Cargo feature that lets an app write this metric, and whether it
    /// is on. `None` for metrics that no app can write.
    fn write_feature(self) -> Option<(&'static str, bool)> {
        macro_rules! feature {
            ($name:literal) => {
                Some(($name, cfg!(feature = $name)))
            };
        }
        match self {
            Metric::Steps => feature!("write-steps"),
            Metric::Distance => feature!("write-distance"),
            Metric::ActiveCalories => feature!("write-active-calories"),
            Metric::TotalCalories => feature!("write-total-calories"),
            Metric::HeartRate => feature!("write-heart-rate"),
            Metric::RestingHeartRate => feature!("write-resting-heart-rate"),
            Metric::HeartRateVariability => feature!("write-hrv"),
            Metric::Workouts => feature!("write-workouts"),
            Metric::Sleep => feature!("write-sleep"),
            Metric::FlightsClimbed => feature!("write-flights-climbed"),
            Metric::Mindfulness => feature!("write-mindfulness"),
            Metric::OxygenSaturation => feature!("write-oxygen-saturation"),
            Metric::RespiratoryRate => feature!("write-respiratory-rate"),
            Metric::ExerciseTime | Metric::ActivitySummary | Metric::WorkoutRoutes => None,
        }
    }

    /// Fails when this app was built without the right to write the metric.
    fn check_writable(self) -> crate::Result<()> {
        match self.write_feature() {
            Some((_, true)) => Ok(()),
            Some((name, false)) => Err(crate::Error::InvalidArgs(format!(
                "writing {self:?} needs the `{name}` Cargo feature of tauri-plugin-health"
            ))),
            None => Err(crate::Error::InvalidArgs(format!(
                "{self:?} cannot be written"
            ))),
        }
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

/// Everything `request_permissions` understands. A plain
/// [`RequestPermissionsOptions`] converts into it.
#[typeshare]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionsRequest {
    pub read: Vec<Metric>,
    /// Metrics to write. Each one needs its `write-*` Cargo feature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub write: Option<Vec<Metric>>,
    /// Read further back than 30 days before the first permission on
    /// Android. Needs the `history` Cargo feature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<bool>,
    /// Read while your app is in the background on Android. Needs the
    /// `background` Cargo feature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<bool>,
}

impl From<RequestPermissionsOptions> for PermissionsRequest {
    fn from(options: RequestPermissionsOptions) -> Self {
        Self {
            read: options.read,
            ..Default::default()
        }
    }
}

impl PermissionsRequest {
    pub(crate) fn validate(&self) -> crate::Result<()> {
        let write = self.write.as_deref().unwrap_or_default();
        let history = self.history.unwrap_or_default();
        let background = self.background.unwrap_or_default();
        if self.read.is_empty() && write.is_empty() && !history && !background {
            return Err(crate::Error::InvalidArgs("no metrics in request".into()));
        }
        for (asked, built_in, name) in [
            (history, cfg!(feature = "history"), "history"),
            (background, cfg!(feature = "background"), "background"),
        ] {
            if asked && !built_in {
                return Err(crate::Error::InvalidArgs(format!(
                    "`{name}` needs the `{name}` Cargo feature of tauri-plugin-health"
                )));
            }
        }
        write.iter().try_for_each(|metric| metric.check_writable())
    }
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
    /// Metrics your app may read, see `state`.
    pub granted: Vec<Metric>,
    pub state: PermissionAccuracy,
    /// Metrics your app may write. Both platforms report this exactly,
    /// `state` is only about reading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub write: Option<Vec<Metric>>,
    /// Whether your app may read data from before the 30 days that Android
    /// allows by default. Always true on iOS, which has no such limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<bool>,
    /// Whether your app may read while it is in the background. Always true
    /// on iOS, where it works as long as the device is unlocked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<bool>,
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
        if self.end < self.start {
            return Err(crate::Error::InvalidArgs(
                "`end` must not be before `start`".into(),
            ));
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
    /// Active kcal. On Android `queryWorkouts` only looks this and the
    /// distance up for the last 100 workouts of the range.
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

/// Options of `query_samples`.
#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SamplesQuery {
    /// Any metric that `query_aggregated` takes.
    pub metric: Metric,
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

#[cfg(feature = "aggregated")]
impl SamplesQuery {
    pub(crate) fn validate(&self) -> crate::Result<()> {
        if !self.metric.is_aggregatable() {
            return Err(crate::Error::InvalidArgs(format!(
                "{:?} has no samples with a value — use querySleep / queryWorkouts / queryActivitySummary",
                self.metric
            )));
        }
        if self.end < self.start {
            return Err(crate::Error::InvalidArgs(
                "`end` must not be before `start`".into(),
            ));
        }
        Ok(())
    }
}

/// One stored value, as an app or a device recorded it.
#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthSample {
    /// Record id. On Android the heart rate samples of one record share it:
    /// use `id` together with `start` to identify one sample.
    pub id: String,
    /// Epoch ms.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch ms. The same as `start` for a single reading.
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    pub value: f64,
    pub unit: HealthUnit,
    /// `heartRateVariability` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<HrvMeasure>,
    /// Recording app/device name (iOS) or package (Android).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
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
pub struct QuerySamplesResponse {
    /// Oldest first.
    pub samples: Vec<HealthSample>,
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

/// A workout to save.
#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteWorkoutOptions {
    pub activity_type: ActivityType,
    /// Epoch ms.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch ms.
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// Active kcal. Saved as a record of its own, so your app must be
    /// allowed to write `activeCalories` too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calories: Option<f64>,
    /// Saved as a record of its own, so your app must be allowed to write
    /// `distance` too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_meters: Option<f64>,
    /// Default `unknown`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_method: Option<RecordingMethod>,
}

/// A night, or a nap, to save.
#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteSleepSessionOptions {
    /// Epoch ms.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch ms.
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// In order, inside the session and without overlaps. `unknown` is not
    /// accepted, and an `id` is ignored. Leave the stages out when you only
    /// know the start and the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stages: Option<Vec<SleepStageSample>>,
    /// Default `unknown`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_method: Option<RecordingMethod>,
}

/// One value to save.
#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSample {
    pub metric: Metric,
    /// In the unit that `queryAggregated` reports for the metric. Leave it
    /// out for `mindfulness`, which is a session from `start` to `end`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    /// Epoch ms.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch ms. Needed for everything that adds up over time (steps,
    /// distance, calories, flights, mindfulness), otherwise it is `start`.
    #[typeshare(serialized_as = "I54")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<i64>,
    /// Required for `heartRateVariability`: what `value` is. HealthKit only
    /// stores SDNN and Health Connect only RMSSD, the other one is rejected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<HrvMeasure>,
    /// Default `unknown`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_method: Option<RecordingMethod>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteSamplesOptions {
    /// Up to 1000. Either all of them are saved or none.
    pub samples: Vec<NewSample>,
}

/// Points at one record in the health store.
#[typeshare]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordRef {
    pub metric: Metric,
    pub id: String,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteResponse {
    /// Every record that was saved, in the order you gave them. A workout
    /// comes first, followed by its calories and distance. Keep them if you
    /// may want to undo this with `deleteRecords`.
    pub records: Vec<RecordRef>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRecordsOptions {
    pub records: Vec<RecordRef>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetSyncTokenOptions {
    /// Any metric but `activitySummary` and `workoutRoutes`.
    pub metrics: Vec<Metric>,
}

impl GetSyncTokenOptions {
    pub(crate) fn validate(&self) -> crate::Result<()> {
        check_recorded(&self.metrics)
    }
}

/// Metrics that exist as records of their own, so that their changes can be
/// followed.
fn check_recorded(metrics: &[Metric]) -> crate::Result<()> {
    if metrics.is_empty() {
        return Err(crate::Error::InvalidArgs("no metrics in request".into()));
    }
    match metrics
        .iter()
        .find(|metric| matches!(metric, Metric::ActivitySummary | Metric::WorkoutRoutes))
    {
        Some(metric) => Err(crate::Error::InvalidArgs(format!(
            "changes of {metric:?} cannot be followed"
        ))),
        None => Ok(()),
    }
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetSyncTokenResponse {
    /// Marks this moment. Store it as it is, it stays valid when the app
    /// restarts, but only on this device.
    pub token: String,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetChangesOptions {
    /// From `getSyncToken`, or the `nextToken` of the last call.
    pub token: String,
}

/// One reading inside a record.
#[typeshare]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesReading {
    /// Epoch ms.
    #[typeshare(serialized_as = "I54")]
    pub timestamp: i64,
    pub value: f64,
}

/// A record as it is stored, of any metric.
#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthRecord {
    pub metric: Metric,
    /// The same id that the query functions report.
    pub id: String,
    /// Epoch ms.
    #[typeshare(serialized_as = "I54")]
    pub start: i64,
    /// Epoch ms. The same as `start` for a single reading.
    #[typeshare(serialized_as = "I54")]
    pub end: i64,
    /// Everything but workouts and sleep. The average of `readings` when
    /// there are several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<HealthUnit>,
    /// `heartRateVariability` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<HrvMeasure>,
    /// `heartRate` only. A Health Connect record holds a series of them, a
    /// HealthKit sample a single one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readings: Option<Vec<SeriesReading>>,
    /// `workouts` only. On Android without `calories` and `distanceMeters`,
    /// `queryWorkoutDetail` has those.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workout: Option<Workout>,
    /// `sleep` only. A Health Connect record is a whole session, a HealthKit
    /// sample is a single stage of one. `querySleep` puts those together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stages: Option<Vec<SleepStageSample>>,
    /// Recording app/device name (iOS) or package (Android).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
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
pub struct GetChangesResponse {
    /// New and edited records. On Android an edited record comes with the id
    /// it already had. HealthKit never edits, it deletes a record and adds a
    /// new one. A record that belongs to two of the metrics you follow, like
    /// `workouts` and `exerciseTime` on Android, is listed for each of them:
    /// store them by `metric` and `id` together.
    pub changes: Vec<HealthRecord>,
    /// Ids of records that are gone. Handle these after `changes`. They can
    /// contain ids that you never saw.
    pub deleted_ids: Vec<String>,
    /// Pass this to the next call, and store it once you have handled this
    /// response.
    pub next_token: String,
    /// There is more to fetch right now, with `nextToken`.
    pub has_more: bool,
    /// Android only: the token was not used for 30 days, and Health Connect
    /// no longer knows what changed since. `changes` is empty and
    /// `nextToken` is a new token that starts now. Replace what you have
    /// with a fresh read, because deletions from that time are not listed
    /// any more, then go on with `nextToken`.
    pub token_expired: bool,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchOptions {
    /// Any metric but `activitySummary` and `workoutRoutes`.
    pub metrics: Vec<Metric>,
}

impl WatchOptions {
    pub(crate) fn validate(&self) -> crate::Result<()> {
        check_recorded(&self.metrics)
    }
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchRef {
    #[typeshare(serialized_as = "I54")]
    pub id: u32,
}

/// Says that there may be something new, not what. `getChanges` has that.
#[typeshare]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthDataChanged {
    /// The metrics that changed. Health Connect does not say what a deleted
    /// record was, so after a deletion on Android these are all the metrics
    /// you follow.
    pub metrics: Vec<Metric>,
}

#[typeshare]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundDeliveryOptions {
    /// Any metric but `activitySummary` and `workoutRoutes`.
    pub metrics: Vec<Metric>,
}

#[cfg_attr(not(feature = "background"), allow(dead_code))]
impl BackgroundDeliveryOptions {
    pub(crate) fn validate(&self) -> crate::Result<()> {
        check_recorded(&self.metrics)
    }
}

/// Checks shared by both platforms, run before the native bridge. HealthKit
/// ends the app when it is handed a sample that makes no sense.
#[cfg_attr(not(feature = "write-all"), allow(dead_code))]
mod write_checks {
    use super::*;
    use crate::{Error, Result};

    /// Health Connect takes no more than this in one request.
    const MAX_SAMPLES: usize = 1000;

    fn invalid<T>(message: impl Into<String>) -> Result<T> {
        Err(Error::InvalidArgs(message.into()))
    }

    fn amount(name: &str, value: f64) -> Result<()> {
        if value.is_finite() && value >= 0.0 {
            Ok(())
        } else {
            invalid(format!("{name} must be 0 or more, got {value}"))
        }
    }

    /// The first day of the years 1 and 4001. HealthKit ends the app, or never
    /// answers, for dates outside of these.
    const DATES: std::ops::Range<i64> = -62_135_596_800_000..64_092_211_200_000;

    fn date(ms: i64) -> Result<()> {
        if DATES.contains(&ms) {
            Ok(())
        } else {
            invalid(format!("{ms} is not a date in epoch milliseconds"))
        }
    }

    fn after(start: i64, end: i64) -> Result<()> {
        date(start)?;
        date(end)?;
        if start < end {
            Ok(())
        } else {
            invalid("`end` must be after `start`")
        }
    }

    impl WriteWorkoutOptions {
        pub(crate) fn validate(&self) -> Result<()> {
            Metric::Workouts.check_writable()?;
            after(self.start, self.end)?;
            if let Some(calories) = self.calories {
                Metric::ActiveCalories.check_writable()?;
                amount("calories", calories)?;
            }
            if let Some(distance) = self.distance_meters {
                Metric::Distance.check_writable()?;
                amount("distanceMeters", distance)?;
            }
            Ok(())
        }
    }

    impl WriteSleepSessionOptions {
        pub(crate) fn validate(&self) -> Result<()> {
            Metric::Sleep.check_writable()?;
            after(self.start, self.end)?;
            let mut from = self.start;
            for stage in self.stages.iter().flatten() {
                after(stage.start, stage.end)?;
                if stage.stage == SleepStage::Unknown {
                    return invalid("a sleep stage to write cannot be `unknown`");
                }
                if stage.start < from || stage.end > self.end {
                    return invalid(
                        "sleep stages must be in order, inside the session and must not overlap",
                    );
                }
                from = stage.end;
            }
            Ok(())
        }
    }

    impl WriteSamplesOptions {
        pub(crate) fn validate(&self) -> Result<()> {
            if self.samples.is_empty() || self.samples.len() > MAX_SAMPLES {
                return invalid(format!(
                    "1 to {MAX_SAMPLES} samples per call, got {}",
                    self.samples.len()
                ));
            }
            self.samples.iter().try_for_each(NewSample::validate)
        }
    }

    impl NewSample {
        fn validate(&self) -> Result<()> {
            match self.metric {
                Metric::Workouts => return invalid("use writeWorkout for workouts"),
                Metric::Sleep => return invalid("use writeSleepSession for sleep"),
                metric => metric.check_writable()?,
            }
            match (self.metric, self.value) {
                (Metric::Mindfulness, None) => {}
                (Metric::Mindfulness, Some(_)) => {
                    return invalid("mindfulness has no value, it lasts from `start` to `end`")
                }
                (metric, None) => return invalid(format!("{metric:?} needs a value")),
                (Metric::OxygenSaturation, Some(value)) if value > 100.0 => {
                    return invalid(format!("oxygen saturation is 0 to 100 percent, got {value}"))
                }
                (metric, Some(value)) => amount(&format!("{metric:?}"), value)?,
            }
            if self.metric == Metric::HeartRateVariability && self.measure.is_none() {
                return invalid("heartRateVariability needs `measure`: 'sdnn' or 'rmssd'");
            }
            let over_time = matches!(
                self.metric,
                Metric::Steps
                    | Metric::Distance
                    | Metric::ActiveCalories
                    | Metric::TotalCalories
                    | Metric::FlightsClimbed
                    | Metric::Mindfulness
            );
            date(self.start)?;
            self.end.map_or(Ok(()), date)?;
            match self.end {
                None if over_time => invalid(format!("{:?} needs an `end`", self.metric)),
                Some(end) if over_time => after(self.start, end),
                Some(end) if end < self.start => invalid("`end` must not be before `start`"),
                _ => Ok(()),
            }
        }
    }

    impl DeleteRecordsOptions {
        pub(crate) fn validate(&self) -> Result<()> {
            if self.records.is_empty() {
                return invalid("no records to delete");
            }
            self.records
                .iter()
                .try_for_each(|record| record.metric.check_writable())
        }
    }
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
    fn ranges_do_not_run_backwards() {
        assert!(steps(0).validate().is_ok());
        assert!(steps(-1).validate().is_err());
    }

    #[test]
    fn records_are_not_aggregatable() {
        let mut query = steps(1);
        query.metric = Metric::Sleep;
        assert!(query.validate().is_err());
    }
}

#[cfg(all(test, feature = "aggregated"))]
mod samples_tests {
    use super::*;

    fn query(metric: Metric, end: i64) -> SamplesQuery {
        SamplesQuery {
            metric,
            start: 10,
            end,
            limit: None,
            sources: None,
        }
    }

    #[test]
    fn samples_have_a_value() {
        assert!(query(Metric::OxygenSaturation, 20).validate().is_ok());
        assert!(query(Metric::HeartRate, 10).validate().is_ok());
        for metric in [
            Metric::Workouts,
            Metric::Sleep,
            Metric::ActivitySummary,
            Metric::WorkoutRoutes,
        ] {
            assert!(query(metric, 20).validate().is_err(), "{metric:?}");
        }
    }

    #[test]
    fn sample_ranges_do_not_run_backwards() {
        assert!(query(Metric::Steps, 9).validate().is_err());
    }
}

#[cfg(test)]
mod request_tests {
    use super::*;

    #[test]
    fn plain_requests_ask_for_no_write_access() {
        let request: PermissionsRequest = RequestPermissionsOptions {
            read: vec![Metric::Steps],
        }
        .into();
        assert!(request.validate().is_ok());
        assert_eq!(request.write, None);
    }

    #[test]
    fn empty_requests_are_rejected() {
        assert!(PermissionsRequest::default().validate().is_err());
    }

    #[test]
    fn some_metrics_can_never_be_written() {
        for metric in [
            Metric::ExerciseTime,
            Metric::ActivitySummary,
            Metric::WorkoutRoutes,
        ] {
            assert!(metric.check_writable().is_err(), "{metric:?}");
        }
    }

    #[test]
    fn only_records_can_be_followed() {
        let check = |metrics: &[Metric]| {
            GetSyncTokenOptions {
                metrics: metrics.to_vec(),
            }
            .validate()
        };
        assert!(check(&[Metric::Steps, Metric::Sleep, Metric::Workouts]).is_ok());
        assert!(check(&[]).is_err());
        assert!(check(&[Metric::Steps, Metric::ActivitySummary]).is_err());
        assert!(check(&[Metric::WorkoutRoutes]).is_err());
    }

    #[test]
    fn history_and_background_need_their_features() {
        let history = PermissionsRequest {
            history: Some(true),
            ..Default::default()
        };
        assert_eq!(history.validate().is_ok(), cfg!(feature = "history"));
        let background = PermissionsRequest {
            background: Some(true),
            ..Default::default()
        };
        assert_eq!(background.validate().is_ok(), cfg!(feature = "background"));
    }

    #[cfg(not(feature = "write-steps"))]
    #[test]
    fn writing_needs_the_cargo_feature() {
        let request = PermissionsRequest {
            write: Some(vec![Metric::Steps]),
            ..Default::default()
        };
        let error = request.validate().unwrap_err().to_string();
        assert!(error.contains("`write-steps`"), "{error}");
    }
}

#[cfg(all(test, feature = "write-all"))]
mod write_tests {
    use super::*;

    fn sample(metric: Metric, value: Option<f64>, end: Option<i64>) -> WriteSamplesOptions {
        WriteSamplesOptions {
            samples: vec![NewSample {
                metric,
                value,
                start: 1000,
                end,
                measure: None,
                recording_method: None,
            }],
        }
    }

    #[test]
    fn samples_are_checked() {
        let ok = |m, v, e| sample(m, v, e).validate().is_ok();
        assert!(ok(Metric::Steps, Some(100.0), Some(2000)));
        assert!(!ok(Metric::Steps, Some(100.0), None));
        assert!(!ok(Metric::Steps, Some(100.0), Some(1000)));
        assert!(!ok(Metric::Steps, None, Some(2000)));
        assert!(!ok(Metric::Steps, Some(-1.0), Some(2000)));
        assert!(!ok(Metric::Steps, Some(f64::NAN), Some(2000)));
        assert!(ok(Metric::HeartRate, Some(60.0), None));
        assert!(!ok(Metric::HeartRate, Some(60.0), Some(999)));
        assert!(ok(Metric::OxygenSaturation, Some(97.0), None));
        assert!(!ok(Metric::OxygenSaturation, Some(101.0), None));
        assert!(ok(Metric::Mindfulness, None, Some(2000)));
        assert!(!ok(Metric::Mindfulness, Some(1.0), Some(2000)));
        assert!(!ok(Metric::Sleep, Some(1.0), Some(2000)));
        assert!(!ok(Metric::ExerciseTime, Some(1.0), Some(2000)));
    }

    #[test]
    fn dates_are_in_milliseconds() {
        let microseconds = 1_798_000_000_000_000;
        let mut options = sample(Metric::HeartRate, Some(60.0), None);
        options.samples[0].start = microseconds;
        assert!(options.validate().is_err());
        assert!(sample(Metric::Steps, Some(1.0), Some(microseconds))
            .validate()
            .is_err());
        let workout = |start| {
            WriteWorkoutOptions {
                activity_type: ActivityType::Running,
                start,
                end: start + 1000,
                calories: None,
                distance_meters: None,
                recording_method: None,
            }
            .validate()
        };
        assert!(workout(-2_200_000_000_000).is_ok());
        assert!(workout(microseconds).is_err());
        assert!(workout(-62_167_219_200_000).is_err());
    }

    #[test]
    fn hrv_needs_its_measure() {
        let mut options = sample(Metric::HeartRateVariability, Some(50.0), None);
        assert!(options.validate().is_err());
        options.samples[0].measure = Some(HrvMeasure::Rmssd);
        assert!(options.validate().is_ok());
    }

    #[test]
    fn sample_batches_are_bounded() {
        let mut options = sample(Metric::HeartRate, Some(60.0), None);
        options.samples = vec![options.samples[0].clone(); 1000];
        assert!(options.validate().is_ok());
        options.samples.push(options.samples[0].clone());
        assert!(options.validate().is_err());
        options.samples.clear();
        assert!(options.validate().is_err());
    }

    fn night(stages: &[(SleepStage, i64, i64)]) -> crate::Result<()> {
        WriteSleepSessionOptions {
            start: 0,
            end: 100,
            stages: Some(
                stages
                    .iter()
                    .map(|&(stage, start, end)| SleepStageSample {
                        stage,
                        start,
                        end,
                        id: None,
                    })
                    .collect(),
            ),
            recording_method: None,
        }
        .validate()
    }

    #[test]
    fn sleep_stages_must_fit_the_session() {
        use SleepStage::*;
        assert!(night(&[]).is_ok());
        assert!(night(&[(Light, 0, 40), (Deep, 40, 60), (Rem, 70, 100)]).is_ok());
        assert!(night(&[(Light, 0, 40), (Deep, 30, 60)]).is_err());
        assert!(night(&[(Deep, 50, 60), (Light, 0, 40)]).is_err());
        assert!(night(&[(Light, 0, 101)]).is_err());
        assert!(night(&[(Light, -1, 10)]).is_err());
        assert!(night(&[(Unknown, 0, 10)]).is_err());
    }

    #[test]
    fn workouts_are_checked() {
        let workout = |end, calories| {
            WriteWorkoutOptions {
                activity_type: ActivityType::Running,
                start: 0,
                end,
                calories,
                distance_meters: None,
                recording_method: None,
            }
            .validate()
        };
        assert!(workout(10, None).is_ok());
        assert!(workout(10, Some(120.0)).is_ok());
        assert!(workout(0, None).is_err());
        assert!(workout(10, Some(f64::INFINITY)).is_err());
    }
}
