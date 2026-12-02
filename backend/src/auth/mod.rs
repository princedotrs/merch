//! Authentication: password login → email 2FA challenge → JWT.

pub mod dto;
pub mod extractors;
pub mod handlers;
pub mod jwt;
pub mod password;
pub mod service;
pub mod two_factor;

use axum::{
    routing::{get, post},
    Router,
};

use crate::state::AppState;

pub use extractors::{AdminUser, AuthUser};

/// Routes: POST /auth/login, POST /auth/verify-2fa, GET /auth/me.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/login", post(handlers::login))
        .route("/auth/verify-2fa", post(handlers::verify_two_factor))
        .route("/auth/me", get(handlers::me))
}
