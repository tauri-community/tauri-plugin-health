// Metric ↔ Health Connect record/permission tables plus the sleep-stage and
// exercise-type maps. The wire types (Metric, HealthUnit, SleepStage,
// ActivityType, …) are generated from the plugin's src/models.rs by
// typeshare — see HealthTypes.generated.kt. Only the Health-Connect-facing
// mapping lives here; the `when`s are exhaustive so a new Metric variant in
// models.rs fails this file's compile until it is mapped.

package app.tauri.health

import androidx.health.connect.client.feature.ExperimentalMindfulnessSessionApi
import androidx.health.connect.client.permission.HealthPermission
import androidx.health.connect.client.records.ActiveCaloriesBurnedRecord
import androidx.health.connect.client.records.DistanceRecord
import androidx.health.connect.client.records.ExerciseLap
import androidx.health.connect.client.records.ExerciseRoute
import androidx.health.connect.client.records.ExerciseSegment
import androidx.health.connect.client.records.ExerciseSessionRecord
import androidx.health.connect.client.records.FloorsClimbedRecord
import androidx.health.connect.client.records.HeartRateRecord
import androidx.health.connect.client.records.HeartRateVariabilityRmssdRecord
import androidx.health.connect.client.records.MindfulnessSessionRecord
import androidx.health.connect.client.records.OxygenSaturationRecord
import androidx.health.connect.client.records.Record
import androidx.health.connect.client.records.RespiratoryRateRecord
import androidx.health.connect.client.records.RestingHeartRateRecord
import androidx.health.connect.client.records.SleepSessionRecord
import androidx.health.connect.client.records.StepsRecord
import androidx.health.connect.client.records.TotalCaloriesBurnedRecord
import androidx.health.connect.client.records.metadata.Device
import androidx.health.connect.client.records.metadata.Metadata
import java.time.Duration
import kotlin.reflect.KClass

object HealthMapping {
    /**
     * Record class per metric — drives permission strings. Null when Health
     * Connect has nothing like it.
     */
    @OptIn(ExperimentalMindfulnessSessionApi::class)
    fun recordType(metric: Metric): KClass<out Record>? = when (metric) {
        Metric.Steps -> StepsRecord::class
        Metric.Distance -> DistanceRecord::class
        Metric.ActiveCalories -> ActiveCaloriesBurnedRecord::class
        Metric.TotalCalories -> TotalCaloriesBurnedRecord::class
        Metric.HeartRate -> HeartRateRecord::class
        Metric.RestingHeartRate -> RestingHeartRateRecord::class
        // RMSSD on Android (iOS reads SDNN) — baseline-relative only.
        Metric.HeartRateVariability -> HeartRateVariabilityRmssdRecord::class
        Metric.Workouts, Metric.WorkoutRoutes -> ExerciseSessionRecord::class
        Metric.Sleep -> SleepSessionRecord::class
        Metric.FlightsClimbed -> FloorsClimbedRecord::class
        Metric.ExerciseTime -> ExerciseSessionRecord::class
        Metric.Mindfulness -> MindfulnessSessionRecord::class
        Metric.OxygenSaturation -> OxygenSaturationRecord::class
        Metric.RespiratoryRate -> RespiratoryRateRecord::class
        Metric.ActivitySummary -> null
    }

    fun readPermission(metric: Metric): String? = when (metric) {
        // Not in connect-client's HealthPermission.
        Metric.WorkoutRoutes -> "android.permission.health.READ_EXERCISE_ROUTES"
        else -> recordType(metric)?.let { HealthPermission.getReadPermission(it) }
    }

    /** Null when apps cannot write the metric. */
    fun writePermission(metric: Metric): String? = when (metric) {
        Metric.ExerciseTime, Metric.WorkoutRoutes, Metric.ActivitySummary -> null
        else -> recordType(metric)?.let { HealthPermission.getWritePermission(it) }
    }

    /** Wire unit per aggregatable metric. */
    fun unit(metric: Metric): HealthUnit = when (metric) {
        Metric.Steps -> HealthUnit.Count
        Metric.Distance -> HealthUnit.M
        Metric.ActiveCalories, Metric.TotalCalories -> HealthUnit.Kcal
        Metric.HeartRate, Metric.RestingHeartRate -> HealthUnit.Bpm
        Metric.HeartRateVariability -> HealthUnit.Ms
        Metric.FlightsClimbed -> HealthUnit.Count
        Metric.ExerciseTime, Metric.Mindfulness -> HealthUnit.Min
        Metric.OxygenSaturation -> HealthUnit.Percent
        Metric.RespiratoryRate -> HealthUnit.BreathsPerMinute
        Metric.Workouts, Metric.Sleep, Metric.ActivitySummary,
        Metric.WorkoutRoutes -> HealthUnit.Count
    }

    fun recordingMethod(method: Int): RecordingMethod = when (method) {
        Metadata.RECORDING_METHOD_MANUAL_ENTRY -> RecordingMethod.Manual
        Metadata.RECORDING_METHOD_AUTOMATICALLY_RECORDED -> RecordingMethod.Automatic
        Metadata.RECORDING_METHOD_ACTIVELY_RECORDED -> RecordingMethod.ActivelyRecorded
        else -> RecordingMethod.Unknown
    }

    private fun deviceKind(type: Int): DeviceKind = when (type) {
        Device.TYPE_WATCH -> DeviceKind.Watch
        Device.TYPE_PHONE -> DeviceKind.Phone
        Device.TYPE_SCALE -> DeviceKind.Scale
        Device.TYPE_RING -> DeviceKind.Ring
        Device.TYPE_HEAD_MOUNTED -> DeviceKind.HeadMounted
        Device.TYPE_FITNESS_BAND -> DeviceKind.FitnessBand
        Device.TYPE_CHEST_STRAP -> DeviceKind.ChestStrap
        Device.TYPE_SMART_DISPLAY -> DeviceKind.SmartDisplay
        else -> DeviceKind.Unknown
    }

    fun device(device: Device?): HealthDevice? = device?.let {
        HealthDevice(manufacturer = it.manufacturer, model = it.model, kind = deviceKind(it.type))
    }

    fun sleepStage(stage: Int): SleepStage = when (stage) {
        SleepSessionRecord.STAGE_TYPE_AWAKE -> SleepStage.Awake
        SleepSessionRecord.STAGE_TYPE_AWAKE_IN_BED -> SleepStage.InBed
        SleepSessionRecord.STAGE_TYPE_LIGHT -> SleepStage.Light
        SleepSessionRecord.STAGE_TYPE_DEEP -> SleepStage.Deep
        SleepSessionRecord.STAGE_TYPE_REM -> SleepStage.Rem
        SleepSessionRecord.STAGE_TYPE_SLEEPING -> SleepStage.Asleep
        SleepSessionRecord.STAGE_TYPE_OUT_OF_BED -> SleepStage.OutOfBed
        else -> SleepStage.Unknown
    }

    /** The stage to write, reads back as the same one. */
    fun rawSleepStage(stage: SleepStage): Int = when (stage) {
        SleepStage.Awake -> SleepSessionRecord.STAGE_TYPE_AWAKE
        SleepStage.InBed -> SleepSessionRecord.STAGE_TYPE_AWAKE_IN_BED
        SleepStage.Light -> SleepSessionRecord.STAGE_TYPE_LIGHT
        SleepStage.Deep -> SleepSessionRecord.STAGE_TYPE_DEEP
        SleepStage.Rem -> SleepSessionRecord.STAGE_TYPE_REM
        SleepStage.Asleep -> SleepSessionRecord.STAGE_TYPE_SLEEPING
        SleepStage.OutOfBed -> SleepSessionRecord.STAGE_TYPE_OUT_OF_BED
        SleepStage.Unknown -> SleepSessionRecord.STAGE_TYPE_UNKNOWN
    }

    /** Common EXERCISE_TYPE_* values → wire activity types. */
    fun exerciseType(type: Int): ActivityType = when (type) {
        ExerciseSessionRecord.EXERCISE_TYPE_RUNNING,
        ExerciseSessionRecord.EXERCISE_TYPE_RUNNING_TREADMILL -> ActivityType.Running
        ExerciseSessionRecord.EXERCISE_TYPE_WALKING -> ActivityType.Walking
        ExerciseSessionRecord.EXERCISE_TYPE_BIKING,
        ExerciseSessionRecord.EXERCISE_TYPE_BIKING_STATIONARY -> ActivityType.Cycling
        ExerciseSessionRecord.EXERCISE_TYPE_SWIMMING_POOL,
        ExerciseSessionRecord.EXERCISE_TYPE_SWIMMING_OPEN_WATER -> ActivityType.Swimming
        ExerciseSessionRecord.EXERCISE_TYPE_STRENGTH_TRAINING,
        ExerciseSessionRecord.EXERCISE_TYPE_WEIGHTLIFTING -> ActivityType.Strength
        ExerciseSessionRecord.EXERCISE_TYPE_HIGH_INTENSITY_INTERVAL_TRAINING -> ActivityType.Hiit
        ExerciseSessionRecord.EXERCISE_TYPE_YOGA -> ActivityType.Yoga
        ExerciseSessionRecord.EXERCISE_TYPE_HIKING -> ActivityType.Hiking
        ExerciseSessionRecord.EXERCISE_TYPE_ELLIPTICAL -> ActivityType.Elliptical
        ExerciseSessionRecord.EXERCISE_TYPE_ROWING,
        ExerciseSessionRecord.EXERCISE_TYPE_ROWING_MACHINE -> ActivityType.Rowing
        ExerciseSessionRecord.EXERCISE_TYPE_TENNIS -> ActivityType.Tennis
        ExerciseSessionRecord.EXERCISE_TYPE_BASKETBALL -> ActivityType.Basketball
        ExerciseSessionRecord.EXERCISE_TYPE_FOOTBALL_AUSTRALIAN,
        ExerciseSessionRecord.EXERCISE_TYPE_SOCCER -> ActivityType.Soccer
        ExerciseSessionRecord.EXERCISE_TYPE_DANCING -> ActivityType.Dance
        ExerciseSessionRecord.EXERCISE_TYPE_PILATES -> ActivityType.Pilates
        ExerciseSessionRecord.EXERCISE_TYPE_STAIR_CLIMBING,
        ExerciseSessionRecord.EXERCISE_TYPE_STAIR_CLIMBING_MACHINE -> ActivityType.Stairs
        ExerciseSessionRecord.EXERCISE_TYPE_GOLF -> ActivityType.Golf
        ExerciseSessionRecord.EXERCISE_TYPE_CALISTHENICS -> ActivityType.Core
        else -> ActivityType.Other
    }

    /** The type to write. All but crossTraining read back as the same one. */
    fun rawExerciseType(type: ActivityType): Int = when (type) {
        ActivityType.Running -> ExerciseSessionRecord.EXERCISE_TYPE_RUNNING
        ActivityType.Walking -> ExerciseSessionRecord.EXERCISE_TYPE_WALKING
        ActivityType.Cycling -> ExerciseSessionRecord.EXERCISE_TYPE_BIKING
        ActivityType.Swimming -> ExerciseSessionRecord.EXERCISE_TYPE_SWIMMING_POOL
        ActivityType.Strength -> ExerciseSessionRecord.EXERCISE_TYPE_STRENGTH_TRAINING
        ActivityType.Hiit -> ExerciseSessionRecord.EXERCISE_TYPE_HIGH_INTENSITY_INTERVAL_TRAINING
        ActivityType.Yoga -> ExerciseSessionRecord.EXERCISE_TYPE_YOGA
        ActivityType.Hiking -> ExerciseSessionRecord.EXERCISE_TYPE_HIKING
        ActivityType.Elliptical -> ExerciseSessionRecord.EXERCISE_TYPE_ELLIPTICAL
        ActivityType.Rowing -> ExerciseSessionRecord.EXERCISE_TYPE_ROWING
        ActivityType.Tennis -> ExerciseSessionRecord.EXERCISE_TYPE_TENNIS
        ActivityType.Basketball -> ExerciseSessionRecord.EXERCISE_TYPE_BASKETBALL
        ActivityType.Soccer -> ExerciseSessionRecord.EXERCISE_TYPE_SOCCER
        ActivityType.Dance -> ExerciseSessionRecord.EXERCISE_TYPE_DANCING
        ActivityType.Pilates -> ExerciseSessionRecord.EXERCISE_TYPE_PILATES
        ActivityType.Stairs -> ExerciseSessionRecord.EXERCISE_TYPE_STAIR_CLIMBING
        ActivityType.Golf -> ExerciseSessionRecord.EXERCISE_TYPE_GOLF
        ActivityType.Core -> ExerciseSessionRecord.EXERCISE_TYPE_CALISTHENICS
        ActivityType.CrossTraining, ActivityType.Other ->
            ExerciseSessionRecord.EXERCISE_TYPE_OTHER_WORKOUT
    }

    fun sleepSession(record: SleepSessionRecord) = SleepSession(
        start = record.startTime.toEpochMilli(),
        end = record.endTime.toEpochMilli(),
        source = record.metadata.dataOrigin.packageName,
        id = record.metadata.id,
        sourceId = record.metadata.dataOrigin.packageName,
        device = device(record.metadata.device),
        recordingMethod = recordingMethod(record.metadata.recordingMethod),
        stages = record.stages.map { stage ->
            SleepStageSample(
                stage = sleepStage(stage.stage),
                start = stage.startTime.toEpochMilli(),
                end = stage.endTime.toEpochMilli(),
            )
        },
    )

    /** Without calories and distance, which Health Connect stores apart. */
    fun workout(record: ExerciseSessionRecord) = Workout(
        start = record.startTime.toEpochMilli(),
        end = record.endTime.toEpochMilli(),
        activityType = exerciseType(record.exerciseType),
        rawActivityType = record.exerciseType.toLong(),
        durationSec = Duration.between(record.startTime, record.endTime).seconds.toDouble(),
        source = record.metadata.dataOrigin.packageName,
        id = record.metadata.id,
        sourceId = record.metadata.dataOrigin.packageName,
        device = device(record.metadata.device),
        recordingMethod = recordingMethod(record.metadata.recordingMethod),
    )

    fun laps(laps: List<ExerciseLap>): List<WorkoutLap> = laps.map {
        WorkoutLap(
            start = it.startTime.toEpochMilli(),
            end = it.endTime.toEpochMilli(),
            lengthMeters = it.length?.inMeters,
        )
    }

    /** Health Connect stores pauses as segments; [pauses] has those. */
    fun segments(segments: List<ExerciseSegment>): List<WorkoutSegment> =
        segments.filterNot { isPause(it) }.map { segment ->
            WorkoutSegment(
                start = segment.startTime.toEpochMilli(),
                end = segment.endTime.toEpochMilli(),
                rawSegmentType = segment.segmentType.toLong(),
                repetitions = segment.repetitions.toLong().takeIf { it > 0 },
            )
        }

    fun pauses(segments: List<ExerciseSegment>): List<WorkoutPause> =
        segments.filter { isPause(it) }.map {
            WorkoutPause(it.startTime.toEpochMilli(), it.endTime.toEpochMilli())
        }

    private fun isPause(segment: ExerciseSegment) =
        segment.segmentType == ExerciseSegment.EXERCISE_SEGMENT_TYPE_PAUSE

    fun route(route: ExerciseRoute): List<RoutePoint> = route.route.map {
        RoutePoint(
            lat = it.latitude,
            lng = it.longitude,
            t = it.time.toEpochMilli(),
            altitude = it.altitude?.inMeters,
            horizontalAccuracy = it.horizontalAccuracy?.inMeters,
            verticalAccuracy = it.verticalAccuracy?.inMeters,
        )
    }
}
