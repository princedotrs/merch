//! One-time email verification codes.
//!
//! Codes are never stored in plain text: the database keeps
//! `hex(HMAC-SHA256(key = JWT_SECRET, msg = "<challenge_id>:<code>"))`.
//! Binding the challenge id into the MAC means a hash copied from one
//! challenge row is useless for any other challenge.

use hmac::{Hmac, Mac};
use rand::Rng;
use sha2::Sha256;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

type HmacSha256 = Hmac<Sha256>;

/// Number of digits in a verification code.
pub const CODE_LENGTH: usize = 6;

/// Generates a uniformly random, zero-padded 6-digit code.
pub fn generate_code() -> String {
    let n: u32 = rand::thread_rng().gen_range(0..1_000_000);
    format!("{n:06}")
}

/// `true` when `code` is exactly six ASCII digits.
pub fn is_well_formed(code: &str) -> bool {
    code.len() == CODE_LENGTH && code.bytes().all(|b| b.is_ascii_digit())
}

fn mac_for(secret: &str, challenge_id: Uuid, code: &str) -> AppResult<HmacSha256> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).map_err(AppError::internal)?;
    mac.update(challenge_id.to_string().as_bytes());
    mac.update(b":");
    mac.update(code.as_bytes());
    Ok(mac)
}

/// Hex-encoded HMAC of the code, bound to its challenge.
pub fn hash_code(secret: &str, challenge_id: Uuid, code: &str) -> AppResult<String> {
    Ok(hex::encode(
        mac_for(secret, challenge_id, code)?.finalize().into_bytes(),
    ))
}

/// Constant-time check of `code` against a stored hex hash.
pub fn verify_code(secret: &str, challenge_id: Uuid, code: &str, stored_hex: &str) -> bool {
    let Ok(expected) = hex::decode(stored_hex) else {
        return false;
    };
    mac_for(secret, challenge_id, code)
        .map(|mac| mac.verify_slice(&expected).is_ok())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "test-secret-test-secret-test-secret-0123456789";

    #[test]
    fn generated_codes_are_six_digits() {
        for _ in 0..1000 {
            let code = generate_code();
            assert!(is_well_formed(&code), "bad code {code}");
        }
    }

    #[test]
    fn format_validation() {
        assert!(is_well_formed("000123"));
        assert!(!is_well_formed("12345"));
        assert!(!is_well_formed("1234567"));
        assert!(!is_well_formed("12a456"));
        assert!(!is_well_formed("１２３４５６")); // full-width digits
    }

    #[test]
    fn hash_is_not_plaintext_and_verifies() {
        let id = Uuid::new_v4();
        let hash = hash_code(SECRET, id, "123456").unwrap();
        assert_ne!(hash, "123456");
        assert_eq!(hash.len(), 64);
        assert!(verify_code(SECRET, id, "123456", &hash));
        assert!(!verify_code(SECRET, id, "123457", &hash));
    }

    #[test]
    fn hash_is_bound_to_challenge_and_secret() {
        let id = Uuid::new_v4();
        let hash = hash_code(SECRET, id, "123456").unwrap();
        assert!(!verify_code(SECRET, Uuid::new_v4(), "123456", &hash));
        assert!(!verify_code("another-secret", id, "123456", &hash));
    }

    #[test]
    fn garbage_stored_hash_never_verifies() {
        assert!(!verify_code(SECRET, Uuid::new_v4(), "123456", "zz-not-hex"));
    }
}
