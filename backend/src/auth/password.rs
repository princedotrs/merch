//! Argon2id password hashing.
//!
//! Hashing is deliberately CPU- and memory-heavy, so both operations run on
//! tokio's blocking pool to avoid stalling the async executor.

use std::sync::OnceLock;

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};

use crate::error::{AppError, AppResult};

/// Hashes `password` with Argon2id and a fresh random salt (PHC string format).
pub async fn hash_password(password: String) -> AppResult<String> {
    tokio::task::spawn_blocking(move || hash_blocking(&password))
        .await
        .map_err(AppError::internal)?
}

/// Returns `true` when `password` matches the stored PHC `hash`.
/// A malformed stored hash is treated as a mismatch, not a server error.
pub async fn verify_password(password: String, hash: String) -> AppResult<bool> {
    tokio::task::spawn_blocking(move || verify_blocking(&password, &hash))
        .await
        .map_err(AppError::internal)
}

/// Performs a verification against a throwaway hash so that a login attempt
/// for an unknown email costs about as much time as one for a known email.
/// This makes it harder to enumerate registered accounts via response timing.
pub async fn dummy_verify(password: String) -> AppResult<()> {
    tokio::task::spawn_blocking(move || {
        static DUMMY_HASH: OnceLock<Option<String>> = OnceLock::new();
        let hash = DUMMY_HASH.get_or_init(|| hash_blocking("dummy-password-for-timing").ok());
        if let Some(hash) = hash {
            let _ = verify_blocking(&password, hash);
        }
    })
    .await
    .map_err(AppError::internal)
}

fn hash_blocking(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(AppError::internal)
}

fn verify_blocking(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hash_and_verify_roundtrip() {
        let hash = hash_password("Admin@12345".into()).await.unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("Admin@12345".into(), hash.clone())
            .await
            .unwrap());
        assert!(!verify_password("wrong".into(), hash).await.unwrap());
    }

    #[tokio::test]
    async fn malformed_hash_is_a_mismatch() {
        assert!(!verify_password("x".into(), "not-a-real-hash".into())
            .await
            .unwrap());
    }
}
