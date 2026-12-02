//! Tasks: create, list, update and assign (admin) plus the per-user cached
//! `view-my-tasks` endpoint (any authenticated user).

pub mod dto;
mod handlers;
pub mod repository;
pub mod service;

use axum::{
    routing::{get, patch, post},
    Router,
};

use crate::state::AppState;

/// Routes: `POST/GET /tasks`, `PATCH /tasks/{id}`, `POST /tasks/assign`,
/// `GET /tasks/view-my-tasks`.
///
/// Static segments (`assign`, `view-my-tasks`) take priority over `{id}` in
/// axum 0.8, and `{id}` only serves PATCH anyway.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/tasks",
            post(handlers::create_task).get(handlers::list_tasks),
        )
        .route("/tasks/assign", post(handlers::assign_tasks))
        .route("/tasks/view-my-tasks", get(handlers::view_my_tasks))
        .route("/tasks/{id}", patch(handlers::update_task))
}
