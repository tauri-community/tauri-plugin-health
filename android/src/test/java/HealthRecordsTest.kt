package app.tauri.health

import androidx.health.connect.client.records.ExerciseSegment
import androidx.health.connect.client.records.ExerciseSessionRecord
import androidx.health.connect.client.records.HeartRateRecord
import androidx.health.connect.client.records.metadata.Metadata
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test
import java.time.Instant
import java.time.ZoneId
import java.util.Base64

class HealthRecordsTest {
    private val writes = HealthWrites(ZoneId.of("UTC"))

    private fun time(ms: Long) = Instant.ofEpochMilli(ms)

    @Test
    fun `tokens keep their metrics`() {
        val token = SyncToken(listOf(Metric.Steps, Metric.HeartRateVariability), "abc/+=")
        assertEquals(token, SyncToken.decode(token.encode()))
    }

    @Test
    fun `foreign tokens are refused`() {
        val fromIos = Base64.getEncoder()
            .encodeToString("""{"metrics":["steps"],"anchors":{}}""".toByteArray())
        for (token in listOf("", "nope", "{}", fromIos)) {
            val error = assertThrows(IllegalArgumentException::class.java) {
                SyncToken.decode(token)
            }
            assertEquals("not a token from getSyncToken on this device", error.message)
        }
    }

    @Test
    fun `values come back in the unit of the metric`() {
        fun roundTrip(sample: NewSample) =
            HealthRecords.of(writes.sample(sample).record, listOf(sample.metric)).single()

        val steps = roundTrip(NewSample(Metric.Steps, 900.0, start = 0L, end = 60_000L))
        assertEquals(900.0, steps.value!!, 0.0)
        assertEquals(HealthUnit.Count, steps.unit)
        assertEquals(60_000L, steps.end)

        val hrv = roundTrip(
            NewSample(
                Metric.HeartRateVariability, 48.0, start = 5L, measure = HrvMeasure.Rmssd,
            ),
        )
        assertEquals(HrvMeasure.Rmssd, hrv.measure)
        assertEquals(5L, hrv.end)

        val mindful = roundTrip(NewSample(Metric.Mindfulness, start = 0L, end = 600_000L))
        assertEquals(10.0, mindful.value!!, 0.0)

        for (metric in listOf(
            Metric.Distance, Metric.ActiveCalories, Metric.TotalCalories, Metric.FlightsClimbed,
            Metric.HeartRate, Metric.RestingHeartRate, Metric.OxygenSaturation,
            Metric.RespiratoryRate,
        )) {
            val record = roundTrip(NewSample(metric, 42.0, start = 0L, end = 60_000L))
            assertEquals(metric.string, 42.0, record.value!!, 1e-9)
        }
    }

    @Test
    fun `heart rate keeps its series`() {
        val record = HeartRateRecord(
            time(0), null, time(20), null,
            listOf(HeartRateRecord.Sample(time(0), 60), HeartRateRecord.Sample(time(10), 70)),
            Metadata.manualEntry(),
        )
        val change = HealthRecords.of(record, listOf(Metric.HeartRate)).single()
        assertEquals(65.0, change.value!!, 0.0)
        assertEquals(listOf(SeriesReading(0L, 60.0), SeriesReading(10L, 70.0)), change.readings)
    }

    @Test
    fun `a series becomes samples that start in the range`() {
        val record = HeartRateRecord(
            time(0), null, time(30), null,
            listOf(
                HeartRateRecord.Sample(time(0), 60), HeartRateRecord.Sample(time(10), 70),
                HeartRateRecord.Sample(time(20), 80),
            ),
            Metadata.manualEntry(),
        )
        val sample = HealthRecords.samples(record, Metric.HeartRate, 10L until 20L).single()
        assertEquals(70.0, sample.value, 0.0)
        assertEquals(10L to 10L, sample.start to sample.end)
        assertEquals(HealthUnit.Bpm, sample.unit)
        assertEquals(RecordingMethod.Manual, sample.recordingMethod)
    }

    @Test
    fun `a sample belongs to the range it starts in`() {
        val steps = writes.sample(NewSample(Metric.Steps, 900.0, start = 5L, end = 50L)).record
        val sample = HealthRecords.samples(steps, Metric.Steps, 0L until 10L).single()
        assertEquals(900.0, sample.value, 0.0)
        assertEquals(50L, sample.end)
        assertEquals(0, HealthRecords.samples(steps, Metric.Steps, 6L until 100L).size)
        assertEquals(0, HealthRecords.samples(steps, Metric.Steps, 0L until 5L).size)
        assertEquals(0, HealthRecords.samples(steps, Metric.Distance, 0L until 10L).size)
    }

    @Test
    fun `an exercise session is a workout and exercise time`() {
        val record = ExerciseSessionRecord(
            startTime = time(0), startZoneOffset = null,
            endTime = time(600_000), endZoneOffset = null,
            metadata = Metadata.manualEntry(),
            exerciseType = ExerciseSessionRecord.EXERCISE_TYPE_RUNNING,
            segments = listOf(
                ExerciseSegment(
                    time(0), time(60_000), ExerciseSegment.EXERCISE_SEGMENT_TYPE_PAUSE,
                ),
            ),
        )
        val (workout, minutes) =
            HealthRecords.of(record, listOf(Metric.Workouts, Metric.ExerciseTime, Metric.Steps))
        assertEquals(ActivityType.Running, workout.workout?.activityType)
        assertNull(workout.value)
        assertEquals(9.0, minutes.value!!, 0.0)
        assertNull(minutes.workout)
    }

    @Test
    fun `sleep keeps its stages`() {
        val stages = listOf(SleepStageSample(SleepStage.Rem, 0L, 50L))
        val record = writes.sleep(WriteSleepSessionOptions(0L, 100L, stages)).record
        assertEquals(stages, HealthRecords.of(record, listOf(Metric.Sleep)).single().stages)
    }
}
