use std::collections::HashMap;
use std::sync::Mutex;

use tauri::{command, ipc::Channel, AppHandle, Manager, Runtime, Webview};

use crate::models::*;
use crate::Error;
use crate::HealthExt;
use crate::Result;

/// For calls that can leave a permission screen open. Each one holds its thread
/// until the user answers, and there are only as many async threads as cores.
async fn waiting_for_the_user<T: Send + 'static>(
    call: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(call)
        .await
        .map_err(|e| Error::Io(std::io::Error::other(e)))?
}

#[command]
pub(crate) async fn is_available<R: Runtime>(app: AppHandle<R>) -> Result<Availability> {
    app.health().is_available()
}

#[command]
pub(crate) async fn request_permissions<R: Runtime>(
    app: AppHandle<R>,
    options: PermissionsRequest,
) -> Result<PermissionsResponse> {
    waiting_for_the_user(move || app.health().request_permissions(options)).await
}

#[command]
pub(crate) async fn check_permissions<R: Runtime>(
    app: AppHandle<R>,
) -> Result<PermissionsResponse> {
    app.health().check_permissions()
}

#[cfg(feature = "aggregated")]
#[command]
pub(crate) async fn query_aggregated<R: Runtime>(
    app: AppHandle<R>,
    options: AggregatedQuery,
) -> Result<QueryAggregatedResponse> {
    app.health().query_aggregated(options)
}

#[cfg(feature = "aggregated")]
#[command]
pub(crate) async fn query_samples<R: Runtime>(
    app: AppHandle<R>,
    options: SamplesQuery,
) -> Result<QuerySamplesResponse> {
    app.health().query_samples(options)
}

#[cfg(feature = "sleep")]
#[command]
pub(crate) async fn query_sleep<R: Runtime>(
    app: AppHandle<R>,
    options: RecordsQuery,
) -> Result<QuerySleepResponse> {
    app.health().query_sleep(options)
}

#[cfg(feature = "workouts")]
#[command]
pub(crate) async fn query_workouts<R: Runtime>(
    app: AppHandle<R>,
    options: RecordsQuery,
) -> Result<QueryWorkoutsResponse> {
    app.health().query_workouts(options)
}

#[cfg(feature = "workouts")]
#[command]
pub(crate) async fn query_workout_detail<R: Runtime>(
    app: AppHandle<R>,
    options: QueryWorkoutDetailOptions,
) -> Result<WorkoutDetail> {
    waiting_for_the_user(move || app.health().query_workout_detail(options)).await
}

#[cfg(feature = "heart-rate")]
#[command]
pub(crate) async fn query_heart_rate_samples<R: Runtime>(
    app: AppHandle<R>,
    options: HeartRateSamplesQuery,
) -> Result<QueryHeartRateSamplesResponse> {
    app.health().query_heart_rate_samples(options)
}

#[cfg(feature = "activity-summary")]
#[command]
pub(crate) async fn query_activity_summary<R: Runtime>(
    app: AppHandle<R>,
    options: QueryRangeOptions,
) -> Result<QueryActivitySummaryResponse> {
    app.health().query_activity_summary(options)
}

#[cfg(feature = "write-workouts")]
#[command]
pub(crate) async fn write_workout<R: Runtime>(
    app: AppHandle<R>,
    options: WriteWorkoutOptions,
) -> Result<WriteResponse> {
    app.health().write_workout(options)
}

#[cfg(feature = "write-sleep")]
#[command]
pub(crate) async fn write_sleep_session<R: Runtime>(
    app: AppHandle<R>,
    options: WriteSleepSessionOptions,
) -> Result<WriteResponse> {
    app.health().write_sleep_session(options)
}

#[cfg(feature = "write")]
#[command]
pub(crate) async fn write_samples<R: Runtime>(
    app: AppHandle<R>,
    options: WriteSamplesOptions,
) -> Result<WriteResponse> {
    app.health().write_samples(options)
}

#[cfg(feature = "write")]
#[command]
pub(crate) async fn delete_records<R: Runtime>(
    app: AppHandle<R>,
    options: DeleteRecordsOptions,
) -> Result<()> {
    app.health().delete_records(options)
}

#[command]
pub(crate) async fn get_sync_token<R: Runtime>(
    app: AppHandle<R>,
    options: GetSyncTokenOptions,
) -> Result<GetSyncTokenResponse> {
    app.health().get_sync_token(options)
}

#[command]
pub(crate) async fn get_changes<R: Runtime>(
    app: AppHandle<R>,
    options: GetChangesOptions,
) -> Result<GetChangesResponse> {
    app.health().get_changes(options)
}

/// Watches that a page started, by webview label. A page that reloads cannot
/// stop its own.
#[derive(Default)]
pub(crate) struct PageWatches(Mutex<HashMap<String, Vec<u32>>>);

/// Runs when a webview starts to load a page: nobody listens to the watches
/// of the page before it.
pub(crate) fn drop_page_watches<R: Runtime>(webview: &Webview<R>) {
    let Some(ids) = webview
        .state::<PageWatches>()
        .0
        .lock()
        .unwrap()
        .remove(webview.label())
    else {
        return;
    };
    let app = webview.app_handle().clone();
    // The native side answers on the main thread, which is the one we are on.
    std::thread::spawn(move || {
        for id in ids {
            let _ = app.health().stop_watching(WatchRef { id });
        }
    });
}

#[command]
pub(crate) async fn start_watching<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    options: WatchOptions,
    channel: Channel<HealthDataChanged>,
) -> Result<WatchRef> {
    let watch = app.health().start_watching(options, move |event| {
        let _ = channel.send(event);
    })?;
    app.state::<PageWatches>()
        .0
        .lock()
        .unwrap()
        .entry(webview.label().into())
        .or_default()
        .push(watch.id);
    Ok(watch)
}

#[command]
pub(crate) async fn stop_watching<R: Runtime>(app: AppHandle<R>, options: WatchRef) -> Result<()> {
    for ids in app.state::<PageWatches>().0.lock().unwrap().values_mut() {
        ids.retain(|id| *id != options.id);
    }
    app.health().stop_watching(options)
}

#[cfg(feature = "background")]
#[command]
pub(crate) async fn enable_background_delivery<R: Runtime>(
    app: AppHandle<R>,
    options: BackgroundDeliveryOptions,
) -> Result<()> {
    app.health().enable_background_delivery(options)
}

#[cfg(feature = "background")]
#[command]
pub(crate) async fn disable_background_delivery<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    app.health().disable_background_delivery()
}

#[command]
pub(crate) async fn list_sources<R: Runtime>(
    app: AppHandle<R>,
    options: ListSourcesOptions,
) -> Result<ListSourcesResponse> {
    if options.metric == Metric::ActivitySummary {
        return Err(Error::InvalidArgs(
            "the activity summary has no sources".into(),
        ));
    }
    app.health().list_sources(options)
}

#[command]
pub(crate) async fn open_settings<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    app.health().open_settings()
}
