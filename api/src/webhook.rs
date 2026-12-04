use crate::error::{AppError, AppResult};
use crate::models::MetaWebhook;
use crate::state::AppState;
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::Sha256;
use std::collections::HashMap;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Deserialize)]
pub struct VerifyQuery {
    #[serde(rename = "hub.mode")]
    hub_mode: Option<String>,
    #[serde(rename = "hub.verify_token")]
    hub_verify_token: Option<String>,
    #[serde(rename = "hub.challenge")]
    hub_challenge: Option<String>,
}

pub async fn verify(
    State(state): State<AppState>,
    Query(query): Query<VerifyQuery>,
) -> impl IntoResponse {
    let expected = &state.config.meta_verify_token;
    if expected.is_empty() {
        tracing::warn!("META_VERIFY_TOKEN is empty — webhook verification will fail until set");
    }

    if query.hub_mode.as_deref() == Some("subscribe")
        && query.hub_verify_token.as_deref() == Some(expected.as_str())
        && query.hub_challenge.is_some()
    {
        let challenge = query.hub_challenge.unwrap_or_default();
        tracing::info!("webhook verified");
        return (StatusCode::OK, challenge).into_response();
    }

    tracing::warn!("webhook verification failed");
    (StatusCode::FORBIDDEN, "verification failed").into_response()
}

pub async fn receive(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<impl IntoResponse> {
    verify_signature(&state, &headers, &body)?;

    let payload: MetaWebhook = serde_json::from_slice(&body).map_err(|e| {
        AppError::BadRequest(format!("invalid webhook JSON: {e}"))
    })?;

    if payload.object.as_deref() != Some("page") {
        return Ok((StatusCode::OK, Json(serde_json::json!({ "status": "ignored" }))));
    }

    let mut ingested = 0u32;
    for entry in payload.entry.unwrap_or_default() {
        let page_id = entry.id.unwrap_or_else(|| "unknown_page".into());
        for event in entry.messaging.unwrap_or_default() {
            let Some(message) = event.message else {
                continue;
            };
            if message.is_echo.unwrap_or(false) {
                continue;
            }
            let Some(text) = message.text.filter(|t| !t.is_empty()) else {
                continue;
            };
            let Some(psid) = event.sender.and_then(|s| s.id) else {
                continue;
            };

            state.db.upsert_inbound_message(
                &psid,
                &page_id,
                &text,
                message.mid.as_deref(),
                event.timestamp,
            )?;
            ingested += 1;
        }
    }

    tracing::info!(ingested, "webhook processed");
    Ok((
        StatusCode::OK,
        Json(serde_json::json!({ "status": "ok", "ingested": ingested })),
    ))
}

fn verify_signature(state: &AppState, headers: &HeaderMap, body: &Bytes) -> AppResult<()> {
    let secret = &state.config.meta_app_secret;
    if secret.is_empty() {
        // Local/dev convenience: allow unsigned payloads when secret is unset.
        tracing::debug!("META_APP_SECRET unset — skipping signature check");
        return Ok(());
    }

    let header = headers
        .get("X-Hub-Signature-256")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::Unauthorized)?;

    let provided = header
        .strip_prefix("sha256=")
        .ok_or_else(|| AppError::Unauthorized)?;

    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).map_err(AppError::internal)?;
    mac.update(body);
    let expected = hex::encode(mac.finalize().into_bytes());

    if !constant_time_eq(provided.as_bytes(), expected.as_bytes()) {
        return Err(AppError::Unauthorized);
    }
    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter()
        .zip(b.iter())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

/// Local smoke helper — invents a Meta-shaped inbound event without hitting Facebook.
pub async fn demo_inbound(
    State(state): State<AppState>,
    Json(body): Json<HashMap<String, String>>,
) -> AppResult<impl IntoResponse> {
    let text = body
        .get("text")
        .cloned()
        .unwrap_or_else(|| "Hello from demo customer".into());
    let (conversation, message) = state.db.seed_demo_inbound(&text)?;
    Ok(Json(serde_json::json!({
        "conversation": conversation,
        "message": message,
    })))
}
