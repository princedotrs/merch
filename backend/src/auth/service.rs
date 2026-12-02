//! Login and 2FA business logic, independent of HTTP.
//!
//! Flow: `login` checks the password and emails a one-time code tied to a new
//! `login_challenges` row; `verify_two_factor` consumes that challenge exactly
//! once and issues the JWT.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{
    dto::{LoginResponse, TokenResponse},
    jwt::issue_token,
    password, two_factor,
};
use crate::{
    email::EmailMessage,
    error::{AppError, AppResult},
    models::UserDto,
    state::AppState,
    users::repo,
};

const INVALID_CREDENTIALS: &str = "Invalid email or password";
const INVALID_CODE: &str = "Invalid verification code";
pub const LOGIN_EMAIL_SUBJECT: &str = "Your login verification code";

/// Trims and lowercases an email address.
pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// Masks the local part of an email for display: `jamesbond@example.com` →
/// `j***@example.com`.
pub fn mask_email(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => {
            let first: String = local.chars().take(1).collect();
            format!("{first}***@{domain}")
        }
        None => "***".to_string(),
    }
}

/// Human-friendly code lifetime for the email body ("5 minutes", "90 seconds").
fn describe_ttl(seconds: i64) -> String {
    match seconds {
        60 => "1 minute".to_string(),
        s if s > 0 && s % 60 == 0 => format!("{} minutes", s / 60),
        1 => "1 second".to_string(),
        s => format!("{s} seconds"),
    }
}

/// Step 1: verify credentials, create a 2FA challenge and email the code.
pub async fn login(
    state: &AppState,
    email: &str,
    password_input: &str,
) -> AppResult<LoginResponse> {
    let email = normalize_email(email);
    if email.is_empty() || password_input.is_empty() {
        return Err(AppError::BadRequest(
            "Email and password are required".into(),
        ));
    }

    let Some(user) = repo::find_by_email(&state.pool, &email).await? else {
        // Equalize timing with the known-user path, then fail identically.
        password::dummy_verify(password_input.to_owned()).await?;
        return Err(AppError::Unauthorized(INVALID_CREDENTIALS.into()));
    };

    let password_ok =
        password::verify_password(password_input.to_owned(), user.hashed_password.clone()).await?;
    if !password_ok {
        return Err(AppError::Unauthorized(INVALID_CREDENTIALS.into()));
    }

    // The id is generated here (not by Postgres) because the code hash is bound to it.
    let challenge_id = Uuid::new_v4();
    let code = two_factor::generate_code();
    let code_hash = two_factor::hash_code(&state.config.jwt_secret, challenge_id, &code)?;
    let ttl = state.config.two_factor_ttl_seconds;

    let expires_at: DateTime<Utc> = sqlx::query_scalar(
        "INSERT INTO login_challenges (id, user_id, code_hash, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(secs => $4))
         RETURNING expires_at",
    )
    .bind(challenge_id)
    .bind(user.id)
    .bind(&code_hash)
    .bind(ttl as f64)
    .fetch_one(&state.pool)
    .await?;

    state
        .email
        .send(EmailMessage {
            to: user.email.clone(),
            subject: LOGIN_EMAIL_SUBJECT.to_string(),
            body: format!(
                "Your verification code is: {code}. It expires in {}.",
                describe_ttl(ttl)
            ),
        })
        .await?;

    Ok(LoginResponse {
        login_challenge_id: challenge_id,
        expires_at,
        message: format!("Verification code sent to {}", mask_email(&user.email)),
    })
}

#[derive(sqlx::FromRow)]
struct ChallengeRow {
    user_id: Uuid,
    code_hash: String,
    consumed_at: Option<DateTime<Utc>>,
    failed_attempts: i32,
    expired: bool,
}

/// Step 2: check the emailed code and, on success, consume the challenge and
/// issue a JWT.
///
/// The challenge row is locked `FOR UPDATE`, so concurrent submissions of the
/// same code serialize: exactly one can observe `consumed_at IS NULL`.
pub async fn verify_two_factor(
    state: &AppState,
    challenge_id: &str,
    code: &str,
) -> AppResult<TokenResponse> {
    let challenge_id = Uuid::parse_str(challenge_id.trim())
        .map_err(|_| AppError::BadRequest("login_challenge_id must be a UUID".into()))?;
    let code = code.trim();
    if !two_factor::is_well_formed(code) {
        return Err(AppError::BadRequest("code must be exactly 6 digits".into()));
    }

    let mut tx = state.pool.begin().await?;

    let challenge = sqlx::query_as::<_, ChallengeRow>(
        "SELECT user_id, code_hash, consumed_at, failed_attempts,
                expires_at <= now() AS expired
         FROM login_challenges WHERE id = $1
         FOR UPDATE",
    )
    .bind(challenge_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::Unauthorized(INVALID_CODE.into()))?;

    if challenge.consumed_at.is_some() {
        return Err(AppError::Unauthorized(
            "Verification code already used".into(),
        ));
    }
    if challenge.expired {
        return Err(AppError::Unauthorized("Verification code expired".into()));
    }
    if challenge.failed_attempts >= state.config.two_factor_max_attempts {
        return Err(AppError::Unauthorized(
            "Too many attempts; please log in again".into(),
        ));
    }

    if !two_factor::verify_code(
        &state.config.jwt_secret,
        challenge_id,
        code,
        &challenge.code_hash,
    ) {
        sqlx::query(
            "UPDATE login_challenges SET failed_attempts = failed_attempts + 1 WHERE id = $1",
        )
        .bind(challenge_id)
        .execute(&mut *tx)
        .await?;
        // Commit so the failed attempt counts even though the request fails.
        tx.commit().await?;
        return Err(AppError::Unauthorized(INVALID_CODE.into()));
    }

    sqlx::query("UPDATE login_challenges SET consumed_at = now() WHERE id = $1")
        .bind(challenge_id)
        .execute(&mut *tx)
        .await?;
    let user = repo::find_by_id(&mut *tx, challenge.user_id)
        .await?
        .ok_or_else(|| AppError::Unauthorized(INVALID_CODE.into()))?;
    tx.commit().await?;

    let (access_token, expires_in) = issue_token(&state.config, &user)?;
    Ok(TokenResponse {
        access_token,
        token_type: "Bearer",
        expires_in,
        user: UserDto::from(&user),
    })
}

/// Current user's profile, read fresh from the database.
pub async fn me(state: &AppState, user_id: Uuid) -> AppResult<UserDto> {
    repo::find_by_id(&state.pool, user_id)
        .await?
        .map(|u| UserDto::from(&u))
        .ok_or_else(|| AppError::NotFound("User not found".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_local_part() {
        assert_eq!(mask_email("jamesbond@example.com"), "j***@example.com");
        assert_eq!(mask_email("a@b.co"), "a***@b.co");
        assert_eq!(mask_email("nope"), "***");
    }

    #[test]
    fn normalizes_email() {
        assert_eq!(normalize_email("  Admin@Example.COM "), "admin@example.com");
    }

    #[test]
    fn describes_ttl() {
        assert_eq!(describe_ttl(300), "5 minutes");
        assert_eq!(describe_ttl(60), "1 minute");
        assert_eq!(describe_ttl(90), "90 seconds");
    }
}
