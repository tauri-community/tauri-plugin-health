package app.tauri.health

import androidx.health.connect.client.records.ExerciseSegment
import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.Instant

class HealthMappingTest {
    private fun segment(start: Long, end: Long, type: Int, repetitions: Int = 0) =
        ExerciseSegment(
            Instant.ofEpochMilli(start), Instant.ofEpochMilli(end), type, repetitions,
        )

    @Test
    fun `pauses are split from the other segments`() {
        val segments = listOf(
            segment(0, 10, ExerciseSegment.EXERCISE_SEGMENT_TYPE_SQUAT, repetitions = 12),
            segment(10, 15, ExerciseSegment.EXERCISE_SEGMENT_TYPE_PAUSE),
            segment(15, 30, ExerciseSegment.EXERCISE_SEGMENT_TYPE_PLANK),
        )
        assertEquals(listOf(WorkoutPause(10, 15)), HealthMapping.pauses(segments))
        assertEquals(
            listOf(
                WorkoutSegment(
                    0, 10, ExerciseSegment.EXERCISE_SEGMENT_TYPE_SQUAT.toLong(), 12,
                ),
                WorkoutSegment(15, 30, ExerciseSegment.EXERCISE_SEGMENT_TYPE_PLANK.toLong()),
            ),
            HealthMapping.segments(segments),
        )
    }

    @Test
    fun `routes have their own permission`() {
        assertEquals(
            "android.permission.health.READ_EXERCISE_ROUTES",
            HealthMapping.readPermission(Metric.WorkoutRoutes),
        )
        assertEquals(
            "android.permission.health.READ_EXERCISE",
            HealthMapping.readPermission(Metric.ExerciseTime),
        )
        assertEquals(null, HealthMapping.readPermission(Metric.ActivitySummary))
    }
}
