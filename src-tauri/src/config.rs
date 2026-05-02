use crate::types::AppConfig;
use anyhow::Result;
use std::path::PathBuf;
use std::fs;

/// Get the config file path
fn config_path() -> Result<PathBuf> {
    let dir = dirs::config_dir()
        .ok_or_else(|| anyhow::anyhow!("Cannot find config directory"))?;
    Ok(dir.join("codexbar").join("config.json"))
}

/// Load config from disk, or return defaults
pub fn load_config() -> AppConfig {
    match config_path() {
        Ok(path) => {
            if path.exists() {
                match fs::read_to_string(&path) {
                    Ok(content) => serde_json::from_str(&content)
                        .unwrap_or_default(),
                    Err(_) => AppConfig::default(),
                }
            } else {
                AppConfig::default()
            }
        }
        Err(_) => AppConfig::default(),
    }
}

/// Save config to disk
pub fn save_config(config: &AppConfig) -> Result<()> {
    let path = config_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(config)?;
    fs::write(&path, content)?;
    Ok(())
}
