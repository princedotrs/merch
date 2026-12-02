//! User persistence helpers shared by auth, seed and the users endpoints.

use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use crate::{
    error::AppResult,
    models::{Role, User},
};

/// Looks a user up by email (case-insensitive; callers should pass a normalized email).
pub async fn find_by_email(pool: &PgPool, email: &str) -> AppResult<Option<User>> {
    Ok(
        sqlx::query_as::<_, User>("SELECT * FROM users WHERE lower(email) = lower($1)")
            .bind(email)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn find_by_id<'e>(db: impl PgExecutor<'e>, id: Uuid) -> AppResult<Option<User>> {
    Ok(
        sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await?,
    )
}

/// Lists users ordered by full name, optionally restricted to one role.
pub async fn list(pool: &PgPool, role: Option<Role>) -> AppResult<Vec<User>> {
    Ok(sqlx::query_as::<_, User>(
        "SELECT * FROM users
         WHERE ($1::text IS NULL OR role = $1)
         ORDER BY full_name, email",
    )
    .bind(role)
    .fetch_all(pool)
    .await?)
}

/// Creates the user or, if the email exists, resets name, password and role.
pub async fn upsert(
    pool: &PgPool,
    full_name: &str,
    email: &str,
    hashed_password: &str,
    role: Role,
) -> AppResult<User> {
    Ok(sqlx::query_as::<_, User>(
        "INSERT INTO users (full_name, email, hashed_password, role)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (email) DO UPDATE SET
             full_name = EXCLUDED.full_name,
             hashed_password = EXCLUDED.hashed_password,
             role = EXCLUDED.role,
             updated_at = now()
         RETURNING *",
    )
    .bind(full_name)
    .bind(email)
    .bind(hashed_password)
    .bind(role)
    .fetch_one(pool)
    .await?)
}
