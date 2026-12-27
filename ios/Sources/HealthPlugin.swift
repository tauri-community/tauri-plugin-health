//
//  HealthPlugin.swift
//  tauri-plugin-health
//
//  Tauri command entry points for HealthKit. The consumer app must carry
//  the com.apple.developer.healthkit entitlement and an
//  NSHealthShareUsageDescription Info.plist string, and an
//  NSHealthUpdateUsageDescription when it writes — see the README.
//
//  Read-permission honesty: HealthKit hides read denials by design, so
//  permission responses report state "unknown" and denied metrics simply
//  return empty data.
//
//  Args and responses use the typeshare-generated wire types
//  (HealthTypes.generated.swift); responses go through Invoke's Encodable
//  overload, so payload shapes are compiler-checked against models.rs.
//

import Foundation
import HealthKit
import Tauri
import UIKit
import WebKit

private struct StartWatchingArgs: Decodable {
    let options: WatchOptions
    let channel: Channel
}

class HealthPlugin: Plugin {
    private let queries = HealthQueries()
    private lazy var observer = HealthObserver(store: queries.store)

    override func load(webview: WKWebView) {
        if HKHealthStore.isHealthDataAvailable() { observer.resumeBackgroundDelivery() }
    }

    private func date(fromMs ms: Int64) -> Date {
        Date(timeIntervalSince1970: Double(ms) / 1000)
    }

    @objc public func isAvailable(_ invoke: Invoke) {
        let available = HKHealthStore.isHealthDataAvailable()
        invoke.resolve(
            Availability(
                available: available,
                platform: .ios,
                reason: available ? nil : .healthDataUnavailable))
    }

    /// Resolves or rejects with the outcome of a query.
    private func finish<T: Encodable>(_ invoke: Invoke) -> (Result<T, Error>) -> Void {
        { result in
            switch result {
            case .success(let value): invoke.resolve(value)
            case .failure(let error): invoke.reject(error.localizedDescription)
            }
        }
    }

    @objc public override func requestPermissions(_ invoke: Invoke) {
        let args: PermissionsRequest
        do {
            args = try invoke.parseArgs(PermissionsRequest.self)
        } catch {
            invoke.reject(error.localizedDescription)
            return
        }
        guard HKHealthStore.isHealthDataAvailable() else {
            invoke.reject("health data is not available on this device")
            return
        }
        let write = args.write ?? []
        let read = Set(args.read.flatMap(\.objectTypes))
        let share = queries.shareTypes(for: write)
        if read.isEmpty && share.isEmpty {
            guard write.isEmpty else {
                invoke.reject(
                    "HealthKit cannot store " + write.map(\.rawValue).joined(separator: ", "))
                return
            }
            // Only `history` or `background`, which HealthKit has no question for.
            invoke.resolve(
                PermissionsResponse(
                    granted: [], state: .unknown, write: [], history: true, background: true))
            return
        }
        // HealthKit ends the app when one of these is missing.
        for (needed, key) in [
            (!read.isEmpty, "NSHealthShareUsageDescription"),
            (!share.isEmpty, "NSHealthUpdateUsageDescription"),
        ] where needed && !HealthQueries.hasUsageString(key) {
            invoke.reject("\(key) is missing in the app's Info.plist")
            return
        }
        queries.requestAuthorization(read: read, share: share) { ok, error in
            if let error {
                invoke.reject(error.localizedDescription)
                return
            }
            guard ok else {
                invoke.reject("HealthKit authorization request failed")
                return
            }
            // HealthKit cannot report read grants — echo the request.
            invoke.resolve(
                PermissionsResponse(
                    granted: args.read, state: .unknown,
                    write: write.filter(self.queries.canWrite), history: true, background: true))
        }
    }

    @objc public override func checkPermissions(_ invoke: Invoke) {
        // Read grants are unknowable on iOS by design; report everything as
        // potentially granted with state "unknown". Write grants are exact.
        invoke.resolve(
            PermissionsResponse(
                granted: Array(Metric.allCases), state: .unknown,
                write: Metric.allCases.filter(queries.canWrite), history: true, background: true))
    }

    @objc public func queryAggregated(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(AggregatedQuery.self)
        queries.aggregate(args) { result in
            switch result {
            case .success(let buckets):
                invoke.resolve(QueryAggregatedResponse(buckets: buckets))
            case .failure(let error):
                invoke.reject(error.localizedDescription)
            }
        }
    }

    @objc public func querySleep(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(RecordsQuery.self)
        queries.sleepSessions(
            start: date(fromMs: args.start), end: date(fromMs: args.end), sources: args.sources
        ) { result in
            switch result {
            case .success(let sessions):
                invoke.resolve(QuerySleepResponse(sessions: sessions))
            case .failure(let error):
                invoke.reject(error.localizedDescription)
            }
        }
    }

    @objc public func queryWorkouts(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(RecordsQuery.self)
        queries.workouts(
            start: date(fromMs: args.start), end: date(fromMs: args.end), sources: args.sources
        ) { result in
            switch result {
            case .success(let workouts):
                invoke.resolve(QueryWorkoutsResponse(workouts: workouts))
            case .failure(let error):
                invoke.reject(error.localizedDescription)
            }
        }
    }

    @objc public func queryWorkoutDetail(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(QueryWorkoutDetailOptions.self)
        queries.workoutDetail(id: args.id) { result in
            switch result {
            case .success(let detail):
                invoke.resolve(detail)
            case .failure(let error):
                invoke.reject(error.localizedDescription)
            }
        }
    }

    @objc public func queryHeartRateSamples(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(HeartRateSamplesQuery.self)
        queries.heartRateSamples(
            start: date(fromMs: args.start),
            end: date(fromMs: args.end),
            limit: Int(args.limit ?? 1000),
            sources: args.sources
        ) { result in
            switch result {
            case .success(let samples):
                invoke.resolve(QueryHeartRateSamplesResponse(samples: samples))
            case .failure(let error):
                invoke.reject(error.localizedDescription)
            }
        }
    }

    @objc public func querySamples(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(SamplesQuery.self)
        queries.samples(args) { result in
            switch result {
            case .success(let samples):
                invoke.resolve(QuerySamplesResponse(samples: samples))
            case .failure(let error):
                invoke.reject(error.localizedDescription)
            }
        }
    }

    @objc public func queryActivitySummary(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(QueryRangeOptions.self)
        queries.activitySummaries(start: date(fromMs: args.start), end: date(fromMs: args.end)) {
            result in
            switch result {
            case .success(let summaries):
                invoke.resolve(QueryActivitySummaryResponse(summaries: summaries))
            case .failure(let error):
                invoke.reject(error.localizedDescription)
            }
        }
    }

    @objc public func listSources(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(ListSourcesOptions.self)
        queries.listSources(
            metric: args.metric,
            start: args.start.map { date(fromMs: $0) },
            end: args.end.map { date(fromMs: $0) }
        ) { result in
            switch result {
            case .success(let sources):
                invoke.resolve(ListSourcesResponse(sources: sources))
            case .failure(let error):
                invoke.reject(error.localizedDescription)
            }
        }
    }

    @objc public func writeWorkout(_ invoke: Invoke) throws {
        queries.writeWorkout(
            try invoke.parseArgs(WriteWorkoutOptions.self), completion: finish(invoke))
    }

    @objc public func writeSleepSession(_ invoke: Invoke) throws {
        queries.writeSleepSession(
            try invoke.parseArgs(WriteSleepSessionOptions.self), completion: finish(invoke))
    }

    @objc public func writeSamples(_ invoke: Invoke) throws {
        queries.writeSamples(
            try invoke.parseArgs(WriteSamplesOptions.self), completion: finish(invoke))
    }

    @objc public func deleteRecords(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(DeleteRecordsOptions.self)
        queries.deleteRecords(args.records, completion: finish(invoke))
    }

    @objc public func getSyncToken(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(GetSyncTokenOptions.self)
        queries.syncToken(args.metrics, completion: finish(invoke))
    }

    @objc public func getChanges(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(GetChangesOptions.self)
        queries.changes(since: args.token, completion: finish(invoke))
    }

    private func finish(_ invoke: Invoke) -> (Error?) -> Void {
        { error in
            if let error {
                invoke.reject(error.localizedDescription)
            } else {
                invoke.resolve()
            }
        }
    }

    @objc public func startWatching(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(StartWatchingArgs.self)
        observer.start(
            id: args.channel.id, metrics: args.options.metrics,
            onChange: { try? args.channel.send(HealthDataChanged(metrics: $0)) },
            completion: finish(invoke))
    }

    @objc public func stopWatching(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(WatchRef.self)
        observer.stop(id: UInt64(args.id)) { invoke.resolve() }
    }

    @objc public func enableBackgroundDelivery(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(BackgroundDeliveryOptions.self)
        observer.enableBackgroundDelivery(args.metrics, completion: finish(invoke))
    }

    @objc public func disableBackgroundDelivery(_ invoke: Invoke) {
        observer.disableBackgroundDelivery(completion: finish(invoke))
    }

    @objc public func openSettings(_ invoke: Invoke) {
        DispatchQueue.main.async {
            if let url = URL(string: "x-apple-health://") {
                UIApplication.shared.open(url)
            }
            invoke.resolve()
        }
    }
}

@_cdecl("init_plugin_health")
func initPlugin() -> Plugin {
    return HealthPlugin()
}
