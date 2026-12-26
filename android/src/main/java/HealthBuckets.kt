// Bucketing for the metrics Health Connect cannot aggregate itself (HRV,
// oxygen saturation, respiratory rate). No Android or Health Connect types
// in here, so it runs in plain JVM tests.

package app.tauri.health

import java.time.Duration
import java.time.Instant
import java.time.ZoneId

/** One reading: epoch ms, value, package of the app that wrote it. */
data class Reading(val time: Long, val value: Double, val origin: String)

/** Half-open [start, end) in epoch ms. */
data class Span(val start: Long, val end: Long)

object HealthBuckets {
    /**
     * Bucket bounds covering [start, end): `day` slices on the calendar of
     * [zone], `hour` slices in fixed steps from [start].
     */
    fun bounds(start: Long, end: Long, bucket: Bucket, zone: ZoneId): List<Span> {
        val spans = mutableListOf<Span>()
        when (bucket) {
            Bucket.Day -> {
                var cursor = Instant.ofEpochMilli(start).atZone(zone).toLocalDate()
                while (cursor.atStartOfDay(zone).toInstant().toEpochMilli() < end) {
                    val next = cursor.plusDays(1)
                    spans.add(
                        Span(
                            cursor.atStartOfDay(zone).toInstant().toEpochMilli(),
                            next.atStartOfDay(zone).toInstant().toEpochMilli(),
                        ),
                    )
                    cursor = next
                }
            }
            Bucket.Hour -> {
                val step = Duration.ofHours(1).toMillis()
                var cursor = start
                while (cursor < end) {
                    spans.add(Span(cursor, cursor + step))
                    cursor += step
                }
            }
        }
        return spans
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
