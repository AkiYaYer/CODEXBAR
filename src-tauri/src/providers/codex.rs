use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use chrono::{Local, TimeZone};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use crate::types::{ProviderDetails, ProviderScope, ProviderStatus, RawUsage, UsageWindowInfo};

use super::Provider;

const DEFAULT_BASE_URL: &str = "https://chatgpt.com/backend-api";
const USAGE_PATH: &str = "/wham/usage";

#[derive(Debug, Clone, PartialEq, Eq)]
struct CodexCredentials {
    access_token: String,
    account_id: Option<String>,
}

/// OpenAI Codex Provider - tracks period request usage
pub struct CodexProvider;

impl CodexProvider {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Provider for CodexProvider {
    fn id(&self) -> &str {
        "codex"
    }

    fn label(&self) -> &str {
        "OpenAI Codex"
    }

    fn icon(&self) -> &str {
        "Code"
    }

    fn scope(&self) -> ProviderScope {
        ProviderScope::Period
    }

    async fn fetch_raw_usage(&self, headers: &HashMap<String, String>) -> Result<RawUsage> {
        let credentials = load_codex_credentials().ok();
        let client = reqwest::Client::builder().build()?;
        let request_headers = build_headers(headers, credentials.as_ref())?;
        let response = client
            .get(resolve_usage_url(None))
            .headers(request_headers)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await?
            .error_for_status()?;

        let data: serde_json::Value = response
            .json()
            .await
            .context("Failed to parse Codex usage response")?;

        parse_wham_usage(&data)
    }
}

fn resolve_usage_url(base_url: Option<&str>) -> String {
    format!(
        "{}{}",
        base_url.unwrap_or(DEFAULT_BASE_URL).trim_end_matches('/'),
        USAGE_PATH
    )
}

fn load_codex_credentials() -> Result<CodexCredentials> {
    let auth_path = codex_auth_path();
    let content = std::fs::read_to_string(&auth_path).with_context(|| {
        format!("Failed to read Codex credentials at {}", auth_path.display())
    })?;
    let json: serde_json::Value =
        serde_json::from_str(&content).context("Invalid Codex auth.json format")?;
    parse_codex_credentials(&json)
}

fn codex_auth_path() -> PathBuf {
    if let Ok(codex_home) = std::env::var("CODEX_HOME") {
        let trimmed = codex_home.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("auth.json");
        }
    }

    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".codex")
        .join("auth.json")
}

fn parse_codex_credentials(json: &serde_json::Value) -> Result<CodexCredentials> {
    if let Some(api_key) = json.get("OPENAI_API_KEY").and_then(|value| value.as_str()) {
        let trimmed = api_key.trim();
        if !trimmed.is_empty() {
            return Ok(CodexCredentials {
                access_token: trimmed.to_string(),
                account_id: None,
            });
        }
    }

    let token_source = json.get("tokens").unwrap_or(json);
    let access_token = token_source
        .get("access_token")
        .and_then(|value| value.as_str())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| anyhow!("Missing access_token in Codex credentials"))?
        .to_string();
    let account_id = token_source
        .get("account_id")
        .and_then(|value| value.as_str())
        .filter(|value| !value.is_empty())
        .map(ToString::to_string);

    Ok(CodexCredentials {
        access_token,
        account_id,
    })
}

fn build_headers(
    headers: &HashMap<String, String>,
    credentials: Option<&CodexCredentials>,
) -> Result<HeaderMap> {
    let mut header_map = HeaderMap::new();
    for (key, value) in headers {
        let name = HeaderName::from_bytes(key.as_bytes())
            .with_context(|| format!("Invalid header name: {key}"))?;
        let header_value =
            HeaderValue::from_str(value).with_context(|| format!("Invalid header value for {key}"))?;
        header_map.insert(name, header_value);
    }

    if !header_map.contains_key("authorization") {
        if let Some(credentials) = credentials {
            header_map.insert(
                HeaderName::from_static("authorization"),
                HeaderValue::from_str(&format!("Bearer {}", credentials.access_token))
                    .context("Invalid Codex access_token for Authorization header")?,
            );
        } else {
            return Err(anyhow!(
                "Codex 缺少 authorization 头，且本地未找到可用的 ~/.codex/auth.json"
            ));
        }
    }

    if !header_map.contains_key("chatgpt-account-id") {
        if let Some(account_id) = credentials.and_then(|credentials| credentials.account_id.as_deref()) {
            header_map.insert(
                HeaderName::from_static("chatgpt-account-id"),
                HeaderValue::from_str(account_id)
                    .context("Invalid Codex account_id for ChatGPT-Account-Id header")?,
            );
        }
    }

    if !header_map.contains_key("accept") {
        header_map.insert(
            HeaderName::from_static("accept"),
            HeaderValue::from_static("application/json"),
        );
    }

    if !header_map.contains_key("user-agent") {
        header_map.insert(
            HeaderName::from_static("user-agent"),
            HeaderValue::from_static("CodexBar"),
        );
    }

    Ok(header_map)
}

fn parse_wham_usage(data: &serde_json::Value) -> Result<RawUsage> {
    let primary_window = select_window(data, 0)
        .ok_or_else(|| anyhow!("Codex wham response missing primary (5h) rate limit window"))?;
    let primary_used = read_f64(primary_window, &["used_percent", "usage_percent"])
        .ok_or_else(|| anyhow!("Codex wham primary window missing used_percent"))?;
    let primary_remaining = (100.0 - primary_used).clamp(0.0, 100.0);
    let primary_reset = reset_text(primary_window);

    let secondary_window = select_window(data, 1);
    let secondary_used = secondary_window
        .and_then(|window| read_f64(window, &["used_percent", "usage_percent"]))
        .unwrap_or(primary_used);
    let secondary_remaining = (100.0 - secondary_used).clamp(0.0, 100.0);
    let secondary_reset = secondary_window.map(reset_text).unwrap_or_else(|| "--".into());

    let details = ProviderDetails {
        windows: vec![
            UsageWindowInfo {
                label: "5h".into(),
                remaining_percent: primary_remaining,
                used_percent: primary_used,
                reset_text: primary_reset.clone(),
            },
            UsageWindowInfo {
                label: "周".into(),
                remaining_percent: secondary_remaining,
                used_percent: secondary_used,
                reset_text: secondary_reset.clone(),
            },
        ],
    };

    Ok(RawUsage {
        provider: "codex".into(),
        scope: ProviderScope::Period,
        used: primary_remaining,
        limit: 100.0,
        tray_percent: Some(secondary_used),
        reset_text: format!("5h: {} | 周: {}", primary_reset, secondary_reset),
        status: status_from_remaining(primary_remaining),
        details: Some(details),
        error: None,
    })
}

fn select_window<'a>(data: &'a serde_json::Value, index: usize) -> Option<&'a serde_json::Value> {
    match index {
        0 => data
            .get("rate_limit")
            .and_then(|rate_limit| rate_limit.get("primary_window"))
            .or_else(|| data.get("rate_limits").and_then(|value| value.get(0))),
        1 => data
            .get("rate_limit")
            .and_then(|rate_limit| rate_limit.get("secondary_window"))
            .or_else(|| data.get("rate_limits").and_then(|value| value.get(1))),
        _ => None,
    }
}

fn reset_text(window: &serde_json::Value) -> String {
    window
        .get("reset_at")
        .and_then(|value| value.as_i64())
        .and_then(|timestamp| Local.timestamp_opt(timestamp, 0).single())
        .map(|datetime| format!("{}", datetime.format("%Y-%m-%d %H:%M")))
        .unwrap_or_else(|| "--".into())
}

fn read_f64(data: &serde_json::Value, paths: &[&str]) -> Option<f64> {
    paths
        .iter()
        .find_map(|path| dig(data, path).and_then(|value| value.as_f64()))
}

fn dig<'a>(data: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    let mut current = data;
    for segment in path.split('.') {
        current = current.get(segment)?;
    }
    Some(current)
}

fn status_from_remaining(remaining: f64) -> ProviderStatus {
    if remaining <= 20.0 {
        ProviderStatus::Error
    } else if remaining <= 40.0 {
        ProviderStatus::Warning
    } else {
        ProviderStatus::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_codex_credentials, parse_wham_usage, resolve_usage_url};

    #[test]
    fn resolve_usage_url_targets_chatgpt_wham_endpoint() {
        assert_eq!(
            resolve_usage_url(None),
            "https://chatgpt.com/backend-api/wham/usage"
        );
    }

    #[test]
    fn parse_wham_usage_prefers_secondary_window_for_period_scope() {
        let json = serde_json::json!({
            "rate_limit": {
                "primary_window": {
                    "used_percent": 18,
                    "reset_at": 1776000000,
                    "limit_window_seconds": 18000
                },
                "secondary_window": {
                    "used_percent": 64,
                    "reset_at": 1776600000,
                    "limit_window_seconds": 604800
                }
            }
        });

        let usage = parse_wham_usage(&json).expect("should parse wham payload");

        assert_eq!(usage.used, 82.0);
        assert_eq!(usage.limit, 100.0);
        assert_eq!(usage.tray_percent, Some(64.0));
        assert_eq!(
            usage.details.as_ref().map(|details| details.windows.len()),
            Some(2)
        );
        assert_eq!(
            usage.details
                .as_ref()
                .and_then(|details| details.windows.first())
                .map(|detail| detail.label.as_str()),
            Some("5h")
        );
        assert!(usage.reset_text.contains("5h:"));
    }

    #[test]
    fn parse_codex_credentials_reads_nested_tokens_shape() {
        let json = serde_json::json!({
            "tokens": {
                "access_token": "access",
                "refresh_token": "refresh",
                "account_id": "account"
            }
        });

        let credentials = parse_codex_credentials(&json).expect("should parse nested tokens");

        assert_eq!(credentials.access_token, "access");
        assert_eq!(credentials.account_id.as_deref(), Some("account"));
    }
}
