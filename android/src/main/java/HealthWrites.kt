// Wire types → Health Connect records, for the commands that write. The ranges
// and the values were checked in Rust (`write_checks` in src/models.rs).

package app.tauri.health

import androidx.health.connect.client.feature.ExperimentalMindfulnessSessionApi
import androidx.health.connect.client.records.ActiveCaloriesBurnedRecord
import androidx.health.connect.client.records.DistanceRecord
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
import androidx.health.connect.client.units.Energy
import androidx.health.connect.client.units.Length
import androidx.health.connect.client.units.Percentage
import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset
import kotlin.math.roundToLong

/** A record to save, and the metric it is reported as. */
data class NewRecord(val metric: Metric, val record: Record)

class HealthWrites(private val zone: ZoneId) {
    private fun offset(time: Instant): ZoneOffset = zone.rules.getOffset(time)

    fun workout(options: WriteWorkoutOptions): List<NewRecord> {
        val start = Instant.ofEpochMilli(options.start)
        val end = Instant.ofEpochMilli(options.end)
        val metadata = metadata(options.recordingMethod)
        return listOfNotNull(
            NewRecord(
                Metric.Workouts,
                ExerciseSessionRecord(
                    startTime = start,
                    startZoneOffset = offset(start),
                    endTime = end,
                    endZoneOffset = offset(end),
                    metadata = metadata,
                    exerciseType = HealthMapping.rawExerciseType(options.activityType),
                ),
            ),
            options.calories?.let {
                interval(Metric.ActiveCalories, it, start, end, metadata)
            },
            options.distanceMeters?.let { interval(Metric.Distance, it, start, end, metadata) },
        )
    }

    fun sleep(options: WriteSleepSessionOptions): NewRecord {
        val start = Instant.ofEpochMilli(options.start)
        val end = Instant.ofEpochMilli(options.end)
        return NewRecord(
            Metric.Sleep,
            SleepSessionRecord(
                startTime = start,
                startZoneOffset = offset(start),
                endTime = end,
                endZoneOffset = offset(end),
                metadata = metadata(options.recordingMethod),
                stages = options.stages.orEmpty().map {
                    SleepSessionRecord.Stage(
                        Instant.ofEpochMilli(it.start),
                        Instant.ofEpochMilli(it.end),
                        HealthMapping.rawSleepStage(it.stage),
                    )
                },
            ),
        )
    }

    @OptIn(ExperimentalMindfulnessSessionApi::class)
    fun sample(sample: NewSample): NewRecord {
        val start = Instant.ofEpochMilli(sample.start)
        val end = Instant.ofEpochMilli(sample.end ?: sample.start)
        val metadata = metadata(sample.recordingMethod)
        if (sample.metric == Metric.Mindfulness) {
            return NewRecord(
                sample.metric,
                MindfulnessSessionRecord(
                    startTime = start,
                    startZoneOffset = offset(start),
                    endTime = end,
                    endZoneOffset = offset(end),
                    metadata = metadata,
                    mindfulnessSessionType =
                        MindfulnessSessionRecord.MINDFULNESS_SESSION_TYPE_UNKNOWN,
                ),
            )
        }
        val value = requireNotNull(sample.value) { "${sample.metric.string} needs a value" }
        val record = when (sample.metric) {
            Metric.HeartRate -> HeartRateRecord(
                startTime = start,
                startZoneOffset = offset(start),
                endTime = end,
                endZoneOffset = offset(end),
                samples = listOf(HeartRateRecord.Sample(start, value.roundToLong())),
                metadata = metadata,
            )
            Metric.RestingHeartRate ->
                RestingHeartRateRecord(start, offset(start), value.roundToLong(), metadata)
            Metric.HeartRateVariability -> {
                require(sample.measure == HrvMeasure.Rmssd) {
                    "Health Connect only stores heart rate variability as RMSSD"
                }
                HeartRateVariabilityRmssdRecord(start, offset(start), value, metadata)
            }
            Metric.OxygenSaturation ->
                OxygenSaturationRecord(start, offset(start), Percentage(value), metadata)
            Metric.RespiratoryRate -> RespiratoryRateRecord(start, offset(start), value, metadata)
            else -> return interval(sample.metric, value, start, end, metadata)
        }
        return NewRecord(sample.metric, record)
    }

    /** The metrics that add up over time. */
    private fun interval(
        metric: Metric,
        value: Double,
        start: Instant,
        end: Instant,
        metadata: Metadata,
    ): NewRecord {
        val from = offset(start)
        val to = offset(end)
        val record = when (metric) {
            Metric.Steps -> StepsRecord(start, from, end, to, value.roundToLong(), metadata)
            Metric.Distance -> DistanceRecord(start, from, end, to, Length.meters(value), metadata)
            Metric.ActiveCalories ->
                ActiveCaloriesBurnedRecord(start, from, end, to, Energy.kilocalories(value), metadata)
            Metric.TotalCalories ->
                TotalCaloriesBurnedRecord(start, from, end, to, Energy.kilocalories(value), metadata)
            Metric.FlightsClimbed -> FloorsClimbedRecord(start, from, end, to, value, metadata)
            else -> throw IllegalArgumentException("${metric.string} cannot be written")
        }
        return NewRecord(metric, record)
    }

    private fun metadata(method: RecordingMethod?): Metadata = when (method) {
        RecordingMethod.Manual -> Metadata.manualEntry()
        // Health Connect wants a device for these two.
        RecordingMethod.Automatic -> Metadata.autoRecorded(UNKNOWN_DEVICE)
        RecordingMethod.ActivelyRecorded -> Metadata.activelyRecorded(UNKNOWN_DEVICE)
        RecordingMethod.Unknown, null -> Metadata.unknownRecordingMethod()
    }

    private companion object {
        val UNKNOWN_DEVICE = Device(type = Device.TYPE_UNKNOWN)
    }
}
