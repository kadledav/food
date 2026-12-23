//! Password hashes: argon2id with the OWASP minimum parameters. Every call
//! takes 19 MiB of memory and tens of milliseconds, see `auth::Hasher`.

use argon2::password_hash::phc::PasswordHash;
use argon2::{Algorithm, Argon2, Params, PasswordHasher, PasswordVerifier, Version};

use crate::error::AppError;
use crate::text::fits;

const MEMORY_KIB: u32 = 19 * 1024;
const PASSES: u32 = 2;
const LANES: u32 = 1;
const SALT_BYTES: usize = 16;

const MIN_CHARS: usize = 8;
const MAX_CHARS: usize = 200;

pub fn check_new(password: &str) -> Result<(), AppError> {
    if fits(password, MIN_CHARS - 1) || !fits(password, MAX_CHARS) {
        return Err(AppError::invalid(format!(
            "Heslo musí mít {MIN_CHARS} až {MAX_CHARS} znaků."
        )));
    }
    Ok(())
}

pub fn hash(password: &str) -> Result<String, AppError> {
    let mut salt = [0; SALT_BYTES];
    getrandom::fill(&mut salt).map_err(AppError::internal)?;
    let params = Params::new(MEMORY_KIB, PASSES, LANES, None).map_err(AppError::internal)?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_with_salt(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(AppError::internal)
}

/// The parameters are those of the hash.
pub fn matches(password: &str, hash: &str) -> bool {
    fits(password, MAX_CHARS)
        && PasswordHash::new(hash).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .is_ok()
        })
}

/// A hash that no password has but that takes as long to compare as a real
/// one, for names that do not exist.
pub fn unmatchable() -> String {
    let (salt, hash) = ("A".repeat(22), "A".repeat(43));
    format!("$argon2id$v=19$m={MEMORY_KIB},t={PASSES},p={LANES}${salt}${hash}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_password_matches() {
        let stored = hash("tajne heslo").expect("a hash");
        assert!(stored.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
        assert!(matches("tajne heslo", &stored));
        assert!(!matches("tajne heslO", &stored));
        assert_ne!(stored, hash("tajne heslo").expect("a hash"));
    }

    #[test]
    fn the_unmatchable_hash_is_really_computed() {
        assert!(PasswordHash::new(&unmatchable()).is_ok());
        assert!(!matches("", &unmatchable()));
    }

    #[test]
    fn length_counts_characters() {
        assert!(check_new(&"ř".repeat(7)).is_err());
        assert!(check_new(&"ř".repeat(8)).is_ok());
        assert!(check_new(&"ř".repeat(201)).is_err());
    }
}
