//! Request and response shapes for the tasks API (see `docs/api-contract.md`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{Role, TaskPriority, TaskStatus};

/// Body of `POST /tasks`.
#[derive(Debug, Deserialize)]
pub struct CreateTaskRequest {
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub priority: Option<TaskPriority>,
    #[serde(default)]
    pub status: Option<TaskStatus>,
}

/// Body of `PATCH /tasks/{id}`: every field is optional.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateTaskRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub status: Option<TaskStatus>,
    #[serde(default)]
    pub priority: Option<TaskPriority>,
}

/// Body of `POST /tasks/assign`.
#[derive(Debug, Deserialize)]
pub struct AssignTasksRequest {
    pub task_ids: Vec<Uuid>,
    pub assignee_email: String,
}

/// Full task representation used by the admin endpoints.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct TaskDto {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    /// Creator email.
    pub created_by: String,
    /// Assignee email.
    pub assigned_to: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// `GET /tasks` response.
#[derive(Debug, Serialize)]
pub struct TaskListResponse {
    pub tasks: Vec<TaskDto>,
}

/// `POST /tasks/assign` response.
#[derive(Debug, Serialize)]
pub struct AssignTasksResponse {
    pub assigned_to: String,
    pub tasks: Vec<TaskDto>,
}

/// A task as shown in `view-my-tasks` (no `created_by`, assignee always set).
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct MyTaskDto {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    pub assigned_to: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyTasksUser {
    pub email: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyTasksSummary {
    pub total_assigned_tasks: usize,
}

/// The cacheable part of `view-my-tasks` (everything except `cache`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyTasksPayload {
    pub user: MyTasksUser,
    pub tasks: Vec<MyTaskDto>,
    pub summary: MyTasksSummary,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct CacheInfo {
    pub hit: bool,
}

/// `GET /tasks/view-my-tasks` response.
#[derive(Debug, Serialize)]
pub struct MyTasksResponse {
    #[serde(flatten)]
    pub payload: MyTasksPayload,
    pub cache: CacheInfo,
}
