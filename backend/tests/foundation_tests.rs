mod common;

use axum::http::StatusCode;
use common::*;
use sqlx::PgPool;

#[sqlx::test]
async fn health_ok(pool: PgPool) {
    let app = test_app(pool);
    let (status, body) = get(&app, "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

#[sqlx::test]
async fn user_role_roundtrips_through_text_column(pool: PgPool) {
    let (admin, _, staff, _) = admin_and_staff(&pool).await;
    assert_eq!(admin.role, task_api::models::Role::Admin);
    assert_eq!(staff.role, task_api::models::Role::Staff);
}
