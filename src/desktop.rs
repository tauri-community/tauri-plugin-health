use serde::de::DeserializeOwned;
use tauri::{plugin::PluginApi, AppHandle, Runtime};

use crate::models::*;
use crate::Error;

const UNSUPPORTED: &str = "health data is only available on iOS and Android";

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<Health<R>> {
    Ok(Health(std::marker::PhantomData))
}

/// Desktop stub — HealthKit does not exist on macOS and there is no
/// desktop equivalent of Health Connect, so every command rejects with
/// `Unsupported` except `is_available`, which reports gracefully.
// fn() -> R keeps Health Send+Sync regardless of R's auto-traits.
pub struct Health<R: Runtime>(std::marker::PhantomData<fn() -> R>);

impl<R: Runtime> Health<R> {
    pub fn is_available(&self) -> crate::Result<Availability> {
        Ok(Availability {
            available: false,
            platform: HealthPlatform::Unsupported,
            reason: Some(AvailabilityReason::UnsupportedPlatform),
        })
    }

    pub fn request_permissions(
        &self,
        options: impl Into<PermissionsRequest>,
    ) -> crate::Result<PermissionsResponse> {
        options.into().validate()?;
        Err(Error::Unsupported(UNSUPPORTED))
    }

    pub fn check_permissions(&self) -> crate::Result<PermissionsResponse> {
        Err(Error::Unsupported(UNSUPPORTED))
    }
    #[cfg(feature = "aggregated")]
    pub fn query_aggregated(
        &self,
        options: impl Into<AggregatedQuery>,
    ) -> crate::Result<QueryAggregatedResponse> {
        options.into().validate()?;
        Err(Error::Unsupported(UNSUPPORTED))
    }
    #[cfg(feature = "aggregated")]
    pub fn query_samples(&self, options: SamplesQuery) -> crate::Result<QuerySamplesResponse> {
        options.validate()?;
        Err(Error::Unsupported(UNSUPPORTED))
    }
    #[cfg(feature = "sleep")]
    pub fn query_sleep(
        &self,
        _options: impl Into<RecordsQuery>,
    ) -> crate::Result<QuerySleepResponse> {
        Err(Error::Unsupported(UNSUPPORTED))
    }
    #[cfg(feature = "workouts")]
    pub fn query_workouts(
        &self,
        _options: impl Into<RecordsQuery>,
    ) -> crate::Result<QueryWorkoutsResponse> {
        Err(Error::Unsupported(UNSUPPORTED))
    }
    #[cfg(feature = "workouts")]
    pub fn query_workout_detail(
        &self,
        _options: QueryWorkoutDetailOptions,
    ) -> crate::Result<WorkoutDetail> {
        Err(Error::Unsupported(UNSUPPORTED))
    }
    #[cfg(feature = "heart-rate")]
    pub fn query_heart_rate_samples(
        &self,
        _options: impl Into<HeartRateSamplesQuery>,
    ) -> crate::Result<QueryHeartRateSamplesResponse> {
        Err(Error::Unsupported(UNSUPPORTED))
    }
    #[cfg(feature = "activity-summary")]
    pub fn query_activity_summary(
        &self,
        _options: QueryRangeOptions,
    ) -> crate::Result<QueryActivitySummaryResponse> {
        Err(Error::Unsupported(UNSUPPORTED))
    }

    #[cfg(feature = "write-workouts")]
    pub fn write_workout(&self, options: WriteWorkoutOptions) -> crate::Result<WriteResponse> {
        options.validate()?;
        Err(Error::Unsupported(UNSUPPORTED))
    }

    #[cfg(feature = "write-sleep")]
    pub fn write_sleep_session(&self, options: WriteSleepSessionOptions) -> crate::Result<WriteResponse> {
        options.validate()?;
        Err(Error::Unsupported(UNSUPPORTED))
    }

    #[cfg(feature = "write")]
    pub fn write_samples(&self, options: WriteSamplesOptions) -> crate::Result<WriteResponse> {
        options.validate()?;
        Err(Error::Unsupported(UNSUPPORTED))
    }

    #[cfg(feature = "write")]
    pub fn delete_records(&self, options: DeleteRecordsOptions) -> crate::Result<()> {
        options.validate()?;
        Err(Error::Unsupported(UNSUPPORTED))
    }

    pub fn get_sync_token(
        &self,
        options: GetSyncTokenOptions,
    ) -> crate::Result<GetSyncTokenResponse> {
        options.validate()?;
        Err(Error::Unsupported(UNSUPPORTED))
    }

    pub fn get_changes(&self, _options: GetChangesOptions) -> crate::Result<GetChangesResponse> {
        Err(Error::Unsupported(UNSUPPORTED))
    }

    pub fn start_watching(
        &self,
        options: WatchOptions,
        _on_change: impl Fn(HealthDataChanged) + Send + Sync + 'static,
    ) -> crate::Result<WatchRef> {
        options.validate()?;
        Err(Error::Unsupported(UNSUPPORTED))
    }

    pub fn stop_watching(&self, _watch: WatchRef) -> crate::Result<()> {
        Err(Error::Unsupported(UNSUPPORTED))
    }

    #[cfg(feature = "background")]
    pub fn enable_background_delivery(
        &self,
        options: BackgroundDeliveryOptions,
    ) -> crate::Result<()> {
        options.validate()?;
        Err(Error::Unsupported(UNSUPPORTED))
    }

    #[cfg(feature = "background")]
    pub fn disable_background_delivery(&self) -> crate::Result<()> {
        Err(Error::Unsupported(UNSUPPORTED))
    }

    pub fn list_sources(&self, _options: ListSourcesOptions) -> crate::Result<ListSourcesResponse> {
        Err(Error::Unsupported(UNSUPPORTED))
    }

    pub fn open_settings(&self) -> crate::Result<()> {
        Err(Error::Unsupported(UNSUPPORTED))
    }
}
