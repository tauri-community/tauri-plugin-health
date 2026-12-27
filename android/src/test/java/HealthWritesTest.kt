package app.tauri.health

import androidx.health.connect.client.records.ActiveCaloriesBurnedRecord
import androidx.health.connect.client.records.DistanceRecord
import androidx.health.connect.client.records.ExerciseSessionRecord
import androidx.health.connect.client.records.HeartRateRecord
import androidx.health.connect.client.records.HeartRateVariabilityRmssdRecord
import androidx.health.connect.client.records.OxygenSaturationRecord
import androidx.health.connect.client.records.SleepSessionRecord
import androidx.health.connect.client.records.StepsRecord
import androidx.health.connect.client.records.metadata.Metadata
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.ZoneId
import java.time.ZoneOffset

class HealthWritesTest {
    private val writes = HealthWrites(ZoneId.of("Asia/Kolkata"))

    @Test
    fun `calories and distance of a workout are records of their own`() {
        val records = writes.workout(
            WriteWorkoutOptions(
                ActivityType.Cycling, start = 1_000L, end = 61_000L,
                calories = 210.5, distanceMeters = 9000.0,
                recordingMethod = RecordingMethod.Manual,
            ),
        )
        assertEquals(
            listOf(Metric.Workouts, Metric.ActiveCalories, Metric.Distance),
            records.map { it.metric },
        )
        val session = records[0].record as ExerciseSessionRecord
        assertEquals(ExerciseSessionRecord.EXERCISE_TYPE_BIKING, session.exerciseType)
        assertEquals(ZoneOffset.ofHoursMinutes(5, 30), session.startZoneOffset)
        assertEquals(Metadata.RECORDING_METHOD_MANUAL_ENTRY, session.metadata.recordingMethod)
        val calories = records[1].record as ActiveCaloriesBurnedRecord
        assertEquals(210.5, calories.energy.inKilocalories, 1e-9)
        assertEquals(61_000L, calories.endTime.toEpochMilli())
        assertEquals(9000.0, (records[2].record as DistanceRecord).distance.inMeters, 1e-9)
    }

    @Test
    fun `a workout without totals is one record`() {
        val records = writes.workout(WriteWorkoutOptions(ActivityType.Yoga, 1_000L, 61_000L))
        assertEquals(listOf(Metric.Workouts), records.map { it.metric })
    }

    @Test
    fun `sleep keeps its stages`() {
        val record = writes.sleep(
            WriteSleepSessionOptions(
                start = 0L, end = 100L,
                stages = listOf(
                    SleepStageSample(SleepStage.Light, 0L, 40L),
                    SleepStageSample(SleepStage.Deep, 40L, 100L),
                ),
            ),
        ).record as SleepSessionRecord
        assertEquals(
            listOf(SleepSessionRecord.STAGE_TYPE_LIGHT, SleepSessionRecord.STAGE_TYPE_DEEP),
            record.stages.map { it.stage },
        )
        assertTrue(
            (writes.sleep(WriteSleepSessionOptions(0L, 100L)).record as SleepSessionRecord)
                .stages.isEmpty(),
        )
    }

    @Test
    fun `samples become the record of their metric`() {
        val steps = writes.sample(NewSample(Metric.Steps, 1234.0, start = 0L, end = 60_000L))
        assertEquals(1234L, (steps.record as StepsRecord).count)

        val heartRate = writes.sample(NewSample(Metric.HeartRate, 61.6, start = 5_000L))
            .record as HeartRateRecord
        assertEquals(62L, heartRate.samples.single().beatsPerMinute)
        assertEquals(5_000L, heartRate.samples.single().time.toEpochMilli())

        val oxygen = writes.sample(NewSample(Metric.OxygenSaturation, 97.0, start = 0L))
        assertEquals(97.0, (oxygen.record as OxygenSaturationRecord).percentage.value, 1e-9)

        val automatic = writes.sample(
            NewSample(
                Metric.RespiratoryRate, 14.0, start = 0L,
                recordingMethod = RecordingMethod.Automatic,
            ),
        )
        assertEquals(
            Metadata.RECORDING_METHOD_AUTOMATICALLY_RECORDED,
            automatic.record.metadata.recordingMethod,
        )
    }

    @Test
    fun `only rmssd is stored as hrv`() {
        fun hrv(measure: HrvMeasure) = writes.sample(
            NewSample(Metric.HeartRateVariability, 48.0, start = 0L, measure = measure),
        ).record as HeartRateVariabilityRmssdRecord

        assertEquals(48.0, hrv(HrvMeasure.Rmssd).heartRateVariabilityMillis, 1e-9)
        assertThrows(IllegalArgumentException::class.java) { hrv(HrvMeasure.Sdnn) }
    }

    @Test
    fun `written types read back as themselves`() {
        for (type in ActivityType.values().filter { it != ActivityType.CrossTraining }) {
            assertEquals(type, HealthMapping.exerciseType(HealthMapping.rawExerciseType(type)))
        }
        for (stage in SleepStage.values()) {
            assertEquals(stage, HealthMapping.sleepStage(HealthMapping.rawSleepStage(stage)))
        }
    }

    @Test
    fun `computed metrics have no write permission`() {
        assertEquals(
            listOf(Metric.ExerciseTime, Metric.ActivitySummary, Metric.WorkoutRoutes),
            Metric.values().filter { HealthMapping.writePermission(it) == null },
        )
        assertEquals(
            "android.permission.health.WRITE_STEPS",
            HealthMapping.writePermission(Metric.Steps),
        )
    }
}
