//! The assignment's required validation flow, end to end, through the HTTP router.

mod common;

use axum::{http::StatusCode, Router};
use common::*;
use serde_json::{json, Value};
use sqlx::PgPool;

/// Login → read the code from the dev mailbox → verify → JWT.
async fn login_with_2fa(app: &Router, email: &str, password: &str) -> String {
    let (status, login) = post(
        app,
        "/auth/login",
        None,
        json!({ "email": email, "password": password }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{login}");
    assert!(
        login.get("access_token").is_none(),
        "login must not return a JWT"
    );
    let challenge_id = login["login_challenge_id"].as_str().expect("challenge id");

    let (status, mail) = get(app, &format!("/dev/email-logs/latest?email={email}"), None).await;
    assert_eq!(status, StatusCode::OK, "{mail}");
    let code = mail["code"].as_str().expect("code in email log");

    let (status, verified) = post(
        app,
        "/auth/verify-2fa",
        None,
        json!({ "login_challenge_id": challenge_id, "code": code }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    verified["access_token"].as_str().expect("jwt").to_string()
}

#[sqlx::test]
async fn full_validation_workflow(pool: PgPool) {
    let app = test_app(pool.clone());

    // 1. Create Admin and James Bond.
    let (status, seeded) = post(&app, "/seed/users", None, json!({})).await;
    assert_eq!(status, StatusCode::CREATED, "{seeded}");

    // 2–4. Admin logs in with 2FA.
    let admin = login_with_2fa(&app, "admin@example.com", "Admin@12345").await;

    // 5. Create exactly 5 tasks.
    let priorities = ["high", "medium", "low", "medium", "low"];
    let mut ids = Vec::new();
    for (i, priority) in priorities.iter().enumerate() {
        let (status, task) = post(
            &app,
            "/tasks",
            Some(&admin),
            json!({ "title": format!("Mission {}", i + 1), "priority": priority }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{task}");
        ids.push(task["id"].as_str().unwrap().to_string());
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 5);

    // 6. Assign exactly 3 tasks to James Bond.
    let (status, assigned) = post(
        &app,
        "/tasks/assign",
        Some(&admin),
        json!({ "task_ids": &ids[..3], "assignee_email": "jamesbond@example.com" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{assigned}");
    assert_eq!(assigned["tasks"].as_array().unwrap().len(), 3);

    // 7–8. James Bond logs in with 2FA.
    let james = login_with_2fa(&app, "jamesbond@example.com", "Bond@007007").await;

    // 9. James cannot create tasks.
    let (status, denied) = post(&app, "/tasks", Some(&james), json!({ "title": "Rogue" })).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(denied["error"]["code"], "forbidden");

    // 10. James sees exactly his 3 tasks, loaded from the database.
    let (status, first) = get(&app, "/tasks/view-my-tasks", Some(&james)).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(
        first["user"],
        json!({ "email": "jamesbond@example.com", "role": "staff" })
    );
    assert_eq!(first["summary"]["total_assigned_tasks"], 3);
    assert_eq!(first["cache"]["hit"], false);
    let tasks = first["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 3);
    assert!(tasks
        .iter()
        .all(|t| t["assigned_to"] == "jamesbond@example.com" && t["status"] == "todo"));
    let got: Vec<&Value> = tasks.iter().map(|t| &t["priority"]).collect();
    assert_eq!(got, [&json!("high"), &json!("medium"), &json!("low")]);

    // 11. Same call again is served from cache with identical data.
    let (status, second) = get(&app, "/tasks/view-my-tasks", Some(&james)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second["cache"]["hit"], true);
    assert_eq!(second["tasks"], first["tasks"]);
}
