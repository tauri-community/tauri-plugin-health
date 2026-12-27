// Stored records → the wire type of `getChanges`, and its token.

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
import java.time.Duration
import java.time.Instant
import java.util.Base64

/**
 * Health Connect's token does not say what it is for, and a token that
 * expired has to be replaced by one for the same metrics.
 */
data class SyncToken(val metrics: List<Metric>, val token: String) {
    fun encode(): String =
        Base64.getEncoder().encodeToString(WireJson.stringify(this).toByteArray())

    companion object {
        fun decode(encoded: String): SyncToken = try {
            WireJson.parse(String(Base64.getDecoder().decode(encoded)))
        } catch (e: Exception) {
            throw IllegalArgumentException("not a token from getSyncToken on this device")
        }
    }
}

object HealthRecords {
    /** What every kind of record comes down to. */
    private class Facts(val start: Instant, val end: Instant, val value: Double? = null)

    /** The record, once for each of the [metrics] that it belongs to. */
    fun of(record: Record, metrics: List<Metric>): List<HealthRecord> =
        metrics.distinct()
            .filter { HealthMapping.recordType(it)?.isInstance(record) == true }
            .mapNotNull { of(record, it) }

    private fun of(record: Record, metric: Metric): HealthRecord? {
        val facts = facts(record) ?: return null
        val origin = record.metadata.dataOrigin.packageName
        val base = HealthRecord(
            metric = metric,
            id = record.metadata.id,
            start = facts.start.toEpochMilli(),
            end = facts.end.toEpochMilli(),
            source = origin,
            sourceId = origin,
            device = HealthMapping.device(record.metadata.device),
            recordingMethod = HealthMapping.recordingMethod(record.metadata.recordingMethod),
        )
        return when {
            record is SleepSessionRecord ->
                base.copy(stages = HealthMapping.sleepSession(record).stages)
            record is ExerciseSessionRecord && metric == Metric.Workouts ->
                base.copy(workout = HealthMapping.workout(record))
            else -> base.copy(
                value = facts.value,
                unit = HealthMapping.unit(metric),
                measure = HrvMeasure.Rmssd.takeIf { metric == Metric.HeartRateVariability },
                readings = (record as? HeartRateRecord)?.samples?.map {
                    SeriesReading(it.time.toEpochMilli(), it.beatsPerMinute.toDouble())
                },
            )
        }
    }

    /** The values in a record that start in [range], one by one. */
    fun samples(record: Record, metric: Metric, range: LongRange): List<HealthSample> {
        val stored = of(record, listOf(metric)).singleOrNull() ?: return emptyList()
        fun sample(start: Long, end: Long, value: Double) = HealthSample(
            id = stored.id,
            start = start,
            end = end,
            value = value,
            unit = HealthMapping.unit(metric),
            measure = stored.measure,
            source = stored.source,
            sourceId = stored.sourceId,
            device = stored.device,
            recordingMethod = stored.recordingMethod,
        )
        val samples = stored.readings?.map { sample(it.timestamp, it.timestamp, it.value) }
            ?: listOfNotNull(stored.value?.let { sample(stored.start, stored.end, it) })
        return samples.filter { it.start in range }
    }

    /** Null for records that no metric reads. */
    @OptIn(ExperimentalMindfulnessSessionApi::class)
    private fun facts(record: Record): Facts? = when (record) {
        is StepsRecord -> Facts(record.startTime, record.endTime, record.count.toDouble())
        is DistanceRecord -> Facts(record.startTime, record.endTime, record.distance.inMeters)
        is ActiveCaloriesBurnedRecord ->
            Facts(record.startTime, record.endTime, record.energy.inKilocalories)
        is TotalCaloriesBurnedRecord ->
            Facts(record.startTime, record.endTime, record.energy.inKilocalories)
        is FloorsClimbedRecord -> Facts(record.startTime, record.endTime, record.floors)
        is HeartRateRecord -> Facts(
            record.startTime, record.endTime,
            record.samples.map { it.beatsPerMinute }.average().takeUnless { it.isNaN() },
        )
        is RestingHeartRateRecord ->
            Facts(record.time, record.time, record.beatsPerMinute.toDouble())
        is HeartRateVariabilityRmssdRecord ->
            Facts(record.time, record.time, record.heartRateVariabilityMillis)
        is OxygenSaturationRecord -> Facts(record.time, record.time, record.percentage.value)
        is RespiratoryRateRecord -> Facts(record.time, record.time, record.rate)
        is MindfulnessSessionRecord -> Facts(
            record.startTime, record.endTime, minutes(record.startTime, record.endTime),
        )
        // The value is for exerciseTime, which leaves out the pauses.
        is ExerciseSessionRecord -> Facts(
            record.startTime, record.endTime,
            minutes(record.startTime, record.endTime) -
                HealthMapping.pauses(record.segments).sumOf { it.end - it.start } / 60_000.0,
        )
        is SleepSessionRecord -> Facts(record.startTime, record.endTime)
        else -> null
    }

    private fun minutes(start: Instant, end: Instant): Double =
        Duration.between(start, end).toMillis() / 60_000.0
}
