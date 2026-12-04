use crate::error::{AppError, AppResult};
use crate::models::{Agent, LoginRequest, LoginResponse};
use crate::state::AppState;
use axum::{
    extract::{FromRequestParts, State},
    http::request::Parts,
    Json,
};

pub struct AuthUser(pub Agent);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or(AppError::Unauthorized)?;

        let token = header
            .strip_prefix("Bearer ")
            .ok_or(AppError::Unauthorized)?;

        let agent = state
            .db
            .agent_by_token(token)?
            .ok_or(AppError::Unauthorized)?;
        Ok(AuthUser(agent))
    }
}

pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginRequest>,
) -> AppResult<Json<LoginResponse>> {
    let email = body.email.trim().to_lowercase();
    if email.is_empty() || body.password.is_empty() {
        return Err(AppError::BadRequest("email and password required".into()));
    }

    let agent = state
        .db
        .authenticate(&email, &body.password)?
        .ok_or(AppError::Unauthorized)?;
    let token = state.db.create_session(&agent.id)?;
    Ok(Json(LoginResponse { token, agent }))
}

pub async fn me(AuthUser(agent): AuthUser) -> Json<Agent> {
    Json(agent)
}

pub async fn list_agents(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<Agent>>> {
    Ok(Json(state.db.list_agents()?))
}
