//! Business rules for tasks and the per-user `view-my-tasks` cache.
//!
//! Cache policy: the cache is an optimisation, never a source of failure.
//! Read errors fall back to the database; write/delete errors are logged.
//! If an invalidation fails, the stale entry lives at most
//! `config.cache_ttl_seconds` before it expires on its own.

use std::{collections::BTreeSet, time::Duration};

use uuid::Uuid;

use super::{
    dto::{
        AssignTasksRequest, AssignTasksResponse, CacheInfo, CreateTaskRequest, MyTasksPayload,
        MyTasksResponse, MyTasksSummary, MyTasksUser, TaskDto, UpdateTaskRequest,
    },
    repository,
};
use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    models::{TaskPriority, TaskStatus},
    state::AppState,
};

/// Maximum task title length, in characters.
pub const MAX_TITLE_CHARS: usize = 200;

/// Cache key holding a user's `view-my-tasks` payload.
pub fn my_tasks_cache_key(user_id: Uuid) -> String {
    format!("tasks:my:{user_id}")
}

/// Trims and validates a title (1..=200 characters).
fn validate_title(title: &str) -> AppResult<&str> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::BadRequest("Title must not be empty".into()));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(AppError::BadRequest(format!(
            "Title must be at most {MAX_TITLE_CHARS} characters"
        )));
    }
    Ok(title)
}

pub async fn create_task(
    state: &AppState,
    created_by_id: Uuid,
    req: CreateTaskRequest,
) -> AppResult<TaskDto> {
    let title = validate_title(&req.title)?;
    let task = repository::insert_task(
        &state.pool,
        title,
        req.description.as_deref().unwrap_or(""),
        req.status.unwrap_or(TaskStatus::Todo),
        req.priority.unwrap_or(TaskPriority::Medium),
        created_by_id,
    )
    .await?;
    Ok(task)
}

pub async fn list_tasks(state: &AppState) -> AppResult<Vec<TaskDto>> {
    Ok(repository::list_tasks(&state.pool).await?)
}

/// Partially updates a task and invalidates its assignee's cached view.
pub async fn update_task(state: &AppState, id: Uuid, req: UpdateTaskRequest) -> AppResult<TaskDto> {
    if req.title.is_none()
        && req.description.is_none()
        && req.status.is_none()
        && req.priority.is_none()
    {
        return Err(AppError::BadRequest(
            "Provide at least one of title, description, status, priority".into(),
        ));
    }
    let title = req.title.as_deref().map(validate_title).transpose()?;

    // Lock the row so the status check and the update see the same state.
    let mut tx = state.pool.begin().await?;
    let current = repository::lock_task(&mut *tx, id)
        .await?
        .ok_or_else(|| AppError::NotFound("Task not found".into()))?;
    if let Some(next) = req.status.filter(|next| *next != current.status) {
        if current.assigned_to_id.is_none() {
            return Err(AppError::Conflict(
                "Cannot change the status of an unassigned task; assign it first".into(),
            ));
        }
        ensure_status_transition(current.status, next)?;
    }

    let updated = repository::update_task(
        &mut *tx,
        id,
        title,
        req.description.as_deref(),
        req.status,
        req.priority,
    )
    .await?
    .ok_or_else(|| AppError::NotFound("Task not found".into()))?;
    tx.commit().await?;

    // The assignee does not change on PATCH, so the current one is the only
    // cached view that can contain this task.
    if let Some(assignee) = updated.assigned_to_id {
        invalidate_my_tasks(state, assignee).await;
    }
    Ok(updated.task)
}

/// Enforces the status workflow (`todo → in_progress → done`).
fn ensure_status_transition(current: TaskStatus, next: TaskStatus) -> AppResult<()> {
    if current.can_transition_to(next) {
        Ok(())
    } else {
        Err(AppError::Conflict(format!(
            "Cannot change status from {} to {}: a task must be in_progress before it can be done",
            status_name(current),
            status_name(next),
        )))
    }
}

fn status_name(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Todo => "todo",
        TaskStatus::InProgress => "in_progress",
        TaskStatus::Done => "done",
    }
}

/// Assigns tasks atomically, then invalidates the cached views of the new
/// assignee and of every previous assignee.
pub async fn assign_tasks(
    state: &AppState,
    req: AssignTasksRequest,
) -> AppResult<AssignTasksResponse> {
    // Dedupe while keeping the caller's order.
    let mut seen = BTreeSet::new();
    let ids: Vec<Uuid> = req
        .task_ids
        .into_iter()
        .filter(|id| seen.insert(*id))
        .collect();
    if ids.is_empty() {
        return Err(AppError::BadRequest("task_ids must not be empty".into()));
    }
    let email = req.assignee_email.trim();
    if email.is_empty() {
        return Err(AppError::BadRequest("assignee_email is required".into()));
    }

    let mut tx = state.pool.begin().await?;

    let (assignee_id, assignee_email) = repository::find_user_by_email(&mut *tx, email)
        .await?
        .ok_or_else(|| AppError::NotFound("User not found".into()))?;

    let locked = repository::lock_tasks(&mut tx, &ids).await?;
    if locked.len() != ids.len() {
        let found: BTreeSet<Uuid> = locked.iter().map(|(id, _)| *id).collect();
        let missing: Vec<String> = ids
            .iter()
            .filter(|id| !found.contains(id))
            .map(Uuid::to_string)
            .collect();
        // Dropping `tx` rolls back.
        return Err(AppError::NotFound(format!(
            "Task(s) not found: {}",
            missing.join(", ")
        )));
    }
    let previous: BTreeSet<Uuid> = locked
        .into_iter()
        .filter_map(|(_, assignee)| assignee)
        .filter(|prev| *prev != assignee_id)
        .collect();

    let tasks = repository::assign_tasks(&mut tx, &ids, assignee_id).await?;
    tx.commit().await?;

    invalidate_my_tasks(state, assignee_id).await;
    for prev in previous {
        invalidate_my_tasks(state, prev).await;
    }

    Ok(AssignTasksResponse {
        assigned_to: assignee_email,
        tasks,
    })
}

/// Returns the caller's assigned tasks, served from the cache when possible.
/// `user`/`role` come from the JWT claims; tasks always come from the DB (or
/// the cached copy of a previous DB read).
pub async fn view_my_tasks(state: &AppState, user: &AuthUser) -> AppResult<MyTasksResponse> {
    let key = my_tasks_cache_key(user.id);

    if let Some(payload) = read_cached(state, &key).await {
        return Ok(MyTasksResponse {
            payload,
            cache: CacheInfo { hit: true },
        });
    }

    let tasks = repository::tasks_assigned_to(&state.pool, user.id).await?;
    let payload = MyTasksPayload {
        user: MyTasksUser {
            email: user.email.clone(),
            role: user.role,
        },
        summary: MyTasksSummary {
            total_assigned_tasks: tasks.len(),
        },
        tasks,
    };
    write_cached(state, &key, &payload).await;

    Ok(MyTasksResponse {
        payload,
        cache: CacheInfo { hit: false },
    })
}

/// Reads and decodes a cached payload; any failure is logged and treated as a miss.
async fn read_cached(state: &AppState, key: &str) -> Option<MyTasksPayload> {
    let raw = match state.cache.get(key).await {
        Ok(raw) => raw?,
        Err(err) => {
            tracing::warn!(%key, error = %err, "cache get failed; falling back to database");
            return None;
        }
    };
    match serde_json::from_str(&raw) {
        Ok(payload) => Some(payload),
        Err(err) => {
            tracing::warn!(%key, error = %err, "discarding undecodable cache entry");
            None
        }
    }
}

/// Stores a payload with the configured TTL; failures are only logged.
async fn write_cached(state: &AppState, key: &str, payload: &MyTasksPayload) {
    let raw = match serde_json::to_string(payload) {
        Ok(raw) => raw,
        Err(err) => {
            tracing::warn!(%key, error = %err, "failed to serialise cache payload");
            return;
        }
    };
    let ttl = Duration::from_secs(state.config.cache_ttl_seconds);
    if let Err(err) = state.cache.set(key, &raw, ttl).await {
        tracing::warn!(%key, error = %err, "cache set failed");
    }
}

/// Drops a user's cached view. On failure the stale entry survives until its
/// TTL expires (at most `cache_ttl_seconds`).
async fn invalidate_my_tasks(state: &AppState, user_id: Uuid) {
    let key = my_tasks_cache_key(user_id);
    if let Err(err) = state.cache.delete(&key).await {
        tracing::warn!(%key, error = %err, "cache invalidation failed; entry may be stale until TTL");
    }
}
