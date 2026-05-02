use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use async_trait::async_trait;
use chrono::{DateTime, Local, TimeZone};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::process::Command;

use crate::types::{ProviderScope, ProviderStatus, RawUsage};

use super::Provider;

const PROCESS_NAME_WINDOWS: &str = "language_server_windows_x64.exe";
const PATH_USER_STATUS: &str = "/exa.language_server_pb.LanguageServerService/GetUserStatus";
const PATH_COMMAND_MODEL_CONFIGS: &str =
    "/exa.language_server_pb.LanguageServerService/GetCommandModelConfigs";
const PATH_UNLEASH_DATA: &str = "/exa.language_server_pb.LanguageServerService/GetUnleashData";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);

/// Antigravity Provider - tracks session usage
pub struct AntigravityProvider;

impl AntigravityProvider {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Provider for AntigravityProvider {
    fn id(&self) -> &str {
        "antigravity"
    }

    fn label(&self) -> &str {
        "Antigravity"
    }

    fn icon(&self) -> &str {
        "Activity"
    }

    fn scope(&self) -> ProviderScope {
        ProviderScope::Session
    }

    async fn fetch_raw_usage(&self, headers: &HashMap<String, String>) -> Result<RawUsage> {
        #[cfg(not(target_os = "windows"))]
        {
            let _ = headers;
            bail!("Antigravity 当前仅支持 Windows 本地语言服务探测");
        }

        #[cfg(target_os = "windows")]
        {
            let extra_headers = build_headers(headers)?;
            let client = reqwest::Client::builder()
                .danger_accept_invalid_certs(true)
                .build()
                .context("Failed to build Antigravity HTTP client")?;

            let process_infos = detect_antigravity_processes().await?;
            if process_infos.is_empty() {
                bail!("未检测到 Antigravity 语言服务，请先启动 Antigravity");
            }

            let mut last_error = String::new();
            for process in process_infos {
                let result = fetch_from_process(&client, &extra_headers, &process).await;
                match result {
                    Ok(raw) => return Ok(raw),
                    Err(error) => {
                        last_error = format!("PID {}: {}", process.pid, error);
                    }
                }
            }

            if last_error.is_empty() {
                bail!("Antigravity 启动中，暂未探测到可用本地端口，请稍后重试");
            }

            bail!("Antigravity 请求失败：{last_error}");
        }
    }
}

#[derive(Debug, Clone)]
struct AntigravityProcessInfo {
    pid: u32,
    csrf_token: String,
    extension_port: Option<u16>,
}

#[derive(Debug, Deserialize)]
struct ProcessRecord {
    #[serde(rename = "ProcessId")]
    process_id: u32,
    #[serde(rename = "CommandLine")]
    command_line: Option<String>,
}

#[derive(Debug, Clone)]
struct ModelQuota {
    label: String,
    model_id: String,
    remaining_fraction: Option<f64>,
    reset_time: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModelFamily {
    Claude,
    GeminiPro,
    GeminiFlash,
    Unknown,
}

#[derive(Debug, Clone)]
struct NormalizedModelQuota {
    quota: ModelQuota,
    family: ModelFamily,
    selection_priority: Option<i32>,
}

async fn fetch_from_process(
    client: &reqwest::Client,
    extra_headers: &HeaderMap,
    process: &AntigravityProcessInfo,
) -> Result<RawUsage> {
    let ports = listening_ports(process.pid).await?;
    if ports.is_empty() {
        bail!("未找到 LISTEN 端口");
    }

    let working_port = find_working_https_port(client, extra_headers, process, &ports).await?;
    let request_body = default_request_body();

    let payload = request_with_fallback(
        client,
        extra_headers,
        process,
        working_port,
        PATH_USER_STATUS,
        &request_body,
    )
    .await;

    let data = match payload {
        Ok(value) => value,
        Err(_) => {
            request_with_fallback(
                client,
                extra_headers,
                process,
                working_port,
                PATH_COMMAND_MODEL_CONFIGS,
                &request_body,
            )
            .await?
        }
    };

    let model_quotas = model_quotas_from_payload(&data)?;
    if model_quotas.is_empty() {
        bail!("响应中没有 quotaInfo");
    }

    let selected = select_representative_quota(&model_quotas)
        .ok_or_else(|| anyhow!("没有可用的模型配额数据"))?;
    let remaining_percent = remaining_percent(selected.remaining_fraction);
    let used_percent = (100.0 - remaining_percent).clamp(0.0, 100.0);

    Ok(RawUsage {
        provider: "antigravity".into(),
        scope: ProviderScope::Session,
        used: remaining_percent,
        limit: 100.0,
        tray_percent: Some(used_percent),
        reset_text: format_reset_text(selected.reset_time.as_deref()),
        status: status_from_remaining(remaining_percent),
        details: None,
        error: None,
    })
}

fn default_request_body() -> Value {
    json!({
        "metadata": {
            "ideName": "antigravity",
            "extensionName": "antigravity",
            "ideVersion": "unknown",
            "locale": "en"
        }
    })
}

fn unleash_request_body() -> Value {
    json!({
        "context": {
            "properties": {
                "devMode": "false",
                "extensionVersion": "unknown",
                "hasAnthropicModelAccess": "true",
                "ide": "antigravity",
                "ideVersion": "unknown",
                "installationId": "codexbar",
                "language": "UNSPECIFIED",
                "os": "windows",
                "requestedModelId": "MODEL_UNSPECIFIED"
            }
        }
    })
}

async fn request_with_fallback(
    client: &reqwest::Client,
    extra_headers: &HeaderMap,
    process: &AntigravityProcessInfo,
    https_port: u16,
    path: &str,
    body: &Value,
) -> Result<Value> {
    match send_request(
        client,
        extra_headers,
        "https",
        https_port,
        &process.csrf_token,
        path,
        body,
    )
    .await
    {
        Ok(value) => Ok(value),
        Err(error) => {
            if let Some(http_port) = process.extension_port {
                if http_port != https_port {
                    return send_request(
                        client,
                        extra_headers,
                        "http",
                        http_port,
                        &process.csrf_token,
                        path,
                        body,
                    )
                    .await
                    .with_context(|| {
                        format!(
                            "HTTPS({https_port}) 与 HTTP fallback({http_port}) 均失败，原始错误: {error}"
                        )
                    });
                }
            }
            Err(error)
        }
    }
}

async fn send_request(
    client: &reqwest::Client,
    extra_headers: &HeaderMap,
    scheme: &str,
    port: u16,
    csrf_token: &str,
    path: &str,
    body: &Value,
) -> Result<Value> {
    let url = format!("{scheme}://127.0.0.1:{port}{path}");
    let mut request = client
        .post(url)
        .timeout(REQUEST_TIMEOUT)
        .header("Content-Type", "application/json")
        .header("Connect-Protocol-Version", "1")
        .header("X-Codeium-Csrf-Token", csrf_token)
        .json(body);

    for (name, value) in extra_headers {
        request = request.header(name, value);
    }

    let response = request.send().await?;
    let status = response.status();
    let body_text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("HTTP {}: {}", status.as_u16(), body_text);
    }

    serde_json::from_str(&body_text).context("Antigravity 响应不是合法 JSON")
}

async fn detect_antigravity_processes() -> Result<Vec<AntigravityProcessInfo>> {
    let script = format!(
        "$list = Get-CimInstance Win32_Process -Filter \"Name = '{PROCESS_NAME_WINDOWS}'\" | Select-Object ProcessId, CommandLine; if (-not $list) {{ '[]' }} else {{ $list | ConvertTo-Json -Compress }}"
    );
    let output = run_powershell(&script).await?;
    let records = parse_process_records(&output)?;

    let mut processes = Vec::new();
    for record in records {
        let command_line = match record.command_line {
            Some(value) if !value.trim().is_empty() => value,
            _ => continue,
        };

        if !is_antigravity_command_line(&command_line) {
            continue;
        }

        let csrf_token = extract_flag_value(&command_line, "--csrf_token")
            .ok_or_else(|| anyhow!("检测到进程但未找到 --csrf_token"))?;
        let extension_port = extract_flag_value(&command_line, "--extension_server_port")
            .and_then(|value| value.parse::<u16>().ok());

        processes.push(AntigravityProcessInfo {
            pid: record.process_id,
            csrf_token,
            extension_port,
        });
    }

    Ok(processes)
}

fn parse_process_records(raw_json: &str) -> Result<Vec<ProcessRecord>> {
    let value: Value = serde_json::from_str(raw_json).context("读取进程信息失败（JSON 解析错误）")?;
    match value {
        Value::Array(_) => serde_json::from_value(value).context("进程信息格式错误"),
        Value::Object(_) => {
            let one: ProcessRecord = serde_json::from_value(value).context("进程信息格式错误")?;
            Ok(vec![one])
        }
        Value::Null => Ok(Vec::new()),
        _ => bail!("进程信息格式错误"),
    }
}

fn is_antigravity_command_line(command_line: &str) -> bool {
    let lower = command_line.to_ascii_lowercase();
    (lower.contains("--app_data_dir") && lower.contains("antigravity"))
        || lower.contains("\\antigravity\\")
        || lower.contains("/antigravity/")
}

fn split_command_line(command_line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote_char: Option<char> = None;

    for ch in command_line.chars() {
        match quote_char {
            Some(quote) if ch == quote => {
                quote_char = None;
            }
            Some(_) => current.push(ch),
            None => {
                if ch == '"' || ch == '\'' {
                    quote_char = Some(ch);
                } else if ch.is_whitespace() {
                    if !current.is_empty() {
                        tokens.push(current.clone());
                        current.clear();
                    }
                } else {
                    current.push(ch);
                }
            }
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
}

fn extract_flag_value(command_line: &str, flag: &str) -> Option<String> {
    let tokens = split_command_line(command_line);
    for (index, token) in tokens.iter().enumerate() {
        if token.eq_ignore_ascii_case(flag) {
            if let Some(next) = tokens.get(index + 1) {
                return Some(next.trim().to_string());
            }
        }

        if let Some(raw) = token.strip_prefix(&format!("{flag}=")) {
            if !raw.trim().is_empty() {
                return Some(raw.trim().to_string());
            }
        }
    }
    None
}

async fn listening_ports(pid: u32) -> Result<Vec<u16>> {
    let script = format!(
        "$ports = Get-NetTCPConnection -State Listen -OwningProcess {pid} -ErrorAction SilentlyContinue | Select-Object -ExpandProperty LocalPort; if (-not $ports) {{ '[]' }} else {{ $ports | Sort-Object -Unique | ConvertTo-Json -Compress }}"
    );
    let output = run_powershell(&script).await?;
    parse_ports_from_json(&output)
}

fn parse_ports_from_json(raw_json: &str) -> Result<Vec<u16>> {
    let value: Value = serde_json::from_str(raw_json).context("读取端口信息失败（JSON 解析错误）")?;
    let mut ports = BTreeSet::new();

    match value {
        Value::Array(values) => {
            for value in values {
                if let Some(port) = value_to_u16(&value) {
                    ports.insert(port);
                }
            }
        }
        Value::Null => {}
        scalar => {
            if let Some(port) = value_to_u16(&scalar) {
                ports.insert(port);
            }
        }
    }

    Ok(ports.into_iter().collect())
}

fn value_to_u16(value: &Value) -> Option<u16> {
    match value {
        Value::Number(number) => number.as_u64().and_then(|v| u16::try_from(v).ok()),
        Value::String(text) => text.trim().parse::<u16>().ok(),
        _ => None,
    }
}

async fn find_working_https_port(
    client: &reqwest::Client,
    extra_headers: &HeaderMap,
    process: &AntigravityProcessInfo,
    ports: &[u16],
) -> Result<u16> {
    for port in ports {
        let result = send_request(
            client,
            extra_headers,
            "https",
            *port,
            &process.csrf_token,
            PATH_UNLEASH_DATA,
            &unleash_request_body(),
        )
        .await;

        if result.is_ok() {
            return Ok(*port);
        }
    }

    bail!("没有探测到可用的本地 HTTPS API 端口")
}

fn model_quotas_from_payload(payload: &Value) -> Result<Vec<ModelQuota>> {
    validate_code(payload)?;

    if let Some(configs) = payload
        .get("userStatus")
        .and_then(|value| value.get("cascadeModelConfigData"))
        .and_then(|value| value.get("clientModelConfigs"))
        .and_then(Value::as_array)
    {
        return Ok(parse_model_quotas(configs));
    }

    if let Some(configs) = payload.get("clientModelConfigs").and_then(Value::as_array) {
        return Ok(parse_model_quotas(configs));
    }

    bail!("响应中缺少 clientModelConfigs")
}

fn validate_code(payload: &Value) -> Result<()> {
    let Some(code_value) = payload.get("code") else {
        return Ok(());
    };

    let is_ok = match code_value {
        Value::Number(number) => number.as_i64().map(|value| value == 0).unwrap_or(false),
        Value::String(text) => {
            let lower = text.to_ascii_lowercase();
            lower == "ok" || lower == "success" || lower == "0"
        }
        _ => false,
    };

    if is_ok {
        Ok(())
    } else {
        bail!("Antigravity 返回异常 code: {code_value}");
    }
}

fn parse_model_quotas(configs: &[Value]) -> Vec<ModelQuota> {
    let mut quotas = Vec::new();

    for config in configs {
        let model_id = config
            .get("modelOrAlias")
            .and_then(|value| value.get("model"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let label = config
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or(&model_id)
            .trim()
            .to_string();

        if model_id.is_empty() && label.is_empty() {
            continue;
        }

        let quota_info = config.get("quotaInfo");
        let remaining_fraction = quota_info.and_then(|value| value.get("remainingFraction")).and_then(value_to_f64);
        let reset_time = quota_info
            .and_then(|value| value.get("resetTime"))
            .and_then(Value::as_str)
            .map(ToString::to_string);

        if remaining_fraction.is_none() && reset_time.is_none() {
            continue;
        }

        quotas.push(ModelQuota {
            label,
            model_id,
            remaining_fraction,
            reset_time,
        });
    }

    quotas
}

fn value_to_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn select_representative_quota(model_quotas: &[ModelQuota]) -> Option<ModelQuota> {
    let normalized: Vec<NormalizedModelQuota> = model_quotas.iter().map(normalize_quota).collect();

    if let Some(value) = representative_for_family(ModelFamily::Claude, &normalized) {
        return Some(value);
    }
    if let Some(value) = representative_for_family(ModelFamily::GeminiPro, &normalized) {
        return Some(value);
    }
    if let Some(value) = representative_for_family(ModelFamily::GeminiFlash, &normalized) {
        return Some(value);
    }
    fallback_representative(&normalized)
}

fn normalize_quota(quota: &ModelQuota) -> NormalizedModelQuota {
    let model_id = quota.model_id.to_ascii_lowercase();
    let label = quota.label.to_ascii_lowercase();
    let family = detect_family(&model_id, &label);

    let is_lite = model_id.contains("lite") || label.contains("lite");
    let is_autocomplete = model_id.contains("autocomplete")
        || label.contains("autocomplete")
        || model_id.starts_with("tab_");
    let is_low_priority_gemini_pro =
        model_id.contains("pro-low") || (label.contains("pro") && label.contains("low"));

    let selection_priority = match family {
        ModelFamily::Claude => Some(0),
        ModelFamily::GeminiPro => {
            if is_low_priority_gemini_pro {
                Some(0)
            } else if !is_lite && !is_autocomplete {
                Some(1)
            } else {
                None
            }
        }
        ModelFamily::GeminiFlash => {
            if !is_lite && !is_autocomplete {
                Some(0)
            } else {
                None
            }
        }
        ModelFamily::Unknown => None,
    };

    NormalizedModelQuota {
        quota: quota.clone(),
        family,
        selection_priority,
    }
}

fn detect_family(model_id: &str, label: &str) -> ModelFamily {
    family_from_text(model_id).or_else(|| family_from_text(label)).unwrap_or(ModelFamily::Unknown)
}

fn family_from_text(text: &str) -> Option<ModelFamily> {
    if text.contains("claude") {
        return Some(ModelFamily::Claude);
    }
    if text.contains("gemini") && text.contains("pro") {
        return Some(ModelFamily::GeminiPro);
    }
    if text.contains("gemini") && text.contains("flash") {
        return Some(ModelFamily::GeminiFlash);
    }
    None
}

fn representative_for_family<'a>(
    family: ModelFamily,
    normalized: &'a [NormalizedModelQuota],
) -> Option<ModelQuota> {
    normalized
        .iter()
        .filter(|item| item.family == family && item.selection_priority.is_some())
        .min_by(|left, right| compare_representative(left, right))
        .map(|item| item.quota.clone())
}

fn fallback_representative(normalized: &[NormalizedModelQuota]) -> Option<ModelQuota> {
    normalized
        .iter()
        .min_by(|left, right| compare_fallback(left, right))
        .map(|item| item.quota.clone())
}

fn compare_representative(left: &NormalizedModelQuota, right: &NormalizedModelQuota) -> std::cmp::Ordering {
    let left_priority = left.selection_priority.unwrap_or(i32::MAX);
    let right_priority = right.selection_priority.unwrap_or(i32::MAX);
    if left_priority != right_priority {
        return left_priority.cmp(&right_priority);
    }

    let left_has_remaining = left.quota.remaining_fraction.is_some();
    let right_has_remaining = right.quota.remaining_fraction.is_some();
    if left_has_remaining != right_has_remaining {
        return if left_has_remaining {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        };
    }

    remaining_percent(left.quota.remaining_fraction)
        .partial_cmp(&remaining_percent(right.quota.remaining_fraction))
        .unwrap_or(std::cmp::Ordering::Equal)
}

fn compare_fallback(left: &NormalizedModelQuota, right: &NormalizedModelQuota) -> std::cmp::Ordering {
    let left_has_remaining = left.quota.remaining_fraction.is_some();
    let right_has_remaining = right.quota.remaining_fraction.is_some();
    if left_has_remaining != right_has_remaining {
        return if left_has_remaining {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        };
    }

    let by_remaining = remaining_percent(left.quota.remaining_fraction)
        .partial_cmp(&remaining_percent(right.quota.remaining_fraction))
        .unwrap_or(std::cmp::Ordering::Equal);
    if by_remaining != std::cmp::Ordering::Equal {
        return by_remaining;
    }

    left.quota
        .label
        .to_ascii_lowercase()
        .cmp(&right.quota.label.to_ascii_lowercase())
}

fn remaining_percent(remaining_fraction: Option<f64>) -> f64 {
    let fraction = remaining_fraction.unwrap_or(0.0);
    (fraction * 100.0).clamp(0.0, 100.0)
}

fn format_reset_text(raw: Option<&str>) -> String {
    let Some(raw) = raw else {
        return "--".into();
    };

    if let Ok(date_time) = DateTime::parse_from_rfc3339(raw) {
        return date_time
            .with_timezone(&Local)
            .format("%Y-%m-%d %H:%M")
            .to_string();
    }

    if let Ok(seconds) = raw.parse::<f64>() {
        if let Some(datetime) = Local.timestamp_opt(seconds as i64, 0).single() {
            return datetime.format("%Y-%m-%d %H:%M").to_string();
        }
    }

    raw.to_string()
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

async fn run_powershell(script: &str) -> Result<String> {
    let command = format!(
        "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; {}",
        script
    );

    let candidates = ["pwsh.exe", "powershell.exe"];
    let mut last_error: Option<anyhow::Error> = None;
    let mut output = None;

    for shell in candidates {
        match Command::new(shell)
            .arg("-NoProfile")
            .arg("-NonInteractive")
            .arg("-Command")
            .arg(&command)
            .output()
            .await
        {
            Ok(value) => {
                output = Some(value);
                break;
            }
            Err(error) => {
                last_error = Some(anyhow!("{} 启动失败: {}", shell, error));
            }
        }
    }

    let output = match output {
        Some(value) => value,
        None => {
            let detail = last_error
                .map(|error| error.to_string())
                .unwrap_or_else(|| "未找到可用 PowerShell 可执行文件".to_string());
            bail!("执行 PowerShell 命令失败: {}", detail);
        }
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.is_empty() {
            bail!("PowerShell 命令执行失败");
        }
        bail!("PowerShell 命令执行失败: {stderr}");
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn build_headers(headers: &HashMap<String, String>) -> Result<HeaderMap> {
    let mut header_map = HeaderMap::new();
    for (key, value) in headers {
        let name = HeaderName::from_bytes(key.as_bytes())
            .with_context(|| format!("Invalid header name: {key}"))?;
        let header_value =
            HeaderValue::from_str(value).with_context(|| format!("Invalid header value for {key}"))?;
        header_map.insert(name, header_value);
    }
    Ok(header_map)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        extract_flag_value, model_quotas_from_payload, parse_ports_from_json, parse_process_records,
        remaining_percent, select_representative_quota,
    };

    #[test]
    fn extract_flag_value_supports_space_and_equals_formats() {
        let command_line = r#"language_server_windows_x64.exe --csrf_token abc --extension_server_port=5347 --app_data_dir antigravity"#;

        assert_eq!(
            extract_flag_value(command_line, "--csrf_token").as_deref(),
            Some("abc")
        );
        assert_eq!(
            extract_flag_value(command_line, "--extension_server_port").as_deref(),
            Some("5347")
        );
    }

    #[test]
    fn parse_process_records_handles_single_object_and_array() {
        let single = r#"{"ProcessId":123,"CommandLine":"abc"}"#;
        let array = r#"[{"ProcessId":123,"CommandLine":"abc"},{"ProcessId":456,"CommandLine":"def"}]"#;

        assert_eq!(
            parse_process_records(single).expect("single object should parse").len(),
            1
        );
        assert_eq!(
            parse_process_records(array).expect("array should parse").len(),
            2
        );
    }

    #[test]
    fn parse_ports_from_json_accepts_scalar_or_array() {
        assert_eq!(
            parse_ports_from_json("5347").expect("scalar should parse"),
            vec![5347]
        );
        assert_eq!(
            parse_ports_from_json("[5347, 4792, 4792]").expect("array should parse"),
            vec![4792, 5347]
        );
    }

    #[test]
    fn model_selection_prefers_claude_family() {
        let payload = json!({
            "code": 0,
            "userStatus": {
                "cascadeModelConfigData": {
                    "clientModelConfigs": [
                        {
                            "label": "Gemini Pro",
                            "modelOrAlias": { "model": "gemini_2_5_pro" },
                            "quotaInfo": { "remainingFraction": 0.9, "resetTime": "2026-04-11T00:00:00Z" }
                        },
                        {
                            "label": "Claude Sonnet",
                            "modelOrAlias": { "model": "claude_sonnet_4" },
                            "quotaInfo": { "remainingFraction": 0.2, "resetTime": "2026-04-11T00:00:00Z" }
                        }
                    ]
                }
            }
        });

        let quotas = model_quotas_from_payload(&payload).expect("payload should parse");
        let selected = select_representative_quota(&quotas).expect("should select representative");

        assert_eq!(selected.model_id, "claude_sonnet_4");
        assert_eq!(remaining_percent(selected.remaining_fraction), 20.0);
    }
}
