//
//  HealthChanges.swift
//  tauri-plugin-health
//
//  Incremental sync with anchored queries. HealthKit keeps one anchor per
//  sample type, so the token carries one for each type of its metrics.
//

import Foundation
import HealthKit

private struct SyncToken: Codable {
    let metrics: [Metric]
    /// HKQueryAnchor by type identifier.
    var anchors: [String: Data]

    var types: [HKSampleType] {
        Array(Set(metrics.flatMap(\.objectTypes).compactMap { $0 as? HKSampleType }))
    }

    func anchor(of type: HKSampleType) throws -> HKQueryAnchor? {
        guard let data = anchors[type.identifier] else { return nil }
        return try NSKeyedUnarchiver.unarchivedObject(ofClass: HKQueryAnchor.self, from: data)
    }

    mutating func set(_ anchor: HKQueryAnchor, of type: HKSampleType) throws {
        anchors[type.identifier] = try NSKeyedArchiver.archivedData(
            withRootObject: anchor, requiringSecureCoding: true)
    }

    func encoded() throws -> String {
        try JSONEncoder().encode(self).base64EncodedString()
    }

    static func decode(_ token: String) throws -> SyncToken {
        guard let data = Data(base64Encoded: token),
            let state = try? JSONDecoder().decode(SyncToken.self, from: data)
        else { throw HealthError("not a token from getSyncToken on this device") }
        return state
    }
}

extension HealthQueries {
    /// Samples and deletions per type and call.
    private static let pageSize = 1000

    private struct Page {
        var samples: [HKSample] = []
        var deleted: [HKDeletedObject] = []
        var anchor: HKQueryAnchor?
    }

    private func page(
        of type: HKSampleType, predicate: NSPredicate? = nil, anchor: HKQueryAnchor?,
        limit: Int = pageSize, completion: @escaping (Result<Page, Error>) -> Void
    ) {
        store.execute(
            HKAnchoredObjectQuery(
                type: type, predicate: predicate, anchor: anchor, limit: limit
            ) { _, samples, deleted, anchor, error in
                if let error {
                    completion(.failure(error))
                } else {
                    completion(
                        .success(
                            Page(samples: samples ?? [], deleted: deleted ?? [], anchor: anchor)))
                }
            })
    }

    /// Runs `query` for every type of the token, all at once.
    private func each<T>(
        _ token: SyncToken,
        query: (HKSampleType, HKQueryAnchor?, @escaping (Result<T, Error>) -> Void) -> Void,
        completion: @escaping (Result<[(HKSampleType, T)], Error>) -> Void
    ) {
        let anchors: [(HKSampleType, HKQueryAnchor?)]
        do {
            anchors = try token.types.map { ($0, try token.anchor(of: $0)) }
        } catch {
            completion(.failure(error))
            return
        }
        let group = DispatchGroup()
        let lock = NSLock()
        var found: [(HKSampleType, T)] = []
        var firstError: Error?
        for (type, anchor) in anchors {
            group.enter()
            query(type, anchor) { result in
                lock.lock()
                switch result {
                case .success(let value): found.append((type, value))
                case .failure(let error): firstError = firstError ?? error
                }
                lock.unlock()
                group.leave()
            }
        }
        group.notify(queue: .global()) {
            completion(firstError.map { .failure($0) } ?? .success(found))
        }
    }

    // MARK: token

    func syncToken(
        _ metrics: [Metric], completion: @escaping (Result<GetSyncTokenResponse, Error>) -> Void
    ) {
        var token = SyncToken(metrics: metrics, anchors: [:])
        each(token, query: { type, _, done in self.newestAnchor(of: type, completion: done) }) {
            result in
            completion(
                Result {
                    for (type, anchor) in try result.get() { try token.set(anchor, of: type) }
                    return GetSyncTokenResponse(token: try token.encoded())
                })
        }
    }

    /// The anchor that stands for now. A query that matches nothing returns
    /// one without reading the whole history, but it can lie before the last
    /// records of other apps, so skip what is left from there.
    private func newestAnchor(
        of type: HKSampleType, completion: @escaping (Result<HKQueryAnchor, Error>) -> Void
    ) {
        func skip(from anchor: HKQueryAnchor?) {
            let limit = 10_000
            page(of: type, anchor: anchor, limit: limit) { result in
                switch result {
                case .failure(let error): completion(.failure(error))
                case .success(let page):
                    guard let next = page.anchor else {
                        completion(
                            .failure(HealthError("HealthKit returned no anchor for \(type)")))
                        return
                    }
                    if page.samples.count + page.deleted.count >= limit {
                        skip(from: next)
                    } else {
                        completion(.success(next))
                    }
                }
            }
        }
        let nothing = HKQuery.predicateForObjects(with: Set<UUID>([UUID()]))
        page(of: type, predicate: nothing, anchor: nil) { result in
            switch result {
            case .failure(let error): completion(.failure(error))
            case .success(let page): skip(from: page.anchor)
            }
        }
    }

    // MARK: changes

    func changes(
        since encoded: String, completion: @escaping (Result<GetChangesResponse, Error>) -> Void
    ) {
        var token: SyncToken
        do {
            token = try SyncToken.decode(encoded)
        } catch {
            completion(.failure(error))
            return
        }
        each(token, query: { self.page(of: $0, anchor: $1, completion: $2) }) { result in
            completion(
                Result {
                    var changes: [HealthRecord] = []
                    var deleted: [String] = []
                    var hasMore = false
                    for (type, page) in try result.get() {
                        let metrics = token.metrics.filter { $0.objectTypes.contains(type) }
                        for metric in metrics {
                            changes += page.samples.map { Self.record($0, metric: metric) }
                        }
                        deleted += page.deleted.map(\.uuid.uuidString)
                        hasMore =
                            hasMore || page.samples.count + page.deleted.count >= Self.pageSize
                        if let anchor = page.anchor { try token.set(anchor, of: type) }
                    }
                    return GetChangesResponse(
                        changes: changes, deletedIds: deleted, nextToken: try token.encoded(),
                        hasMore: hasMore, tokenExpired: false)
                })
        }
    }

    private static func record(_ sample: HKSample, metric: Metric) -> HealthRecord {
        var value: Double?
        var readings: [SeriesReading]?
        var workout: Workout?
        var stages: [SleepStageSample]?
        if let sample = sample as? HKQuantitySample {
            let reading = sample.quantity.doubleValue(for: metric.unit.0) * metric.scale
            value = reading
            if metric == .heartRate {
                readings = [SeriesReading(timestamp: ms(sample.startDate), value: reading)]
            }
        } else if let sample = sample as? HKWorkout {
            workout = Self.workout(from: sample)
        } else if let sample = sample as? HKCategorySample {
            if metric == .sleep {
                stages = [stage(from: sample)]
            } else {
                value = sample.endDate.timeIntervalSince(sample.startDate) / 60
            }
        }
        return HealthRecord(
            metric: metric,
            id: sample.uuid.uuidString,
            start: ms(sample.startDate),
            end: ms(sample.endDate),
            value: value,
            unit: value == nil ? nil : metric.unit.1,
            measure: metric == .heartRateVariability ? .sdnn : nil,
            readings: readings,
            workout: workout,
            stages: stages,
            source: sample.sourceRevision.source.name,
            sourceId: sample.sourceRevision.source.bundleIdentifier,
            device: device(of: sample),
            recordingMethod: recordingMethod(of: sample))
    }
}
