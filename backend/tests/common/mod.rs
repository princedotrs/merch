//! Shared integration-test helpers.
//!
//! Each test uses `#[sqlx::test]`, which creates a fresh database, runs
//! `./migrations`, and hands the test a `PgPool`.
#![allow(dead_code)]

use std::sync::Arc;

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use task_api::{
    auth::jwt::issue_token,
    build_router,
    cache::InMemoryCache,
    config::Config,
    email::DevEmailSender,
    models::{Role, User},
    AppState,
};
use tower::ServiceExt;

pub fn test_state(pool: PgPool) -> AppState {
    AppState::new(
        pool.clone(),
        Arc::new(InMemoryCache::new()),
        Arc::new(DevEmailSender::new(pool)),
        Config::for_tests(),
    )
}

pub fn test_app(pool: PgPool) -> Router {
    build_router(test_state(pool))
}

/// Sends a request through the router; returns status and parsed JSON body
/// (`Value::Null` for empty bodies).
pub async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = match body {
        Some(json) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };

    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (status, json)
}

pub async fn get(app: &Router, uri: &str, token: Option<&str>) -> (StatusCode, Value) {
    send(app, Method::GET, uri, token, None).await
}

pub async fn post(
    app: &Router,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    send(app, Method::POST, uri, token, Some(body)).await
}

pub async fn patch(
    app: &Router,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    send(app, Method::PATCH, uri, token, Some(body)).await
}

/// Inserts a user directly (bypassing seed/auth) with an unusable password hash.
pub async fn insert_user(pool: &PgPool, full_name: &str, email: &str, role: Role) -> User {
    sqlx::query_as::<_, User>(
        "INSERT INTO users (full_name, email, hashed_password, role)
         VALUES ($1, $2, 'not-a-real-hash', $3)
         RETURNING *",
    )
    .bind(full_name)
    .bind(email)
    .bind(role)
    .fetch_one(pool)
    .await
    .expect("insert user")
}

/// Mints a JWT for a user without going through the 2FA flow.
pub fn token_for(user: &User) -> String {
    issue_token(&Config::for_tests(), user)
        .expect("issue token")
        .0
}

pub async fn admin_and_staff(pool: &PgPool) -> (User, String, User, String) {
    let admin = insert_user(pool, "Admin", "admin@example.com", Role::Admin).await;
    let staff = insert_user(pool, "James Bond", "jamesbond@example.com", Role::Staff).await;
    let (at, st) = (token_for(&admin), token_for(&staff));
    (admin, at, staff, st)
}
