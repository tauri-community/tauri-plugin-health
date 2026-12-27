# tauri-plugin-health

Health & fitness data for [Tauri 2](https://tauri.app) apps. Read-only unless
you turn on [writing](#writing), metric by metric.

- **iOS** — Apple **HealthKit**
- **Android** — **Health Connect** (`androidx.health.connect`), Google Fit's
  replacement. Google Fit's APIs shut down at the end of 2026 and have been
  closed to new apps since 2024 — Health Connect is built into Android 14+
  and available as a Play app on Android 9–13.
- **Desktop** — graceful stubs: `isAvailable()` resolves
  `{ available: false, platform: 'unsupported' }`, queries reject.

**Documentation:** [kodski.com/docs/health](https://www.kodski.com/docs/health)

| | iOS | Android |
| --- | --- | --- |
| Asking for permission | <img src="https://raw.githubusercontent.com/tauri-community/tauri-plugin-health/main/media/allow-ios.webp" width="240" alt="The HealthKit sheet with a switch for heart rate, sleep, steps and workouts"> | <img src="https://raw.githubusercontent.com/tauri-community/tauri-plugin-health/main/media/allow-android.webp" width="240" alt="The Health Connect screen asking for the same data"> |
| Steps, distance and calories | <img src="https://raw.githubusercontent.com/tauri-community/tauri-plugin-health/main/media/activity-ios.webp" width="240" alt="Bar charts for the last seven days on iOS"> | <img src="https://raw.githubusercontent.com/tauri-community/tauri-plugin-health/main/media/activity-android.webp" width="240" alt="The same charts on Android"> |
| Sleep with stages | <img src="https://raw.githubusercontent.com/tauri-community/tauri-plugin-health/main/media/sleep-ios.webp" width="240" alt="Last night in blocks for awake, REM, light and deep on iOS"> | <img src="https://raw.githubusercontent.com/tauri-community/tauri-plugin-health/main/media/sleep-android.webp" width="240" alt="The same night on Android"> |

The pictures show the [example app](#example-app) with its made-up sample data.

## Metrics

Every metric has its own Cargo feature, and the feature decides which Android
permission ends up in your manifest. Nine are on by default. The ones marked
"off" stay off until you name them, so updating the plugin never makes your
app ask for more health data.

| Metric | Cargo feature | iOS reads | Android reads | Unit |
| --- | --- | --- | --- | --- |
| `steps` | `steps` | `stepCount` | `StepsRecord` | `count` |
| `distance` | `distance` | `distanceWalkingRunning` | `DistanceRecord` | `m` |
| `activeCalories` | `active-calories` | `activeEnergyBurned` | `ActiveCaloriesBurnedRecord` | `kcal` |
| `totalCalories` | `total-calories` | active + basal energy | `TotalCaloriesBurnedRecord` | `kcal` |
| `heartRate` | `heart-rate` | `heartRate` | `HeartRateRecord` | `bpm` |
| `restingHeartRate` | `resting-heart-rate` | `restingHeartRate` | `RestingHeartRateRecord` | `bpm` |
| `heartRateVariability` | `hrv` | `heartRateVariabilitySDNN` | `HeartRateVariabilityRmssdRecord` | `ms` |
| `workouts` | `workouts` | `HKWorkout` | `ExerciseSessionRecord` | |
| `workoutRoutes` | `workout-routes` (off) | `HKWorkoutRoute` | `ExerciseRoute` | |
| `sleep` | `sleep` | `sleepAnalysis` | `SleepSessionRecord` | |
| `flightsClimbed` | `flights-climbed` (off) | `flightsClimbed` | `FloorsClimbedRecord` | `count` |
| `exerciseTime` | `exercise-time` (off) | `appleExerciseTime` | `ExerciseSessionRecord` lengths | `min` |
| `mindfulness` | `mindfulness` (off) | `mindfulSession` | `MindfulnessSessionRecord` | `min` |
| `oxygenSaturation` | `oxygen-saturation` (off) | `oxygenSaturation` | `OxygenSaturationRecord` | `percent` |
| `respiratoryRate` | `respiratory-rate` (off) | `respiratoryRate` | `RespiratoryRateRecord` | `breathsPerMinute` |
| `activitySummary` | `activity-summary` (off) | `HKActivitySummary` | not available | |

> **HRV platform contract.** iOS reads **SDNN**
> (`heartRateVariabilitySDNN`), Android reads **RMSSD**
> (`HeartRateVariabilityRmssdRecord`) — both in `ms` but **not comparable
> across platforms or methods**. Every HRV bucket says which one it is in
> `measure` (`'sdnn'` or `'rmssd'`). Treat HRV as baseline-relative only:
> compare a value against the same user's rolling baseline on the same
> device.

## Install

```toml
# src-tauri/Cargo.toml
[dependencies]
# The nine default metrics:
tauri-plugin-health = { path = "..." }

# The defaults plus blood oxygen and mindfulness:
# tauri-plugin-health = { path = "...", features = ["oxygen-saturation", "mindfulness"] }

# Every metric there is:
# tauri-plugin-health = { path = "...", features = ["all"] }

# Only sleep data:
# tauri-plugin-health = { path = "...", default-features = false, features = ["sleep"] }

# Pendi's specific combination (no distance or total calories):
# tauri-plugin-health = { path = "...", default-features = false, features = ["steps", "active-calories", "resting-heart-rate", "hrv", "workouts", "sleep"] }
```

```rust
// src-tauri/src/lib.rs
tauri::Builder::default()
    .plugin(tauri_plugin_health::init())
```

```json
// src-tauri/capabilities/default.json
{ "permissions": ["health:default"] }
```

```bash
pnpm add @sosweetham/tauri-plugin-health-api
```

## Consumer app setup (required)

### iOS

After `tauri ios init`:

1. `src-tauri/gen/apple/<app>_iOS/<app>_iOS.entitlements`:
   ```xml
   <key>com.apple.developer.healthkit</key>
   <true/>
   ```
2. `src-tauri/gen/apple/<app>_iOS/Info.plist`:
   ```xml
   <key>NSHealthShareUsageDescription</key>
   <string>Reads your activity and sleep to plan your day.</string>
   ```
3. Enable the HealthKit capability for your App ID if signing complains.

The iOS **simulator** supports HealthKit but starts empty. Add samples in the
Health app (Browse → metric → Add Data), or run the example app and tap
"Fill with sample data".

Two more things, only if you use them:

- Your app writes: add an `NSHealthUpdateUsageDescription` string next to the
  other one. Without it, asking for write access is rejected.
- Your app wants [updates in the background](#being-told-about-changes): add
  the background delivery entitlement. In Xcode it is the "Background Delivery"
  checkbox of the HealthKit capability. Without it, `enableBackgroundDelivery`
  is rejected.
  ```xml
  <key>com.apple.developer.healthkit.background-delivery</key>
  <true/>
  ```

### Android

1. **`tauri.conf.json`**: Health Connect requires API 26+ (Tauri defaults
   to 24):
   ```json
   "bundle": { "android": { "minSdkVersion": 26 } }
   ```
2. Permissions, provider visibility, and the mandatory permissions-rationale
   activity merge in automatically from the plugin. Optionally point the
   rationale screen at your privacy policy in
   `src-tauri/gen/android/app/src/main/AndroidManifest.xml`:
   ```xml
   <meta-data
     android:name="app.tauri.health.PRIVACY_POLICY_URL"
     android:value="https://example.com/privacy" />
   ```
   The rationale title/body can be overridden by redefining the
   `tauri_health_rationale_title` / `tauri_health_rationale_text` string
   resources in your app.
3. The plugin automatically generates its Android manifest permissions based on the Cargo features you enable. Production health apps also need the Play Console health declaration.

## Usage

```ts
import {
  isAvailable, requestPermissions, queryAggregated,
  querySleep, queryWorkouts, queryHeartRateSamples, queryActivitySummary,
  querySamples, queryWorkoutDetail, listSources, openSettings,
} from '@sosweetham/tauri-plugin-health-api';

const { available, platform, reason } = await isAvailable();

const { granted, state } = await requestPermissions({
  read: ['steps', 'sleep', 'heartRate', 'workouts'],
});

// Daily steps for the past week. setDate finds local midnight six days ago,
// also when the clocks changed in between:
const midnight = new Date();
midnight.setHours(0, 0, 0, 0);
midnight.setDate(midnight.getDate() - 6);
const { buckets } = await queryAggregated({
  metric: 'steps',
  start: midnight.getTime(),
  end: Date.now(),
  bucket: 'day',
});

// Last night's sleep with stages:
const dayMs = 86_400_000;
const { sessions } = await querySleep({
  start: Date.now() - dayMs,
  end: Date.now(),
});
for (const session of sessions) {
  for (const stage of session.stages) {
    console.log(stage.stage, new Date(stage.start), new Date(stage.end));
  }
}
```

All timestamps are **epoch milliseconds**. The unit of each metric is in the
[metrics table](#metrics) and in every bucket.

### Bucket sizes

`bucket` takes `'hour'`, `'day'`, `'week'`, `'month'` or a number of minutes:

```ts
await queryAggregated({ metric: 'heartRate', start, end, bucket: { minutes: 15 } });
```

Weeks begin on the first weekday of the device's region, months on the 1st.
When `start` falls inside a week or month, the first bucket reports the whole
calendar week or month as its bounds but only counts data from `start` on.
Minute buckets count from `start`, and one query can return at most 5000 of
them.

### Single readings

`queryAggregated` adds up or averages. `querySamples` gives you the readings
behind that, one by one and oldest first, for every metric with a unit in the
[metrics table](#metrics):

```ts
const { samples } = await querySamples({
  metric: 'heartRateVariability',
  start: Date.now() - 30 * dayMs,
  end: Date.now(),
});
// [{ id, start, end, value: 48, unit: 'ms', measure: 'sdnn', source, device?, ... }]
```

You get the newest 1000, or as many as you pass as `limit`. A sample counts
when it starts inside the range, so two ranges that follow each other never
return the same one twice.

Do not add up steps, distance or calories from here. A phone and a watch both
record the same walk, and only `queryAggregated` leaves the duplicates out.
`totalCalories` on iOS returns the active and the basal samples, which are
parts of the total. On Android the total also has Health Connect's own
estimate for the time that nothing was recorded. `queryHeartRateSamples` still works and does the same for
heart rate alone.

### Picking a source

A watch, a phone and a third-party app can all report the same walk. Both
platforms remove duplicates when they add things up. When you would rather
pick one writer yourself, list them and pass their ids:

```ts
const { sources } = await listSources({ metric: 'steps' });
// [{ id: 'com.example.band', name: 'Example Band' }, ...]

await queryAggregated({
  metric: 'steps', start, end, bucket: 'day',
  sources: [sources[0].id],
});
```

`sources` works on `queryAggregated`, `querySamples`, `querySleep`,
`queryWorkouts` and `queryHeartRateSamples`. To compare writers, pass `separateBySource: true` to
`queryAggregated`: you get one bucket per source, with `source` and `sourceId`
filled in.

On Android `listSources` looks through the records of the last 30 days unless
you pass `start`, and `name` is only there when your app is allowed to see the
other app ([package visibility](https://developer.android.com/training/package-visibility)).

### Inside a workout

```ts
const { workouts } = await queryWorkouts({ start, end });
const detail = await queryWorkoutDetail({ id: workouts[0].id });

detail.route;    // [{ lat, lng, t, altitude?, ... }] or undefined
detail.laps;     // [{ start, end, lengthMeters? }]
detail.segments; // [{ start, end, rawSegmentType?, repetitions? }]
detail.pauses;   // [{ start, end }]
detail.stats;    // { avgHeartRate?, steps?, distanceMeters?, ... }
```

Laps, segments, pauses and stats come with the `workouts` metric. A stat is
missing when there is no data for it or your app may not read that metric.

Routes need the `workout-routes` Cargo feature. On iOS, add `'workoutRoutes'`
to `requestPermissions`. Android leaves routes out of its permission screen and
asks for them per workout: pass `requestRouteConsent: true` and Health Connect
offers "Allow this route" (this one time) or "Allow all routes". That is a
screen over your app, so do it when the user taps something.

`routeStatus` tells you what happened:

- `available`: the points are in `route`.
- `none`: no route was recorded. On iOS it can also mean the user said no.
- `consentRequired`: your app may not read the route yet.

### Activity rings (iOS only)

```ts
const { summaries } = await queryActivitySummary({
  start: Date.now() - 7 * dayMs,
  end: Date.now(),
});
for (const day of summaries) {
  console.log(day.activeCalories, day.activeCaloriesGoal, day.exerciseMinutes, day.standHours);
}
```

This needs the `activity-summary` Cargo feature and `'activitySummary'` in
`requestPermissions`. Health Connect has no rings, so the command rejects on
Android.

### Only what changed

To keep a copy of the data up to date, ask for changes instead of reading the
same range over and over:

```ts
import { getSyncToken, getChanges } from '@sosweetham/tauri-plugin-health-api';

// Once. Get the token first, then read the range you want to start with.
let { token } = await getSyncToken({ metrics: ['steps', 'sleep', 'workouts'] });

// Every time after that:
let page;
do {
  page = await getChanges(token);
  if (page.tokenExpired) await replaceMyCopy();
  await save(page.changes); // by metric and id together
  await removeById(page.deletedIds);
  token = page.nextToken;
  await storeToken(token);
} while (page.hasMore);
```

The token is a string (up to about 12 kB on iOS). It works after a restart, on
the device it came from. Every change is a full record with its `metric`, `id`,
times and source, plus a `value`, a `workout` or sleep `stages`. On Android an
edited record arrives with the `id` it already had.

- `tokenExpired` happens on Android when a token was not used for 30 days.
  `nextToken` is then a fresh one that starts now. Replace your copy with a new
  read of the range, because deletions from that time are not listed any more,
  and carry on. A token that Health Connect does not recognise counts as
  expired.
- A record can belong to two of the metrics you follow, for example `workouts`
  and `exerciseTime` on Android. It is then listed once for each, with the same
  `id`.
- Android leaves out new records about a time that your app may not read yet,
  see the history window [below](#platform-contract--read-these).
- iOS cleans up its list of deleted records after a while. If an app was not
  opened for a long time, read the range again now and then.
- On iOS a sleep change is one stage, because that is what HealthKit stores.
  `querySleep` puts the night together.
- On Android a workout in `changes` has no calories and distance. They are
  records of their own, and `queryWorkoutDetail` adds them up.
- HealthKit never edits a record. An edit there is a deletion and a new record.
- With `totalCalories` on iOS you get the active and the basal records, which
  are parts of the total. `activitySummary` and `workoutRoutes` have no
  changes.

### Being told about changes

```ts
import { onHealthDataChanged } from '@sosweetham/tauri-plugin-health-api';

const listener = await onHealthDataChanged({ metrics: ['steps', 'sleep'] }, ({ metrics }) => {
  // Something about these metrics changed. Fetch it with getChanges().
});
await listener.unregister();
```

The event only says where to look. It can also come without news, and iOS sends
one for each type of data as soon as you start listening.

- **iOS** calls you when HealthKit reports a change.
- **Android** has nothing like that. The plugin looks for changes when your app
  comes to the front, and every 15 seconds while it stays there.

On iOS your app can also be woken, or started, in the background:

```ts
await enableBackgroundDelivery({ metrics: ['steps', 'sleep'] });
await disableBackgroundDelivery();
```

This needs the `background` Cargo feature and the entitlement from the
[setup](#ios). Ask for permission to
read the metrics first, otherwise it is rejected. It is remembered until you
turn it off. Call
`onHealthDataChanged` every time your page loads, it gets these updates too.
The app then has about 20 seconds. HealthKit decides when to wake it: steps come
at most once an hour, nothing is read while the iPhone is locked, and the user
can switch off Background App Refresh. The simulator never wakes an app for
this, so test it on an iPhone.

In Rust, `app.health().start_watching(options, |event| { ... })` does the same
without a page.

### Older data, and reading in the background

Android has two more permissions. Each has a Cargo feature, `history` and
`background`, and a switch in `requestPermissions`:

```ts
const { history, background } = await requestPermissions({
  read: ['steps', 'sleep'],
  history: true,
  background: true,
});
```

- `history`: read data from more than 30 days before the first permission.
- `background`: read while your app is not on the screen, for example from a
  job that you schedule with WorkManager. Health Connect cannot wake your app,
  so `enableBackgroundDelivery` rejects on Android.

Both come back as `false` when the user said no, or when Health Connect on the
device is too old to know them. On iOS there is nothing to ask for, and they are
always `true`.

### Writing

Writing is off until you turn it on. An app that only reads needs no write
permission, no extra usage string and gets no write entries in its manifest.

Each metric has a `write-*` Cargo feature. These are separate from the ones
for reading, so an app can write workouts without reading any:

```toml
tauri-plugin-health = { path = "...", features = ["write-workouts", "write-active-calories", "write-distance"] }
```

They are called `write-steps`, `write-distance`, `write-active-calories`,
`write-total-calories` (Android only), `write-heart-rate`,
`write-resting-heart-rate`, `write-hrv`, `write-sleep`, `write-workouts`,
`write-flights-climbed`, `write-mindfulness`, `write-oxygen-saturation` and
`write-respiratory-rate`. `write-all` turns on all of them, `all` only covers
reading. On iOS you also need the `NSHealthUpdateUsageDescription` from the
[setup](#ios).

```ts
import {
  requestPermissions, writeWorkout, writeSleepSession, writeSample, deleteRecords,
} from '@sosweetham/tauri-plugin-health-api';

const { write } = await requestPermissions({
  read: ['steps'],
  write: ['workouts', 'activeCalories', 'distance'],
});
// `write` lists what the user allowed. It is exact on both platforms.

const { records } = await writeWorkout({
  activityType: 'running',
  start, end,
  calories: 340,         // needs write access to activeCalories
  distanceMeters: 5600,  // needs write access to distance
});

await writeSleepSession({
  start: bedtime, end: wakeUp,
  stages: [
    { stage: 'light', start: bedtime, end: bedtime + 40 * 60_000 },
    { stage: 'deep', start: bedtime + 40 * 60_000, end: wakeUp },
  ],
});

await writeSample({ metric: 'steps', value: 1200, start, end });
await writeSample({ metric: 'heartRate', value: 62, start: Date.now() });

// Undo the workout, with its calories and distance:
await deleteRecords({ records });
```

`writeSamples` saves up to 1000 values in one go, all of them or none. Values
use the unit from the [metrics table](#metrics).

- Pass `recordingMethod: 'manual'` for something the user typed in. iOS keeps
  only that one and reads the others back as `unknown`.
- `heartRateVariability` needs a `measure`. HealthKit stores `sdnn`, Health
  Connect stores `rmssd`, and the other one is rejected.
- `mindfulness` has no `value`, only `start` and `end`.
- Health Connect stores heart rate as whole beats, does not accept records
  that start in the future, and has no cross training: that becomes `other`.
- HealthKit has no sleep session. Every stage is saved as a sample, so the
  session reads back from the first stage to the last. `outOfBed` becomes
  `awake`, and before iOS 16 every sleep stage becomes `asleep`.
- HealthKit files the distance of a ride or a swim under cycling or swimming.
  It shows up in the workout, not in the `distance` metric, which is walking
  and running.
- Neither platform lets an app change or delete the records of another app.

### Which record is this?

Sleep sessions, workouts and heart-rate samples say where they came from, so
you can drop duplicates when a watch, a phone and a third-party app all write
the same thing:

| Field | iOS | Android |
| --- | --- | --- |
| `id` | `HKSample.uuid` | `metadata.id` |
| `source` | app or device name | package |
| `sourceId` | bundle id | package |
| `device` | `name`, `manufacturer`, `model` | `manufacturer`, `model`, `kind` |
| `recordingMethod` | `manual` or `unknown` | `manual`, `automatic`, `activelyRecorded` or `unknown` |

An iOS sleep session is put together from many samples. Its `id` is the first
sample's, and every stage has its own. On Android a heart-rate record holds a
series of samples, and those share one `id`.

## Platform contract — read these

- **iOS cannot report read-permission grants.** HealthKit hides read
  denials by design: `requestPermissions`/`checkPermissions` return
  `state: 'unknown'` on iOS and a denied metric just returns empty data.
  Treat "no data" as possibly-denied and offer `openSettings()`. Android
  returns the real grant set (`state: 'exact'`), and after two refusals it no
  longer shows its screen, so offer `openSettings()` there too. On Android 13
  and lower without Health Connect, `openSettings()` opens its store page.
- **Health Connect history window**: by default an app can only read data
  from up to 30 days before its **first** permission grant. Older data is left
  out without an error. Ask for
  [`history`](#older-data-and-reading-in-the-background) to lift this.
- **iOS asks about reading and writing together.** HealthKit keeps one answer
  per type of data. When you ask to write something your app already reads, or
  the other way round, the sheet shows both questions again and the user has to
  answer both. If you know you need both, ask in one call.
- **Sleep sessions on iOS are reconstructed** (HealthKit has no session
  object): samples are grouped per source and split on >60-minute gaps,
  which may differ slightly from the Health app's own grouping. Android
  returns Health Connect's native sessions.
- **`totalCalories` on iOS** = active + basal energy summed; basal data is
  sparse without an Apple Watch.
- **Workout `activityType`** is a curated cross-platform union (~20 names,
  `'other'` fallback); the platform-native enum value is always present as
  `rawActivityType`.
- Heart-rate aggregates are integer bpm on Android, fractional on iOS.
- **HRV is method-specific**: SDNN on iOS vs RMSSD on Android (see the
  banner up top) — baseline-relative comparisons only, never
  cross-platform.
- **Buckets computed by the plugin**: Health Connect has no aggregate for HRV,
  oxygen saturation, respiratory rate and mindfulness. The plugin reads the
  raw records and buckets them itself.
- **Android only adds up trusted sources.** Totals of steps, distance, active
  calories, flights and exercise time only count apps on Health Connect's
  priority list, also when you name the app in `sources`. An app gets on the
  list when the user allows it to write that data, and can be moved under
  Health Connect > Data sources and priority.
- **Day buckets on Android count from `start`**, on iOS they begin at
  midnight. Pass local midnight as `start` to get calendar days on both.
- **Records at the edge of the range**: iOS returns sleep, workouts and heart
  rate that overlap the range, Android the sleep and the workouts that start
  inside it. A
  night starts the day before it ends, so ask for sleep from the evening
  before. From midnight, iOS cuts off the first stages and Android leaves the
  night out.
- **Long lists of workouts on Android**: `queryWorkouts` returns all of them,
  but only the last 100 of the range have `calories` and `distanceMeters`,
  because each one takes a request of its own. `queryWorkoutDetail` has the
  numbers of the older ones.
- **`distance` on iOS** is walking and running only. Android counts everything
  that was recorded, bike rides included.
- **`exerciseTime` is not the same number on both platforms.** iOS counts
  Apple's exercise minutes, Android adds up the recorded exercise sessions
  without their pauses.
- **`mindfulness` on Android** needs a Health Connect version that supports
  mindfulness sessions. Without it, `queryAggregated` rejects and
  `requestPermissions` leaves the metric out of `granted`.

## Wire types are generated — single source of truth

Every type that crosses a language boundary (TypeScript ⇄ Rust ⇄
Kotlin/Swift) is defined once, in `src/models.rs`, and generated into the
other three languages with [typeshare]:

| Output | Consumed by |
| --- | --- |
| `guest-js/bindings.ts` | the published JS API (`guest-js/index.ts` re-exports it) |
| `ios/Sources/HealthTypes.generated.swift` | Swift plugin (`Codable`, resolved via Tauri's `Encodable` overload) |
| `android/src/main/java/HealthTypes.generated.kt` | Kotlin plugin (serialized through `WireJson`, which maps the generated enums' wire names onto Tauri's Jackson bridge) |

To change or add a wire type:

```bash
cargo install typeshare-cli   # once (or brew install typeshare)
# edit src/models.rs, then:
pnpm generate-types
```

Never edit the generated files by hand. Vocabulary fields are real enums
(`Metric`, `SleepStage`, `ActivityType`, `HealthUnit`, …), so adding a
variant in `models.rs` surfaces as a compile error in the Kotlin/Swift
`when`/`switch` mappings until both platforms handle it.

[typeshare]: https://github.com/1Password/typeshare

## Example app

`examples/tauri-app` is a small Svelte 5 app with tabs for activity, heart,
sleep and workouts, and one for the rest: weeks, sources, rings and a live list
of what changed. Under "Access" you pick what it may read, and "Fill with
sample data" writes a made-up month so there is something to see.

```bash
cd examples/tauri-app
pnpm install
pnpm tauri dev                       # desktop: validates the unsupported path
pnpm tauri ios init                  # then apply the iOS setup above
pnpm tauri ios dev "iPhone 17 Pro"   # boot the simulator first
pnpm tauri android init
pnpm tauri android dev               # use an API 34+ emulator (HC built in)
```
