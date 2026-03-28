use anyhow::{anyhow, Result};
use reqwest::Client;
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use tokio::time::{sleep, Duration};

use crate::config::{save_config, SharedConfig};
use crate::models::*;

pub const DEFAULT_BASE_URL: &str = "https://ilinkai.weixin.qq.com";

/// Generate random WeChat UIN
fn random_wechat_uin() -> String {
    use rand::Rng;
    let val: u32 = rand::thread_rng().gen();
    STANDARD.encode(val.to_string())
}

/// Set common headers for requests
pub fn set_common_headers(req: reqwest::RequestBuilder, token: &str) -> reqwest::RequestBuilder {
    let mut req = req
        .header("Content-Type", "application/json")
        .header("AuthorizationType", "ilink_bot_token")
        .header("X-WECHAT-UIN", random_wechat_uin());

    if !token.is_empty() {
        req = req.header("Authorization", format!("Bearer {}", token));
    }
    req
}

/// Get bot config (for typing ticket)
pub async fn get_bot_config(client: &Client, user: &UserConfig) -> Result<String> {
    let req_data = GetConfigRequest {
        ilink_user_id: user.ilink_user_id.clone(),
        context_token: user.context_token.clone(),
        base_info: BaseInfo::default(),
    };

    let req = client.post(format!("{}/ilink/bot/getconfig", DEFAULT_BASE_URL))
        .json(&req_data);

    let req = set_common_headers(req, &user.bot_token);

    let resp = req
        .timeout(Duration::from_secs(10))
        .send()
        .await?;

    let res: BotConfigResponse = resp.json().await?;

    if res.ret != 0 {
        return Err(anyhow!("getconfig ret {}", res.ret));
    }

    Ok(res.typing_ticket)
}

/// Send typing status
pub async fn send_typing(client: &Client, user: &UserConfig, status: i32) -> Result<()> {
    let ticket = get_bot_config(client, user).await?;

    let req_data = SendTypingRequest {
        ilink_user_id: user.ilink_user_id.clone(),
        typing_ticket: ticket,
        status,
        base_info: BaseInfo::default(),
    };

    let req = client.post(format!("{}/ilink/bot/sendtyping", DEFAULT_BASE_URL))
        .json(&req_data);

    let req = set_common_headers(req, &user.bot_token);

    let resp = req
        .timeout(Duration::from_secs(10))
        .send()
        .await?;

    let res: ApiResponse = resp.json().await?;

    if res.ret != 0 {
        return Err(anyhow!("sendtyping ret {}", res.ret));
    }

    Ok(())
}

/// Send message
pub async fn send_message(
    client: &Client,
    user: &UserConfig,
    to: &str,
    text: &str,
    context_token: &str,
) -> Result<()> {
    use rand::Rng;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let random_bytes: [u8; 4] = rand::thread_rng().gen();
    let client_id = format!(
        "openclaw-weixin:{}-{}",
        timestamp,
        URL_SAFE_NO_PAD.encode(random_bytes)
    );

    let req_data = SendMessageRequest {
        msg: SendMessageMsg {
            from_user_id: "",
            to_user_id: to.to_string(),
            client_id,
            message_type: 2,
            message_state: 2,
            context_token: context_token.to_string(),
            item_list: vec![SendMessageItem {
                msg_type: 1,
                text_item: TextItemData {
                    text: text.to_string(),
                },
            }],
        },
        base_info: BaseInfo { channel_version: "1.0.2" },
    };

    let req = client.post(format!("{}/ilink/bot/sendmessage", DEFAULT_BASE_URL))
        .json(&req_data);

    let req = set_common_headers(req, &user.bot_token);

    let resp = req
        .timeout(Duration::from_secs(10))
        .send()
        .await?;

    let status = resp.status();
    let body = resp.text().await?;

    if !status.is_success() {
        return Err(anyhow!("HTTP {}: {}", status, body));
    }

    // Try to parse as ApiResponse, but handle cases where fields are missing
    let res: ApiResponse = match serde_json::from_str(&body) {
        Ok(r) => r,
        Err(_) => {
            // If we can't parse, check if body contains error info
            return Err(anyhow!("Failed to parse response: {}", body));
        }
    };

    // Check for errors - some responses might not have ret field
    if res.ret != 0 {
        let msg = if !res.errmsg.is_empty() {
            res.errmsg
        } else if !res.err_msg.is_empty() {
            res.err_msg
        } else if !res.msg.is_empty() {
                res.msg
        } else {
            body
        };
        return Err(anyhow!("API Error: ret={}, errcode={}, msg={}", res.ret, res.errcode, msg));
    }

    if res.errcode != 0 {
        let msg = if !res.errmsg.is_empty() {
            res.errmsg
        } else if !res.err_msg.is_empty() {
            res.err_msg
        } else {
            body
        };
        return Err(anyhow!("API Error: ret={}, errcode={}, msg={}", res.ret, res.errcode, msg));
    }

    Ok(())
}

/// Monitor WeChat messages (long polling)
pub async fn monitor_weixin(config: SharedConfig, bot_id: String, config_path: String) {
    println!("[Bot: {}] Started listening for messages...", bot_id);

    let client = Client::builder()
        .timeout(Duration::from_secs(45))
        .build()
        .unwrap();

    loop {
        // Get current user config
        let (bot_token, get_updates_buf) = {
            let cfg = config.lock().await;
            let user = match cfg.bots.get(&bot_id) {
                Some(u) => u.clone(),
                None => {
                    println!("[Bot: {}] Bot not found in config, stopping monitor", bot_id);
                    return;
                }
            };
            (user.bot_token, user.get_updates_buf)
        };

        let req_data = GetUpdatesRequest {
            get_updates_buf,
            base_info: BaseInfo::default(),
        };

        let req = client.post(format!("{}/ilink/bot/getupdates", DEFAULT_BASE_URL))
            .json(&req_data);

        let req = set_common_headers(req, &bot_token);

        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[Bot: {}] Request error: {}", bot_id, e);
                sleep(Duration::from_secs(2)).await;
                continue;
            }
        };

        let status = resp.status();
        let body = match resp.text().await {
            Ok(b) => b,
            Err(_) => {
                sleep(Duration::from_secs(2)).await;
                continue;
            }
        };

        if !status.is_success() {
            eprintln!("[Bot: {}] HTTP error: {} - body: {}", bot_id, status, body);
            sleep(Duration::from_secs(2)).await;
            continue;
        }

        let update_res: UpdateResponse = match serde_json::from_str(&body) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[Bot: {}] JSON parse error: {} - body: {}", bot_id, e, body);
                sleep(Duration::from_secs(2)).await;
                continue;
            }
        };

        if update_res.ret != 0 || update_res.errcode != 0 {
            eprintln!("[Bot: {}] API error: ret={}, errcode={}", bot_id, update_res.ret, update_res.errcode);
            sleep(Duration::from_secs(2)).await;
            continue;
        }

        // Debug: show if we received any messages
        if !update_res.msgs.is_empty() {
            println!("[Bot: {}] Received {} messages", bot_id, update_res.msgs.len());
        }

        // Update get_updates_buf if present
        if !update_res.get_updates_buf.is_empty() {
            {
                let mut cfg = config.lock().await;
                if let Some(user) = cfg.bots.get_mut(&bot_id) {
                    user.get_updates_buf = update_res.get_updates_buf.clone();
                }
            }
            let _ = save_config(&config, &config_path).await;
        }

        // Process messages
        for msg in update_res.msgs {
            if !msg.from_user_id.is_empty() {
                if !msg.context_token.is_empty() {
                    {
                        let mut cfg = config.lock().await;
                        if let Some(user) = cfg.bots.get_mut(&bot_id) {
                            user.context_token = msg.context_token.clone();
                        }
                    }
                    let _ = save_config(&config, &config_path).await;
                }
            }

            for item in msg.item_list {
                if item.msg_type == 1 {
                    if let Some(text_item) = &item.text_item {
                        if !text_item.text.is_empty() {
                            println!(
                                "\n[Bot: {} | Message from {}]: {}",
                                bot_id, msg.from_user_id, text_item.text
                            );
                            print!("> ");
                            use std::io::Write;
                            let _ = std::io::stdout().flush();
                        }
                    }
                } else {
                    println!(
                        "\n[Bot: {} | Message from {}]: <Media/Other type {}>",
                        bot_id, msg.from_user_id, item.msg_type
                    );
                    print!("> ");
                    use std::io::Write;
                    let _ = std::io::stdout().flush();
                }
            }
        }
    }
}
