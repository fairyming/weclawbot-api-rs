use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Json,
    routing::post,
    Router,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::Arc;

use crate::config::SharedConfig;
use crate::models::UserConfig;
use crate::weixin::{send_message, send_typing};

#[derive(Debug, Serialize)]
pub struct ApiResponse {
    pub code: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ApiResponse {
    pub fn success() -> Self {
        Self {
            code: 200,
            message: Some("OK".to_string()),
            error: None,
        }
    }

    pub fn error(code: u16, msg: &str) -> Self {
        Self {
            code,
            message: None,
            error: Some(msg.to_string()),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct MessagesRequest {
    pub bot_id: Option<String>,
    pub text: Option<String>,
    pub token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TypingRequest {
    pub bot_id: Option<String>,
    pub status: Option<i32>,
    pub token: Option<String>,
}

pub struct AppState {
    pub config: SharedConfig,
    pub client: Client,
}

pub fn create_api_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/messages", post(handle_messages_simple))
        .route("/typing", post(handle_typing_simple))
        .route("/bots/{bot_id}/messages", post(handle_messages))
        .route("/bots/{bot_id}/typing", post(handle_typing))
        .with_state(state)
}

async fn handle_messages(
    Path(bot_id_from_path): Path<String>,
    State(state): State<Arc<AppState>>,
    Json(body): Json<MessagesRequest>,
) -> Result<Json<ApiResponse>, (StatusCode, Json<ApiResponse>)> {
    // Prefer bot_id from body, fallback to path
    let bot_id = body.bot_id.as_deref().unwrap_or(&bot_id_from_path);
    let (user, _token) = authenticate(&state, bot_id, body.token.as_deref()).await?;

    let text = match body.text {
        Some(t) if !t.is_empty() => t,
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ApiResponse::error(400, "Missing text")),
            ));
        }
    };

    if user.ilink_user_id.is_empty() || user.context_token.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::error(400, "Context not ready")),
        ));
    }

    match send_message(&state.client, &user, &user.ilink_user_id, &text, &user.context_token).await
    {
        Ok(_) => Ok(Json(ApiResponse::success())),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::error(500, &e.to_string())),
        )),
    }
}

async fn handle_typing(
    Path(bot_id_from_path): Path<String>,
    State(state): State<Arc<AppState>>,
    Json(body): Json<TypingRequest>,
) -> Result<Json<ApiResponse>, (StatusCode, Json<ApiResponse>)> {
    // Prefer bot_id from body, fallback to path
    let bot_id = body.bot_id.as_deref().unwrap_or(&bot_id_from_path);
    let (user, _) = authenticate(&state, bot_id, body.token.as_deref()).await?;

    let status = body.status.unwrap_or(1);

    match send_typing(&state.client, &user, status).await {
        Ok(_) => Ok(Json(ApiResponse::success())),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::error(500, &e.to_string())),
        )),
    }
}

async fn handle_messages_simple(
    State(state): State<Arc<AppState>>,
    Json(body): Json<MessagesRequest>,
) -> Result<Json<ApiResponse>, (StatusCode, Json<ApiResponse>)> {
    let bot_id = match &body.bot_id {
        Some(id) if !id.is_empty() => id.clone(),
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ApiResponse::error(400, "Missing bot_id")),
            ));
        }
    };

    let (user, _token) = authenticate(&state, &bot_id, body.token.as_deref()).await?;

    let text = match &body.text {
        Some(t) if !t.is_empty() => t.clone(),
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ApiResponse::error(400, "Missing text")),
            ));
        }
    };

    if user.ilink_user_id.is_empty() || user.context_token.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::error(400, "Context not ready")),
        ));
    }

    match send_message(&state.client, &user, &user.ilink_user_id, &text, &user.context_token).await
    {
        Ok(_) => Ok(Json(ApiResponse::success())),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::error(500, &e.to_string())),
        )),
    }
}

async fn handle_typing_simple(
    State(state): State<Arc<AppState>>,
    Json(body): Json<TypingRequest>,
) -> Result<Json<ApiResponse>, (StatusCode, Json<ApiResponse>)> {
    let bot_id = match &body.bot_id {
        Some(id) if !id.is_empty() => id.clone(),
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ApiResponse::error(400, "Missing bot_id")),
            ));
        }
    };

    let (user, _) = authenticate(&state, &bot_id, body.token.as_deref()).await?;

    let status = body.status.unwrap_or(1);

    match send_typing(&state.client, &user, status).await {
        Ok(_) => Ok(Json(ApiResponse::success())),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::error(500, &e.to_string())),
        )),
    }
}

async fn authenticate(
    state: &AppState,
    bot_id: &str,
    token_param: Option<&str>,
) -> Result<(UserConfig, String), (StatusCode, Json<ApiResponse>)> {
    // Get token from body
    let token = match token_param {
        Some(t) if !t.is_empty() => t.to_string(),
        _ => {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(ApiResponse::error(401, "Unauthorized")),
            ));
        }
    };

    // Get user config
    let user = {
        let cfg = state.config.lock().await;
        match cfg.bots.get(bot_id) {
            Some(u) => u.clone(),
            None => {
                return Err((
                    StatusCode::NOT_FOUND,
                    Json(ApiResponse::error(404, "Bot not found")),
                ));
            }
        }
    };

    // Validate token
    if user.api_token != token {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(ApiResponse::error(401, "Unauthorized")),
        ));
    }

    Ok((user, token))
}

pub async fn start_api_server(state: Arc<AppState>, port: u16) {
    let app = create_api_router(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
