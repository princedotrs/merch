//! Development-only helpers: a peek into the email log ("mailbox").

use axum::{
    extract::{rejection::QueryRejection, Query, State},
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    state::AppState,
};

/// Routes: GET /dev/email-logs/latest?email= (mounted only when dev endpoints are enabled).
pub fn router() -> Router<AppState> {
    Router::new().route("/dev/email-logs/latest", get(latest_email))
}

#[derive(Debug, Deserialize)]
pub struct LatestEmailQuery {
    pub email: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct EmailLogDto {
    pub id: Uuid,
    pub to: String,
    pub subject: String,
    pub body: String,
    /// First 6-digit number found in the body, for convenience in scripts/tests.
    pub code: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct EmailLogRow {
    id: Uuid,
    recipient: String,
    subject: String,
    body: String,
    created_at: DateTime<Utc>,
}

/// Returns the first maximal run of exactly six ASCII digits in `text`.
fn extract_code(text: &str) -> Option<String> {
    text.split(|c: char| !c.is_ascii_digit())
        .find(|run| run.len() == 6)
        .map(str::to_string)
}

async fn latest_email(
    State(state): State<AppState>,
    query: Result<Query<LatestEmailQuery>, QueryRejection>,
) -> AppResult<Json<EmailLogDto>> {
    let Query(query) = query.map_err(|e| AppError::BadRequest(e.body_text()))?;
    let recipient = query
        .email
        .map(|e| e.trim().to_lowercase())
        .filter(|e| !e.is_empty());

    let row = sqlx::query_as::<_, EmailLogRow>(
        "SELECT id, recipient, subject, body, created_at FROM email_logs
         WHERE ($1::text IS NULL OR lower(recipient) = $1)
         ORDER BY created_at DESC, id DESC
         LIMIT 1",
    )
    .bind(recipient)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("No email found".into()))?;

    Ok(Json(EmailLogDto {
        code: extract_code(&row.body),
        id: row.id,
        to: row.recipient,
        subject: row.subject,
        body: row.body,
        created_at: row.created_at,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_six_digit_code() {
        assert_eq!(
            extract_code("Your verification code is: 012345. It expires in 5 minutes.").as_deref(),
            Some("012345")
        );
        assert_eq!(
            extract_code("1234567 then 654321").as_deref(),
            Some("654321")
        );
        assert_eq!(extract_code("no code here, 5 minutes"), None);
    }
}
