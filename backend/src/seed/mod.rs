//! Development-only seeding of the two demo accounts.

use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use serde::Serialize;

use crate::{
    auth::password::hash_password,
    error::AppResult,
    models::{Role, UserDto},
    state::AppState,
    users::repo,
};

/// Routes: POST /seed/users (mounted only when dev endpoints are enabled).
pub fn router() -> Router<AppState> {
    Router::new().route("/seed/users", post(seed_users))
}

struct SeedUser {
    full_name: &'static str,
    email: &'static str,
    password: &'static str,
    role: Role,
}

const SEED_USERS: [SeedUser; 2] = [
    SeedUser {
        full_name: "Admin",
        email: "admin@example.com",
        password: "Admin@12345",
        role: Role::Admin,
    },
    SeedUser {
        full_name: "James Bond",
        email: "jamesbond@example.com",
        password: "Bond@007007",
        role: Role::Staff,
    },
];

#[derive(Debug, Serialize)]
pub struct Credential {
    pub email: &'static str,
    pub password: &'static str,
}

#[derive(Debug, Serialize)]
pub struct SeedResponse {
    pub users: Vec<UserDto>,
    pub credentials: Vec<Credential>,
}

/// Creates the demo users, or resets their name/password/role if they exist.
/// Safe to call repeatedly.
async fn seed_users(State(state): State<AppState>) -> AppResult<(StatusCode, Json<SeedResponse>)> {
    let mut users = Vec::with_capacity(SEED_USERS.len());
    let mut credentials = Vec::with_capacity(SEED_USERS.len());
    for seed in &SEED_USERS {
        let hashed = hash_password(seed.password.to_string()).await?;
        let user =
            repo::upsert(&state.pool, seed.full_name, seed.email, &hashed, seed.role).await?;
        users.push(UserDto::from(&user));
        credentials.push(Credential {
            email: seed.email,
            password: seed.password,
        });
    }
    Ok((
        StatusCode::CREATED,
        Json(SeedResponse { users, credentials }),
    ))
}
