//
//  WorkoutDetail.swift
//  tauri-plugin-health
//
//  Route, laps, segments, pauses and stats of a single workout.
//

import CoreLocation
import Foundation
import HealthKit

enum WorkoutDetailError: LocalizedError {
    case notFound(String)

    var errorDescription: String? {
        switch self {
        case .notFound(let id):
            return "no workout with id \(id), or no permission to read it"
        }
    }
}

extension HealthQueries {
    func workoutDetail(
        id: String, completion: @escaping (Result<WorkoutDetail, Error>) -> Void
    ) {
        guard let uuid = UUID(uuidString: id) else {
            completion(.failure(WorkoutDetailError.notFound(id)))
            return
        }
        let query = HKSampleQuery(
            sampleType: HKObjectType.workoutType(),
            predicate: HKQuery.predicateForObject(with: uuid),
            limit: 1,
            sortDescriptors: nil
        ) { _, samples, error in
            if let error {
                completion(.failure(error))
                return
            }
            guard let workout = samples?.first as? HKWorkout else {
                completion(.failure(WorkoutDetailError.notFound(id)))
                return
            }
            self.route(of: workout) { routeResult in
                switch routeResult {
                case .failure(let error): completion(.failure(error))
                case .success(let (route, status)):
                    self.stats(of: workout) { stats in
                        completion(
                            .success(
                                Self.detail(
                                    of: workout, route: route, status: status, stats: stats)))
                    }
                }
            }
        }
        store.execute(query)
    }

    private static func detail(
        of workout: HKWorkout, route: [RoutePoint]?, status: RouteStatus, stats: WorkoutStats
    ) -> WorkoutDetail {
        let events = workout.workoutEvents ?? []
        let lapLength = (workout.metadata?[HKMetadataKeyLapLength] as? HKQuantity)?
            .doubleValue(for: .meter())
        return WorkoutDetail(
            id: workout.uuid.uuidString,
            route: route,
            routeStatus: status,
            laps: events.filter { $0.type == .lap }.map {
                WorkoutLap(
                    start: ms($0.dateInterval.start), end: ms($0.dateInterval.end),
                    lengthMeters: lapLength)
            },
            segments: events.filter { $0.type == .segment }.map {
                WorkoutSegment(
                    start: ms($0.dateInterval.start), end: ms($0.dateInterval.end),
                    rawSegmentType: nil, repetitions: nil)
            },
            pauses: pauses(events, end: workout.endDate),
            stats: stats)
    }

    /// HealthKit stores a pause as two events. A pause that is never resumed
    /// lasts until the end of the workout.
    private static func pauses(_ events: [HKWorkoutEvent], end: Date) -> [WorkoutPause] {
        var pauses: [WorkoutPause] = []
        var pausedAt: Date?
        for event in events.sorted(by: { $0.dateInterval.start < $1.dateInterval.start }) {
            let time = event.dateInterval.start
            switch event.type {
            case .pause, .motionPaused:
                pausedAt = pausedAt ?? time
            case .resume, .motionResumed:
                if let start = pausedAt {
                    pauses.append(WorkoutPause(start: ms(start), end: ms(time)))
                    pausedAt = nil
                }
            default: break
            }
        }
        if let start = pausedAt {
            pauses.append(WorkoutPause(start: ms(start), end: ms(end)))
        }
        return pauses
    }

    // MARK: route

    private func route(
        of workout: HKWorkout,
        completion: @escaping (Result<([RoutePoint]?, RouteStatus), Error>) -> Void
    ) {
        let query = HKSampleQuery(
            sampleType: HKSeriesType.workoutRoute(),
            predicate: HKQuery.predicateForObjects(from: workout),
            limit: HKObjectQueryNoLimit,
            sortDescriptors: nil
        ) { _, samples, error in
            if let error {
                // The app never asked for routes. A user who said no looks
                // like a workout without a route.
                if (error as? HKError)?.code == .errorAuthorizationNotDetermined {
                    completion(.success((nil, .consentRequired)))
                } else {
                    completion(.failure(error))
                }
                return
            }
            let routes = (samples ?? []).compactMap { $0 as? HKWorkoutRoute }
            self.locations(of: routes) { result in
                completion(
                    result.map { locations in
                        guard !locations.isEmpty else { return (nil, .none) }
                        return (
                            locations.sorted { $0.timestamp < $1.timestamp }.map(Self.point),
                            .available
                        )
                    })
            }
        }
        store.execute(query)
    }

    /// A workout can have several routes, and each comes in batches.
    private func locations(
        of routes: [HKWorkoutRoute],
        completion: @escaping (Result<[CLLocation], Error>) -> Void
    ) {
        let group = DispatchGroup()
        let lock = NSLock()
        var all: [CLLocation] = []
        var firstError: Error?
        for route in routes {
            group.enter()
            var finished = false
            store.execute(
                HKWorkoutRouteQuery(route: route) { _, locations, done, error in
                    lock.lock()
                    all += locations ?? []
                    firstError = firstError ?? error
                    let leave = !finished && (done || error != nil)
                    if leave { finished = true }
                    lock.unlock()
                    if leave { group.leave() }
                })
        }
        group.notify(queue: .global()) {
            completion(firstError.map { .failure($0) } ?? .success(all))
        }
    }

    private static func point(_ location: CLLocation) -> RoutePoint {
        // Core Location marks an unknown accuracy with a negative number.
        let hasAltitude = location.verticalAccuracy > 0
        return RoutePoint(
            lat: location.coordinate.latitude,
            lng: location.coordinate.longitude,
            t: ms(location.timestamp),
            altitude: hasAltitude ? location.altitude : nil,
            horizontalAccuracy: location.horizontalAccuracy >= 0
                ? location.horizontalAccuracy : nil,
            verticalAccuracy: hasAltitude ? location.verticalAccuracy : nil)
    }

    // MARK: stats

    /// Energy and distance are what the workout itself recorded, the same
    /// numbers `workouts` reports. Heart rate, steps and flights fall back to
    /// everything recorded during the workout, because many apps do not
    /// attach those samples to it.
    private func stats(
        of workout: HKWorkout, completion: @escaping (WorkoutStats) -> Void
    ) {
        let bpm = HKUnit.count().unitDivided(by: .minute())
        let group = DispatchGroup()
        let lock = NSLock()
        var found: [HKQuantityTypeIdentifier: HKStatistics] = [:]
        for (id, options) in [
            (.heartRate, [.discreteAverage, .discreteMin, .discreteMax]),
            (.stepCount, .cumulativeSum),
            (.flightsClimbed, .cumulativeSum),
        ] as [(HKQuantityTypeIdentifier, HKStatisticsOptions)] {
            if #available(iOS 16.0, *), let own = workout.statistics(for: quantityType(id)) {
                lock.lock()
                found[id] = own
                lock.unlock()
                continue
            }
            group.enter()
            store.execute(
                HKStatisticsQuery(
                    quantityType: quantityType(id),
                    quantitySamplePredicate: HKQuery.predicateForSamples(
                        withStart: workout.startDate, end: workout.endDate,
                        options: .strictStartDate),
                    options: options
                ) { _, statistics, _ in
                    // No data and no permission both leave the value out.
                    lock.lock()
                    found[id] = statistics
                    lock.unlock()
                    group.leave()
                })
        }
        group.notify(queue: .global()) {
            let summary = Self.workout(from: workout)
            var basal: Double?
            if #available(iOS 16.0, *) {
                basal = workout.statistics(for: quantityType(.basalEnergyBurned))?
                    .sumQuantity()?.doubleValue(for: .kilocalorie())
            }
            let heartRate = found[.heartRate]
            completion(
                WorkoutStats(
                    activeCalories: summary.calories,
                    totalCalories: basal.map { $0 + (summary.calories ?? 0) },
                    distanceMeters: summary.distanceMeters,
                    steps: found[.stepCount]?.sumQuantity()?.doubleValue(for: .count()),
                    flightsClimbed: found[.flightsClimbed]?.sumQuantity()?
                        .doubleValue(for: .count()),
                    avgHeartRate: heartRate?.averageQuantity()?.doubleValue(for: bpm),
                    minHeartRate: heartRate?.minimumQuantity()?.doubleValue(for: bpm),
                    maxHeartRate: heartRate?.maximumQuantity()?.doubleValue(for: bpm)))
        }
    }
}
