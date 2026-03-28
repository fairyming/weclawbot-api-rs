use anyhow::Result;
use qrcode::{QrCode, render::unicode};
use reqwest::Client;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::{sleep, Duration};

use crate::config::{generate_token, save_config, SharedConfig};
use crate::models::*;
use crate::weixin::{set_common_headers, DEFAULT_BASE_URL};

/// Do QR code login
pub async fn do_qr_login(
    config: SharedConfig,
    config_path: &str,
    active_user: Arc<Mutex<String>>,
) -> Result<String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(35))
        .build()?;

    'outer: loop {
        // Get QR code
        let resp = client
            .get(format!("{}/ilink/bot/get_bot_qrcode?bot_type=3", DEFAULT_BASE_URL))
            .send()
            .await?;

        let qr_res: QRCodeResponse = resp.json().await?;

        // Display QR code in terminal
        let code = QrCode::new(&qr_res.qrcode_img_content)?;
        let qr_string = code
            .render::<unicode::Dense1x2>()
            .dark_color(unicode::Dense1x2::Dark)
            .light_color(unicode::Dense1x2::Light)
            .build();

        println!("\n{}", qr_string);
        println!("Please scan the QR code to log in");

        // Poll for status
        loop {
            let req = client.get(format!(
                "{}/ilink/bot/get_qrcode_status?qrcode={}",
                DEFAULT_BASE_URL,
                urlencoding::encode(&qr_res.qrcode)
            ));

            let req = set_common_headers(req, "");
            let req = req.header("iLink-App-ClientVersion", "1");

            let resp = match req.send().await {
                Ok(r) => r,
                Err(_) => {
                    sleep(Duration::from_secs(1)).await;
                    continue;
                }
            };

            let status_res: QRCodeStatusResponse = match resp.json().await {
                Ok(s) => s,
                Err(_) => {
                    sleep(Duration::from_secs(1)).await;
                    continue;
                }
            };

            match status_res.status.as_str() {
                "wait" => {}
                "scaned" => {
                    println!("Scanned, please confirm on your phone...");
                }
                "expired" => {
                    println!("QR code expired, refreshing...");
                    continue 'outer;
                }
                "confirmed" => {
                    println!("Login confirmed! BotID: {}", status_res.ilink_bot_id);

                    let bot_id = status_res.ilink_bot_id.clone();

                    // Save to config
                    {
                        let mut cfg = config.lock().await;
                        let user = UserConfig {
                            bot_token: status_res.bot_token,
                            bot_id: bot_id.clone(),
                            ilink_user_id: status_res.ilink_user_id,
                            api_token: generate_token(16),
                            ..Default::default()
                        };
                        cfg.bots.insert(bot_id.clone(), user);

                        // Auto select if first bot
                        if cfg.bots.len() == 1 {
                            *active_user.lock().await = bot_id.clone();
                        }
                    }

                    let _ = save_config(&config, config_path).await;

                    return Ok(bot_id);
                }
                _ => {}
            }

            sleep(Duration::from_secs(1)).await;
        }
    }
}
