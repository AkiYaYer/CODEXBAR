use image::{ImageBuffer, Rgba};
use tauri::menu::{CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::{ProgressBarState, ProgressBarStatus};
use tauri::{AppHandle, Emitter, Manager};

use crate::types::{ProviderScope, UsageInfo};
use crate::{focus_loss_was_recent, next_tray_click_action, AppState, TrayClickAction};

const TRAY_ID: &str = "main";

// Menu item IDs
const MENU_SELECT_CODEX: &str = "select_codex";
const MENU_SELECT_ANTIGRAVITY: &str = "select_antigravity";
const MENU_QUIT: &str = "quit";

fn blend_pixel(img: &mut ImageBuffer<Rgba<u8>, Vec<u8>>, px: u32, py: u32, color: Rgba<u8>, alpha: f32) {
    if alpha <= 0.0 { return; }
    let mut current = *img.get_pixel(px, py);
    let src_a = (color[3] as f32 / 255.0) * alpha;
    let dst_a = current[3] as f32 / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    
    if out_a > 0.0 {
        current[0] = ((color[0] as f32 * src_a + current[0] as f32 * dst_a * (1.0 - src_a)) / out_a) as u8;
        current[1] = ((color[1] as f32 * src_a + current[1] as f32 * dst_a * (1.0 - src_a)) / out_a) as u8;
        current[2] = ((color[2] as f32 * src_a + current[2] as f32 * dst_a * (1.0 - src_a)) / out_a) as u8;
        current[3] = (out_a * 255.0) as u8;
        img.put_pixel(px, py, current);
    }
}

fn draw_ring(
    img: &mut ImageBuffer<Rgba<u8>, Vec<u8>>,
    cx: f32,
    cy: f32,
    radius: f32,
    thickness: f32,
    percent: f64,
    bg_color: Rgba<u8>,
    fg_color: Rgba<u8>,
) {
    let half_thick = thickness / 2.0;
    // ensure even 0% doesn't draw a full ring by making it tiny
    let pct = percent.clamp(0.01, 100.0);
    let end_angle = (pct / 100.0 * std::f64::consts::PI * 2.0) as f32;
    
    for py in 0..img.height() {
        for px in 0..img.width() {
            let x = px as f32 + 0.5 - cx;
            let y = py as f32 + 0.5 - cy;
            let dist = (x * x + y * y).sqrt();
            let sdf = (dist - radius).abs() - half_thick;
            
            let alpha = (0.5 - sdf).clamp(0.0, 1.0);
            if alpha > 0.0 {
                let mut angle = y.atan2(x) + std::f32::consts::FRAC_PI_2;
                if angle < 0.0 {
                    angle += std::f32::consts::PI * 2.0;
                }
                
                // Cap rounded ends
                let start_cap_dist = (x * x + (y + radius).powi(2)).sqrt();
                let end_cap_x = radius * (end_angle - std::f32::consts::FRAC_PI_2).cos();
                let end_cap_y = radius * (end_angle - std::f32::consts::FRAC_PI_2).sin();
                let end_cap_dist = ((x - end_cap_x).powi(2) + (y - end_cap_y).powi(2)).sqrt();
                
                let in_fg = angle <= end_angle || start_cap_dist <= half_thick || end_cap_dist <= half_thick;
                let color = if in_fg { fg_color } else { bg_color };
                
                blend_pixel(img, px, py, color, alpha);
            }
        }
    }
}

pub fn generate_tray_icon(session_percent: f64, period_percent: f64) -> Vec<u8> {
    let size = 32u32;
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::new(size, size);

    for pixel in img.pixels_mut() {
        *pixel = Rgba([0, 0, 0, 0]);
    }

    let max_pct = session_percent.max(period_percent);
    let (s_r, s_g, s_b) = if max_pct >= 80.0 {
        (255, 69, 58) // Bright Red
    } else if max_pct >= 60.0 {
        (255, 214, 10) // Yellow
    } else {
        (48, 209, 88) // Green
    };

    let session_color = Rgba([s_r, s_g, s_b, 255]);
    let session_bg = Rgba([s_r / 4, s_g / 4, s_b / 4, 150]);

    // Period color uses a nice cyan/blue
    let (p_r, p_g, p_b) = (10, 132, 255); 
    let period_color = Rgba([p_r, p_g, p_b, 255]);
    let period_bg = Rgba([p_r / 4, p_g / 4, p_b / 4, 150]);

    // Draw Session Ring (Outer)
    draw_ring(&mut img, 16.0, 16.0, 11.0, 4.0, session_percent, session_bg, session_color);
    
    // Draw Period Ring (Inner)
    draw_ring(&mut img, 16.0, 16.0, 6.0, 4.0, period_percent, period_bg, period_color);

    img.into_raw()
}

pub fn collect_tray_percentages(providers: &[UsageInfo]) -> (f64, f64) {
    let mut session = 0.0_f64;
    let mut period = 0.0_f64;

    for provider in providers {
        let tray_percent = provider.tray_percent.unwrap_or(provider.usage_percent);
        match provider.scope {
            ProviderScope::Session => {
                session = session.max(tray_percent);
            }
            ProviderScope::Period => {
                period = period.max(tray_percent);
            }
        }
    }

    (session, period)
}

fn tooltip_text(updated_at: &str, session_percent: f64, period_percent: f64) -> String {
    format!(
        "CodexBar - 会话 {:.0}% / 周期 {:.0}%\n更新于 {}",
        session_percent, period_percent, updated_at
    )
}

/// Format the window title based on the selected provider's usage.
fn format_taskbar_title(providers: &[UsageInfo], taskbar_provider: &str) -> String {
    let provider = providers.iter().find(|p| p.provider == taskbar_provider);

    match provider {
        Some(info) if info.provider == "codex" => {
            if let Some(details) = &info.details {
                let parts: Vec<String> = details
                    .windows
                    .iter()
                    .map(|w| format!("{}:{:.0}%", w.label, w.used_percent))
                    .collect();
                if !parts.is_empty() {
                    return format!("CodexBar | {}", parts.join(" "));
                }
            }
            format!("CodexBar | {:.0}%", info.usage_percent)
        }
        Some(info) => {
            format!("CodexBar | {:.0}%", info.usage_percent)
        }
        None => "CodexBar".into(),
    }
}

pub fn create_tray(app: &AppHandle) {
    let icon_data = generate_tray_icon(0.0, 0.0);
    let icon = tauri::image::Image::new_owned(icon_data, 32, 32);

    // Build the right-click menu
    let taskbar_provider = app
        .state::<AppState>()
        .config
        .lock()
        .ok()
        .map(|c| c.taskbar_provider.clone())
        .unwrap_or_else(|| "codex".into());

    let menu = build_tray_menu(app, &taskbar_provider);

    let app_handle = app.clone();
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("CodexBar - AI Usage Monitor")
        .menu(&menu)
        .on_tray_icon_event(move |_tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if let Some(window) = app_handle.get_webview_window("main") {
                    let is_visible = window.is_visible().unwrap_or(false);
                    let is_minimized = window.is_minimized().unwrap_or(false);
                    let effectively_visible = is_visible && !is_minimized;

                    let lost_focus_just_now = app_handle
                        .state::<AppState>()
                        .last_focus_loss_at
                        .lock()
                        .ok()
                        .and_then(|guard| *guard)
                        .map(|timestamp| focus_loss_was_recent(Some(timestamp)))
                        .unwrap_or(false);

                    let action = next_tray_click_action(effectively_visible, lost_focus_just_now);

                    if let Ok(mut last_focus_loss_at) =
                        app_handle.state::<AppState>().last_focus_loss_at.lock()
                    {
                        *last_focus_loss_at = None;
                    }

                    match action {
                        TrayClickAction::Show => {
                            let _ = window.unminimize();
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                        TrayClickAction::Hide => {
                            let _ = window.minimize();
                        }
                        TrayClickAction::KeepHidden => {}
                    }
                }
            }
        })
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            match id {
                MENU_QUIT => {
                    app.exit(0);
                }
                MENU_SELECT_CODEX | MENU_SELECT_ANTIGRAVITY => {
                    let new_provider = if id == MENU_SELECT_CODEX {
                        "codex"
                    } else {
                        "antigravity"
                    };

                    // Update config
                    let mut updated_config = None;
                    if let Ok(mut config) = app.state::<AppState>().config.lock() {
                        config.taskbar_provider = new_provider.to_string();
                        let _ = crate::config::save_config(&config);
                        updated_config = Some(config.clone());
                    }

                    if let Some(config) = updated_config {
                        let _ = app.emit("config-updated", config);
                    }

                    // Rebuild menu with updated checkmarks
                    if let Some(tray) = app.tray_by_id(TRAY_ID) {
                        let menu = build_tray_menu(app, new_provider);
                        let _ = tray.set_menu(Some(menu));
                    }

                    // Trigger a refresh to update taskbar title
                    let app_clone = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let config = app_clone
                            .state::<AppState>()
                            .config
                            .lock()
                            .ok()
                            .map(|c| c.clone());
                        if let Some(config) = config {
                            let _ = crate::broadcast_usage(&app_clone, &config).await;
                        }
                    });
                }
                _ => {}
            }
        })
        .build(app)
        .expect("Failed to create tray icon");
}

fn build_tray_menu(app: &AppHandle, selected_provider: &str) -> tauri::menu::Menu<tauri::Wry> {
    let codex_item = CheckMenuItemBuilder::new("OpenAI Codex")
        .id(MENU_SELECT_CODEX)
        .checked(selected_provider == "codex")
        .build(app)
        .expect("Failed to build codex menu item");

    let antigravity_item = CheckMenuItemBuilder::new("Antigravity")
        .id(MENU_SELECT_ANTIGRAVITY)
        .checked(selected_provider == "antigravity")
        .build(app)
        .expect("Failed to build antigravity menu item");

    let separator = PredefinedMenuItem::separator(app)
        .expect("Failed to build separator");

    let quit_item = MenuItemBuilder::new("退出")
        .id(MENU_QUIT)
        .build(app)
        .expect("Failed to build quit menu item");

    MenuBuilder::new(app)
        .item(&codex_item)
        .item(&antigravity_item)
        .item(&separator)
        .item(&quit_item)
        .build()
        .expect("Failed to build tray menu")
}

pub fn update_tray_icon(app: &AppHandle, providers: &[UsageInfo], updated_at: &str) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let (session_percent, period_percent) = collect_tray_percentages(providers);
        let icon_data = generate_tray_icon(session_percent, period_percent);
        let icon = tauri::image::Image::new_owned(icon_data, 32, 32);

        let _ = tray.set_icon(Some(icon));
        let _ = tray.set_tooltip(Some(tooltip_text(updated_at, session_percent, period_percent)));
    }

    // Update taskbar title and clear taskbar progress bar overlay.
    let taskbar_provider = app
        .state::<AppState>()
        .config
        .lock()
        .ok()
        .map(|c| c.taskbar_provider.clone())
        .unwrap_or_else(|| "codex".into());

    if let Some(window) = app.get_webview_window("main") {
        let title = format_taskbar_title(providers, &taskbar_provider);
        let _ = window.set_title(&title);
        let _ = window.set_progress_bar(ProgressBarState {
            status: Some(ProgressBarStatus::None),
            progress: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::types::{ProviderDetails, ProviderScope, ProviderStatus, UsageInfo, UsageWindowInfo};

    use super::{collect_tray_percentages, format_taskbar_title};

    fn usage_info(scope: ProviderScope, usage_percent: f64, tray_percent: Option<f64>) -> UsageInfo {
        UsageInfo {
            provider: format!("{scope:?}").to_lowercase(),
            label: "Test".into(),
            icon: "Activity".into(),
            scope,
            usage_percent,
            tray_percent,
            used_text: "1".into(),
            limit_text: "2".into(),
            reset_text: "soon".into(),
            status: ProviderStatus::Ok,
            error_message: None,
            fetched_at: "2026-01-01T00:00:00Z".into(),
            details: None,
        }
    }

    fn codex_usage(primary_used: f64, secondary_used: f64) -> UsageInfo {
        UsageInfo {
            provider: "codex".into(),
            label: "OpenAI Codex".into(),
            icon: "Code".into(),
            scope: ProviderScope::Period,
            usage_percent: primary_used,
            tray_percent: Some(secondary_used),
            used_text: format!("{primary_used:.0}%"),
            limit_text: "100%".into(),
            reset_text: "--".into(),
            status: ProviderStatus::Ok,
            error_message: None,
            fetched_at: "2026-01-01T00:00:00Z".into(),
            details: Some(ProviderDetails {
                windows: vec![
                    UsageWindowInfo {
                        label: "5h".into(),
                        remaining_percent: 100.0 - primary_used,
                        used_percent: primary_used,
                        reset_text: "--".into(),
                    },
                    UsageWindowInfo {
                        label: "周".into(),
                        remaining_percent: 100.0 - secondary_used,
                        used_percent: secondary_used,
                        reset_text: "--".into(),
                    },
                ],
            }),
        }
    }

    #[test]
    fn collect_tray_percentages_uses_max_per_scope() {
        let providers = vec![
            usage_info(ProviderScope::Session, 25.0, None),
            usage_info(ProviderScope::Session, 80.0, None),
            usage_info(ProviderScope::Period, 35.0, Some(90.0)),
            usage_info(ProviderScope::Period, 60.0, Some(60.0)),
        ];

        let (session, period) = collect_tray_percentages(&providers);

        assert_eq!(session, 80.0);
        assert_eq!(period, 90.0);
    }

    #[test]
    fn collect_tray_percentages_defaults_missing_scopes_to_zero() {
        let providers = vec![usage_info(ProviderScope::Session, 40.0, None)];

        let (session, period) = collect_tray_percentages(&providers);

        assert_eq!(session, 40.0);
        assert_eq!(period, 0.0);
    }

    #[test]
    fn generate_tray_icon_keeps_neutral_baseline_visible_without_usage() {
        let icon = super::generate_tray_icon(0.0, 0.0);
        let visible_pixels = icon.chunks_exact(4).filter(|rgba| rgba[3] > 0).count();

        assert!(visible_pixels > 0, "default tray icon should not be fully transparent");
    }

    #[test]
    fn format_taskbar_title_shows_codex_dual_windows() {
        let providers = vec![codex_usage(18.0, 64.0)];
        let title = format_taskbar_title(&providers, "codex");
        assert_eq!(title, "CodexBar | 5h:18% 周:64%");
    }

    #[test]
    fn format_taskbar_title_shows_fallback_for_unknown_provider() {
        let providers = vec![codex_usage(18.0, 64.0)];
        let title = format_taskbar_title(&providers, "unknown");
        assert_eq!(title, "CodexBar");
    }

}
