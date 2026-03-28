use anyhow::Result;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use std::path::Path;
use std::sync::Arc;
use tokio::fs;
use tokio::sync::Mutex;

use crate::models::AppConfig;

pub const DEFAULT_CONFIG_PATH: &str = "./config/auth.json";

pub type SharedConfig = Arc<Mutex<AppConfig>>;

/// Create a new shared config
pub fn new_shared_config() -> SharedConfig {
    Arc::new(Mutex::new(AppConfig::default()))
}

/// Load config from file
pub async fn load_config(config: &SharedConfig, path: &str) -> Result<()> {
    let data = tokio::fs::read_to_string(path).await;
    match data {
        Ok(content) => {
            let parsed: AppConfig = serde_json::from_str(&content)?;
            let mut cfg = config.lock().await;
            *cfg = parsed;
        }
        Err(_) => {
            // File doesn't exist, use default
        }
    }
    Ok(())
}

/// Save config to file
pub async fn save_config(config: &SharedConfig, path: &str) -> Result<()> {
    let cfg = config.lock().await;
    let content = serde_json::to_string_pretty(&*cfg)?;

    // Ensure parent directory exists
    if let Some(parent) = Path::new(path).parent() {
        fs::create_dir_all(parent).await?;
    }

    fs::write(path, content).await?;
    Ok(())
}

/// Generate a random token
pub fn generate_token(n: usize) -> String {
    use rand::RngCore;
    let mut bytes = vec![0u8; n];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(&bytes)
}
