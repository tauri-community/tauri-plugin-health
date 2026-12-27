// Health Connect bridge. All connect-client APIs are suspend functions, so
// commands run inside a CoroutineScope and resolve the Invoke from the
// coroutine. The permission flow goes through Health Connect's
// ActivityResultContract via Tauri's startActivityForResult, and re-queries
// getGrantedPermissions() on return rather than parsing the result intent.
//
// Args and responses use the typeshare-generated wire types
// (HealthTypes.generated.kt), parsed/serialized through WireJson so the
// payload shape is compiler-checked against models.rs.

package app.tauri.health

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import androidx.activity.result.ActivityResult
import androidx.health.connect.client.HealthConnectClient
import androidx.health.connect.client.HealthConnectFeatures
import androidx.health.connect.client.PermissionController
import androidx.health.connect.client.aggregate.AggregationResult
import androidx.health.connect.client.changes.DeletionChange
import androidx.health.connect.client.changes.UpsertionChange
import androidx.health.connect.client.contracts.ExerciseRouteRequestContract
import androidx.health.connect.client.feature.ExperimentalMindfulnessSessionApi
import androidx.health.connect.client.permission.HealthPermission
import androidx.health.connect.client.records.ExerciseRouteResult
import androidx.health.connect.client.records.ExerciseSessionRecord
import androidx.health.connect.client.records.FloorsClimbedRecord
import androidx.health.connect.client.records.HeartRateRecord
import androidx.health.connect.client.records.HeartRateVariabilityRmssdRecord
import androidx.health.connect.client.records.MindfulnessSessionRecord
import androidx.health.connect.client.records.OxygenSaturationRecord
import androidx.health.connect.client.records.Record
import androidx.health.connect.client.records.RespiratoryRateRecord
import androidx.health.connect.client.records.RestingHeartRateRecord
import androidx.health.connect.client.records.SleepSessionRecord
import androidx.health.connect.client.records.ActiveCaloriesBurnedRecord
import androidx.health.connect.client.records.DistanceRecord
import androidx.health.connect.client.records.StepsRecord
import androidx.health.connect.client.records.TotalCaloriesBurnedRecord
import androidx.health.connect.client.records.metadata.DataOrigin
import androidx.health.connect.client.request.AggregateGroupByDurationRequest
import androidx.health.connect.client.request.AggregateGroupByPeriodRequest
import androidx.health.connect.client.request.AggregateRequest
import androidx.health.connect.client.request.ChangesTokenRequest
import androidx.health.connect.client.request.ReadRecordsRequest
import androidx.health.connect.client.time.TimeRangeFilter
import app.tauri.Logger
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.fasterxml.jackson.databind.JsonNode
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.Duration
import java.time.Instant
import java.time.Period
import java.time.ZoneId
import java.time.temporal.WeekFields
import java.util.Locale
import kotlin.reflect.KClass

/** Resolves with a typeshare wire type serialized through WireJson. */
private fun Invoke.resolveWire(value: Any) {
    resolve(JSObject(WireJson.stringify(value)))
}

/** Apps in front may ask Health Connect far more often than this. */
private const val POLL_INTERVAL_MS = 15_000L

private const val MAX_WORKOUTS_WITH_TOTALS = 100

/** Longer than any app keeps adding heart rates to one record. */
private val LONGEST_SERIES = Duration.ofDays(1)

private fun originFilter(sources: List<String>?): Set<DataOrigin> =
    sources.orEmpty().map { DataOrigin(it) }.toSet()

private fun RecordsQuery.originFilter(): Set<DataOrigin> = originFilter(sources)

@InvokeArg
class StartWatchingArgs {
    lateinit var options: JsonNode
    lateinit var channel: Channel
}

private const val HEALTH_CONNECT_STORE_URL =
    "market://details?id=com.google.android.apps.healthdata&url=healthconnect%3A%2F%2Fonboarding"

@TauriPlugin
class HealthPlugin(private val activity: Activity) : Plugin(activity) {
    // Off the main thread: a month of heart rates takes a while to turn into
    // JSON, and the app cannot react to a touch in the meantime.
    private val scope = CoroutineScope(Dispatchers.Default + SupervisorJob())

    private val client: HealthConnectClient?
        get() = if (HealthConnectClient.getSdkStatus(activity) == HealthConnectClient.SDK_AVAILABLE) {
            HealthConnectClient.getOrCreate(activity)
        } else {
            null
        }

    @Command
    fun isAvailable(invoke: Invoke) {
        val status = HealthConnectClient.getSdkStatus(activity)
        invoke.resolveWire(
            Availability(
                available = status == HealthConnectClient.SDK_AVAILABLE,
                platform = HealthPlatform.Android,
                reason = when (status) {
                    HealthConnectClient.SDK_UNAVAILABLE_PROVIDER_UPDATE_REQUIRED ->
                        AvailabilityReason.ProviderUpdateRequired
                    HealthConnectClient.SDK_UNAVAILABLE -> AvailabilityReason.ProviderUnavailable
                    else -> null
                },
            ),
        )
    }

    /** False for metrics this device's Health Connect does not know. */
    @OptIn(ExperimentalMindfulnessSessionApi::class)
    private fun isSupported(metric: Metric): Boolean = when (metric) {
        Metric.ActivitySummary -> false
        Metric.Mindfulness -> client?.features?.getFeatureStatus(
            HealthConnectFeatures.FEATURE_MINDFULNESS_SESSION,
        ) == HealthConnectFeatures.FEATURE_STATUS_AVAILABLE
        else -> true
    }

    private fun unsupported(metric: Metric) =
        "${metric.string} is not supported by the Health Connect version on this device"

    /**
     * Runs a command against Health Connect and resolves with the wire type
     * that [block] returns, or with nothing for Unit.
     */
    private fun withClient(
        invoke: Invoke,
        name: String,
        block: suspend (HealthConnectClient) -> Any,
    ) {
        val healthClient = client ?: run {
            invoke.reject("Health Connect is not available on this device")
            return
        }
        scope.launch {
            try {
                val result = block(healthClient)
                if (result == Unit) invoke.resolve() else invoke.resolveWire(result)
            } catch (e: SecurityException) {
                invoke.reject("permission not granted: ${e.message}")
            } catch (e: Exception) {
                invoke.reject(e.message ?: "$name failed")
            }
        }
    }

    @Command
    override fun requestPermissions(invoke: Invoke) {
        val args = WireJson.parse<PermissionsRequest>(invoke.getRawArgs())
        if (client == null) {
            invoke.reject("Health Connect is not available on this device")
            return
        }
        val write = args.write.orEmpty()
        val permissions = (
            args.read.filter { isSupported(it) }.mapNotNull { HealthMapping.readPermission(it) } +
                write.filter { isSupported(it) }.mapNotNull { HealthMapping.writePermission(it) } +
                extraPermissions(args)
            ).toSet()
        if (permissions.isEmpty()) {
            val asked = (args.read + write).map { it.string } + listOfNotNull(
                "history".takeIf { args.history == true },
                "background".takeIf { args.background == true },
            )
            invoke.reject(
                "not available in Health Connect on this device: ${asked.joinToString()}",
            )
            return
        }
        val contract = PermissionController.createRequestPermissionResultContract()
        val intent: Intent = contract.createIntent(activity, permissions)
        screens.show(Screen(invoke, intent, "onHealthPermissionResult"))
    }

    private class Screen(val invoke: Invoke, val intent: Intent, val callback: String)

    /** Everything about these runs on the main thread. */
    private val screens = OneAtATime<Screen> { screen ->
        try {
            startActivityForResult(screen.invoke, screen.intent, screen.callback)
            true
        } catch (e: Exception) {
            screen.invoke.reject(e.message ?: "could not open Health Connect")
            false
        }
    }

    /** The answer to a screen goes to the activity that opened it. */
    @Deprecated("The other one takes a type that tauri-android does not pass on")
    override fun onDestroy() {
        if (!activity.isDestroyed) return
        screens.clear().forEach { it.invoke.reject("the app was closed before the user answered") }
    }

    /** Left out when this device's Health Connect does not know them. */
    private fun extraPermissions(args: PermissionsRequest): List<String> {
        fun has(feature: Int) = client?.features?.getFeatureStatus(feature) ==
            HealthConnectFeatures.FEATURE_STATUS_AVAILABLE
        return listOfNotNull(
            HealthPermission.PERMISSION_READ_HEALTH_DATA_HISTORY.takeIf {
                args.history == true &&
                    has(HealthConnectFeatures.FEATURE_READ_HEALTH_DATA_HISTORY)
            },
            HealthPermission.PERMISSION_READ_HEALTH_DATA_IN_BACKGROUND.takeIf {
                args.background == true &&
                    has(HealthConnectFeatures.FEATURE_READ_HEALTH_DATA_IN_BACKGROUND)
            },
        )
    }

    @ActivityCallback
    fun onHealthPermissionResult(invoke: Invoke, result: ActivityResult) {
        screens.closed()
        val args = WireJson.parse<PermissionsRequest>(invoke.getRawArgs())
        // The most robust source of truth is re-querying the grant set.
        withClient(invoke, "permission check") { permissions(it, args.read, args.write.orEmpty()) }
    }

    @Command
    override fun checkPermissions(invoke: Invoke) = withClient(invoke, "permission check") {
        permissions(it, Metric.values().toList(), Metric.values().toList())
    }

    /** Which of the given metrics the app may read and write. */
    private suspend fun permissions(
        healthClient: HealthConnectClient,
        read: List<Metric>,
        write: List<Metric>,
    ): PermissionsResponse {
        val granted = healthClient.permissionController.getGrantedPermissions()
        return PermissionsResponse(
            granted = read.filter { HealthMapping.readPermission(it) in granted },
            state = PermissionAccuracy.Exact,
            write = write.filter { HealthMapping.writePermission(it) in granted },
            history = HealthPermission.PERMISSION_READ_HEALTH_DATA_HISTORY in granted,
            background = HealthPermission.PERMISSION_READ_HEALTH_DATA_IN_BACKGROUND in granted,
        )
    }

    @Command
    fun queryAggregated(invoke: Invoke) {
        val args = WireJson.parse<AggregatedQuery>(invoke.getRawArgs())
        val healthClient = client ?: run {
            invoke.reject("Health Connect is not available on this device")
            return
        }
        scope.launch {
            try {
                if (!isSupported(args.metric)) {
                    invoke.reject(unsupported(args.metric))
                    return@launch
                }
                invoke.resolveWire(QueryAggregatedResponse(aggregate(healthClient, args)))
            } catch (e: SecurityException) {
                invoke.reject("permission not granted: ${e.message}")
            } catch (e: Exception) {
                invoke.reject(e.message ?: "queryAggregated failed")
            }
        }
    }

    private suspend fun aggregate(
        healthClient: HealthConnectClient,
        query: AggregatedQuery,
    ): List<AggregatedBucket> {
        val sources = query.sources.orEmpty().distinct()
        if (query.separateBySource != true) {
            return aggregateFrom(healthClient, query, sources)
        }
        // Health Connect cannot group by source, so ask once per source.
        val type = HealthMapping.recordType(query.metric) ?: return emptyList()
        return sources.ifEmpty { origins(healthClient, type, rangeOf(query.start, query.end)) }
            .flatMap { source ->
                aggregateFrom(healthClient, query, listOf(source))
                    // Averages have a min and skip empty buckets already.
                    .filter { it.min != null || it.value > 0 }
                    .map { it.copy(source = source, sourceId = source) }
            }
            .sortedBy { it.start }
    }

    /** Merged buckets of the given sources, all of them when empty. */
    private suspend fun aggregateFrom(
        healthClient: HealthConnectClient,
        query: AggregatedQuery,
        sources: List<String>,
    ): List<AggregatedBucket> {
        val zone = ZoneId.systemDefault()
        val origins = originFilter(sources)
        val bounds = {
            HealthBuckets.bounds(
                query.start, query.end, query.bucket, zone, query.bucketMinutes,
                WeekFields.of(Locale.getDefault()).firstDayOfWeek,
            )
        }

        // Health Connect has no aggregate for these — read the raw records
        // and bucket them here with the same semantics.
        readings(healthClient, query, origins)?.let { readings ->
            return HealthBuckets.average(
                readings,
                bounds(),
                HealthMapping.unit(query.metric),
                measure = HrvMeasure.Rmssd.takeIf { query.metric == Metric.HeartRateVariability },
            )
        }

        if (query.metric == Metric.Mindfulness) {
            val sessions = mindfulSessions(healthClient, query, origins)
            return HealthBuckets.minutes(sessions, bounds(), HealthMapping.unit(query.metric))
        }

        query.bucketMinutes?.let {
            return groupByDuration(healthClient, query, origins, Duration.ofMinutes(it))
        }
        return when (query.bucket) {
            Bucket.Hour -> groupByDuration(healthClient, query, origins, Duration.ofHours(1))
            Bucket.Day -> groupByPeriod(healthClient, query, origins, query.start, Period.ofDays(1))
            Bucket.Week, Bucket.Month -> {
                val period =
                    if (query.bucket == Bucket.Week) Period.ofWeeks(1) else Period.ofMonths(1)
                groupByCalendar(healthClient, query, origins, period, bounds())
            }
        }
    }

    private suspend fun groupByDuration(
        healthClient: HealthConnectClient,
        query: AggregatedQuery,
        origins: Set<DataOrigin>,
        step: Duration,
    ): List<AggregatedBucket> =
        healthClient.aggregateGroupByDuration(
            AggregateGroupByDurationRequest(
                metrics = aggregateMetricsFor(query.metric),
                timeRangeFilter = rangeOf(query.start, query.end),
                timeRangeSlicer = step,
                dataOriginFilter = origins,
            ),
        ).mapNotNull { row ->
            bucketFor(
                query.metric, row.result,
                start = row.startTime.toEpochMilli(),
                end = row.endTime.toEpochMilli(),
            )
        }

    private suspend fun groupByPeriod(
        healthClient: HealthConnectClient,
        query: AggregatedQuery,
        origins: Set<DataOrigin>,
        from: Long,
        period: Period,
    ): List<AggregatedBucket> {
        val zone = ZoneId.systemDefault()
        return healthClient.aggregateGroupByPeriod(
            AggregateGroupByPeriodRequest(
                metrics = aggregateMetricsFor(query.metric),
                timeRangeFilter = TimeRangeFilter.between(
                    HealthBuckets.localTime(from, zone),
                    HealthBuckets.localTime(query.end, zone),
                ),
                timeRangeSlicer = period,
                dataOriginFilter = origins,
            ),
        ).mapNotNull { row ->
            bucketFor(
                query.metric, row.result,
                start = row.startTime.atZone(zone).toInstant().toEpochMilli(),
                end = row.endTime.atZone(zone).toInstant().toEpochMilli(),
            )
        }
    }

    /**
     * Calendar weeks and months. Health Connect counts periods from the
     * start of the range, so the piece before the first full bucket is a
     * request of its own.
     */
    private suspend fun groupByCalendar(
        healthClient: HealthConnectClient,
        query: AggregatedQuery,
        origins: Set<DataOrigin>,
        period: Period,
        bounds: List<Span>,
    ): List<AggregatedBucket> {
        val first = bounds.firstOrNull() ?: return emptyList()
        val buckets = mutableListOf<AggregatedBucket>()
        var from = query.start
        if (from > first.start) {
            val result = healthClient.aggregate(
                AggregateRequest(
                    metrics = aggregateMetricsFor(query.metric),
                    timeRangeFilter = rangeOf(from, minOf(first.end, query.end)),
                    dataOriginFilter = origins,
                ),
            )
            bucketFor(query.metric, result, first.start, first.end)?.let { buckets.add(it) }
            from = first.end
        }
        if (from < query.end) {
            // The last row can be cut off at the end of the range. Report
            // the whole calendar bucket, like HealthKit does.
            val ends = bounds.associate { it.start to it.end }
            groupByPeriod(healthClient, query, origins, from, period)
                .mapTo(buckets) { it.copy(end = ends[it.start] ?: it.end) }
        }
        return buckets
    }

    private fun rangeOf(start: Long, end: Long) =
        TimeRangeFilter.between(Instant.ofEpochMilli(start), Instant.ofEpochMilli(end))

    /** All records of a type in a range, page by page. */
    private suspend fun <T : Record> forEachRecord(
        healthClient: HealthConnectClient,
        type: KClass<T>,
        range: TimeRangeFilter,
        origins: Set<DataOrigin> = emptySet(),
        pageSize: Int = 1000,
        newestFirst: Boolean = false,
        enough: () -> Boolean = { false },
        action: suspend (T) -> Unit,
    ) {
        var pageToken: String? = null
        do {
            val response = healthClient.readRecords(
                ReadRecordsRequest(
                    recordType = type,
                    timeRangeFilter = range,
                    dataOriginFilter = origins,
                    ascendingOrder = !newestFirst,
                    pageSize = pageSize,
                    pageToken = pageToken,
                ),
            )
            response.records.forEach { action(it) }
            // On Android 13 and lower the last page has an empty token, not none.
            pageToken = response.pageToken?.takeIf { it.isNotEmpty() }
        } while (pageToken != null && !enough())
    }

    /** Packages that wrote records of a type in a range. */
    private suspend fun origins(
        healthClient: HealthConnectClient,
        type: KClass<out Record>,
        range: TimeRangeFilter,
    ): List<String> {
        val packages = sortedSetOf<String>()
        forEachRecord(healthClient, type, range, pageSize = 5000) {
            packages.add(it.metadata.dataOrigin.packageName)
        }
        return packages.toList()
    }

    private fun aggregateMetricsFor(metric: Metric) = when (metric) {
        Metric.Steps -> setOf(StepsRecord.COUNT_TOTAL)
        Metric.Distance -> setOf(DistanceRecord.DISTANCE_TOTAL)
        Metric.ActiveCalories -> setOf(ActiveCaloriesBurnedRecord.ACTIVE_CALORIES_TOTAL)
        Metric.TotalCalories -> setOf(TotalCaloriesBurnedRecord.ENERGY_TOTAL)
        Metric.HeartRate -> setOf(
            HeartRateRecord.BPM_AVG,
            HeartRateRecord.BPM_MIN,
            HeartRateRecord.BPM_MAX,
        )
        Metric.RestingHeartRate -> setOf(
            RestingHeartRateRecord.BPM_AVG,
            RestingHeartRateRecord.BPM_MIN,
            RestingHeartRateRecord.BPM_MAX,
        )
        Metric.FlightsClimbed -> setOf(FloorsClimbedRecord.FLOORS_CLIMBED_TOTAL)
        Metric.ExerciseTime -> setOf(ExerciseSessionRecord.EXERCISE_DURATION_TOTAL)
        // The first four are bucketed by hand above; the rest is rejected
        // by the Rust command before it reaches the bridge.
        Metric.HeartRateVariability, Metric.OxygenSaturation, Metric.RespiratoryRate,
        Metric.Mindfulness,
        Metric.Workouts, Metric.Sleep, Metric.ActivitySummary, Metric.WorkoutRoutes ->
            throw IllegalArgumentException("not an aggregatable metric: ${metric.string}")
    }

    /**
     * Raw readings of the metrics Health Connect has no aggregate for; null
     * for every other metric.
     */
    private suspend fun readings(
        healthClient: HealthConnectClient,
        query: AggregatedQuery,
        origins: Set<DataOrigin>,
    ): List<Reading>? {
        val range = rangeOf(query.start, query.end)
        val readings = mutableListOf<Reading>()
        fun add(time: Instant, value: Double) {
            readings.add(Reading(time.toEpochMilli(), value))
        }
        when (query.metric) {
            Metric.HeartRateVariability ->
                forEachRecord(healthClient, HeartRateVariabilityRmssdRecord::class, range, origins) {
                    add(it.time, it.heartRateVariabilityMillis)
                }
            Metric.OxygenSaturation ->
                forEachRecord(healthClient, OxygenSaturationRecord::class, range, origins) {
                    add(it.time, it.percentage.value)
                }
            Metric.RespiratoryRate ->
                forEachRecord(healthClient, RespiratoryRateRecord::class, range, origins) {
                    add(it.time, it.rate)
                }
            else -> return null
        }
        return readings
    }

    /**
     * Mindfulness sessions cut to the range. connect-client declares a
     * duration aggregate for them, but Android's Health Connect rejects it.
     */
    @OptIn(ExperimentalMindfulnessSessionApi::class)
    private suspend fun mindfulSessions(
        healthClient: HealthConnectClient,
        query: AggregatedQuery,
        origins: Set<DataOrigin>,
    ): List<Span> {
        val sessions = mutableListOf<Span>()
        forEachRecord(
            healthClient, MindfulnessSessionRecord::class,
            rangeOf(query.start, query.end), origins,
        ) {
            sessions.add(
                Span(
                    maxOf(it.startTime.toEpochMilli(), query.start),
                    minOf(it.endTime.toEpochMilli(), query.end),
                ),
            )
        }
        return sessions
    }

    /** Builds one bucket; null when the bucket is empty. */
    private fun bucketFor(
        metric: Metric,
        result: AggregationResult,
        start: Long,
        end: Long,
        unit: HealthUnit = HealthMapping.unit(metric),
    ): AggregatedBucket? = when (metric) {
        Metric.Steps -> AggregatedBucket(
            start, end,
            value = (result[StepsRecord.COUNT_TOTAL] ?: 0L).toDouble(),
            unit = unit,
        )
        Metric.Distance -> AggregatedBucket(
            start, end,
            value = result[DistanceRecord.DISTANCE_TOTAL]?.inMeters ?: 0.0,
            unit = unit,
        )
        Metric.ActiveCalories -> AggregatedBucket(
            start, end,
            value = result[ActiveCaloriesBurnedRecord.ACTIVE_CALORIES_TOTAL]?.inKilocalories
                ?: 0.0,
            unit = unit,
        )
        Metric.TotalCalories -> AggregatedBucket(
            start, end,
            value = result[TotalCaloriesBurnedRecord.ENERGY_TOTAL]?.inKilocalories ?: 0.0,
            unit = unit,
        )
        // Skip empty buckets for discrete metrics.
        Metric.HeartRate -> result[HeartRateRecord.BPM_AVG]?.let { avg ->
            AggregatedBucket(
                start, end,
                value = avg.toDouble(),
                unit = unit,
                min = result[HeartRateRecord.BPM_MIN]?.toDouble(),
                max = result[HeartRateRecord.BPM_MAX]?.toDouble(),
            )
        }
        Metric.RestingHeartRate -> result[RestingHeartRateRecord.BPM_AVG]?.let { avg ->
            AggregatedBucket(
                start, end,
                value = avg.toDouble(),
                unit = unit,
                min = result[RestingHeartRateRecord.BPM_MIN]?.toDouble(),
                max = result[RestingHeartRateRecord.BPM_MAX]?.toDouble(),
            )
        }
        Metric.FlightsClimbed -> AggregatedBucket(
            start, end,
            value = result[FloorsClimbedRecord.FLOORS_CLIMBED_TOTAL] ?: 0.0,
            unit = unit,
        )
        Metric.ExerciseTime -> AggregatedBucket(
            start, end,
            value = (result[ExerciseSessionRecord.EXERCISE_DURATION_TOTAL]?.toMillis() ?: 0L) /
                60_000.0,
            unit = unit,
        )
        Metric.HeartRateVariability, Metric.OxygenSaturation, Metric.RespiratoryRate,
        Metric.Mindfulness,
        Metric.Workouts, Metric.Sleep, Metric.ActivitySummary, Metric.WorkoutRoutes -> null
    }

    @Command
    fun querySleep(invoke: Invoke) {
        val args = WireJson.parse<RecordsQuery>(invoke.getRawArgs())
        val healthClient = client ?: run {
            invoke.reject("Health Connect is not available on this device")
            return
        }
        scope.launch {
            try {
                val sessions = mutableListOf<SleepSession>()
                forEachRecord(
                    healthClient, SleepSessionRecord::class,
                    rangeOf(args.start, args.end), args.originFilter(),
                ) { record ->
                    sessions.add(HealthMapping.sleepSession(record))
                }
                invoke.resolveWire(QuerySleepResponse(sessions))
            } catch (e: SecurityException) {
                invoke.reject("permission not granted: ${e.message}")
            } catch (e: Exception) {
                invoke.reject(e.message ?: "querySleep failed")
            }
        }
    }

    @Command
    fun queryWorkouts(invoke: Invoke) {
        val args = WireJson.parse<RecordsQuery>(invoke.getRawArgs())
        val healthClient = client ?: run {
            invoke.reject("Health Connect is not available on this device")
            return
        }
        scope.launch {
            try {
                val records = mutableListOf<ExerciseSessionRecord>()
                forEachRecord(
                    healthClient, ExerciseSessionRecord::class,
                    rangeOf(args.start, args.end), args.originFilter(),
                ) { records.add(it) }
                // Calories and distance take a request per workout, and Health
                // Connect limits how many an app may send.
                val metrics = readable(healthClient, listOf(Metric.ActiveCalories, Metric.Distance))
                val rest = records.size - MAX_WORKOUTS_WITH_TOTALS
                val workouts = records.sortedBy { it.startTime }.mapIndexed { i, record ->
                    val workout = HealthMapping.workout(record)
                    if (i < rest || metrics.isEmpty()) {
                        workout
                    } else {
                        withTotals(healthClient, workout, record, metrics, args.originFilter())
                    }
                }
                invoke.resolveWire(QueryWorkoutsResponse(workouts))
            } catch (e: SecurityException) {
                invoke.reject("permission not granted: ${e.message}")
            } catch (e: Exception) {
                invoke.reject(e.message ?: "queryWorkouts failed")
            }
        }
    }

    /** The metrics that the app may read right now. */
    private suspend fun readable(
        healthClient: HealthConnectClient,
        metrics: List<Metric>,
    ): List<Metric> {
        val granted = healthClient.permissionController.getGrantedPermissions()
        return metrics.filter { HealthMapping.readPermission(it) in granted }
    }

    /** Best effort: a workout without its totals is better than none. */
    private suspend fun withTotals(
        healthClient: HealthConnectClient,
        workout: Workout,
        record: ExerciseSessionRecord,
        metrics: List<Metric>,
        origins: Set<DataOrigin>,
    ): Workout = try {
        val result = healthClient.aggregate(
            AggregateRequest(
                metrics = metrics.flatMap { aggregateMetricsFor(it) }.toSet(),
                timeRangeFilter = TimeRangeFilter.between(record.startTime, record.endTime),
                dataOriginFilter = origins,
            ),
        )
        workout.copy(
            calories = result[ActiveCaloriesBurnedRecord.ACTIVE_CALORIES_TOTAL]?.inKilocalories,
            distanceMeters = result[DistanceRecord.DISTANCE_TOTAL]?.inMeters,
        )
    } catch (e: CancellationException) {
        throw e
    } catch (_: Exception) {
        workout
    }

    @Command
    fun queryWorkoutDetail(invoke: Invoke) = workoutDetail(invoke, consent = null)

    @ActivityCallback
    fun onExerciseRouteResult(invoke: Invoke, result: ActivityResult) {
        screens.closed()
        workoutDetail(invoke, consent = result)
    }

    /** [consent] is the answer to the route question, null before asking. */
    private fun workoutDetail(invoke: Invoke, consent: ActivityResult?) {
        val args = WireJson.parse<QueryWorkoutDetailOptions>(invoke.getRawArgs())
        val healthClient = client ?: run {
            invoke.reject("Health Connect is not available on this device")
            return
        }
        scope.launch {
            try {
                val record = try {
                    healthClient.readRecord(ExerciseSessionRecord::class, args.id).record
                } catch (e: SecurityException) {
                    throw e
                } catch (e: Exception) {
                    invoke.reject("no workout with id ${args.id} (${e.message})")
                    return@launch
                }
                val contract = ExerciseRouteRequestContract()
                val result = record.exerciseRouteResult
                if (result is ExerciseRouteResult.ConsentRequired &&
                    args.requestRouteConsent == true && consent == null
                ) {
                    val intent = contract.createIntent(activity, args.id)
                    withContext(Dispatchers.Main) {
                        screens.show(Screen(invoke, intent, "onExerciseRouteResult"))
                    }
                    return@launch
                }
                val route = when (result) {
                    is ExerciseRouteResult.Data -> result.exerciseRoute
                    else -> consent?.let { contract.parseResult(it.resultCode, it.data) }
                }
                invoke.resolveWire(
                    WorkoutDetail(
                        id = record.metadata.id,
                        route = route?.let { HealthMapping.route(it) },
                        routeStatus = when {
                            route != null -> RouteStatus.Available
                            result is ExerciseRouteResult.ConsentRequired ->
                                RouteStatus.ConsentRequired
                            else -> RouteStatus.None
                        },
                        laps = HealthMapping.laps(record.laps),
                        segments = HealthMapping.segments(record.segments),
                        pauses = HealthMapping.pauses(record.segments),
                        stats = workoutStats(healthClient, record),
                    ),
                )
            } catch (e: SecurityException) {
                invoke.reject("permission not granted: ${e.message}")
            } catch (e: Exception) {
                invoke.reject(e.message ?: "queryWorkoutDetail failed")
            }
        }
    }

    /** Aggregates over the session's time, for the metrics we may read. */
    private suspend fun workoutStats(
        healthClient: HealthConnectClient,
        record: ExerciseSessionRecord,
    ): WorkoutStats {
        val metrics = readable(
            healthClient,
            listOf(
                Metric.ActiveCalories, Metric.TotalCalories, Metric.Distance, Metric.Steps,
                Metric.FlightsClimbed, Metric.HeartRate,
            ),
        )
        if (metrics.isEmpty()) return WorkoutStats()
        val result = healthClient.aggregate(
            AggregateRequest(
                metrics = metrics.flatMap { aggregateMetricsFor(it) }.toSet(),
                timeRangeFilter = TimeRangeFilter.between(record.startTime, record.endTime),
            ),
        )
        return WorkoutStats(
            activeCalories =
                result[ActiveCaloriesBurnedRecord.ACTIVE_CALORIES_TOTAL]?.inKilocalories,
            totalCalories = result[TotalCaloriesBurnedRecord.ENERGY_TOTAL]?.inKilocalories,
            distanceMeters = result[DistanceRecord.DISTANCE_TOTAL]?.inMeters,
            steps = result[StepsRecord.COUNT_TOTAL]?.toDouble(),
            flightsClimbed = result[FloorsClimbedRecord.FLOORS_CLIMBED_TOTAL],
            avgHeartRate = result[HeartRateRecord.BPM_AVG]?.toDouble(),
            minHeartRate = result[HeartRateRecord.BPM_MIN]?.toDouble(),
            maxHeartRate = result[HeartRateRecord.BPM_MAX]?.toDouble(),
        )
    }

    @Command
    fun queryHeartRateSamples(invoke: Invoke) {
        val args = WireJson.parse<HeartRateSamplesQuery>(invoke.getRawArgs())
        val healthClient = client ?: run {
            invoke.reject("Health Connect is not available on this device")
            return
        }
        scope.launch {
            try {
                val all = mutableListOf<HeartRateSample>()
                // Health Connect picks records by their start, and one holds a
                // series: look further back, and only keep what is in range.
                forEachRecord(
                    healthClient, HeartRateRecord::class,
                    rangeOf(args.start - LONGEST_SERIES.toMillis(), args.end),
                    originFilter(args.sources),
                ) { record ->
                    val source = record.metadata.dataOrigin.packageName
                    val device = HealthMapping.device(record.metadata.device)
                    val method = HealthMapping.recordingMethod(record.metadata.recordingMethod)
                    for (sample in record.samples) {
                        if (sample.time.toEpochMilli() !in args.start until args.end) continue
                        all.add(
                            HeartRateSample(
                                timestamp = sample.time.toEpochMilli(),
                                bpm = sample.beatsPerMinute.toDouble(),
                                source = source,
                                id = record.metadata.id,
                                sourceId = source,
                                device = device,
                                recordingMethod = method,
                            ),
                        )
                    }
                }

                all.sortBy { it.timestamp }
                val limit = args.limit?.toInt() ?: 1000
                invoke.resolveWire(QueryHeartRateSamplesResponse(all.takeLast(limit)))
            } catch (e: SecurityException) {
                invoke.reject("permission not granted: ${e.message}")
            } catch (e: Exception) {
                invoke.reject(e.message ?: "queryHeartRateSamples failed")
            }
        }
    }

    @Command
    fun querySamples(invoke: Invoke) = withClient(invoke, "querySamples") { healthClient ->
        val args = WireJson.parse<SamplesQuery>(invoke.getRawArgs())
        val metric = args.metric
        requireRead(healthClient, listOf(metric))
        val limit = args.limit?.toInt() ?: 1000
        val samples = mutableListOf<HealthSample>()
        // As in queryHeartRateSamples: a series that began before the range
        // can reach into it. A series says nothing about how many samples are
        // in the records before it, so only the others can stop early.
        val isSeries = metric == Metric.HeartRate
        val lookBack = if (isSeries) LONGEST_SERIES.toMillis() else 0
        val type = requireNotNull(HealthMapping.recordType(metric)) { unsupported(metric) }
        if (limit > 0) {
            forEachRecord(
                healthClient, type, rangeOf(args.start - lookBack, args.end),
                originFilter(args.sources),
                pageSize = if (isSeries) 1000 else limit.coerceAtMost(1000),
                newestFirst = true,
                enough = { !isSeries && samples.size >= limit },
            ) { samples += HealthRecords.samples(it, metric, args.start until args.end) }
        }
        QuerySamplesResponse(samples.sortedBy { it.start }.takeLast(limit))
    }

    @Command
    fun writeWorkout(invoke: Invoke) = withClient(invoke, "writeWorkout") {
        val args = WireJson.parse<WriteWorkoutOptions>(invoke.getRawArgs())
        insert(it, HealthWrites(ZoneId.systemDefault()).workout(args))
    }

    @Command
    fun writeSleepSession(invoke: Invoke) = withClient(invoke, "writeSleepSession") {
        val args = WireJson.parse<WriteSleepSessionOptions>(invoke.getRawArgs())
        insert(it, listOf(HealthWrites(ZoneId.systemDefault()).sleep(args)))
    }

    @Command
    fun writeSamples(invoke: Invoke) = withClient(invoke, "writeSamples") {
        val args = WireJson.parse<WriteSamplesOptions>(invoke.getRawArgs())
        val writes = HealthWrites(ZoneId.systemDefault())
        insert(it, args.samples.map { sample -> writes.sample(sample) })
    }

    /** Saves all of the records or none. */
    private suspend fun insert(
        healthClient: HealthConnectClient,
        records: List<NewRecord>,
    ): WriteResponse {
        requireWrite(healthClient, records.map { it.metric })
        val ids = healthClient.insertRecords(records.map { it.record }).recordIdsList
        return WriteResponse(records.zip(ids) { record, id -> RecordRef(record.metric, id) })
    }

    @Command
    fun deleteRecords(invoke: Invoke) = withClient(invoke, "deleteRecords") { healthClient ->
        val args = WireJson.parse<DeleteRecordsOptions>(invoke.getRawArgs())
        requireWrite(healthClient, args.records.map { it.metric })
        for ((metric, records) in args.records.groupBy { it.metric }) {
            val type = HealthMapping.recordType(metric) ?: continue
            healthClient.deleteRecords(
                type,
                recordIdsList = records.map { it.id },
                clientRecordIdsList = emptyList(),
            )
        }
    }

    private suspend fun requireWrite(healthClient: HealthConnectClient, metrics: List<Metric>) =
        require(healthClient, metrics, "write", HealthMapping::writePermission)

    private suspend fun requireRead(healthClient: HealthConnectClient, metrics: List<Metric>) =
        require(healthClient, metrics, "read", HealthMapping::readPermission)

    /** Names the metrics that are missing, which Health Connect does not. */
    private suspend fun require(
        healthClient: HealthConnectClient,
        metrics: List<Metric>,
        access: String,
        permission: (Metric) -> String?,
    ) {
        metrics.distinct().firstOrNull { !isSupported(it) }?.let {
            throw IllegalArgumentException(unsupported(it))
        }
        val granted = healthClient.permissionController.getGrantedPermissions()
        val missing = metrics.distinct().filter { permission(it) !in granted }
        if (missing.isNotEmpty()) {
            throw SecurityException("$access access to ${missing.joinToString { it.string }}")
        }
    }

    @Command
    fun getSyncToken(invoke: Invoke) = withClient(invoke, "getSyncToken") {
        val args = WireJson.parse<GetSyncTokenOptions>(invoke.getRawArgs())
        requireRead(it, args.metrics)
        GetSyncTokenResponse(newToken(it, args.metrics))
    }

    private suspend fun newToken(
        healthClient: HealthConnectClient,
        metrics: List<Metric>,
    ): String {
        val types = metrics.mapNotNull { HealthMapping.recordType(it) }.toSet()
        val token = healthClient.getChangesToken(ChangesTokenRequest(types, emptySet()))
        return SyncToken(metrics, token).encode()
    }

    @Command
    fun getChanges(invoke: Invoke) = withClient(invoke, "getChanges") {
        changesSince(it, WireJson.parse<GetChangesOptions>(invoke.getRawArgs()).token)
    }

    /** One page. */
    private suspend fun changesSince(
        healthClient: HealthConnectClient,
        token: String,
    ): GetChangesResponse {
        val state = SyncToken.decode(token)
        requireRead(healthClient, state.metrics)
        val response = healthClient.getChanges(state.token)
        if (response.changesTokenExpired) {
            return GetChangesResponse(
                changes = emptyList(),
                deletedIds = emptyList(),
                nextToken = newToken(healthClient, state.metrics),
                hasMore = false,
                tokenExpired = true,
            )
        }
        return GetChangesResponse(
            changes = response.changes.filterIsInstance<UpsertionChange>()
                .flatMap { HealthRecords.of(it.record, state.metrics) },
            deletedIds = response.changes.filterIsInstance<DeletionChange>().map { it.recordId },
            nextToken = SyncToken(state.metrics, response.nextChangesToken).encode(),
            hasMore = response.hasMore,
            tokenExpired = false,
        )
    }

    private suspend fun allChanges(
        healthClient: HealthConnectClient,
        token: String,
    ): GetChangesResponse {
        var page = changesSince(healthClient, token)
        while (page.hasMore) {
            val next = changesSince(healthClient, page.nextToken)
            page = next.copy(
                changes = page.changes + next.changes,
                deletedIds = page.deletedIds + next.deletedIds,
            )
        }
        return page
    }

    @Command
    fun listSources(invoke: Invoke) {
        val args = WireJson.parse<ListSourcesOptions>(invoke.getRawArgs())
        val healthClient = client ?: run {
            invoke.reject("Health Connect is not available on this device")
            return
        }
        scope.launch {
            try {
                val type = HealthMapping.recordType(args.metric)?.takeIf { isSupported(args.metric) }
                if (type == null) {
                    invoke.reject(unsupported(args.metric))
                    return@launch
                }
                val end = args.end ?: System.currentTimeMillis()
                val start = args.start ?: (end - Duration.ofDays(30).toMillis())
                val sources = origins(healthClient, type, rangeOf(start, end))
                    .map { HealthSource(id = it, name = appName(it)) }
                invoke.resolveWire(ListSourcesResponse(sources))
            } catch (e: SecurityException) {
                invoke.reject("permission not granted: ${e.message}")
            } catch (e: Exception) {
                invoke.reject(e.message ?: "listSources failed")
            }
        }
    }

    // Health Connect has no way to tell an app about changes, so look for them
    // while the app is in front. The watches belong to the main thread.

    private class Watch(val metrics: List<Metric>, var token: String, val channel: Channel)

    private val watches = mutableMapOf<Long, Watch>()
    private var polling: Job? = null
    private var inFront = true

    @Command
    fun startWatching(invoke: Invoke) {
        val args = invoke.parseArgs(StartWatchingArgs::class.java)
        val options = WireJson.mapper.treeToValue(args.options, WatchOptions::class.java)
        withClient(invoke, "startWatching") {
            requireRead(it, options.metrics)
            val token = newToken(it, options.metrics)
            withContext(Dispatchers.Main) {
                watches[args.channel.id] = Watch(options.metrics, token, args.channel)
                startPolling()
            }
        }
    }

    @Command
    fun stopWatching(invoke: Invoke) {
        val args = WireJson.parse<WatchRef>(invoke.getRawArgs())
        scope.launch(Dispatchers.Main) {
            watches.remove(args.id)
            if (watches.isEmpty()) polling?.cancel()
            invoke.resolve()
        }
    }

    override fun onPause() {
        inFront = false
        polling?.cancel()
    }

    override fun onResume() {
        inFront = true
        startPolling()
    }

    private fun startPolling() {
        if (!inFront || watches.isEmpty() || polling?.isActive == true) return
        polling = scope.launch(Dispatchers.Main) {
            while (true) {
                watches.values.toList().forEach { look(it) }
                delay(POLL_INTERVAL_MS)
            }
        }
    }

    private suspend fun look(watch: Watch) {
        try {
            val healthClient = client ?: return
            val page = withContext(Dispatchers.Default) { allChanges(healthClient, watch.token) }
            watch.token = page.nextToken
            // A deletion does not say what was deleted.
            val changed = if (page.tokenExpired || page.deletedIds.isNotEmpty()) {
                watch.metrics
            } else {
                page.changes.map { it.metric }.distinct()
            }
            if (changed.isNotEmpty()) {
                watch.channel.send(JSObject(WireJson.stringify(HealthDataChanged(changed))))
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            // No permission any more, or too many requests: try again later.
            Logger.warn(getLogTag(), "could not look for changes: ${e.message}")
        }
    }

    /** Null when package visibility hides the app, or it was uninstalled. */
    private fun appName(packageName: String): String? = try {
        val manager = activity.packageManager
        manager.getApplicationLabel(manager.getApplicationInfo(packageName, 0)).toString()
    } catch (_: PackageManager.NameNotFoundException) {
        null
    }

    @Command
    fun openSettings(invoke: Invoke) {
        try {
            // Without the app (Android 13 and lower) its store page is the next step.
            val missing = HealthConnectClient.getSdkStatus(activity) ==
                HealthConnectClient.SDK_UNAVAILABLE_PROVIDER_UPDATE_REQUIRED
            activity.startActivity(
                if (missing) {
                    Intent(Intent.ACTION_VIEW, Uri.parse(HEALTH_CONNECT_STORE_URL))
                } else {
                    // The action has another name since Android 14.
                    Intent(HealthConnectClient.ACTION_HEALTH_CONNECT_SETTINGS)
                },
            )
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "could not open Health Connect settings")
        }
    }
}
