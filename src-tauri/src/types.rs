use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Provider status
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProviderStatus {
    Ok,
    Warning,
    Error,
    Unknown,
}

/// Usage scope rendered in the tray icon.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProviderScope {
    Session,
    Period,
}

/// Per-provider authentication config stored locally.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCredentialConfig {
    #[serde(default)]
    pub headers: HashMap<String, String>,
}

/// Provider auth config.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthConfig {
    #[serde(default)]
    pub antigravity: ProviderCredentialConfig,
    #[serde(default)]
    pub codex: ProviderCredentialConfig,
}

/// Usage info for a single provider (sent to frontend)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindowInfo {
    pub label: String,
    pub remaining_percent: f64,
    pub used_percent: f64,
    pub reset_text: String,
}

/// Extra provider details for richer cards.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDetails {
    pub windows: Vec<UsageWindowInfo>,
}

/// Usage info for a single provider (sent to frontend)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageInfo {
    pub provider: String,
    pub label: String,
    pub icon: String,
    pub scope: ProviderScope,
    pub usage_percent: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_percent: Option<f64>,
    pub used_text: String,
    pub limit_text: String,
    pub reset_text: String,
    pub status: ProviderStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<ProviderDetails>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub fetched_at: String,
}

/// All usage data payload
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllUsageData {
    pub providers: Vec<UsageInfo>,
    pub updated_at: String,
}

/// Saved taskbar widget position.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskbarWidgetPosition {
    pub x: i32,
    pub y: i32,
}

/// App configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(alias = "enabled_providers")]
    pub enabled_providers: Vec<String>,
    #[serde(alias = "refresh_interval")]
    pub refresh_interval: u64,
    #[serde(default, alias = "provider_auth")]
    pub provider_auth: ProviderAuthConfig,
    #[serde(default = "default_taskbar_provider")]
    pub taskbar_provider: String,
    #[serde(default)]
    pub show_taskbar_widget: bool,
    #[serde(default)]
    pub lock_taskbar_widget: bool,
    #[serde(default, alias = "show_taskbar_widget_debug_log")]
    pub show_taskbar_widget_debug_log: bool,
    #[serde(default, alias = "taskbar_widget_position")]
    pub taskbar_widget_position: Option<TaskbarWidgetPosition>,
}

fn default_taskbar_provider() -> String {
    "codex".into()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            enabled_providers: vec!["antigravity".into(), "codex".into()],
            refresh_interval: 300,
            provider_auth: ProviderAuthConfig::default(),
            taskbar_provider: default_taskbar_provider(),
            show_taskbar_widget: false,
            lock_taskbar_widget: false,
            show_taskbar_widget_debug_log: false,
            taskbar_widget_position: None,
        }
    }
}

/// Raw usage data from a provider (internal)
#[derive(Debug, Clone)]
pub struct RawUsage {
    pub provider: String,
    pub scope: ProviderScope,
    pub used: f64,
    pub limit: f64,
    pub tray_percent: Option<f64>,
    pub reset_text: String,
    pub status: ProviderStatus,
    pub details: Option<ProviderDetails>,
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{AppConfig, TaskbarWidgetPosition};
    use serde_json::json;

    #[test]
    fn app_config_deserializes_camel_case_shape() {
        let config: AppConfig = serde_json::from_value(serde_json::json!({
            "enabledProviders": ["antigravity"],
            "refreshInterval": 60,
            "providerAuth": {
                "antigravity": {
                    "headers": {
                        "cookie": "session=abc"
                    }
                },
                "codex": {
                    "headers": {
                        "authorization": "Bearer secret"
                    }
                }
            }
        }))
        .expect("camelCase config should deserialize");

        assert_eq!(config.enabled_providers, vec!["antigravity"]);
        assert_eq!(config.refresh_interval, 60);
        assert_eq!(
            config.provider_auth.antigravity.headers.get("cookie"),
            Some(&"session=abc".to_string())
        );
        assert_eq!(
            config.provider_auth.codex.headers.get("authorization"),
            Some(&"Bearer secret".to_string())
        );
    }

    #[test]
    fn app_config_deserializes_legacy_snake_case_shape() {
        let config: AppConfig = serde_json::from_value(serde_json::json!({
            "enabled_providers": ["codex"],
            "refresh_interval": 900,
            "provider_auth": {
                "antigravity": {
                    "headers": {}
                },
                "codex": {
                    "headers": {
                        "x-api-key": "secret"
                    }
                }
            }
        }))
        .expect("legacy snake_case config should deserialize");

        assert_eq!(config.enabled_providers, vec!["codex"]);
        assert_eq!(config.refresh_interval, 900);
        assert_eq!(
            config.provider_auth.codex.headers.get("x-api-key"),
            Some(&"secret".to_string())
        );
    }

    #[test]
    fn app_config_serializes_taskbar_widget_debug_log_flag() {
        let value = serde_json::to_value(AppConfig::default())
            .expect("app config should serialize");

        assert_eq!(
            value.get("showTaskbarWidgetDebugLog"),
            Some(&json!(false))
        );
    }

    #[test]
    fn app_config_deserializes_taskbar_widget_position() {
        let config: AppConfig = serde_json::from_value(serde_json::json!({
            "enabledProviders": ["codex"],
            "refreshInterval": 300,
            "providerAuth": {
                "antigravity": { "headers": {} },
                "codex": { "headers": {} }
            },
            "taskbarWidgetPosition": {
                "x": 1280,
                "y": 920
            }
        }))
        .expect("config with taskbarWidgetPosition should deserialize");

        assert_eq!(
            config.taskbar_widget_position,
            Some(TaskbarWidgetPosition { x: 1280, y: 920 })
        );
    }
}
