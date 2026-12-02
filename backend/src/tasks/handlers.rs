//! Thin HTTP handlers: extract, delegate to the service, wrap the response.

use axum::{
    extract::{
        rejection::{JsonRejection, PathRejection},
        Path, State,
    },
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use super::{
    dto::{
        AssignTasksRequest, AssignTasksResponse, CreateTaskRequest, MyTasksResponse, TaskDto,
        TaskListResponse, UpdateTaskRequest,
    },
    service,
};
use crate::{
    auth::{AdminUser, AuthUser},
    error::{AppError, AppResult},
    state::AppState,
};

/// Maps axum's JSON rejection (malformed body, bad enum value, wrong content
/// type) into our standard `bad_request` error.
fn json_body<T>(body: Result<Json<T>, JsonRejection>) -> AppResult<T> {
    body.map(|Json(v)| v)
        .map_err(|rej| AppError::BadRequest(rej.body_text()))
}

pub async fn create_task(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    body: Result<Json<CreateTaskRequest>, JsonRejection>,
) -> AppResult<(StatusCode, Json<TaskDto>)> {
    let task = service::create_task(&state, admin.id, json_body(body)?).await?;
    Ok((StatusCode::CREATED, Json(task)))
}

pub async fn list_tasks(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> AppResult<Json<TaskListResponse>> {
    let tasks = service::list_tasks(&state).await?;
    Ok(Json(TaskListResponse { tasks }))
}

pub async fn update_task(
    State(state): State<AppState>,
    _admin: AdminUser,
    id: Result<Path<Uuid>, PathRejection>,
    body: Result<Json<UpdateTaskRequest>, JsonRejection>,
) -> AppResult<Json<TaskDto>> {
    let Path(id) = id.map_err(|_| AppError::BadRequest("Invalid task id".into()))?;
    let task = service::update_task(&state, id, json_body(body)?).await?;
    Ok(Json(task))
}

pub async fn assign_tasks(
    State(state): State<AppState>,
    _admin: AdminUser,
    body: Result<Json<AssignTasksRequest>, JsonRejection>,
) -> AppResult<Json<AssignTasksResponse>> {
    let response = service::assign_tasks(&state, json_body(body)?).await?;
    Ok(Json(response))
}

pub async fn view_my_tasks(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<MyTasksResponse>> {
    let response = service::view_my_tasks(&state, &user).await?;
    Ok(Json(response))
}
