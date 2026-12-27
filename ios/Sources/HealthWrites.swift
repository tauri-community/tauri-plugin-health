//
//  HealthWrites.swift
//  tauri-plugin-health
//
//  Saving and deleting. HealthKit raises exceptions, which end the app, for
//  samples it finds nonsensical. Ranges and values were checked in Rust
//  (`write_checks` in src/models.rs), the durations HealthKit allows are
//  checked here.
//

import Foundation
import HealthKit

struct HealthError: LocalizedError {
    let errorDescription: String?

    init(_ message: String) { errorDescription = message }
}

extension Metric {
    /// HK types an app may write for this metric. Empty when there is none:
    /// HealthKit works out the exercise time and the rings itself, and has no
    /// type for total calories.
    var writeTypes: [HKSampleType] {
        switch self {
        case .totalCalories, .exerciseTime, .activitySummary, .workoutRoutes: return []
        default: return objectTypes.compactMap { $0 as? HKSampleType }
        }
    }
}

extension HealthMapping {
    /// The type that the distance of a workout is stored as.
    static func distanceType(of activity: ActivityType) -> HKQuantityType {
        switch activity {
        case .cycling: return quantityType(.distanceCycling)
        case .swimming: return quantityType(.distanceSwimming)
        default: return quantityType(.distanceWalkingRunning)
        }
    }

    static let workoutDistanceTypes: [HKQuantityType] = [
        quantityType(.distanceWalkingRunning), quantityType(.distanceCycling),
        quantityType(.distanceSwimming),
    ]

    /// Reads back as the same activity.
    static func hkActivity(_ activity: ActivityType) -> HKWorkoutActivityType {
        switch activity {
        case .running: return .running
        case .walking: return .walking
        case .cycling: return .cycling
        case .swimming: return .swimming
        case .strength: return .traditionalStrengthTraining
        case .hiit: return .highIntensityIntervalTraining
        case .yoga: return .yoga
        case .hiking: return .hiking
        case .elliptical: return .elliptical
        case .rowing: return .rowing
        case .tennis: return .tennis
        case .basketball: return .basketball
        case .soccer: return .soccer
        case .dance:
            if #available(iOS 14.0, *) { return .cardioDance }
            return .other
        case .pilates: return .pilates
        case .stairs: return .stairClimbing
        case .golf: return .golf
        case .core: return .coreTraining
        case .crossTraining: return .crossTraining
        case .other: return .other
        }
    }

    /// HKCategoryValueSleepAnalysis raw value. The stages exist since iOS 16,
    /// an older HealthKit refuses them and gets plain sleep.
    static func hkSleepValue(_ stage: SleepStage) -> Int {
        var hasStages = false
        if #available(iOS 16.0, *) { hasStages = true }
        switch stage {
        case .inBed: return 0
        // HealthKit has nothing for being out of bed.
        case .awake, .outOfBed: return 2
        case .light: return hasStages ? 3 : 1
        case .deep: return hasStages ? 4 : 1
        case .rem: return hasStages ? 5 : 1
        case .asleep, .unknown: return 1
        }
    }
}

extension HealthQueries {
    typealias WriteCompletion = (Result<WriteResponse, Error>) -> Void

    private static func metadata(_ method: RecordingMethod?) -> [String: Any] {
        var metadata: [String: Any] = [HKMetadataKeyTimeZone: TimeZone.current.identifier]
        // HealthKit can only mark manual entries.
        if method == .manual { metadata[HKMetadataKeyWasUserEntered] = true }
        return metadata
    }

    /// Types to ask write access for. Workouts store their distance as
    /// different types, so both metrics together need all of them, also when
    /// the app got one of the two earlier.
    func shareTypes(for metrics: [Metric]) -> Set<HKSampleType> {
        var types = Set(metrics.flatMap(\.writeTypes))
        let both = [Metric.workouts, .distance]
        if both.contains(where: metrics.contains),
            both.allSatisfy({ metrics.contains($0) || canWrite($0) })
        {
            types.formUnion(HealthMapping.workoutDistanceTypes)
        }
        return types
    }

    func canWrite(_ metric: Metric) -> Bool {
        guard let type = metric.writeTypes.first else { return false }
        return canWrite(type)
    }

    private func canWrite(_ type: HKSampleType) -> Bool {
        store.authorizationStatus(for: type) == .sharingAuthorized
    }

    private func requireWrite(_ type: HKSampleType, _ name: String) throws {
        guard canWrite(type) else {
            throw HealthError("permission not granted: write access to \(name)")
        }
    }

    private static func requireDuration(
        _ type: HKSampleType, _ start: Date, _ end: Date, _ name: String
    ) throws {
        let length = end.timeIntervalSince(start)
        if type.isMaximumDurationRestricted, length > type.maximumAllowedDuration {
            throw HealthError(
                "HealthKit allows at most \(Int(type.maximumAllowedDuration / 3600)) hours for one record of \(name)"
            )
        }
        if type.isMinimumDurationRestricted, length < type.minimumAllowedDuration {
            throw HealthError("this record of \(name) is too short for HealthKit")
        }
    }

    private func save(
        _ samples: [(Metric, HKSample)], completion: @escaping WriteCompletion
    ) {
        store.save(samples.map(\.1)) { ok, error in
            guard ok else {
                completion(.failure(error ?? HealthError("HealthKit did not save the records")))
                return
            }
            completion(.success(Self.response(samples)))
        }
    }

    private static func response(_ samples: [(Metric, HKSample)]) -> WriteResponse {
        WriteResponse(records: samples.map { RecordRef(metric: $0.0, id: $0.1.uuid.uuidString) })
    }

    // MARK: samples

    func writeSamples(
        _ options: WriteSamplesOptions, completion: @escaping WriteCompletion
    ) {
        do {
            save(try options.samples.map { ($0.metric, try sample($0)) }, completion: completion)
        } catch {
            completion(.failure(error))
        }
    }

    private func sample(_ sample: NewSample) throws -> HKSample {
        let name = sample.metric.rawValue
        guard let type = sample.metric.writeTypes.first else {
            throw HealthError("HealthKit cannot store \(name)")
        }
        if sample.metric == .heartRateVariability && sample.measure != .sdnn {
            throw HealthError("HealthKit only stores heart rate variability as SDNN")
        }
        let start = Self.date(sample.start)
        let end = Self.date(sample.end ?? sample.start)
        try requireWrite(type, name)
        try Self.requireDuration(type, start, end, name)
        let metadata = Self.metadata(sample.recordingMethod)
        if let type = type as? HKCategoryType {
            return HKCategorySample(
                type: type, value: HKCategoryValue.notApplicable.rawValue,
                start: start, end: end, metadata: metadata)
        }
        guard let type = type as? HKQuantityType, let value = sample.value else {
            throw HealthError("\(name) needs a value")
        }
        return HKQuantitySample(
            type: type,
            quantity: HKQuantity(
                unit: sample.metric.unit.0, doubleValue: value / sample.metric.scale),
            start: start, end: end, metadata: metadata)
    }

    // MARK: sleep

    /// HealthKit has no sleep session: every stage becomes a sample, and a
    /// session without stages is one sample of plain sleep.
    func writeSleepSession(
        _ options: WriteSleepSessionOptions, completion: @escaping WriteCompletion
    ) {
        let type = categoryType(.sleepAnalysis)
        var stages = options.stages ?? []
        if stages.isEmpty {
            stages = [
                SleepStageSample(stage: .asleep, start: options.start, end: options.end, id: nil)
            ]
        }
        do {
            try requireWrite(type, Metric.sleep.rawValue)
            let samples = try stages.map { stage -> (Metric, HKSample) in
                let start = Self.date(stage.start)
                let end = Self.date(stage.end)
                try Self.requireDuration(type, start, end, Metric.sleep.rawValue)
                return (
                    .sleep,
                    HKCategorySample(
                        type: type, value: HealthMapping.hkSleepValue(stage.stage),
                        start: start, end: end, metadata: Self.metadata(options.recordingMethod))
                )
            }
            save(samples, completion: completion)
        } catch {
            completion(.failure(error))
        }
    }

    // MARK: workouts

    func writeWorkout(
        _ options: WriteWorkoutOptions, completion: @escaping WriteCompletion
    ) {
        let start = Self.date(options.start)
        let end = Self.date(options.end)
        let metadata = Self.metadata(options.recordingMethod)
        var parts: [(Metric, HKSample)] = []
        do {
            let workoutType = HKObjectType.workoutType()
            try requireWrite(workoutType, Metric.workouts.rawValue)
            try Self.requireDuration(workoutType, start, end, Metric.workouts.rawValue)
            let distanceType = HealthMapping.distanceType(of: options.activityType)
            for (metric, type, unit, value) in [
                (.activeCalories, quantityType(.activeEnergyBurned), .kilocalorie(), options.calories),
                (.distance, distanceType, .meter(), options.distanceMeters),
            ] as [(Metric, HKQuantityType, HKUnit, Double?)] {
                guard let value else { continue }
                try requireWrite(type, "\(metric.rawValue) (\(options.activityType.rawValue))")
                try Self.requireDuration(type, start, end, metric.rawValue)
                parts.append(
                    (
                        metric,
                        HKQuantitySample(
                            type: type, quantity: HKQuantity(unit: unit, doubleValue: value),
                            start: start, end: end, metadata: metadata)
                    ))
            }
        } catch {
            completion(.failure(error))
            return
        }

        let configuration = HKWorkoutConfiguration()
        configuration.activityType = HealthMapping.hkActivity(options.activityType)
        let builder = HKWorkoutBuilder(
            healthStore: store, configuration: configuration, device: nil)
        var steps: [(@escaping (Bool, Error?) -> Void) -> Void] = [
            { builder.beginCollection(withStart: start, completion: $0) },
            { builder.addMetadata(metadata, completion: $0) },
        ]
        if !parts.isEmpty {
            steps.append { builder.add(parts.map(\.1), completion: $0) }
        }
        steps.append { builder.endCollection(withEnd: end, completion: $0) }

        func next(_ index: Int) {
            guard index < steps.count else {
                builder.finishWorkout { workout, error in
                    if let error {
                        self.discard(parts) { completion(.failure(error)) }
                        return
                    }
                    // Saved, but unknown to us, when the iPhone is locked.
                    let saved = workout.map { [(Metric.workouts, $0 as HKSample)] } ?? []
                    completion(.success(Self.response(saved + parts)))
                }
                return
            }
            let step = steps[index]
            step { ok, error in
                guard ok else {
                    builder.discardWorkout()
                    self.discard(parts) {
                        completion(.failure(error ?? HealthError("HealthKit did not save the workout")))
                    }
                    return
                }
                next(index + 1)
            }
        }
        next(0)
    }

    /// The builder saves calories and distance before the workout itself.
    /// Takes them back when the workout fails.
    private func discard(_ parts: [(Metric, HKSample)], then: @escaping () -> Void) {
        guard !parts.isEmpty else {
            then()
            return
        }
        store.delete(parts.map(\.1)) { _, _ in then() }
    }

    // MARK: delete

    /// HealthKit only lets an app delete its own records. Ids that are gone
    /// already are fine.
    func deleteRecords(
        _ records: [RecordRef], completion: @escaping (Error?) -> Void
    ) {
        var work: [(HKSampleType, Set<UUID>)] = []
        do {
            for (metric, records) in Dictionary(grouping: records, by: \.metric) {
                let ids = Set(
                    try records.map { record -> UUID in
                        guard let id = UUID(uuidString: record.id) else {
                            throw HealthError("not a record id: \(record.id)")
                        }
                        return id
                    })
                let types =
                    metric == .distance ? HealthMapping.workoutDistanceTypes : metric.writeTypes
                if types.isEmpty {
                    throw HealthError("HealthKit cannot store \(metric.rawValue)")
                }
                let writable = types.filter(canWrite)
                if writable.isEmpty {
                    throw HealthError("permission not granted: write access to \(metric.rawValue)")
                }
                work += writable.map { ($0, ids) }
            }
        } catch {
            completion(error)
            return
        }
        let group = DispatchGroup()
        let lock = NSLock()
        var firstError: Error?
        for (type, ids) in work {
            group.enter()
            store.deleteObjects(of: type, predicate: HKQuery.predicateForObjects(with: ids)) {
                _, _, error in
                if let error, !Self.isNoData(error) {
                    lock.lock()
                    firstError = firstError ?? error
                    lock.unlock()
                }
                group.leave()
            }
        }
        group.notify(queue: .global()) { completion(firstError) }
    }

    private static func isNoData(_ error: Error) -> Bool {
        if #available(iOS 14.0, *) { return (error as? HKError)?.code == .errorNoData }
        return false
    }
}
