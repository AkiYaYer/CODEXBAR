pub mod antigravity;
pub mod codex;

use std::collections::HashMap;

use anyhow::Result;
use async_trait::async_trait;

use crate::types::{
    ProviderAuthConfig, ProviderCredentialConfig, ProviderScope, ProviderStatus, RawUsage, UsageInfo,
};

/// Provider trait - all AI service usage queries implement this
#[async_trait]
pub trait Provider: Send + Sync {
    /// Unique identifier
    fn id(&self) -> &str;
    /// Display name
    fn label(&self) -> &str;
    /// Icon name for frontend
    fn icon(&self) -> &str;
    /// Scope for tray aggregation
    fn scope(&self) -> ProviderScope;

    /// Fetch raw usage data
    async fn fetch_raw_usage(&self, headers: &HashMap<String, String>) -> Result<RawUsage>;

    /// Convert raw usage to frontend-friendly UsageInfo
    fn to_usage_info(&self, raw: RawUsage) -> UsageInfo {
        let percent = if raw.limit > 0.0 {
            (raw.used / raw.limit * 100.0).min(100.0)
        } else {
            0.0
        };

        let used_text = format_usage(&raw.provider, raw.used);
        let limit_text = format_limit(&raw.provider, raw.limit);

        UsageInfo {
            provider: raw.provider.clone(),
            label: self.label().to_string(),
            icon: self.icon().to_string(),
            scope: raw.scope,
            usage_percent: percent,
            tray_percent: raw.tray_percent,
            used_text,
            limit_text,
            reset_text: raw.reset_text,
            status: raw.status,
            details: raw.details,
            error_message: raw.error,
            fetched_at: chrono::Utc::now().to_rfc3339(),
        }
    }
}

fn format_usage(provider: &str, used: f64) -> String {
    match provider {
        "antigravity" => format!("{used:.0}%"),
        "codex" => format!("{used:.0}%"),
        _ => format!("{used:.0}"),
    }
}

fn format_limit(provider: &str, limit: f64) -> String {
    match provider {
        "antigravity" => format!("{limit:.0}%"),
        "codex" => format!("{limit:.0}%"),
        _ => format!("{limit:.0}"),
    }
}

fn credential_config<'a>(provider_id: &str, auth: &'a ProviderAuthConfig) -> &'a ProviderCredentialConfig {
    match provider_id {
        "antigravity" => &auth.antigravity,
        "codex" => &auth.codex,
        _ => &auth.codex,
    }
}

/// Build all providers
pub fn build_providers() -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(antigravity::AntigravityProvider::new()),
        Box::new(codex::CodexProvider::new()),
    ]
}

/// Fetch all providers concurrently
pub async fn fetch_all_providers(
    enabled: &[String],
    auth: &ProviderAuthConfig,
) -> Vec<UsageInfo> {
    let all_providers = build_providers();
    let mut handles = Vec::new();

    for (index, provider) in all_providers.into_iter().enumerate() {
        if !enabled.contains(&provider.id().to_string()) {
            continue;
        }

        let id = provider.id().to_string();
        let icon = provider.icon().to_string();
        let label = provider.label().to_string();
        let scope = provider.scope();
        let headers = credential_config(&id, auth).headers.clone();

        handles.push(tokio::spawn(async move {
            let info = match provider.fetch_raw_usage(&headers).await {
                Ok(raw) => provider.to_usage_info(raw),
                Err(error) => UsageInfo {
                    provider: id.clone(),
                    label,
                    icon,
                    scope,
                    usage_percent: 0.0,
                    tray_percent: None,
                    used_text: "--".into(),
                    limit_text: "--".into(),
                    reset_text: "--".into(),
                    status: ProviderStatus::Error,
                    details: None,
                    error_message: Some(error.to_string()),
                    fetched_at: chrono::Utc::now().to_rfc3339(),
                },
            };

            (index, info)
        }));
    }

    let mut results = Vec::new();
    for handle in handles {
        if let Ok(result) = handle.await {
            results.push(result);
        }
    }

    results.sort_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, info)| info).collect()
}
