//! Health data for Tauri 2 apps. Read-only unless you turn on the `write-*`
//! Cargo features.
//!
//! - **iOS**: Apple HealthKit (`HKHealthStore`). Requires the consumer app
//!   to carry the `com.apple.developer.healthkit` entitlement and an
//!   `NSHealthShareUsageDescription` Info.plist string.
//! - **Android**: Health Connect (`androidx.health.connect`) — Google Fit's
//!   replacement, built into Android 14+. Requires
//!   `bundle.android.minSdkVersion: 26`.
//! - **Desktop**: every command rejects with `Unsupported`;
//!   `is_available` reports `{ available: false, platform: "unsupported" }`.

use tauri::{
    plugin::{Builder, TauriPlugin},
    webview::PageLoadEvent,
    Manager, Runtime,
};

pub use models::*;

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

mod commands;
mod error;
mod models;

pub use error::{Error, Result};

#[cfg(desktop)]
use desktop::Health;
#[cfg(mobile)]
use mobile::Health;

/// Extensions to [`tauri::App`], [`tauri::AppHandle`] and [`tauri::Window`] to access the health APIs.
pub trait HealthExt<R: Runtime> {
    fn health(&self) -> &Health<R>;
}

impl<R: Runtime, T: Manager<R>> crate::HealthExt<R> for T {
    fn health(&self) -> &Health<R> {
        self.state::<Health<R>>().inner()
    }
}

/// Initializes the plugin. Call this from your Tauri app's `lib.rs`:
///
/// ```ignore
/// .plugin(tauri_plugin_health::init())
/// ```
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("health")
        .invoke_handler(tauri::generate_handler![
            commands::is_available,
            commands::request_permissions,
            commands::check_permissions,
            commands::open_settings,
            commands::list_sources,
            commands::get_sync_token,
            commands::get_changes,
            commands::start_watching,
            commands::stop_watching,
            #[cfg(feature = "background")]
            commands::enable_background_delivery,
            #[cfg(feature = "background")]
            commands::disable_background_delivery,
            #[cfg(feature = "aggregated")]
            commands::query_aggregated,
            #[cfg(feature = "aggregated")]
            commands::query_samples,
            #[cfg(feature = "sleep")]
            commands::query_sleep,
            #[cfg(feature = "workouts")]
            commands::query_workouts,
            #[cfg(feature = "workouts")]
            commands::query_workout_detail,
            #[cfg(feature = "heart-rate")]
            commands::query_heart_rate_samples,
            #[cfg(feature = "activity-summary")]
            commands::query_activity_summary,
            #[cfg(feature = "write-workouts")]
            commands::write_workout,
            #[cfg(feature = "write-sleep")]
            commands::write_sleep_session,
            #[cfg(feature = "write")]
            commands::write_samples,
            #[cfg(feature = "write")]
            commands::delete_records,
        ])
        .setup(|app, api| {
            #[cfg(mobile)]
            let health = mobile::init(app, api)?;
            #[cfg(desktop)]
            let health = desktop::init(app, api)?;
            app.manage(health);
            app.manage(commands::PageWatches::default());
            Ok(())
        })
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started {
                commands::drop_page_watches(webview);
            }
        })
        .build()
}
