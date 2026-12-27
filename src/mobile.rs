use serde::{de::DeserializeOwned, Serialize};
use tauri::{
    ipc::Channel,
    plugin::{PluginApi, PluginHandle},
    AppHandle, Runtime,
};

use crate::models::*;

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_health);

/// Initializes the Kotlin or Swift plugin classes registered by the host app.
pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> crate::Result<Health<R>> {
    #[cfg(target_os = "android")]
    let handle = api.register_android_plugin("app.tauri.health", "HealthPlugin")?;
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_health)?;
    Ok(Health(handle))
}

#[cfg(all(feature = "background", not(target_os = "ios")))]
const NO_WAKE_UPS: &str =
    "Health Connect cannot wake an app, schedule your own work and read the changes there";

#[derive(Serialize)]
struct StartWatching {
    options: WatchOptions,
    channel: Channel,
}

/// Access to the health APIs on mobile.
pub struct Health<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> Health<R> {
    // Method names are camelCase to match the @objc / @Command methods on
    // the Swift / Kotlin sides.

    pub fn is_available(&self) -> crate::Result<Availability> {
        self.0
            .run_mobile_plugin("isAvailable", ())
            .map_err(Into::into)
    }

    pub fn request_permissions(
        &self,
        options: impl Into<PermissionsRequest>,
    ) -> crate::Result<PermissionsResponse> {
        let options = options.into();
        options.validate()?;
        self.0
            .run_mobile_plugin("requestPermissions", options)
            .map_err(Into::into)
    }

    pub fn check_permissions(&self) -> crate::Result<PermissionsResponse> {
        self.0
            .run_mobile_plugin("checkPermissions", ())
            .map_err(Into::into)
    }
    #[cfg(feature = "aggregated")]
    pub fn query_aggregated(
        &self,
        options: impl Into<AggregatedQuery>,
    ) -> crate::Result<QueryAggregatedResponse> {
        let options = options.into();
        options.validate()?;
        self.0
            .run_mobile_plugin("queryAggregated", options)
            .map_err(Into::into)
    }
    #[cfg(feature = "aggregated")]
    pub fn query_samples(&self, options: SamplesQuery) -> crate::Result<QuerySamplesResponse> {
        options.validate()?;
        self.0
            .run_mobile_plugin("querySamples", options)
            .map_err(Into::into)
    }
    #[cfg(feature = "sleep")]
    pub fn query_sleep(
        &self,
        options: impl Into<RecordsQuery>,
    ) -> crate::Result<QuerySleepResponse> {
        self.0
            .run_mobile_plugin("querySleep", options.into())
            .map_err(Into::into)
    }
    #[cfg(feature = "workouts")]
    pub fn query_workouts(
        &self,
        options: impl Into<RecordsQuery>,
    ) -> crate::Result<QueryWorkoutsResponse> {
        self.0
            .run_mobile_plugin("queryWorkouts", options.into())
            .map_err(Into::into)
    }
    #[cfg(feature = "workouts")]
    pub fn query_workout_detail(
        &self,
        options: QueryWorkoutDetailOptions,
    ) -> crate::Result<WorkoutDetail> {
        self.0
            .run_mobile_plugin("queryWorkoutDetail", options)
            .map_err(Into::into)
    }
    #[cfg(feature = "heart-rate")]
    pub fn query_heart_rate_samples(
        &self,
        options: impl Into<HeartRateSamplesQuery>,
    ) -> crate::Result<QueryHeartRateSamplesResponse> {
        self.0
            .run_mobile_plugin("queryHeartRateSamples", options.into())
            .map_err(Into::into)
    }
    /// iOS only: Health Connect has nothing like the activity rings.
    #[cfg(feature = "activity-summary")]
    pub fn query_activity_summary(
        &self,
        options: QueryRangeOptions,
    ) -> crate::Result<QueryActivitySummaryResponse> {
        #[cfg(target_os = "ios")]
        return self
            .0
            .run_mobile_plugin("queryActivitySummary", options)
            .map_err(Into::into);
        #[cfg(not(target_os = "ios"))]
        {
            let _ = options;
            Err(crate::Error::Unsupported(
                "activity rings only exist in HealthKit (iOS)",
            ))
        }
    }

    #[cfg(feature = "write-workouts")]
    pub fn write_workout(&self, options: WriteWorkoutOptions) -> crate::Result<WriteResponse> {
        options.validate()?;
        self.0
            .run_mobile_plugin("writeWorkout", options)
            .map_err(Into::into)
    }

    #[cfg(feature = "write-sleep")]
    pub fn write_sleep_session(&self, options: WriteSleepSessionOptions) -> crate::Result<WriteResponse> {
        options.validate()?;
        self.0
            .run_mobile_plugin("writeSleepSession", options)
            .map_err(Into::into)
    }

    #[cfg(feature = "write")]
    pub fn write_samples(&self, options: WriteSamplesOptions) -> crate::Result<WriteResponse> {
        options.validate()?;
        self.0
            .run_mobile_plugin("writeSamples", options)
            .map_err(Into::into)
    }

    #[cfg(feature = "write")]
    pub fn delete_records(&self, options: DeleteRecordsOptions) -> crate::Result<()> {
        options.validate()?;
        self.0
            .run_mobile_plugin("deleteRecords", options)
            .map_err(Into::into)
    }

    pub fn get_sync_token(
        &self,
        options: GetSyncTokenOptions,
    ) -> crate::Result<GetSyncTokenResponse> {
        options.validate()?;
        self.0
            .run_mobile_plugin("getSyncToken", options)
            .map_err(Into::into)
    }

    pub fn get_changes(&self, options: GetChangesOptions) -> crate::Result<GetChangesResponse> {
        self.0
            .run_mobile_plugin("getChanges", options)
            .map_err(Into::into)
    }

    /// Calls `on_change` when records of the metrics may have been added,
    /// edited or deleted. iOS also calls it once right away.
    pub fn start_watching(
        &self,
        options: WatchOptions,
        on_change: impl Fn(HealthDataChanged) + Send + Sync + 'static,
    ) -> crate::Result<WatchRef> {
        options.validate()?;
        let channel = Channel::new(move |event| {
            on_change(event.deserialize()?);
            Ok(())
        });
        let watch = WatchRef { id: channel.id() };
        self.0
            .run_mobile_plugin::<()>("startWatching", StartWatching { options, channel })?;
        Ok(watch)
    }

    pub fn stop_watching(&self, watch: WatchRef) -> crate::Result<()> {
        self.0
            .run_mobile_plugin("stopWatching", watch)
            .map_err(Into::into)
    }

    /// iOS only: Health Connect cannot wake an app.
    #[cfg(feature = "background")]
    pub fn enable_background_delivery(
        &self,
        options: BackgroundDeliveryOptions,
    ) -> crate::Result<()> {
        options.validate()?;
        #[cfg(target_os = "ios")]
        return self
            .0
            .run_mobile_plugin("enableBackgroundDelivery", options)
            .map_err(Into::into);
        #[cfg(not(target_os = "ios"))]
        Err(crate::Error::Unsupported(NO_WAKE_UPS))
    }

    #[cfg(feature = "background")]
    pub fn disable_background_delivery(&self) -> crate::Result<()> {
        #[cfg(target_os = "ios")]
        return self
            .0
            .run_mobile_plugin("disableBackgroundDelivery", ())
            .map_err(Into::into);
        #[cfg(not(target_os = "ios"))]
        Err(crate::Error::Unsupported(NO_WAKE_UPS))
    }

    pub fn list_sources(&self, options: ListSourcesOptions) -> crate::Result<ListSourcesResponse> {
        self.0
            .run_mobile_plugin("listSources", options)
            .map_err(Into::into)
    }

    pub fn open_settings(&self) -> crate::Result<()> {
        self.0
            .run_mobile_plugin("openSettings", ())
            .map_err(Into::into)
    }
}
