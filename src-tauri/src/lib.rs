mod config;
mod providers;
mod tray_icon;
mod types;
pub(crate) mod widget;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use providers::fetch_all_providers;
use tauri::async_runtime::JoinHandle;
use tauri::{Emitter, Manager};
use types::{AllUsageData, AppConfig, TaskbarWidgetPosition};

pub(crate) struct AppState {
    config: Mutex<AppConfig>,
    refresh_task: Mutex<Option<JoinHandle<()>>>,
    refresh_interval: Mutex<Option<u64>>,
    pub(crate) last_focus_loss_at: Mutex<Option<Instant>>,
}

#[derive(Debug, PartialEq, Eq)]
enum RefreshAction {
    Keep,
    Stop,
    Restart(u64),
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TrayClickAction {
    Show,
    Hide,
    KeepHidden,
}

pub(crate) const TRAY_FOCUS_LOSS_GRACE_PERIOD: Duration = Duration::from_millis(250);

fn next_refresh_action(current_interval: Option<u64>, new_interval: u64) -> RefreshAction {
    match (current_interval, new_interval) {
        (Some(current), interval) if interval == current => RefreshAction::Keep,
        (Some(_), 0) => RefreshAction::Stop,
        (Some(_), interval) => RefreshAction::Restart(interval),
        (None, 0) => RefreshAction::Keep,
        (None, interval) => RefreshAction::Restart(interval),
    }
}

pub(crate) fn next_tray_click_action(
    is_visible: bool,
    lost_focus_just_now: bool,
) -> TrayClickAction {
    match (is_visible, lost_focus_just_now) {
        (true, _) => TrayClickAction::Hide,
        (false, true) => TrayClickAction::KeepHidden,
        (false, false) => TrayClickAction::Show,
    }
}

pub(crate) fn focus_loss_was_recent(last_focus_loss_at: Option<Instant>) -> bool {
    last_focus_loss_at
        .map(|timestamp| timestamp.elapsed() <= TRAY_FOCUS_LOSS_GRACE_PERIOD)
        .unwrap_or(false)
}

fn build_usage_data(updated_at: String, providers: Vec<types::UsageInfo>) -> AllUsageData {
    AllUsageData { updated_at, providers }
}

async fn collect_usage_data(config: &AppConfig) -> AllUsageData {
    let providers = fetch_all_providers(&config.enabled_providers, &config.provider_auth).await;
    build_usage_data(chrono::Utc::now().to_rfc3339(), providers)
}

pub(crate) async fn broadcast_usage(app: &tauri::AppHandle, config: &AppConfig) -> Result<AllUsageData, String> {
    let data = collect_usage_data(config).await;
    tray_icon::update_tray_icon(app, &data.providers, &data.updated_at);
    app.emit("usage-updated", data.clone())
        .map_err(|error| error.to_string())?;
    Ok(data)
}

fn sync_refresh_task(app: &tauri::AppHandle, interval_secs: u64) {
    let state = app.state::<AppState>();
    let current_interval = state.refresh_interval.lock().ok().and_then(|interval| *interval);
    let action = next_refresh_action(current_interval, interval_secs);

    if matches!(action, RefreshAction::Stop | RefreshAction::Restart(_)) {
        if let Ok(mut task) = state.refresh_task.lock() {
            if let Some(handle) = task.take() {
                handle.abort();
            }
        }
    }

    match action {
        RefreshAction::Keep => {}
        RefreshAction::Stop => {
            if let Ok(mut interval) = state.refresh_interval.lock() {
                *interval = None;
            }
        }
        RefreshAction::Restart(interval_secs) => {
            let app_handle = app.clone();
            let handle = tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(interval_secs)).await;
                    let config = match app_handle.state::<AppState>().config.lock() {
                        Ok(config) => config.clone(),
                        Err(_) => continue,
                    };

                    let _ = broadcast_usage(&app_handle, &config).await;
                }
            });

            if let Ok(mut task) = state.refresh_task.lock() {
                *task = Some(handle);
            }
            if let Ok(mut interval) = state.refresh_interval.lock() {
                *interval = Some(interval_secs);
            }
        }
    }
}

#[tauri::command]
async fn fetch_all_usage(state: tauri::State<'_, AppState>) -> Result<AllUsageData, String> {
    let config = state.config.lock().map_err(|error| error.to_string())?.clone();
    Ok(collect_usage_data(&config).await)
}

#[tauri::command]
async fn get_config(state: tauri::State<'_, AppState>) -> Result<AppConfig, String> {
    let cfg = state.config.lock().map_err(|error| error.to_string())?;
    Ok(cfg.clone())
}

#[tauri::command]
async fn update_config(
    state: tauri::State<'_, AppState>,
    config: AppConfig,
    app: tauri::AppHandle,
) -> Result<(), String> {
    config::save_config(&config).map_err(|error| error.to_string())?;

    {
        let mut current = state.config.lock().map_err(|error| error.to_string())?;
        *current = config.clone();
    }

    let _ = crate::widget::sync_widget(&app, &config);
    sync_refresh_task(&app, config.refresh_interval);
    let _ = app.emit("config-updated", config.clone());
    broadcast_usage(&app, &config).await?;
    Ok(())
}

#[tauri::command]
async fn save_taskbar_widget_position(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    position: TaskbarWidgetPosition,
) -> Result<(), String> {
    let next_config = {
        let mut config = state.config.lock().map_err(|error| error.to_string())?;
        if config.taskbar_widget_position == Some(position) {
            return Ok(());
        }
        config.taskbar_widget_position = Some(position);
        config.clone()
    };

    config::save_config(&next_config).map_err(|error| error.to_string())?;
    let _ = app.emit("config-updated", next_config);

    Ok(())
}

#[tauri::command]
async fn refresh_providers(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let config = state.config.lock().map_err(|error| error.to_string())?.clone();
    broadcast_usage(&app, &config).await?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_config = config::load_config();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            config: Mutex::new(initial_config.clone()),
            refresh_task: Mutex::new(None),
            refresh_interval: Mutex::new(None),
            last_focus_loss_at: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            fetch_all_usage,
            get_config,
            update_config,
            refresh_providers,
            save_taskbar_widget_position,
        ])
        .setup(move |app| {
            let window = app.get_webview_window("main").unwrap();
            window.minimize().map_err(|error| error.to_string())?;
            window
                .set_decorations(false)
                .map_err(|error| error.to_string())?;
            window
                .set_size(tauri::Size::Physical(tauri::PhysicalSize::new(380, 520)))
                .map_err(|error| error.to_string())?;
            window
                .set_resizable(false)
                .map_err(|error| error.to_string())?;
            window
                .set_always_on_top(true)
                .map_err(|error| error.to_string())?;
            window
                .set_skip_taskbar(false)
                .map_err(|error| error.to_string())?;

            let _ = crate::widget::sync_widget(app.handle(), &initial_config);
            tray_icon::create_tray(app.handle());
            sync_refresh_task(app.handle(), initial_config.refresh_interval);

            let app_handle = app.handle().clone();
            let config = initial_config.clone();
            tauri::async_runtime::spawn(async move {
                let _ = broadcast_usage(&app_handle, &config).await;
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.minimize();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running codexbar application");
}

#[cfg(test)]
mod tests {
    use super::{next_refresh_action, next_tray_click_action, RefreshAction, TrayClickAction};
    use serde_json::Value;

    fn default_capability_json() -> Value {
        serde_json::from_str(include_str!("../capabilities/default.json"))
            .expect("default capability json should be valid")
    }

    #[test]
    fn next_refresh_action_stops_background_task_for_manual_mode() {
        let action = next_refresh_action(Some(300), 0);

        assert_eq!(action, RefreshAction::Stop);
    }

    #[test]
    fn next_refresh_action_restarts_background_task_when_interval_changes() {
        let action = next_refresh_action(Some(300), 60);

        assert_eq!(action, RefreshAction::Restart(60));
    }

    #[test]
    fn next_refresh_action_keeps_existing_task_when_interval_is_unchanged() {
        let action = next_refresh_action(Some(300), 300);

        assert_eq!(action, RefreshAction::Keep);
    }

    #[test]
    fn tray_click_hides_visible_window() {
        let action = next_tray_click_action(true, false);

        assert_eq!(action, TrayClickAction::Hide);
    }

    #[test]
    fn tray_click_keeps_window_hidden_when_focus_loss_was_just_triggered_by_tray() {
        let action = next_tray_click_action(false, true);

        assert_eq!(action, TrayClickAction::KeepHidden);
    }

    #[test]
    fn tray_click_shows_hidden_window_without_recent_focus_loss() {
        let action = next_tray_click_action(false, false);

        assert_eq!(action, TrayClickAction::Show);
    }

    #[test]
    fn default_capability_grants_taskbar_widget_drag_related_permissions() {
        let capability = default_capability_json();
        let windows = capability["windows"]
            .as_array()
            .expect("windows should be an array");
        let permissions = capability["permissions"]
            .as_array()
            .expect("permissions should be an array");

        let has_taskbar_widget = windows
            .iter()
            .any(|window| window.as_str() == Some("taskbar-widget"));
        let has_outer_position = permissions
            .iter()
            .any(|permission| permission.as_str() == Some("core:window:allow-outer-position"));
        let has_set_position = permissions
            .iter()
            .any(|permission| permission.as_str() == Some("core:window:allow-set-position"));

        assert!(
            has_taskbar_widget,
            "default capability should include taskbar-widget window"
        );
        assert!(
            has_outer_position,
            "default capability should include core:window:allow-outer-position permission"
        );
        assert!(
            has_set_position,
            "default capability should include core:window:allow-set-position permission"
        );
    }
}
