//! Outgoing email abstraction. In development, "sending" means logging to the
//! console and recording the message in the `email_logs` table.

use async_trait::async_trait;
use sqlx::PgPool;

use crate::error::AppResult;

#[derive(Debug, Clone)]
pub struct EmailMessage {
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[async_trait]
pub trait EmailSender: Send + Sync {
    async fn send(&self, message: EmailMessage) -> AppResult<()>;
}

/// Development sender: console output + `email_logs` row.
pub struct DevEmailSender {
    pool: PgPool,
}

impl DevEmailSender {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl EmailSender for DevEmailSender {
    async fn send(&self, message: EmailMessage) -> AppResult<()> {
        sqlx::query("INSERT INTO email_logs (recipient, subject, body) VALUES ($1, $2, $3)")
            .bind(&message.to)
            .bind(&message.subject)
            .bind(&message.body)
            .execute(&self.pool)
            .await?;

        tracing::info!(
            to = %message.to,
            subject = %message.subject,
            "📧 [dev email] {}",
            message.body
        );
        Ok(())
    }
}
