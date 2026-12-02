//! Thin HTTP adapters for the auth endpoints; logic lives in `service`.

use axum::{
    extract::{rejection::JsonRejection, State},
    Json,
};

use super::{
    dto::{LoginRequest, LoginResponse, TokenResponse, VerifyTwoFactorRequest},
    service, AuthUser,
};
use crate::{
    error::{AppError, AppResult},
    models::UserDto,
    state::AppState,
};

/// Unwraps a JSON body, turning axum's rejection (bad content type, invalid
/// JSON, missing fields) into our standard `bad_request` error body.
pub fn json_body<T>(body: Result<Json<T>, JsonRejection>) -> AppResult<T> {
    body.map(|Json(value)| value)
        .map_err(|e| AppError::BadRequest(e.body_text()))
}

pub async fn login(
    State(state): State<AppState>,
    body: Result<Json<LoginRequest>, JsonRejection>,
) -> AppResult<Json<LoginResponse>> {
    let req = json_body(body)?;
    Ok(Json(
        service::login(&state, &req.email, &req.password).await?,
    ))
}

pub async fn verify_two_factor(
    State(state): State<AppState>,
    body: Result<Json<VerifyTwoFactorRequest>, JsonRejection>,
) -> AppResult<Json<TokenResponse>> {
    let req = json_body(body)?;
    Ok(Json(
        service::verify_two_factor(&state, &req.login_challenge_id, &req.code).await?,
    ))
}

pub async fn me(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<UserDto>> {
    Ok(Json(service::me(&state, user.id).await?))
}
