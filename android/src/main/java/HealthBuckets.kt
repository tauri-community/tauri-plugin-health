// Bucket arithmetic that Health Connect does not do: calendar weeks and
// months, and buckets for the metrics it cannot aggregate (HRV, oxygen
// saturation, respiratory rate, mindfulness). No Android or Health Connect
// types in here, so it runs in plain JVM tests.

package app.tauri.health

import java.time.DayOfWeek
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.temporal.TemporalAdjusters

/** One reading: epoch ms and value. */
data class Reading(val time: Long, val value: Double)

/** Half-open [start, end) in epoch ms. */
data class Span(val start: Long, val end: Long)

object HealthBuckets {
    /**
     * Bucket bounds covering [start, end). `day`, `week` and `month` slice on
     * the calendar of [zone], so the first bucket can begin before [start].
     * `hour` and [minutes] slice in fixed steps from [start].
     */
    fun bounds(
        start: Long,
        end: Long,
        bucket: Bucket,
        zone: ZoneId,
        minutes: Long? = null,
        weekStart: DayOfWeek = DayOfWeek.MONDAY,
    ): List<Span> {
        if (minutes != null) return steps(start, end, Duration.ofMinutes(minutes))
        val day = Instant.ofEpochMilli(start).atZone(zone).toLocalDate()
        return when (bucket) {
            Bucket.Hour -> steps(start, end, Duration.ofHours(1))
            Bucket.Day -> dates(day, end, zone) { it.plusDays(1) }
            Bucket.Week ->
                dates(day.with(TemporalAdjusters.previousOrSame(weekStart)), end, zone) {
                    it.plusWeeks(1)
                }
            Bucket.Month -> dates(day.withDayOfMonth(1), end, zone) { it.plusMonths(1) }
        }
    }

    private fun steps(start: Long, end: Long, step: Duration): List<Span> =
        (start until end step step.toMillis()).map { Span(it, it + step.toMillis()) }

    private fun dates(
        first: LocalDate,
        end: Long,
        zone: ZoneId,
        next: (LocalDate) -> LocalDate,
    ): List<Span> =
        generateSequence(first, next)
            .map { Span(startOf(it, zone), startOf(next(it), zone)) }
            .takeWhile { it.start < end }
            .toList()

    private fun startOf(day: LocalDate, zone: ZoneId): Long =
        day.atStartOfDay(zone).toInstant().toEpochMilli()

    /**
     * What the clock shows at [time], but midnight for the start of a day that
     * has no midnight because the clocks go forward then. Days, weeks and
     * months counted from it stay on the calendar.
     */
    fun localTime(time: Long, zone: ZoneId): LocalDateTime {
        val local = Instant.ofEpochMilli(time).atZone(zone)
        val day = local.toLocalDate()
        return if (startOf(day, zone) == time) day.atStartOfDay() else local.toLocalDateTime()
    }

    /** Minutes of each bucket covered by at least one session. */
    fun minutes(
        sessions: List<Span>,
        bounds: List<Span>,
        unit: HealthUnit,
    ): List<AggregatedBucket> {
        val sorted = sessions.sortedBy { it.start }
        return bounds.map { bucket ->
            var covered = 0L
            var reached = bucket.start
            for (session in sorted) {
                val from = maxOf(session.start, reached)
                val to = minOf(session.end, bucket.end)
                if (to > from) {
                    covered += to - from
                    reached = to
                }
            }
            AggregatedBucket(bucket.start, bucket.end, value = covered / 60_000.0, unit = unit)
        }
    }

    /** Mean / min / max per bucket. Buckets without a reading are left out. */
    fun average(
        readings: List<Reading>,
        bounds: List<Span>,
        unit: HealthUnit,
        measure: HrvMeasure? = null,
    ): List<AggregatedBucket> {
        val sorted = readings.sortedBy { it.time }
        val buckets = mutableListOf<AggregatedBucket>()
        var i = 0
        for (span in bounds) {
            while (i < sorted.size && sorted[i].time < span.start) i++
            val first = i
            while (i < sorted.size && sorted[i].time < span.end) i++
            if (i == first) continue
            val values = sorted.subList(first, i).map { it.value }
            buckets.add(
                AggregatedBucket(
                    start = span.start,
                    end = span.end,
                    value = values.average(),
                    unit = unit,
                    min = values.min(),
                    max = values.max(),
                    measure = measure,
                ),
            )
        }
        return buckets
    }
}
