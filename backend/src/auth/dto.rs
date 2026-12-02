//! Request/response bodies for the auth endpoints (see docs/api-contract.md).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::UserDto;

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

/// Returned after a correct password. Deliberately carries no token: the
/// client must complete the email 2FA step first.
#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub login_challenge_id: Uuid,
    pub expires_at: DateTime<Utc>,
    pub message: String,
}

/// Fields are plain strings so malformed values produce our own 400 messages
/// rather than a generic deserialization error.
#[derive(Debug, Deserialize)]
pub struct VerifyTwoFactorRequest {
    pub login_challenge_id: String,
    pub code: String,
}

#[derive(Debug, Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub user: UserDto,
}
