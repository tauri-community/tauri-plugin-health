//
//  HealthObserver.swift
//  tauri-plugin-health
//
//  Observer queries for onHealthDataChanged, and HealthKit's background
//  delivery. All state lives on the main thread.
//
//  HealthKit stops waking an app that leaves completion handlers unanswered.
//  There is one place that creates observer queries, and it answers every
//  call, also for errors and when nobody listens.
//

import Foundation
import HealthKit
import UIKit
import os.log

final class HealthObserver {
    private static let storageKey = "tauri-plugin-health.background-metrics"
    /// HealthKit gives a background app more, but not a promised number.
    private static let awakeSeconds: TimeInterval = 20

    private let store: HKHealthStore
    private var watches: [UInt64: [HKObserverQuery]] = [:]
    private var backgroundQueries: [HKObserverQuery] = []
    private var awake = UIBackgroundTaskIdentifier.invalid

    init(store: HKHealthStore) {
        self.store = store
    }

    private static func types(of metrics: [Metric]) -> Set<HKSampleType> {
        Set(metrics.flatMap(\.objectTypes).compactMap { $0 as? HKSampleType })
    }

    // MARK: queries

    private func observe(
        _ metrics: [Metric], onChange: @escaping ([Metric]) -> Void
    ) -> [HKObserverQuery] {
        Self.types(of: metrics).map { type in
            let changed = metrics.filter { $0.objectTypes.contains(type) }
            let query = HKObserverQuery(sampleType: type, predicate: nil) { _, done, error in
                DispatchQueue.main.async {
                    if let error {
                        os_log(
                            "[health] observing %{public}@ failed: %{public}@", type: .error,
                            type.identifier, error.localizedDescription)
                    } else {
                        self.stayAwake()
                        onChange(changed)
                    }
                    done()
                }
            }
            store.execute(query)
            return query
        }
    }

    /// The app may be suspended as soon as HealthKit has its answer. Buys the
    /// page and the Rust side some time to fetch the changes.
    private func stayAwake() {
        let app = UIApplication.shared
        guard app.applicationState != .active, awake == .invalid else { return }
        awake = app.beginBackgroundTask(withName: "HealthKit changes") { [weak self] in
            self?.sleep()
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.awakeSeconds) { [weak self] in
            self?.sleep()
        }
    }

    private func sleep() {
        guard awake != .invalid else { return }
        UIApplication.shared.endBackgroundTask(awake)
        awake = .invalid
    }

    // MARK: watching

    func start(
        id: UInt64, metrics: [Metric], onChange: @escaping ([Metric]) -> Void,
        completion: @escaping (Error?) -> Void
    ) {
        requireAsked(metrics) { error in
            if error == nil { self.watches[id] = self.observe(metrics, onChange: onChange) }
            completion(error)
        }
    }

    /// An observer for a type that the app never asked for only fails later,
    /// and does not recover when the user allows it.
    private func requireAsked(
        _ metrics: [Metric], completion: @escaping (Error?) -> Void
    ) {
        store.getRequestStatusForAuthorization(toShare: [], read: Self.types(of: metrics)) {
            status, error in
            DispatchQueue.main.async {
                if let error {
                    completion(error)
                } else if status == .shouldRequest {
                    completion(
                        HealthError(
                            "permission not granted: ask for \(metrics.map(\.rawValue).joined(separator: ", ")) with requestPermissions first"
                        ))
                } else {
                    completion(nil)
                }
            }
        }
    }

    func stop(id: UInt64, completion: @escaping () -> Void) {
        DispatchQueue.main.async {
            self.watches.removeValue(forKey: id)?.forEach(self.store.stop)
            completion()
        }
    }

    // MARK: background delivery

    /// HealthKit starts the app to deliver changes and expects an observer
    /// query early on, before the page has loaded.
    func resumeBackgroundDelivery() {
        DispatchQueue.main.async {
            guard self.backgroundQueries.isEmpty else { return }
            let names = UserDefaults.standard.stringArray(forKey: Self.storageKey) ?? []
            self.observeInBackground(names.compactMap(Metric.init(rawValue:)))
        }
    }

    /// These only answer HealthKit. Listeners have queries of their own.
    private func observeInBackground(_ metrics: [Metric]) {
        backgroundQueries.forEach(store.stop)
        backgroundQueries = observe(metrics) { _ in }
    }

    func enableBackgroundDelivery(
        _ metrics: [Metric], completion: @escaping (Error?) -> Void
    ) {
        requireAsked(metrics) { error in
            if let error {
                completion(error)
                return
            }
            self.replaceBackgroundDelivery(metrics, completion: completion)
        }
    }

    private func replaceBackgroundDelivery(
        _ metrics: [Metric], completion: @escaping (Error?) -> Void
    ) {
        disableBackgroundDelivery { error in
            if let error {
                completion(error)
                return
            }
            let group = DispatchGroup()
            var firstError: Error?
            for type in Self.types(of: metrics) {
                group.enter()
                self.store.enableBackgroundDelivery(for: type, frequency: .immediate) {
                    ok, error in
                    DispatchQueue.main.async {
                        if !ok {
                            firstError =
                                firstError ?? error ?? HealthError("HealthKit gave no reason")
                        }
                        group.leave()
                    }
                }
            }
            group.notify(queue: .main) {
                if let error = firstError {
                    self.disableBackgroundDelivery { _ in completion(Self.explain(error)) }
                    return
                }
                UserDefaults.standard.set(metrics.map(\.rawValue), forKey: Self.storageKey)
                self.observeInBackground(metrics)
                completion(nil)
            }
        }
    }

    func disableBackgroundDelivery(completion: @escaping (Error?) -> Void) {
        store.disableAllBackgroundDelivery { ok, error in
            DispatchQueue.main.async {
                guard ok else {
                    completion(
                        Self.explain(error ?? HealthError("HealthKit gave no reason")))
                    return
                }
                UserDefaults.standard.removeObject(forKey: Self.storageKey)
                self.observeInBackground([])
                completion(nil)
            }
        }
    }

    private static func explain(_ error: Error) -> Error {
        guard error.localizedDescription.contains("entitlement") else { return error }
        return HealthError(
            "background delivery needs the com.apple.developer.healthkit.background-delivery entitlement, see the README of tauri-plugin-health (\(error.localizedDescription))"
        )
    }
}
