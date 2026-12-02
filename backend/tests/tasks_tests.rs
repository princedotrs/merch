//! Integration tests for the tasks API and the per-user `view-my-tasks` cache.

mod common;

use axum::{http::StatusCode, Router};
use common::*;
use serde_json::{json, Value};
use sqlx::PgPool;
use task_api::models::Role;
use uuid::Uuid;

/// Creates a task as admin and returns its JSON.
async fn create(app: &Router, token: &str, body: Value) -> Value {
    let (status, task) = post(app, "/tasks", Some(token), body).await;
    assert_eq!(status, StatusCode::CREATED, "{task}");
    task
}

/// Creates five tasks with priorities low, high, medium, low, high and
/// returns their ids in creation order.
async fn create_five(app: &Router, token: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for (i, priority) in ["low", "high", "medium", "low", "high"].iter().enumerate() {
        let task = create(
            app,
            token,
            json!({ "title": format!("Task {}", i + 1), "priority": priority }),
        )
        .await;
        ids.push(task["id"].as_str().unwrap().to_string());
    }
    ids
}

async fn assign(app: &Router, token: &str, ids: &[&String], email: &str) -> (StatusCode, Value) {
    post(
        app,
        "/tasks/assign",
        Some(token),
        json!({ "task_ids": ids, "assignee_email": email }),
    )
    .await
}

async fn my_tasks(app: &Router, token: &str) -> Value {
    let (status, body) = get(app, "/tasks/view-my-tasks", Some(token)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

fn assert_error(body: &Value, code: &str) {
    assert_eq!(body["error"]["code"], code, "{body}");
    assert!(body["error"]["message"].is_string(), "{body}");
}

#[sqlx::test]
async fn admin_creates_tasks_with_defaults(pool: PgPool) {
    let (_, admin, _, _) = admin_and_staff(&pool).await;
    let app = test_app(pool);

    let task = create(&app, &admin, json!({ "title": "  Write report  " })).await;
    assert_eq!(task["title"], "Write report");
    assert_eq!(task["description"], "");
    assert_eq!(task["status"], "todo");
    assert_eq!(task["priority"], "medium");
    assert_eq!(task["created_by"], "admin@example.com");
    assert_eq!(task["assigned_to"], Value::Null);
    assert!(task["created_at"].is_string() && task["updated_at"].is_string());

    let ids = create_five(&app, &admin).await;
    assert_eq!(ids.len(), 5);

    let (status, body) = get(&app, "/tasks", Some(&admin)).await;
    assert_eq!(status, StatusCode::OK);
    let tasks = body["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 6);
    // Newest first.
    assert_eq!(tasks[0]["id"], ids[4].as_str());
    assert_eq!(tasks[5]["title"], "Write report");
}

#[sqlx::test]
async fn create_task_authorization_and_validation(pool: PgPool) {
    let (_, admin, _, staff) = admin_and_staff(&pool).await;
    let app = test_app(pool);

    let (status, body) = post(&app, "/tasks", Some(&staff), json!({ "title": "x" })).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_error(&body, "forbidden");

    let (status, body) = post(&app, "/tasks", None, json!({ "title": "x" })).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_error(&body, "unauthorized");

    let (status, body) = post(&app, "/tasks", Some(&admin), json!({ "title": "   " })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_error(&body, "bad_request");

    let long = "a".repeat(201);
    let (status, _) = post(&app, "/tasks", Some(&admin), json!({ "title": long })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = post(
        &app,
        "/tasks",
        Some(&admin),
        json!({ "title": "x", "priority": "urgent" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_error(&body, "bad_request");

    let (status, body) = post(&app, "/tasks", Some(&admin), json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_error(&body, "bad_request");
}

#[sqlx::test]
async fn list_tasks_is_admin_only(pool: PgPool) {
    let (_, _, _, staff) = admin_and_staff(&pool).await;
    let app = test_app(pool);

    let (status, body) = get(&app, "/tasks", Some(&staff)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_error(&body, "forbidden");
}

#[sqlx::test]
async fn assign_tasks_and_errors(pool: PgPool) {
    let (_, admin, _, staff) = admin_and_staff(&pool).await;
    let app = test_app(pool);
    let ids = create_five(&app, &admin).await;

    // Duplicate ids are deduplicated.
    let (status, body) = assign(
        &app,
        &admin,
        &[&ids[0], &ids[1], &ids[2], &ids[0]],
        "jamesbond@example.com",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["assigned_to"], "jamesbond@example.com");
    let tasks = body["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 3);
    assert!(tasks
        .iter()
        .all(|t| t["assigned_to"] == "jamesbond@example.com"));

    let (status, body) = assign(&app, &staff, &[&ids[3]], "jamesbond@example.com").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_error(&body, "forbidden");

    let unknown = Uuid::new_v4().to_string();
    let (status, body) = assign(&app, &admin, &[&ids[3], &unknown], "jamesbond@example.com").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");
    assert!(body["error"]["message"]
        .as_str()
        .unwrap()
        .contains(&unknown));

    let (status, body) = assign(&app, &admin, &[&ids[3]], "nobody@example.com").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["message"], "User not found");

    let (status, body) = assign(&app, &admin, &[], "jamesbond@example.com").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_error(&body, "bad_request");

    let (status, _) = post(
        &app,
        "/tasks/assign",
        Some(&admin),
        json!({ "task_ids": ["not-a-uuid"], "assignee_email": "jamesbond@example.com" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // The failed request (unknown id) must not have assigned ids[3].
    let (_, list) = get(&app, "/tasks", Some(&admin)).await;
    let task3 = list["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == ids[3].as_str())
        .unwrap()
        .clone();
    assert_eq!(task3["assigned_to"], Value::Null);
}

#[sqlx::test]
async fn view_my_tasks_cache_lifecycle(pool: PgPool) {
    let (_, admin, _, james) = admin_and_staff(&pool).await;
    let other = insert_user(&pool, "Moneypenny", "moneypenny@example.com", Role::Staff).await;
    let app = test_app(pool);
    let ids = create_five(&app, &admin).await;

    // Priorities: ids[0]=low, ids[1]=high, ids[2]=medium.
    let (status, _) = assign(
        &app,
        &admin,
        &[&ids[0], &ids[1], &ids[2]],
        "jamesbond@example.com",
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let first = my_tasks(&app, &james).await;
    assert_eq!(
        first["user"],
        json!({ "email": "jamesbond@example.com", "role": "staff" })
    );
    let tasks = first["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 3);
    assert!(tasks
        .iter()
        .all(|t| t["assigned_to"] == "jamesbond@example.com"));
    let priorities: Vec<&str> = tasks
        .iter()
        .map(|t| t["priority"].as_str().unwrap())
        .collect();
    assert_eq!(priorities, ["high", "medium", "low"]);
    // Exact contract shape for each task.
    let mut keys: Vec<&String> = tasks[0].as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "assigned_to",
            "created_at",
            "description",
            "id",
            "priority",
            "status",
            "title",
            "updated_at"
        ]
    );
    assert_eq!(first["summary"]["total_assigned_tasks"], 3);
    assert_eq!(first["cache"]["hit"], false);

    let second = my_tasks(&app, &james).await;
    assert_eq!(second["cache"]["hit"], true);
    assert_eq!(second["tasks"], first["tasks"]);

    // Assigning a 4th task invalidates James's cache.
    let (status, _) = assign(&app, &admin, &[&ids[3]], "jamesbond@example.com").await;
    assert_eq!(status, StatusCode::OK);
    let after_assign = my_tasks(&app, &james).await;
    assert_eq!(after_assign["cache"]["hit"], false);
    assert_eq!(after_assign["summary"]["total_assigned_tasks"], 4);
    assert_eq!(my_tasks(&app, &james).await["cache"]["hit"], true);

    // PATCH on an assigned task invalidates the assignee's cache.
    let (status, patched) = patch(
        &app,
        &format!("/tasks/{}", ids[1]),
        Some(&admin),
        json!({ "status": "in_progress" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["status"], "in_progress");
    let after_patch = my_tasks(&app, &james).await;
    assert_eq!(after_patch["cache"]["hit"], false);
    let t1 = after_patch["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == ids[1].as_str())
        .unwrap()
        .clone();
    assert_eq!(t1["status"], "in_progress");
    assert_eq!(my_tasks(&app, &james).await["cache"]["hit"], true);

    // Reassigning away from James invalidates his cache (previous assignee).
    let (status, body) = assign(&app, &admin, &[&ids[0]], &other.email).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["assigned_to"], "moneypenny@example.com");
    let after_reassign = my_tasks(&app, &james).await;
    assert_eq!(after_reassign["cache"]["hit"], false);
    assert_eq!(after_reassign["summary"]["total_assigned_tasks"], 3);
    assert!(after_reassign["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["id"] != ids[0].as_str()));

    // Admin only sees tasks assigned to themselves (none).
    let admin_view = my_tasks(&app, &admin).await;
    assert_eq!(
        admin_view["user"],
        json!({ "email": "admin@example.com", "role": "admin" })
    );
    assert_eq!(admin_view["tasks"], json!([]));
    assert_eq!(admin_view["summary"]["total_assigned_tasks"], 0);
    assert_eq!(admin_view["cache"]["hit"], false);
}

#[sqlx::test]
async fn view_my_tasks_requires_auth(pool: PgPool) {
    let app = test_app(pool);
    let (status, body) = get(&app, "/tasks/view-my-tasks", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_error(&body, "unauthorized");
}

#[sqlx::test]
async fn patch_task_validation(pool: PgPool) {
    let (_, admin, _, staff) = admin_and_staff(&pool).await;
    let app = test_app(pool);
    let task = create(
        &app,
        &admin,
        json!({ "title": "Original", "description": "d" }),
    )
    .await;
    let uri = format!("/tasks/{}", task["id"].as_str().unwrap());

    let (status, body) = patch(
        &app,
        &uri,
        Some(&admin),
        json!({ "title": "Renamed", "priority": "high" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["title"], "Renamed");
    assert_eq!(body["priority"], "high");
    assert_eq!(body["description"], "d");
    assert_eq!(body["status"], "todo");
    assert_ne!(body["updated_at"], task["updated_at"]);

    let (status, _) = patch(&app, &uri, Some(&admin), json!({ "title": "" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = patch(&app, &uri, Some(&admin), json!({ "status": "nope" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = patch(&app, &uri, Some(&admin), json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, body) = patch(
        &app,
        "/tasks/not-a-uuid",
        Some(&admin),
        json!({ "title": "x" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_error(&body, "bad_request");

    let (status, body) = patch(
        &app,
        &format!("/tasks/{}", Uuid::new_v4()),
        Some(&admin),
        json!({ "title": "x" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");

    let (status, _) = patch(&app, &uri, Some(&staff), json!({ "title": "x" })).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn status_must_pass_through_in_progress_before_done(pool: PgPool) {
    let app = test_app(pool.clone());
    let (_, admin, _, _) = admin_and_staff(&pool).await;

    let (status, task) = post(&app, "/tasks", Some(&admin), json!({ "title": "Workflow" })).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(task["status"], "todo");
    let uri = format!("/tasks/{}", task["id"].as_str().unwrap());
    let (status, _) = post(
        &app,
        "/tasks/assign",
        Some(&admin),
        json!({ "task_ids": [task["id"]], "assignee_email": "jamesbond@example.com" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // todo → done is rejected, and nothing in the request is applied.
    let (status, err) = patch(
        &app,
        &uri,
        Some(&admin),
        json!({ "status": "done", "title": "Skipped ahead" }),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{err}");
    assert_eq!(err["error"]["code"], "conflict");
    let (title, db_status): (String, String) =
        sqlx::query_as("SELECT title, status FROM tasks WHERE id = $1::uuid")
            .bind(task["id"].as_str().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((title.as_str(), db_status.as_str()), ("Workflow", "todo"));

    // todo → in_progress → done is allowed.
    let (status, t) = patch(&app, &uri, Some(&admin), json!({ "status": "in_progress" })).await;
    assert_eq!(status, StatusCode::OK, "{t}");
    let (status, t) = patch(&app, &uri, Some(&admin), json!({ "status": "done" })).await;
    assert_eq!(status, StatusCode::OK, "{t}");
    assert_eq!(t["status"], "done");

    // Non-status edits on a done task still work.
    let (status, t) = patch(&app, &uri, Some(&admin), json!({ "priority": "high" })).await;
    assert_eq!(status, StatusCode::OK, "{t}");
    assert_eq!(t["status"], "done");
}

#[sqlx::test]
async fn unassigned_task_status_cannot_change(pool: PgPool) {
    let app = test_app(pool.clone());
    let (_, admin, _, _) = admin_and_staff(&pool).await;

    let (_, task) = post(&app, "/tasks", Some(&admin), json!({ "title": "Orphan" })).await;
    let uri = format!("/tasks/{}", task["id"].as_str().unwrap());

    let (status, err) = patch(&app, &uri, Some(&admin), json!({ "status": "in_progress" })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{err}");
    assert!(err["error"]["message"]
        .as_str()
        .unwrap()
        .contains("unassigned"));

    // Other fields can still be edited, and re-sending the current status is a no-op.
    let (status, t) = patch(
        &app,
        &uri,
        Some(&admin),
        json!({ "status": "todo", "priority": "high" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{t}");
    assert_eq!(
        (t["status"].as_str(), t["priority"].as_str()),
        (Some("todo"), Some("high"))
    );

    // Once assigned, the status can move.
    let (status, _) = post(
        &app,
        "/tasks/assign",
        Some(&admin),
        json!({ "task_ids": [task["id"]], "assignee_email": "jamesbond@example.com" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, t) = patch(&app, &uri, Some(&admin), json!({ "status": "in_progress" })).await;
    assert_eq!(status, StatusCode::OK, "{t}");
}
