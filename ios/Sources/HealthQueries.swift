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

    static func date(_ ms: Int64) -> Date {
        Date(timeIntervalSince1970: Double(ms) / 1000)
    }

    static func ms(_ date: Date) -> Int64 {
        Int64((date.timeIntervalSince1970 * 1000).rounded())
    }

    // MARK: permissions

    static func hasUsageString(_ key: String) -> Bool {
        Bundle.main.object(forInfoDictionaryKey: key) != nil
    }

    /// HealthKit keeps one answer per type, for reading and writing together.
    /// Asking for one of the two takes the other one away, so ask again for
    /// what the app has already. Types with nothing new are not shown.
    ///
    /// Leaves out what the app has no usage string for (any more), because
    /// HealthKit ends the app over that.
    func requestAuthorization(
        read: Set<HKObjectType>, share: Set<HKSampleType>,
        completion: @escaping (Bool, Error?) -> Void
    ) {
        var read = read
        var share = share
        let readable = read.compactMap { $0 as? HKSampleType }
        if Self.hasUsageString("NSHealthUpdateUsageDescription") {
            share.formUnion(
                readable.filter { store.authorizationStatus(for: $0) == .sharingAuthorized })
        }
        let group = DispatchGroup()
        for type in share.subtracting(readable)
        where Self.hasUsageString("NSHealthShareUsageDescription") {
            group.enter()
            store.getRequestStatusForAuthorization(toShare: [], read: [type]) { status, _ in
                DispatchQueue.main.async {
                    if status == .unnecessary { read.insert(type) }
                    group.leave()
                }
            }
        }
        group.notify(queue: .main) {
            self.store.requestAuthorization(
                toShare: share.isEmpty ? nil : share, read: read.isEmpty ? nil : read,
                completion: completion)
        }
    }

    // MARK: record metadata

    static func device(of sample: HKSample) -> HealthDevice? {
        guard let device = sample.device else { return nil }
        if device.name == nil && device.manufacturer == nil && device.model == nil { return nil }
        return HealthDevice(
            name: device.name, manufacturer: device.manufacturer, model: device.model, kind: nil)
    }

    /// HealthKit only marks manual entries; it does not say how the rest
    /// was recorded.
    static func recordingMethod(of sample: HKSample) -> RecordingMethod {
        (sample.metadata?[HKMetadataKeyWasUserEntered] as? Bool) == true ? .manual : .unknown
    }

    // MARK: sources

    /// Everything that wrote samples of the given types.
    private func findSources(
        types: [HKSampleType], predicate: NSPredicate? = nil,
        completion: @escaping (Result<Set<HKSource>, Error>) -> Void
    ) {
        let group = DispatchGroup()
        let lock = NSLock()
        var found = Set<HKSource>()
        var firstError: Error?
        for type in types {
            group.enter()
            store.execute(
                HKSourceQuery(sampleType: type, samplePredicate: predicate) { _, sources, error in
                    lock.lock()
                    found.formUnion(sources ?? [])
                    firstError = firstError ?? error
                    lock.unlock()
                    group.leave()
                })
        }
        group.notify(queue: .global()) {
            completion(firstError.map { .failure($0) } ?? .success(found))
        }
    }

    /// `base`, narrowed to the sources with the given bundle ids. No ids
    /// means every source.
    private func narrow(
        _ base: NSPredicate, to ids: [String]?, types: [HKSampleType],
        completion: @escaping (Result<NSPredicate, Error>) -> Void
    ) {
        guard let ids, !ids.isEmpty else {
            completion(.success(base))
            return
        }
        findSources(types: types) { result in
            completion(
                result.map { sources in
                    let wanted = sources.filter { ids.contains($0.bundleIdentifier) }
                    return NSCompoundPredicate(andPredicateWithSubpredicates: [
                        base, HKQuery.predicateForObjects(from: wanted),
                    ])
                })
        }
    }

    func listSources(
        metric: Metric, start: Date?, end: Date?,
        completion: @escaping (Result<[HealthSource], Error>) -> Void
    ) {
        let types = metric.objectTypes.compactMap { $0 as? HKSampleType }
        let predicate =
            start == nil && end == nil
            ? nil : HKQuery.predicateForSamples(withStart: start, end: end, options: [])
        findSources(types: types, predicate: predicate) { result in
            completion(
                result.map { sources in
                    sources
                        .map { HealthSource(id: $0.bundleIdentifier, name: $0.name) }
                        .sorted { ($0.name ?? "", $0.id) < ($1.name ?? "", $1.id) }
                })
        }
    }

    // MARK: aggregates

    /// Single-quantity-type statistics collection over [start, end).
    private func statistics(
        type: HKQuantityType,
        query: AggregatedQuery,
        predicate: NSPredicate,
        completion: @escaping (Result<[AggregatedBucket], Error>) -> Void
    ) {
        let metric = query.metric
        let start = Self.date(query.start)
        let end = Self.date(query.end)
        let grid = HealthBuckets.grid(
            start: start, bucket: query.bucket, minutes: query.bucketMinutes)
        let bySource = query.separateBySource == true

        var options: HKStatisticsOptions =
            metric.isDiscrete ? [.discreteAverage, .discreteMin, .discreteMax] : .cumulativeSum
        if bySource { options.insert(.separateBySource) }

        let collectionQuery = HKStatisticsCollectionQuery(
            quantityType: type,
            quantitySamplePredicate: predicate,
            options: options,
            anchorDate: grid.anchor,
            intervalComponents: grid.interval
        )
        collectionQuery.initialResultsHandler = { _, collection, error in
            if let error {
                completion(.failure(error))
                return
            }
            var buckets: [AggregatedBucket] = []
            collection?.enumerateStatistics(from: start, to: end) { stats, _ in
                // `end` is exclusive, but HealthKit adds the bucket that
                // begins right there.
                guard stats.startDate < end else { return }
                if bySource {
                    let sources = (stats.sources ?? [])
                        .sorted { $0.bundleIdentifier < $1.bundleIdentifier }
                    for source in sources {
                        if let bucket = Self.bucket(stats, metric: metric, source: source) {
                            buckets.append(bucket)
                        }
                    }
                } else if let bucket = Self.bucket(stats, metric: metric, source: nil) {
                    buckets.append(bucket)
                }
            }
            completion(.success(buckets))
        }
        store.execute(collectionQuery)
    }

    /// One wire bucket, nil when there is nothing to report. Merged sums
    /// report empty buckets as 0; averages and separate sources leave them
    /// out.
    private static func bucket(
        _ stats: HKStatistics, metric: Metric, source: HKSource?
    ) -> AggregatedBucket? {
        let (unit, unitName) = metric.unit
        func read(_ quantity: HKQuantity?) -> Double? {
            quantity.map { $0.doubleValue(for: unit) * metric.scale }
        }
        var value: Double?
        var min: Double?
        var max: Double?
        if metric.isDiscrete {
            if let source {
                value = read(stats.averageQuantity(for: source))
                min = read(stats.minimumQuantity(for: source))
                max = read(stats.maximumQuantity(for: source))
            } else {
                value = read(stats.averageQuantity())
                min = read(stats.minimumQuantity())
                max = read(stats.maximumQuantity())
            }
        } else if let source {
            value = read(stats.sumQuantity(for: source))
        } else {
            value = read(stats.sumQuantity()) ?? 0
        }
        guard let value else { return nil }
        return AggregatedBucket(
            start: ms(stats.startDate), end: ms(stats.endDate),
            value: value, unit: unitName, min: min, max: max,
            measure: metric == .heartRateVariability ? .sdnn : nil,
            source: source?.name, sourceId: source?.bundleIdentifier)
    }

    func aggregate(
        _ query: AggregatedQuery,
        completion: @escaping (Result<[AggregatedBucket], Error>) -> Void
    ) {
        if query.metric == .mindfulness {
            mindfulMinutes(query, completion: completion)
            return
        }
        let types = query.metric.objectTypes.compactMap { $0 as? HKQuantityType }
        let range = HKQuery.predicateForSamples(
            withStart: Self.date(query.start), end: Self.date(query.end),
            options: .strictStartDate)
        narrow(range, to: query.sources, types: types) { result in
            switch result {
            case .failure(let error): completion(.failure(error))
            case .success(let predicate):
                self.sum(types, query: query, predicate: predicate, completion: completion)
            }
        }
    }

    /// Adds the buckets of several quantity types together: total calories
    /// are active + basal. Every other metric has a single type.
    private func sum(
        _ types: [HKQuantityType], query: AggregatedQuery, predicate: NSPredicate,
        completion: @escaping (Result<[AggregatedBucket], Error>) -> Void
    ) {
        if types.count == 1 {
            statistics(type: types[0], query: query, predicate: predicate, completion: completion)
            return
        }
        let group = DispatchGroup()
        let lock = NSLock()
        var all: [AggregatedBucket] = []
        var firstError: Error?
        for type in types {
            group.enter()
            statistics(type: type, query: query, predicate: predicate) { result in
                lock.lock()
                switch result {
                case .success(let buckets): all += buckets
                case .failure(let error): firstError = firstError ?? error
                }
                lock.unlock()
                group.leave()
            }
        }
        group.notify(queue: .global()) {
            if let error = firstError {
                completion(.failure(error))
                return
            }
            // Buckets share the same grid → merge by start time and source.
            let merged = Dictionary(grouping: all) { "\($0.start) \($0.sourceId ?? "")" }
                .values.map { parts in
                    AggregatedBucket(
                        start: parts[0].start, end: parts[0].end,
                        value: parts.reduce(0) { $0 + $1.value },
                        unit: parts[0].unit, min: nil, max: nil, measure: nil,
                        source: parts[0].source, sourceId: parts[0].sourceId)
                }
            completion(
                .success(
                    merged.sorted { ($0.start, $0.sourceId ?? "") < ($1.start, $1.sourceId ?? "") }))
        }
    }

    // MARK: mindfulness

    /// Mindful sessions are category samples, which HealthKit does not
    /// aggregate: add up their length per bucket. Time covered by several
    /// sessions counts once.
    private func mindfulMinutes(
        _ query: AggregatedQuery,
        completion: @escaping (Result<[AggregatedBucket], Error>) -> Void
    ) {
        let start = Self.date(query.start)
        let end = Self.date(query.end)
        let bounds = HealthBuckets.bounds(
            HealthBuckets.grid(start: start, bucket: query.bucket, minutes: query.bucketMinutes),
            end: end)
        func buckets(of samples: [HKSample], source: HKSource?) -> [AggregatedBucket] {
            let sessions = samples.compactMap {
                HealthBuckets.clip($0.startDate, $0.endDate, to: start..<end)
            }
            return bounds.map {
                AggregatedBucket(
                    start: Self.ms($0.lowerBound), end: Self.ms($0.upperBound),
                    value: HealthBuckets.covered(by: sessions, in: $0) / 60,
                    unit: .min, min: nil, max: nil, measure: nil,
                    source: source?.name, sourceId: source?.bundleIdentifier)
            }
        }
        samples(
            of: categoryType(.mindfulSession), start: start, end: end, sources: query.sources
        ) { result in
            completion(
                result.map { samples in
                    guard query.separateBySource == true else {
                        return buckets(of: samples, source: nil)
                    }
                    return Dictionary(grouping: samples) { $0.sourceRevision.source }
                        .flatMap { source, samples in buckets(of: samples, source: source) }
                        .filter { $0.value > 0 }
                        .sorted { ($0.start, $0.sourceId ?? "") < ($1.start, $1.sourceId ?? "") }
                })
        }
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

    // MARK: samples

    /// Samples overlapping [start, end), or with `startingInside` only those
    /// that start in it. Oldest first unless `newestFirst`.
    private func samples(
        of type: HKSampleType, start: Date, end: Date, sources: [String]?,
        limit: Int = HKObjectQueryNoLimit, newestFirst: Bool = false,
        startingInside: Bool = false,
        completion: @escaping (Result<[HKSample], Error>) -> Void
    ) {
        let range = HKQuery.predicateForSamples(
            withStart: start, end: end, options: startingInside ? .strictStartDate : [])
        let sort =
            newestFirst && !startingInside
            ? NSSortDescriptor(key: HKSampleSortIdentifierEndDate, ascending: false)
            : NSSortDescriptor(key: HKSampleSortIdentifierStartDate, ascending: !newestFirst)
        narrow(range, to: sources, types: [type]) { result in
            switch result {
            case .failure(let error): completion(.failure(error))
            case .success(let predicate):
                self.store.execute(
                    HKSampleQuery(
                        sampleType: type, predicate: predicate, limit: limit,
                        sortDescriptors: [sort]
                    ) { _, samples, error in
                        completion(error.map { .failure($0) } ?? .success(samples ?? []))
                    })
            }
        }
    }

    // MARK: sleep

    func sleepSessions(
        start: Date, end: Date, sources: [String]?,
        completion: @escaping (Result<[SleepSession], Error>) -> Void
    ) {
        samples(
            of: categoryType(.sleepAnalysis), start: start, end: end, sources: sources
        ) { result in
            completion(result.map { Self.sleepSessions(from: $0.compactMap { $0 as? HKCategorySample }) })
        }
    }

    /// HealthKit has no sleep-session object: samples are grouped per
    /// source and split into sessions on gaps > 60 minutes.
    private static func sleepSessions(from samples: [HKCategorySample]) -> [SleepSession] {
        let maxGap: TimeInterval = 60 * 60
        var sessions: [SleepSession] = []
        let bySource = Dictionary(grouping: samples) {
            $0.sourceRevision.source.bundleIdentifier
        }
        for sourceSamples in bySource.values {
            var current: [HKCategorySample] = []
            // One "in bed" sample can cover a whole night of stages, so the
            // last sample is not always the one that ends last.
            var reached = Date.distantPast
            for sample in sourceSamples {
                if !current.isEmpty, sample.startDate.timeIntervalSince(reached) > maxGap {
                    sessions.append(sleepSession(from: current))
                    current = []
                    reached = .distantPast
                }
                current.append(sample)
                reached = max(reached, sample.endDate)
            }
            sessions.append(sleepSession(from: current))
        }
        return sessions.sorted { $0.start < $1.start }
    }

    /// `samples` is never empty and sorted by start.
    private static func sleepSession(from samples: [HKCategorySample]) -> SleepSession {
        let first = samples[0]
        return SleepSession(
            start: ms(first.startDate),
            end: ms(samples.map(\.endDate).max() ?? first.endDate),
            source: first.sourceRevision.source.name,
            id: first.uuid.uuidString,
            sourceId: first.sourceRevision.source.bundleIdentifier,
            device: device(of: first),
            recordingMethod: recordingMethod(of: first),
            stages: samples.map(stage(from:)))
    }

    static func stage(from sample: HKCategorySample) -> SleepStageSample {
        SleepStageSample(
            stage: HealthMapping.sleepStage(fromRawValue: sample.value),
            start: ms(sample.startDate),
            end: ms(sample.endDate),
            id: sample.uuid.uuidString)
    }

    // MARK: workouts

    func workouts(
        start: Date, end: Date, sources: [String]?,
        completion: @escaping (Result<[Workout], Error>) -> Void
    ) {
        samples(
            of: HKObjectType.workoutType(), start: start, end: end, sources: sources
        ) { result in
            completion(result.map { $0.compactMap { $0 as? HKWorkout }.map(Self.workout(from:)) })
        }
    }

    static func workout(from workout: HKWorkout) -> Workout {
        var calories: Double?
        if #available(iOS 16.0, *) {
            calories = workout.statistics(for: quantityType(.activeEnergyBurned))?
                .sumQuantity()?.doubleValue(for: .kilocalorie())
        } else {
            calories = workout.totalEnergyBurned?.doubleValue(for: .kilocalorie())
        }
        return Workout(
            start: ms(workout.startDate),
            end: ms(workout.endDate),
            activityType: HealthMapping.activityName(
                fromHKRawValue: workout.workoutActivityType.rawValue),
            rawActivityType: Int64(workout.workoutActivityType.rawValue),
            durationSec: workout.duration,
            calories: calories,
            distanceMeters: workout.totalDistance?.doubleValue(for: .meter()),
            source: workout.sourceRevision.source.name,
            id: workout.uuid.uuidString,
            sourceId: workout.sourceRevision.source.bundleIdentifier,
            device: device(of: workout),
            recordingMethod: recordingMethod(of: workout))
    }

    // MARK: heart-rate samples

    func heartRateSamples(
        start: Date, end: Date, limit: Int, sources: [String]?,
        completion: @escaping (Result<[HeartRateSample], Error>) -> Void
    ) {
        // HealthKit takes 0 for no limit.
        guard limit > 0 else {
            completion(.success([]))
            return
        }
        let bpmUnit = HKUnit.count().unitDivided(by: .minute())
        // Newest first so `limit` keeps the most recent; reversed below.
        samples(
            of: quantityType(.heartRate), start: start, end: end, sources: sources,
            limit: limit, newestFirst: true
        ) { result in
            completion(
                result.map { samples in
                    samples.compactMap { $0 as? HKQuantitySample }.reversed().map {
                        HeartRateSample(
                            timestamp: Self.ms($0.startDate),
                            bpm: $0.quantity.doubleValue(for: bpmUnit),
                            source: $0.sourceRevision.source.name,
                            id: $0.uuid.uuidString,
                            sourceId: $0.sourceRevision.source.bundleIdentifier,
                            device: Self.device(of: $0),
                            recordingMethod: Self.recordingMethod(of: $0))
                    }
                })
        }
    }

    // MARK: samples of any metric with a value

    func samples(
        _ query: SamplesQuery, completion: @escaping (Result<[HealthSample], Error>) -> Void
    ) {
        let limit = Int(query.limit ?? 1000)
        // HealthKit takes 0 for no limit.
        guard limit > 0 else {
            completion(.success([]))
            return
        }
        // Total calories are active + basal, every other metric has one type.
        let types = query.metric.objectTypes.compactMap { $0 as? HKSampleType }
        let group = DispatchGroup()
        let lock = NSLock()
        var all: [HKSample] = []
        var firstError: Error?
        for type in types {
            group.enter()
            samples(
                of: type, start: Self.date(query.start), end: Self.date(query.end),
                sources: query.sources, limit: limit, newestFirst: true, startingInside: true
            ) { result in
                lock.lock()
                switch result {
                case .success(let samples): all += samples
                case .failure(let error): firstError = firstError ?? error
                }
                lock.unlock()
                group.leave()
            }
        }
        group.notify(queue: .global()) {
            if let error = firstError {
                completion(.failure(error))
                return
            }
            let newest = all.sorted { $0.startDate < $1.startDate }.suffix(limit)
            completion(.success(newest.compactMap { Self.sample($0, metric: query.metric) }))
        }
    }

    private static func sample(_ sample: HKSample, metric: Metric) -> HealthSample? {
        guard let value = value(of: sample, metric: metric) else { return nil }
        return HealthSample(
            id: sample.uuid.uuidString,
            start: ms(sample.startDate),
            end: ms(sample.endDate),
            value: value,
            unit: metric.unit.1,
            measure: metric == .heartRateVariability ? .sdnn : nil,
            source: sample.sourceRevision.source.name,
            sourceId: sample.sourceRevision.source.bundleIdentifier,
            device: device(of: sample),
            recordingMethod: recordingMethod(of: sample))
    }

    /// The value in the unit of the metric: a quantity, or the length of a
    /// mindful session. Nil for sleep and workouts.
    static func value(of sample: HKSample, metric: Metric) -> Double? {
        if let sample = sample as? HKQuantitySample {
            return sample.quantity.doubleValue(for: metric.unit.0) * metric.scale
        }
        guard metric == .mindfulness else { return nil }
        return sample.endDate.timeIntervalSince(sample.startDate) / 60
    }
}
