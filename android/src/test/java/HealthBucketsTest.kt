package app.tauri.health

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.ZoneId
import java.time.ZonedDateTime

class HealthBucketsTest {
    private val berlin = ZoneId.of("Europe/Berlin")

    private fun at(text: String, zone: ZoneId = berlin): Long =
        ZonedDateTime.parse("$text[${zone.id}]", java.time.format.DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm'['VV']'"))
            .toInstant().toEpochMilli()

    @Test
    fun `day buckets start at local midnight`() {
        val bounds = HealthBuckets.bounds(
            at("2026-03-10 15:00"), at("2026-03-12 08:00"), Bucket.Day, berlin,
        )
        assertEquals(
            listOf(
                Span(at("2026-03-10 00:00"), at("2026-03-11 00:00")),
                Span(at("2026-03-11 00:00"), at("2026-03-12 00:00")),
                Span(at("2026-03-12 00:00"), at("2026-03-13 00:00")),
            ),
            bounds,
        )
    }

    @Test
    fun `day bucket is 23 hours long when the clocks go forward`() {
        val day = HealthBuckets.bounds(
            at("2026-03-29 00:00"), at("2026-03-30 00:00"), Bucket.Day, berlin,
        ).single()
        assertEquals(23 * 3_600_000L, day.end - day.start)
    }

    @Test
    fun `hour buckets count from the start of the range`() {
        val start = at("2026-03-10 15:20")
        val bounds = HealthBuckets.bounds(start, start + 90 * 60_000, Bucket.Hour, berlin)
        assertEquals(
            listOf(Span(start, start + 3_600_000), Span(start + 3_600_000, start + 7_200_000)),
            bounds,
        )
    }

    @Test
    fun `averages per bucket and leaves empty buckets out`() {
        val bounds = listOf(Span(0, 10), Span(10, 20), Span(20, 30))
        val buckets = HealthBuckets.average(
            listOf(
                Reading(25, 97.0, "a"),
                Reading(1, 95.0, "a"),
                Reading(9, 99.0, "b"),
                Reading(30, 50.0, "a"),
            ),
            bounds,
            HealthUnit.Percent,
        )
        assertEquals(listOf(0L, 20L), buckets.map { it.start })
        assertEquals(97.0, buckets[0].value, 0.0)
        assertEquals(95.0, buckets[0].min!!, 0.0)
        assertEquals(99.0, buckets[0].max!!, 0.0)
        assertEquals(97.0, buckets[1].value, 0.0)
        assertTrue(buckets.all { it.measure == null })
    }
}
