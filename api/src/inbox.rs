use crate::auth::AuthUser;
use crate::error::{AppError, AppResult};
use crate::models::{AssignRequest, Conversation, Message, SendReplyRequest};
use crate::state::AppState;
use axum::{
    extract::{Path, State},
    Json,
};

pub async fn list_conversations(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<Conversation>>> {
    Ok(Json(state.db.list_conversations()?))
}

pub async fn get_conversation(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Conversation>> {
    let conversation = state
        .db
        .get_conversation(&id)?
        .ok_or(AppError::NotFound)?;
    Ok(Json(conversation))
}

pub async fn list_messages(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<Message>>> {
    if state.db.get_conversation(&id)?.is_none() {
        return Err(AppError::NotFound);
    }
    state.db.mark_read(&id)?;
    Ok(Json(state.db.list_messages(&id)?))
}

pub async fn send_reply(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(body): Json<SendReplyRequest>,
) -> AppResult<Json<Message>> {
    let text = body.body.trim().to_string();
    if text.is_empty() {
        return Err(AppError::BadRequest("body required".into()));
    }
    if text.chars().count() > 2000 {
        return Err(AppError::BadRequest("body too long".into()));
    }

    let conversation = state
        .db
        .get_conversation(&id)?
        .ok_or(AppError::NotFound)?;

    let mid = state
        .graph
        .send_text(&conversation.psid, &text)
        .await?;

    let message = state.db.insert_outbound_message(
        &id,
        &text,
        &user.0.id,
        mid.as_deref(),
    )?;
    Ok(Json(message))
}

pub async fn assign_conversation(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
    Json(body): Json<AssignRequest>,
) -> AppResult<Json<Conversation>> {
    let conversation = state
        .db
        .assign_conversation(&id, body.agent_id.as_deref())?;
    Ok(Json(conversation))
}
