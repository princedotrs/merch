//! SQL for tasks. Runtime-checked `sqlx` queries only.

use sqlx::{PgExecutor, Postgres, Transaction};
use uuid::Uuid;

use super::dto::{MyTaskDto, TaskDto};
use crate::models::{TaskPriority, TaskStatus};

/// Columns of a `TaskDto`, selected from a CTE named `t` (task rows) joined
/// via [`TASK_DTO_FROM`] to the creator and assignee emails.
const TASK_DTO_COLUMNS: &str = "t.id, t.title, t.description, t.status, t.priority, \
     c.email AS created_by, a.email AS assigned_to, t.created_at, t.updated_at";

const TASK_DTO_FROM: &str = "FROM t \
     JOIN users c ON c.id = t.created_by_id \
     LEFT JOIN users a ON a.id = t.assigned_to_id";

/// A task row plus its current assignee id (used for cache invalidation).
pub struct UpdatedTask {
    pub task: TaskDto,
    pub assigned_to_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct UpdatedTaskRow {
    #[sqlx(flatten)]
    task: TaskDto,
    assigned_to_id: Option<Uuid>,
}

pub async fn insert_task(
    db: impl PgExecutor<'_>,
    title: &str,
    description: &str,
    status: TaskStatus,
    priority: TaskPriority,
    created_by_id: Uuid,
) -> sqlx::Result<TaskDto> {
    let sql = format!(
        "WITH t AS (
            INSERT INTO tasks (title, description, status, priority, created_by_id)
            VALUES ($1, $2, $3, $4, $5)
            RETURNING *
         ) SELECT {TASK_DTO_COLUMNS} {TASK_DTO_FROM}"
    );
    sqlx::query_as::<_, TaskDto>(&sql)
        .bind(title)
        .bind(description)
        .bind(status)
        .bind(priority)
        .bind(created_by_id)
        .fetch_one(db)
        .await
}

/// All tasks, newest first.
pub async fn list_tasks(db: impl PgExecutor<'_>) -> sqlx::Result<Vec<TaskDto>> {
    let sql = format!(
        "WITH t AS (SELECT * FROM tasks) SELECT {TASK_DTO_COLUMNS} {TASK_DTO_FROM} ORDER BY t.created_at DESC, t.id"
    );
    sqlx::query_as::<_, TaskDto>(&sql).fetch_all(db).await
}

/// Applies the provided fields (`None` keeps the current value) and bumps
/// `updated_at`. Returns `None` if the task does not exist.
pub async fn update_task(
    db: impl PgExecutor<'_>,
    id: Uuid,
    title: Option<&str>,
    description: Option<&str>,
    status: Option<TaskStatus>,
    priority: Option<TaskPriority>,
) -> sqlx::Result<Option<UpdatedTask>> {
    let sql = format!(
        "WITH t AS (
            UPDATE tasks SET
                title = COALESCE($2, title),
                description = COALESCE($3, description),
                status = COALESCE($4, status),
                priority = COALESCE($5, priority),
                updated_at = now()
            WHERE id = $1
            RETURNING *
         ) SELECT {TASK_DTO_COLUMNS}, t.assigned_to_id {TASK_DTO_FROM}"
    );
    let row = sqlx::query_as::<_, UpdatedTaskRow>(&sql)
        .bind(id)
        .bind(title)
        .bind(description)
        .bind(status)
        .bind(priority)
        .fetch_optional(db)
        .await?;
    Ok(row.map(|r| UpdatedTask {
        task: r.task,
        assigned_to_id: r.assigned_to_id,
    }))
}

/// A task's workflow-relevant state, read under a row lock.
#[derive(Debug, sqlx::FromRow)]
pub struct LockedTask {
    pub status: TaskStatus,
    pub assigned_to_id: Option<Uuid>,
}

/// Reads a task's status and assignee and locks the row until the transaction
/// ends, so the workflow checks and the following update cannot race.
pub async fn lock_task(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<Option<LockedTask>> {
    sqlx::query_as::<_, LockedTask>(
        "SELECT status, assigned_to_id FROM tasks WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Looks up a user id by email (case-insensitive). Returns `(id, email)`.
pub async fn find_user_by_email(
    db: impl PgExecutor<'_>,
    email: &str,
) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, email FROM users WHERE lower(email) = lower($1)",
    )
    .bind(email)
    .fetch_optional(db)
    .await
}

/// Locks the given tasks for update and returns `(id, assigned_to_id)` for
/// each one that exists.
pub async fn lock_tasks(
    tx: &mut Transaction<'_, Postgres>,
    ids: &[Uuid],
) -> sqlx::Result<Vec<(Uuid, Option<Uuid>)>> {
    sqlx::query_as::<_, (Uuid, Option<Uuid>)>(
        "SELECT id, assigned_to_id FROM tasks WHERE id = ANY($1) ORDER BY id FOR UPDATE",
    )
    .bind(ids)
    .fetch_all(&mut **tx)
    .await
}

/// Sets the assignee of the given tasks and returns them in request order.
pub async fn assign_tasks(
    tx: &mut Transaction<'_, Postgres>,
    ids: &[Uuid],
    assignee_id: Uuid,
) -> sqlx::Result<Vec<TaskDto>> {
    sqlx::query("UPDATE tasks SET assigned_to_id = $1, updated_at = now() WHERE id = ANY($2)")
        .bind(assignee_id)
        .bind(ids)
        .execute(&mut **tx)
        .await?;

    let sql = format!(
        "WITH t AS (SELECT * FROM tasks WHERE id = ANY($1)) SELECT {TASK_DTO_COLUMNS} {TASK_DTO_FROM} \
         ORDER BY array_position($1, t.id)"
    );
    sqlx::query_as::<_, TaskDto>(&sql)
        .bind(ids)
        .fetch_all(&mut **tx)
        .await
}

/// Tasks assigned to a user, ordered by priority (high → low) then oldest first.
pub async fn tasks_assigned_to(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
) -> sqlx::Result<Vec<MyTaskDto>> {
    sqlx::query_as::<_, MyTaskDto>(
        "SELECT t.id, t.title, t.description, t.status, t.priority,
                a.email AS assigned_to, t.created_at, t.updated_at
         FROM tasks t
         JOIN users a ON a.id = t.assigned_to_id
         WHERE t.assigned_to_id = $1
         ORDER BY CASE t.priority WHEN 'high' THEN 0 WHEN 'medium' THEN 1 ELSE 2 END,
                  t.created_at ASC, t.id",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}
