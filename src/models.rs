use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// User configuration for a bot
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UserConfig {
    pub bot_token: String,
    pub bot_id: String,
    pub get_updates_buf: String,
    pub ilink_user_id: String,
    pub context_token: String,
    pub api_token: String,
}

/// Application configuration containing all bots
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub bots: HashMap<String, UserConfig>,
}

/// Base info for API requests
#[derive(Debug, Serialize)]
pub struct BaseInfo {
    pub channel_version: &'static str,
}

impl Default for BaseInfo {
    fn default() -> Self {
        Self {
            channel_version: "1.0.0",
        }
    }
}

/// QR code response
#[derive(Debug, Deserialize)]
pub struct QRCodeResponse {
    pub qrcode: String,
    pub qrcode_img_content: String,
}

/// QR code status response
#[derive(Debug, Deserialize)]
pub struct QRCodeStatusResponse {
    pub status: String,
    pub bot_token: String,
    pub ilink_bot_id: String,
    pub ilink_user_id: String,
}

/// Message item in a WeChat message
#[derive(Debug, Deserialize)]
pub struct MessageItem {
    #[serde(rename = "type")]
    pub msg_type: i32,
    pub text_item: Option<TextItem>,
}

#[derive(Debug, Deserialize)]
pub struct TextItem {
    pub text: String,
}

/// WeChat message
#[derive(Debug, Deserialize)]
pub struct WeixinMessage {
    pub from_user_id: String,
    pub context_token: String,
    pub item_list: Vec<MessageItem>,
}

/// Update response from getupdates API
#[derive(Debug, Deserialize)]
pub struct UpdateResponse {
    #[serde(default)]
    pub ret: i32,
    #[serde(default)]
    pub errcode: i32,
    #[serde(default)]
    pub get_updates_buf: String,
    #[serde(default)]
    pub sync_buf: String,
    #[serde(default)]
    pub longpolling_timeout_ms: i32,
    pub msgs: Vec<WeixinMessage>,
}

/// Bot config response
#[derive(Debug, Deserialize)]
pub struct BotConfigResponse {
    pub ret: i32,
    pub typing_ticket: String,
}

/// Generic API response
#[derive(Debug, Deserialize)]
pub struct ApiResponse {
    #[serde(default)]
    pub ret: i32,
    #[serde(default)]
    pub errcode: i32,
    #[serde(default)]
    pub errmsg: String,
    #[serde(default)]
    pub err_msg: String,
    #[serde(default)]
    pub msg: String,
}

/// Send message request body
#[derive(Debug, Serialize)]
pub struct SendMessageRequest {
    pub msg: SendMessageMsg,
    pub base_info: BaseInfo,
}

#[derive(Debug, Serialize)]
pub struct SendMessageMsg {
    pub from_user_id: &'static str,
    pub to_user_id: String,
    pub client_id: String,
    pub message_type: i32,
    pub message_state: i32,
    pub context_token: String,
    pub item_list: Vec<SendMessageItem>,
}

#[derive(Debug, Serialize)]
pub struct SendMessageItem {
    #[serde(rename = "type")]
    pub msg_type: i32,
    pub text_item: TextItemData,
}

#[derive(Debug, Serialize)]
pub struct TextItemData {
    pub text: String,
}

/// GetUpdates request
#[derive(Debug, Serialize)]
pub struct GetUpdatesRequest {
    pub get_updates_buf: String,
    pub base_info: BaseInfo,
}

/// GetConfig request
#[derive(Debug, Serialize)]
pub struct GetConfigRequest {
    pub ilink_user_id: String,
    pub context_token: String,
    pub base_info: BaseInfo,
}

/// SendTyping request
#[derive(Debug, Serialize)]
pub struct SendTypingRequest {
    pub ilink_user_id: String,
    pub typing_ticket: String,
    pub status: i32,
    pub base_info: BaseInfo,
}
