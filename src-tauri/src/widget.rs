use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

use crate::types::{AppConfig, TaskbarWidgetPosition};

const WIDGET_WIDTH: u32 = 260;
const WIDGET_HEIGHT: u32 = 80;
const RIGHT_MARGIN: i32 = 20;
const BOTTOM_MARGIN: i32 = 58;

fn default_widget_position(
    monitor_position: PhysicalPosition<i32>,
    monitor_size: PhysicalSize<u32>,
) -> TaskbarWidgetPosition {
    TaskbarWidgetPosition {
        x: monitor_position.x + monitor_size.width as i32 - WIDGET_WIDTH as i32 - RIGHT_MARGIN,
        y: monitor_position.y + monitor_size.height as i32 - WIDGET_HEIGHT as i32 - BOTTOM_MARGIN,
    }
}

fn resolve_widget_position(
    saved_position: Option<TaskbarWidgetPosition>,
    monitor_position: PhysicalPosition<i32>,
    monitor_size: PhysicalSize<u32>,
) -> TaskbarWidgetPosition {
    saved_position.unwrap_or_else(|| default_widget_position(monitor_position, monitor_size))
}

pub fn sync_widget(app: &AppHandle, config: &AppConfig) -> Result<(), String> {
    let window_label = "taskbar-widget";

    if !config.show_taskbar_widget {
        if let Some(window) = app.get_webview_window(window_label) {
            let _ = window.hide();
        }
        return Ok(());
    }

    // If it already exists, just make sure it's visible and correctly positioned
    if let Some(window) = app.get_webview_window(window_label) {
        let _ = window.show();
        return Ok(());
    }

    // Create new window
    let builder = WebviewWindowBuilder::new(app, window_label, WebviewUrl::App("index.html".into()))
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .inner_size(WIDGET_WIDTH as f64, WIDGET_HEIGHT as f64);

    #[cfg(target_os = "windows")]
    {
        // Add Windows specific builder options if needed in the future
    }

    let window = builder.build().map_err(|e| e.to_string())?;

    if let Ok(Some(monitor)) = window.current_monitor() {
        let position = resolve_widget_position(
            config.taskbar_widget_position,
            *monitor.position(),
            *monitor.size(),
        );

        let _ = window.set_size(tauri::Size::Physical(PhysicalSize::new(
            WIDGET_WIDTH,
            WIDGET_HEIGHT,
        )));
        let _ = window.set_position(tauri::Position::Physical(PhysicalPosition::new(
            position.x,
            position.y,
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{resolve_widget_position, BOTTOM_MARGIN, RIGHT_MARGIN, WIDGET_HEIGHT, WIDGET_WIDTH};
    use crate::types::TaskbarWidgetPosition;
    use tauri::{PhysicalPosition, PhysicalSize};

    #[test]
    fn resolve_widget_position_prefers_saved_position() {
        let resolved = resolve_widget_position(
            Some(TaskbarWidgetPosition { x: 111, y: 222 }),
            PhysicalPosition::new(0, 0),
            PhysicalSize::new(1920, 1080),
        );

        assert_eq!(resolved, TaskbarWidgetPosition { x: 111, y: 222 });
    }

    #[test]
    fn resolve_widget_position_uses_bottom_right_default_without_saved_value() {
        let resolved = resolve_widget_position(
            None,
            PhysicalPosition::new(0, 0),
            PhysicalSize::new(1920, 1080),
        );

        assert_eq!(
            resolved,
            TaskbarWidgetPosition {
                x: 1920 - WIDGET_WIDTH as i32 - RIGHT_MARGIN,
                y: 1080 - WIDGET_HEIGHT as i32 - BOTTOM_MARGIN,
            }
        );
    }
}
