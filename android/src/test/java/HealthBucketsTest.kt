package app.tauri.health

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId

class HealthBucketsTest {
    private val berlin = ZoneId.of("Europe/Berlin")

    private fun at(text: String): Long =
        LocalDateTime.parse(text.replace(' ', 'T')).atZone(berlin).toInstant().toEpochMilli()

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
    fun `days stay on the calendar when one has no midnight`() {
        // In Chile the clocks go from Saturday 24:00 to Sunday 1:00.
        val santiago = ZoneId.of("America/Santiago")
        val start = LocalDate.of(2026, 9, 6).atStartOfDay(santiago)
        assertEquals(1, start.hour)
        val from = HealthBuckets.localTime(start.toInstant().toEpochMilli(), santiago)
        assertEquals(LocalDateTime.of(2026, 9, 6, 0, 0), from)
        // This is how the rows of Health Connect turn back into times.
        assertEquals(start.toInstant(), from.atZone(santiago).toInstant())
        assertEquals(
            LocalDate.of(2026, 9, 7).atStartOfDay(santiago).toInstant(),
            from.plusDays(1).atZone(santiago).toInstant(),
        )
        assertEquals(
            LocalDateTime.of(2026, 3, 10, 15, 20),
            HealthBuckets.localTime(at("2026-03-10 15:20"), berlin),
        )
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
    fun `week buckets start on the given weekday`() {
        // 2026-03-11 is a Wednesday.
        val from = at("2026-03-11 09:00")
        val to = at("2026-03-17 09:00")
        assertEquals(
            listOf(
                Span(at("2026-03-09 00:00"), at("2026-03-16 00:00")),
                Span(at("2026-03-16 00:00"), at("2026-03-23 00:00")),
            ),
            HealthBuckets.bounds(from, to, Bucket.Week, berlin, weekStart = DayOfWeek.MONDAY),
        )
        assertEquals(
            listOf(at("2026-03-08 00:00"), at("2026-03-15 00:00")),
            HealthBuckets.bounds(from, to, Bucket.Week, berlin, weekStart = DayOfWeek.SUNDAY)
                .map { it.start },
        )
    }

    @Test
    fun `month buckets follow the calendar`() {
        assertEquals(
            listOf(
                Span(at("2026-01-01 00:00"), at("2026-02-01 00:00")),
                Span(at("2026-02-01 00:00"), at("2026-03-01 00:00")),
            ),
            HealthBuckets.bounds(
                at("2026-01-31 12:00"), at("2026-03-01 00:00"), Bucket.Month, berlin,
            ),
        )
    }

    @Test
    fun `minutes replace the bucket`() {
        val start = at("2026-03-10 15:20")
        val quarter = 15 * 60_000L
        assertEquals(
            listOf(
                Span(start, start + quarter),
                Span(start + quarter, start + 2 * quarter),
            ),
            HealthBuckets.bounds(start, start + 2 * quarter, Bucket.Day, berlin, minutes = 15),
        )
    }

    @Test
    fun `overlapping sessions count once and split across buckets`() {
        val minute = 60_000L
        val buckets = HealthBuckets.minutes(
            listOf(
                Span(5 * minute, 15 * minute),
                Span(0, 10 * minute),
                Span(2 * minute, 4 * minute),
                Span(28 * minute, 33 * minute),
            ),
            listOf(Span(0, 30 * minute), Span(30 * minute, 60 * minute)),
            HealthUnit.Min,
        )
        assertEquals(listOf(17.0, 3.0), buckets.map { it.value })
    }

    @Test
    fun `averages per bucket and leaves empty buckets out`() {
        val bounds = listOf(Span(0, 10), Span(10, 20), Span(20, 30))
        val buckets = HealthBuckets.average(
            listOf(
                Reading(25, 97.0),
                Reading(1, 95.0),
                Reading(9, 99.0),
                Reading(30, 50.0),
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
