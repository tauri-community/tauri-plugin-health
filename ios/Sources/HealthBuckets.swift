//
//  HealthBuckets.swift
//  tauri-plugin-health
//
//  Bucket arithmetic for data HealthKit does not aggregate itself. Plain
//  Foundation, no HealthKit.
//

import Foundation

/// Where a grid of buckets starts and how long each one is.
struct BucketGrid {
    let anchor: Date
    let interval: DateComponents
}

enum HealthBuckets {
    /// `day`, `week`, `month` and `hour` sit on the device's calendar, so
    /// the first bucket can begin before `start`. `minutes` counts from
    /// `start`.
    static func grid(
        start: Date, bucket: Bucket, minutes: Int64?, calendar: Calendar = .current
    ) -> BucketGrid {
        if let minutes {
            return BucketGrid(anchor: start, interval: DateComponents(minute: Int(minutes)))
        }
        func beginning(_ component: Calendar.Component) -> Date {
            calendar.dateInterval(of: component, for: start)?.start ?? start
        }
        switch bucket {
        case .hour: return BucketGrid(anchor: beginning(.hour), interval: DateComponents(hour: 1))
        case .day: return BucketGrid(anchor: beginning(.day), interval: DateComponents(day: 1))
        case .week:
            return BucketGrid(anchor: beginning(.weekOfYear), interval: DateComponents(day: 7))
        case .month:
            return BucketGrid(anchor: beginning(.month), interval: DateComponents(month: 1))
        }
    }

    /// The buckets of a grid up to `end`. Where the clocks change at midnight a
    /// day can start at 1:00, and the days after it must not.
    static func bounds(
        _ grid: BucketGrid, end: Date, calendar: Calendar = .current
    ) -> [Range<Date>] {
        let fixed = grid.interval.minute != nil || grid.interval.hour != nil
        var cursor = grid.anchor
        var bounds: [Range<Date>] = []
        while cursor < end {
            guard var next = calendar.date(byAdding: grid.interval, to: cursor) else { break }
            if !fixed { next = calendar.startOfDay(for: next) }
            guard next > cursor else { break }
            bounds.append(cursor..<next)
            cursor = next
        }
        return bounds
    }

    /// The part of from...to inside `range`, nil when they do not overlap.
    static func clip(_ from: Date, _ to: Date, to range: Range<Date>) -> Range<Date>? {
        let lower = max(from, range.lowerBound)
        let upper = min(to, range.upperBound)
        return lower < upper ? lower..<upper : nil
    }

    /// Seconds of `bucket` covered by at least one of the spans.
    static func covered(by spans: [Range<Date>], in bucket: Range<Date>) -> TimeInterval {
        var total: TimeInterval = 0
        var reached = bucket.lowerBound
        let clipped = spans.compactMap { clip($0.lowerBound, $0.upperBound, to: bucket) }
        for span in clipped.sorted(by: { $0.lowerBound < $1.lowerBound }) {
            let from = max(span.lowerBound, reached)
            if span.upperBound > from {
                total += span.upperBound.timeIntervalSince(from)
                reached = span.upperBound
            }
        }
        return total
    }
}
