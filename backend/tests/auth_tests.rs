//! Integration tests for seeding, login + email 2FA, /auth/me and /users.

mod common;

use axum::{http::StatusCode, Router};
use common::*;
use serde_json::{json, Value};
use sqlx::PgPool;

const ADMIN_EMAIL: &str = "admin@example.com";
const ADMIN_PASSWORD: &str = "Admin@12345";
const STAFF_EMAIL: &str = "jamesbond@example.com";
const STAFF_PASSWORD: &str = "Bond@007007";

async fn seeded_app(pool: &PgPool) -> Router {
    let app = test_app(pool.clone());
    let (status, _) = post(&app, "/seed/users", None, json!({})).await;
    assert_eq!(status, StatusCode::CREATED);
    app
}

/// Logs in and returns the challenge id.
async fn login(app: &Router, email: &str, password: &str) -> String {
    let (status, body) = post(
        app,
        "/auth/login",
        None,
        json!({ "email": email, "password": password }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["login_challenge_id"].as_str().unwrap().to_string()
}

async fn latest_code(app: &Router, email: &str) -> String {
    let (status, body) = get(app, &format!("/dev/email-logs/latest?email={email}"), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["code"].as_str().unwrap().to_string()
}

async fn verify(app: &Router, challenge_id: &str, code: &str) -> (StatusCode, Value) {
    post(
        app,
        "/auth/verify-2fa",
        None,
        json!({ "login_challenge_id": challenge_id, "code": code }),
    )
    .await
}

/// A code guaranteed to differ from `code`.
fn wrong_code(code: &str) -> String {
    if code == "000000" { "111111" } else { "000000" }.to_string()
}

fn assert_unauthorized(status: StatusCode, body: &Value) {
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["error"]["code"], "unauthorized");
}

/// Full login → 2FA flow; returns the access token.
async fn full_login(app: &Router, email: &str, password: &str) -> String {
    let challenge = login(app, email, password).await;
    let code = latest_code(app, email).await;
    let (status, body) = verify(app, &challenge, &code).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["access_token"].as_str().unwrap().to_string()
}

#[sqlx::test]
async fn seed_creates_both_users_and_is_idempotent(pool: PgPool) {
    let app = test_app(pool.clone());
    let (status, first) = post(&app, "/seed/users", None, json!({})).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(first["users"][0]["email"], ADMIN_EMAIL);
    assert_eq!(first["users"][0]["full_name"], "Admin");
    assert_eq!(first["users"][0]["role"], "admin");
    assert_eq!(first["users"][1]["email"], STAFF_EMAIL);
    assert_eq!(first["users"][1]["full_name"], "James Bond");
    assert_eq!(first["users"][1]["role"], "staff");
    assert_eq!(
        first["credentials"],
        json!([
            { "email": ADMIN_EMAIL, "password": ADMIN_PASSWORD },
            { "email": STAFF_EMAIL, "password": STAFF_PASSWORD }
        ])
    );
    assert!(first["users"][0].get("hashed_password").is_none());

    let (status, second) = post(&app, "/seed/users", None, json!({})).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(first["users"][0]["id"], second["users"][0]["id"]);
    assert_eq!(first["users"][1]["id"], second["users"][1]["id"]);

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 2);

    let hash: String = sqlx::query_scalar("SELECT hashed_password FROM users WHERE email = $1")
        .bind(ADMIN_EMAIL)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(hash.starts_with("$argon2id$"));
}

#[sqlx::test]
async fn login_returns_challenge_without_token(pool: PgPool) {
    let app = seeded_app(&pool).await;
    let (status, body) = post(
        &app,
        "/auth/login",
        None,
        json!({ "email": "  JamesBond@Example.com ", "password": STAFF_PASSWORD }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(uuid::Uuid::parse_str(body["login_challenge_id"].as_str().unwrap()).is_ok());
    assert!(body["expires_at"].is_string());
    assert_eq!(
        body["message"],
        "Verification code sent to j***@example.com"
    );
    assert!(body.get("access_token").is_none());
    assert!(
        !body.to_string().contains("eyJ"),
        "no JWT in login response"
    );
}

#[sqlx::test]
async fn email_log_contains_code_and_dev_endpoint_returns_it(pool: PgPool) {
    let app = seeded_app(&pool).await;
    login(&app, ADMIN_EMAIL, ADMIN_PASSWORD).await;

    let (status, body) = get(&app, "/dev/email-logs/latest?email=ADMIN@example.com", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["to"], ADMIN_EMAIL);
    assert_eq!(body["subject"], "Your login verification code");
    let code = body["code"].as_str().unwrap();
    assert_eq!(code.len(), 6);
    assert_eq!(
        body["body"],
        format!("Your verification code is: {code}. It expires in 5 minutes.")
    );

    let stored: String =
        sqlx::query_scalar("SELECT body FROM email_logs ORDER BY created_at DESC LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(stored.contains(code));

    // Unfiltered also works; unknown recipient is 404.
    let (status, _) = get(&app, "/dev/email-logs/latest", None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = get(
        &app,
        "/dev/email-logs/latest?email=nobody@example.com",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
}

#[sqlx::test]
async fn code_is_not_stored_in_plaintext(pool: PgPool) {
    let app = seeded_app(&pool).await;
    let challenge = login(&app, STAFF_EMAIL, STAFF_PASSWORD).await;
    let code = latest_code(&app, STAFF_EMAIL).await;

    let hash: String =
        sqlx::query_scalar("SELECT code_hash FROM login_challenges WHERE id = $1::uuid")
            .bind(&challenge)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_ne!(hash, code);
    assert!(!hash.contains(&code));
    assert_eq!(hash.len(), 64);
}

#[sqlx::test]
async fn correct_code_issues_jwt_that_works_on_me(pool: PgPool) {
    let app = seeded_app(&pool).await;
    let challenge = login(&app, STAFF_EMAIL, STAFF_PASSWORD).await;
    let code = latest_code(&app, STAFF_EMAIL).await;

    let (status, body) = verify(&app, &challenge, &code).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["token_type"], "Bearer");
    assert_eq!(body["expires_in"], 3600);
    assert_eq!(body["user"]["email"], STAFF_EMAIL);
    assert_eq!(body["user"]["role"], "staff");
    let token = body["access_token"].as_str().unwrap();

    let (status, me) = get(&app, "/auth/me", Some(token)).await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["email"], STAFF_EMAIL);
    assert_eq!(me["full_name"], "James Bond");
    assert_eq!(me["role"], "staff");

    let admin_token = full_login(&app, ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let (status, me) = get(&app, "/auth/me", Some(&admin_token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["role"], "admin");
}

#[sqlx::test]
async fn wrong_code_is_rejected_and_counted(pool: PgPool) {
    let app = seeded_app(&pool).await;
    let challenge = login(&app, STAFF_EMAIL, STAFF_PASSWORD).await;
    let code = latest_code(&app, STAFF_EMAIL).await;

    let (status, body) = verify(&app, &challenge, &wrong_code(&code)).await;
    assert_unauthorized(status, &body);
    assert_eq!(body["error"]["message"], "Invalid verification code");

    let attempts: i32 =
        sqlx::query_scalar("SELECT failed_attempts FROM login_challenges WHERE id = $1::uuid")
            .bind(&challenge)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(attempts, 1);

    // The right code still works after a single mistake.
    let (status, _) = verify(&app, &challenge, &code).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn reused_code_is_rejected(pool: PgPool) {
    let app = seeded_app(&pool).await;
    let challenge = login(&app, STAFF_EMAIL, STAFF_PASSWORD).await;
    let code = latest_code(&app, STAFF_EMAIL).await;

    let (status, _) = verify(&app, &challenge, &code).await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = verify(&app, &challenge, &code).await;
    assert_unauthorized(status, &body);
    assert!(body.get("access_token").is_none());
}

#[sqlx::test]
async fn expired_code_is_rejected(pool: PgPool) {
    let app = seeded_app(&pool).await;
    let challenge = login(&app, STAFF_EMAIL, STAFF_PASSWORD).await;
    let code = latest_code(&app, STAFF_EMAIL).await;

    sqlx::query(
        "UPDATE login_challenges SET expires_at = now() - interval '1 second' WHERE id = $1::uuid",
    )
    .bind(&challenge)
    .execute(&pool)
    .await
    .unwrap();

    let (status, body) = verify(&app, &challenge, &code).await;
    assert_unauthorized(status, &body);
    assert!(body["error"]["message"]
        .as_str()
        .unwrap()
        .contains("expired"));
}

#[sqlx::test]
async fn too_many_attempts_blocks_even_the_right_code(pool: PgPool) {
    let app = seeded_app(&pool).await;
    let challenge = login(&app, STAFF_EMAIL, STAFF_PASSWORD).await;
    let code = latest_code(&app, STAFF_EMAIL).await;
    let wrong = wrong_code(&code);

    for _ in 0..5 {
        let (status, body) = verify(&app, &challenge, &wrong).await;
        assert_unauthorized(status, &body);
    }
    let (status, body) = verify(&app, &challenge, &code).await;
    assert_unauthorized(status, &body);
    assert!(body["error"]["message"]
        .as_str()
        .unwrap()
        .contains("Too many attempts"));
}

#[sqlx::test]
async fn bad_password_and_unknown_email_get_the_same_401(pool: PgPool) {
    let app = seeded_app(&pool).await;
    let (s1, b1) = post(
        &app,
        "/auth/login",
        None,
        json!({ "email": ADMIN_EMAIL, "password": "wrong-password" }),
    )
    .await;
    let (s2, b2) = post(
        &app,
        "/auth/login",
        None,
        json!({ "email": "ghost@example.com", "password": "whatever" }),
    )
    .await;
    assert_unauthorized(s1, &b1);
    assert_unauthorized(s2, &b2);
    assert_eq!(b1, b2);
    assert_eq!(b1["error"]["message"], "Invalid email or password");

    let challenges: i64 = sqlx::query_scalar("SELECT count(*) FROM login_challenges")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(challenges, 0);
}

#[sqlx::test]
async fn malformed_requests_are_400(pool: PgPool) {
    let app = seeded_app(&pool).await;

    let (status, body) = post(
        &app,
        "/auth/login",
        None,
        json!({ "email": " ", "password": "x" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");

    let (status, body) = post(&app, "/auth/login", None, json!({ "email": ADMIN_EMAIL })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "bad_request");

    let (status, body) = verify(&app, "not-a-uuid", "123456").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");

    let (status, body) = verify(&app, &uuid::Uuid::new_v4().to_string(), "12ab56").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");

    // Well-formed but unknown challenge → 401.
    let (status, body) = verify(&app, &uuid::Uuid::new_v4().to_string(), "123456").await;
    assert_unauthorized(status, &body);
}

#[sqlx::test]
async fn list_users_requires_admin(pool: PgPool) {
    let app = seeded_app(&pool).await;
    let staff_token = full_login(&app, STAFF_EMAIL, STAFF_PASSWORD).await;
    let admin_token = full_login(&app, ADMIN_EMAIL, ADMIN_PASSWORD).await;

    let (status, body) = get(&app, "/users", Some(&staff_token)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "forbidden");

    let (status, body) = get(&app, "/users", Some(&admin_token)).await;
    assert_eq!(status, StatusCode::OK);
    let names: Vec<&str> = body["users"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["full_name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Admin", "James Bond"]);

    let (status, body) = get(&app, "/users?role=staff", Some(&admin_token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["users"].as_array().unwrap().len(), 1);
    assert_eq!(body["users"][0]["email"], STAFF_EMAIL);

    let (status, body) = get(&app, "/users?role=superuser", Some(&admin_token)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");
}

#[sqlx::test]
async fn missing_or_garbage_bearer_is_401(pool: PgPool) {
    let app = seeded_app(&pool).await;

    let (status, body) = get(&app, "/auth/me", None).await;
    assert_unauthorized(status, &body);

    let (status, body) = get(&app, "/auth/me", Some("garbage.token.value")).await;
    assert_unauthorized(status, &body);

    let (status, body) = get(&app, "/users", None).await;
    assert_unauthorized(status, &body);
}

#[sqlx::test]
async fn me_is_404_when_user_was_deleted(pool: PgPool) {
    let app = test_app(pool.clone());
    let (_, _, staff, staff_token) = admin_and_staff(&pool).await;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(staff.id)
        .execute(&pool)
        .await
        .unwrap();
    let (status, body) = get(&app, "/auth/me", Some(&staff_token)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
}
