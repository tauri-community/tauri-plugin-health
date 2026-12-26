//
//  HealthQueries.swift
//  tauri-plugin-health
//
//  HealthKit query helpers. Aggregates use HKStatisticsCollectionQuery with
//  device-local calendar bucketing; sleep/workouts/heart-rate use
//  HKSampleQuery. HK completion handlers arrive on background queues —
//  results are resolved directly (no main-thread hop needed for IPC).
//
//  Results are built as the typeshare-generated wire structs
//  (HealthTypes.generated.swift) and resolved through Invoke's Encodable
//  overload, so the payload shape is compiler-checked against models.rs.
//

import Foundation
import HealthKit

final class HealthQueries {
    let store = HKHealthStore()

    private static func ms(_ date: Date) -> Int64 {
        Int64((date.timeIntervalSince1970 * 1000).rounded())
    }

    // MARK: record metadata

    private static func device(of sample: HKSample) -> HealthDevice? {
        guard let device = sample.device else { return nil }
        if device.name == nil && device.manufacturer == nil && device.model == nil { return nil }
        return HealthDevice(
            name: device.name, manufacturer: device.manufacturer, model: device.model, kind: nil)
    }

    /// HealthKit only marks manual entries; it does not say how the rest
    /// was recorded.
    private static func recordingMethod(of sample: HKSample) -> RecordingMethod {
        (sample.metadata?[HKMetadataKeyWasUserEntered] as? Bool) == true ? .manual : .unknown
    }

    // MARK: aggregates

    /// Single-quantity-type statistics collection over [start, end).
    private func statistics(
        type: HKQuantityType,
        metric: Metric,
        start: Date,
        end: Date,
        hourly: Bool,
        completion: @escaping (Result<[AggregatedBucket], Error>) -> Void
    ) {
        let calendar = Calendar.current
        let anchor = calendar.startOfDay(for: start)
        var interval = DateComponents()
        if hourly { interval.hour = 1 } else { interval.day = 1 }

        let options: HKStatisticsOptions =
            metric.isDiscrete ? [.discreteAverage, .discreteMin, .discreteMax] : .cumulativeSum
        let predicate = HKQuery.predicateForSamples(
            withStart: start, end: end, options: .strictStartDate)

        let query = HKStatisticsCollectionQuery(
            quantityType: type,
            quantitySamplePredicate: predicate,
            options: options,
            anchorDate: anchor,
            intervalComponents: interval
        )
        let (unit, unitName) = metric.unit
        let scale = metric.scale
        query.initialResultsHandler = { _, collection, error in
            if let error {
                completion(.failure(error))
                return
            }
            var buckets: [AggregatedBucket] = []
            collection?.enumerateStatistics(from: start, to: end) { stats, _ in
                if metric.isDiscrete {
                    guard let avg = stats.averageQuantity() else { return }
                    buckets.append(
                        AggregatedBucket(
                            start: Self.ms(stats.startDate), end: Self.ms(stats.endDate),
                            value: avg.doubleValue(for: unit) * scale, unit: unitName,
                            min: stats.minimumQuantity().map { $0.doubleValue(for: unit) * scale },
                            max: stats.maximumQuantity().map { $0.doubleValue(for: unit) * scale },
                            measure: metric == .heartRateVariability ? .sdnn : nil))
                } else {
                    let sum = stats.sumQuantity()?.doubleValue(for: unit) ?? 0
                    buckets.append(
                        AggregatedBucket(
                            start: Self.ms(stats.startDate), end: Self.ms(stats.endDate),
                            value: sum, unit: unitName, min: nil, max: nil, measure: nil))
                }
            }
            completion(.success(buckets))
        }
        store.execute(query)
    }

    func aggregate(
        metric: Metric,
        start: Date,
        end: Date,
        hourly: Bool,
        completion: @escaping (Result<[AggregatedBucket], Error>) -> Void
    ) {
        if metric == .totalCalories {
            // active + basal summed per bucket.
            let group = DispatchGroup()
            var active: [AggregatedBucket] = []
            var basal: [AggregatedBucket] = []
            var firstError: Error?

            group.enter()
            statistics(
                type: quantityType(.activeEnergyBurned), metric: metric,
                start: start, end: end, hourly: hourly
            ) { result in
                switch result {
                case .success(let buckets): active = buckets
                case .failure(let error): firstError = firstError ?? error
                }
                group.leave()
            }
            group.enter()
            statistics(
                type: quantityType(.basalEnergyBurned), metric: metric,
                start: start, end: end, hourly: hourly
            ) { result in
                switch result {
                case .success(let buckets): basal = buckets
                case .failure(let error): firstError = firstError ?? error
                }
                group.leave()
            }
            group.notify(queue: .global()) {
                if let error = firstError {
                    completion(.failure(error))
                    return
                }
                // Buckets share the same anchor/interval → merge by start time.
                var byStart: [Int64: AggregatedBucket] = [:]
                for bucket in active { byStart[bucket.start] = bucket }
                for bucket in basal {
                    if let existing = byStart[bucket.start] {
                        byStart[bucket.start] = AggregatedBucket(
                            start: existing.start, end: existing.end,
                            value: existing.value + bucket.value,
                            unit: existing.unit, min: nil, max: nil, measure: nil)
                    } else {
                        byStart[bucket.start] = bucket
                    }
                }
                completion(.success(byStart.values.sorted { $0.start < $1.start }))
            }
            return
        }

        if metric == .mindfulness {
            mindfulMinutes(start: start, end: end, hourly: hourly, completion: completion)
            return
        }

        guard let type = metric.objectTypes.first as? HKQuantityType else {
            completion(.success([]))
            return
        }
        statistics(
            type: type, metric: metric, start: start, end: end, hourly: hourly,
            completion: completion)
    }

    // MARK: mindfulness

    /// Mindful sessions are category samples, which HealthKit does not
    /// aggregate: add up their length per bucket. Time covered by several
    /// sessions counts once.
    private func mindfulMinutes(
        start: Date, end: Date, hourly: Bool,
        completion: @escaping (Result<[AggregatedBucket], Error>) -> Void
    ) {
        let query = HKSampleQuery(
            sampleType: categoryType(.mindfulSession),
            predicate: HKQuery.predicateForSamples(withStart: start, end: end, options: []),
            limit: HKObjectQueryNoLimit,
            sortDescriptors: nil
        ) { _, samples, error in
            if let error {
                completion(.failure(error))
                return
            }
            let sessions = (samples ?? []).compactMap {
                HealthBuckets.clip($0.startDate, $0.endDate, to: start..<end)
            }
            let buckets = HealthBuckets.bounds(start: start, end: end, hourly: hourly)
                .map { bucket in
                    AggregatedBucket(
                        start: Self.ms(bucket.lowerBound), end: Self.ms(bucket.upperBound),
                        value: HealthBuckets.covered(by: sessions, in: bucket) / 60,
                        unit: .min, min: nil, max: nil, measure: nil)
                }
            completion(.success(buckets))
        }
        store.execute(query)
    }

    // MARK: activity summary

    func activitySummaries(
        start: Date, end: Date,
        completion: @escaping (Result<[ActivitySummary], Error>) -> Void
    ) {
        let calendar = Calendar.current
        func day(_ date: Date) -> DateComponents {
            var components = calendar.dateComponents([.era, .year, .month, .day], from: date)
            components.calendar = calendar
            return components
        }
        // `end` is exclusive, the predicate includes both days.
        let lastDay = max(start, end.addingTimeInterval(-0.001))
        let query = HKActivitySummaryQuery(
            predicate: HKQuery.predicate(
                forActivitySummariesBetweenStart: day(start), end: day(lastDay))
        ) { _, summaries, error in
            if let error {
                completion(.failure(error))
                return
            }
            let results = (summaries ?? []).compactMap { summary -> ActivitySummary? in
                guard let date = calendar.date(from: summary.dateComponents(for: calendar)),
                    let bounds = calendar.dateInterval(of: .day, for: date)
                else { return nil }
                return Self.activitySummary(summary, bounds: bounds)
            }
            completion(.success(results.sorted { $0.start < $1.start }))
        }
        store.execute(query)
    }

    private static func activitySummary(
        _ summary: HKActivitySummary, bounds: DateInterval
    ) -> ActivitySummary {
        var moveMinutes: Double?
        var moveMinutesGoal: Double?
        if #available(iOS 14.0, *), summary.activityMoveMode == .appleMoveTime {
            moveMinutes = summary.appleMoveTime.doubleValue(for: .minute())
            moveMinutesGoal = summary.appleMoveTimeGoal.doubleValue(for: .minute())
        }
        var exerciseGoal: HKQuantity?
        var standGoal: HKQuantity?
        if #available(iOS 16.0, *) {
            exerciseGoal = summary.exerciseTimeGoal
            standGoal = summary.standHoursGoal
        } else {
            exerciseGoal = summary.appleExerciseTimeGoal
            standGoal = summary.appleStandHoursGoal
        }
        return ActivitySummary(
            start: ms(bounds.start),
            end: ms(bounds.end),
            activeCalories: summary.activeEnergyBurned.doubleValue(for: .kilocalorie()),
            activeCaloriesGoal: summary.activeEnergyBurnedGoal.doubleValue(for: .kilocalorie()),
            moveMinutes: moveMinutes,
            moveMinutesGoal: moveMinutesGoal,
            exerciseMinutes: summary.appleExerciseTime.doubleValue(for: .minute()),
            exerciseMinutesGoal: exerciseGoal?.doubleValue(for: .minute()),
            standHours: summary.appleStandHours.doubleValue(for: .count()),
            standHoursGoal: standGoal?.doubleValue(for: .count()))
    }

    // MARK: sleep

    /// HealthKit has no sleep-session object: samples are grouped per
    /// source and split into sessions on gaps > 60 minutes.
    func sleepSessions(
        start: Date, end: Date,
        completion: @escaping (Result<[SleepSession], Error>) -> Void
    ) {
        let predicate = HKQuery.predicateForSamples(withStart: start, end: end, options: [])
        let sort = NSSortDescriptor(key: HKSampleSortIdentifierStartDate, ascending: true)
        let query = HKSampleQuery(
            sampleType: categoryType(.sleepAnalysis),
            predicate: predicate,
            limit: HKObjectQueryNoLimit,
            sortDescriptors: [sort]
        ) { _, samples, error in
            if let error {
                completion(.failure(error))
                return
            }
            let categorySamples = (samples as? [HKCategorySample]) ?? []
            var bySource: [String: [HKCategorySample]] = [:]
            for sample in categorySamples {
                bySource[sample.sourceRevision.source.bundleIdentifier, default: []].append(sample)
            }

            var sessions: [SleepSession] = []
            let maxGap: TimeInterval = 60 * 60
            for (_, sourceSamples) in bySource {
                var current: [HKCategorySample] = []
                func flush() {
                    guard let first = current.first, let last = current.max(by: { $0.endDate < $1.endDate })
                    else { return }
                    sessions.append(
                        SleepSession(
                            start: Self.ms(first.startDate),
                            end: Self.ms(last.endDate),
                            source: first.sourceRevision.source.name,
                            id: first.uuid.uuidString,
                            sourceId: first.sourceRevision.source.bundleIdentifier,
                            device: Self.device(of: first),
                            recordingMethod: Self.recordingMethod(of: first),
                            stages: current.map {
                                SleepStageSample(
                                    stage: HealthMapping.sleepStage(fromRawValue: $0.value),
                                    start: Self.ms($0.startDate),
                                    end: Self.ms($0.endDate),
                                    id: $0.uuid.uuidString)
                            }))
                    current = []
                }
                for sample in sourceSamples {
                    if let last = current.last,
                        sample.startDate.timeIntervalSince(last.endDate) > maxGap
                    {
                        flush()
                    }
                    current.append(sample)
                }
                flush()
            }
            completion(.success(sessions.sorted { $0.start < $1.start }))
        }
        store.execute(query)
    }

    // MARK: workouts

    func workouts(
        start: Date, end: Date,
        completion: @escaping (Result<[Workout], Error>) -> Void
    ) {
        let predicate = HKQuery.predicateForSamples(withStart: start, end: end, options: [])
        let sort = NSSortDescriptor(key: HKSampleSortIdentifierStartDate, ascending: true)
        let query = HKSampleQuery(
            sampleType: HKObjectType.workoutType(),
            predicate: predicate,
            limit: HKObjectQueryNoLimit,
            sortDescriptors: [sort]
        ) { _, samples, error in
            if let error {
                completion(.failure(error))
                return
            }
            let workouts = (samples as? [HKWorkout]) ?? []
            let results = workouts.map { workout -> Workout in
                var calories: Double?
                if #available(iOS 16.0, *) {
                    calories = workout.statistics(for: quantityType(.activeEnergyBurned))?
                        .sumQuantity()?.doubleValue(for: .kilocalorie())
                } else {
                    calories = workout.totalEnergyBurned?.doubleValue(for: .kilocalorie())
                }
                return Workout(
                    start: Self.ms(workout.startDate),
                    end: Self.ms(workout.endDate),
                    activityType: HealthMapping.activityName(
                        fromHKRawValue: workout.workoutActivityType.rawValue),
                    rawActivityType: Int64(workout.workoutActivityType.rawValue),
                    durationSec: workout.duration,
                    calories: calories,
                    distanceMeters: workout.totalDistance?.doubleValue(for: .meter()),
                    source: workout.sourceRevision.source.name,
                    id: workout.uuid.uuidString,
                    sourceId: workout.sourceRevision.source.bundleIdentifier,
                    device: Self.device(of: workout),
                    recordingMethod: Self.recordingMethod(of: workout))
            }
            completion(.success(results))
        }
        store.execute(query)
    }

    // MARK: heart-rate samples

    func heartRateSamples(
        start: Date, end: Date, limit: Int,
        completion: @escaping (Result<[HeartRateSample], Error>) -> Void
    ) {
        let predicate = HKQuery.predicateForSamples(withStart: start, end: end, options: [])
        // Newest first so `limit` keeps the most recent; reversed below.
        let sort = NSSortDescriptor(key: HKSampleSortIdentifierEndDate, ascending: false)
        let bpmUnit = HKUnit.count().unitDivided(by: .minute())
        let query = HKSampleQuery(
            sampleType: quantityType(.heartRate),
            predicate: predicate,
            limit: limit,
            sortDescriptors: [sort]
        ) { _, samples, error in
            if let error {
                completion(.failure(error))
                return
            }
            let quantitySamples = (samples as? [HKQuantitySample]) ?? []
            let results = quantitySamples.map {
                HeartRateSample(
                    timestamp: Self.ms($0.startDate),
                    bpm: $0.quantity.doubleValue(for: bpmUnit),
                    source: $0.sourceRevision.source.name,
                    id: $0.uuid.uuidString,
                    sourceId: $0.sourceRevision.source.bundleIdentifier,
                    device: Self.device(of: $0),
                    recordingMethod: Self.recordingMethod(of: $0))
            }
            completion(.success(results.reversed()))
        }
        store.execute(query)
    }
}
