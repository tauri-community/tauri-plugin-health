//
//  HealthBuckets.swift
//  tauri-plugin-health
//
//  Bucket arithmetic for data HealthKit does not aggregate itself. Plain
//  Foundation, no HealthKit.
//

import Foundation

enum HealthBuckets {
    /// Bucket bounds covering start..<end, on the same grid the statistics
    /// queries use: whole days or hours counted from the start day.
    static func bounds(
        start: Date, end: Date, hourly: Bool, calendar: Calendar = .current
    ) -> [Range<Date>] {
        let component: Calendar.Component = hourly ? .hour : .day
        var cursor = calendar.dateInterval(of: component, for: start)?.start ?? start
        var bounds: [Range<Date>] = []
        while cursor < end {
            guard let next = calendar.date(byAdding: component, value: 1, to: cursor), next > cursor
            else { break }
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
