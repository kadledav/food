//! Password hashes: argon2id with the OWASP minimum parameters. Every call
//! takes 19 MiB of memory and tens of milliseconds, see `auth::Hasher`.

use argon2::password_hash::phc::PasswordHash;
use argon2::{Algorithm, Argon2, Params, PasswordHasher, PasswordVerifier, Version};

use crate::error::AppError;
use crate::text::{fits, letters_and_digits};

const MEMORY_KIB: u32 = 19 * 1024;
const PASSES: u32 = 2;
const LANES: u32 = 1;
const SALT_BYTES: usize = 16;

/// Only of a new one. Those of older versions have 8 and go on working.
const MIN_CHARS: usize = 12;
const MAX_CHARS: usize = 200;
/// So few letters are no password, however many times they are there.
const SHORT_PIECE: usize = 4;

/// What people begin with when they guess, as `core` gives it: so each stands
/// also for itself with other letter case, accents, marks, repeated, and with
/// digits around.
const COMMON: [&str; 70] = [
    "heslo",
    "mojeheslo",
    "tajneheslo",
    "tajnyheslo",
    "noveheslo",
    "silneheslo",
    "heslojeveslo",
    "nevimheslo",
    "zadneheslo",
    "nemamheslo",
    "zapomnelheslo",
    "maminka",
    "mamatata",
    "tatinek",
    "milacek",
    "milujute",
    "milujite",
    "miluji",
    "slunicko",
    "beruska",
    "kocicka",
    "lasicka",
    "pejsek",
    "sparta",
    "spartapraha",
    "slavia",
    "slaviapraha",
    "banik",
    "cesko",
    "ceskarepublika",
    "praha",
    "ahoj",
    "nevim",
    "jidelnicek",
    "sprava",
    "spravce",
    "password",
    "passw0rd",
    "p4ssw0rd",
    "mypassword",
    "thisisapassword",
    "letmein",
    "iloveyou",
    "welcome",
    "admin",
    "administrator",
    "changeme",
    "default",
    "secret",
    "login",
    "master",
    "dragon",
    "monkey",
    "football",
    "sunshine",
    "princess",
    "superman",
    "correcthorsebatterystaple",
    "qwerty",
    "qwertz",
    "qwertyuiop",
    "qwertzuiop",
    "asdfghjkl",
    "qwertyuiopasdfghjkl",
    "qwertzuiopasdfghjkl",
    "abcdefghijkl",
    "abcdefghijklmnopqrstuvwxyz",
    "qaz2wsx3edc",
    "qazwsxedcrfv",
    "q2w3e4r5t6y",
];

/// For an account of this name.
pub fn check_new(password: &str, name: &str) -> Result<(), AppError> {
    if fits(password, MIN_CHARS - 1) || !fits(password, MAX_CHARS) {
        return Err(AppError::invalid(format!(
            "Heslo musí mít {MIN_CHARS} až {MAX_CHARS} znaků."
        )));
    }
    let guessed = core(password);
    if !guessed.is_empty() && guessed == core(name) {
        return Err(AppError::invalid("Heslo nesmí být stejné jako jméno."));
    }
    let is_short = fits(&guessed, SHORT_PIECE) && is_simple_number(password);
    if is_short || COMMON.contains(&guessed.as_str()) {
        return Err(AppError::invalid(
            "Tohle heslo se uhodne mezi prvními. Vymysli jiné, třeba čtyři slova za sebou.",
        ));
    }
    Ok(())
}

/// What is left of a password without what people add to a word.
fn core(password: &str) -> String {
    let plain = letters_and_digits(password);
    let plain = plain.trim_matches(|letter: char| letter.is_ascii_digit());
    repeated_piece(plain).to_owned()
}

/// The shortest piece that makes the whole when repeated.
fn repeated_piece(text: &str) -> &str {
    let ends = text.char_indices().skip(1).map(|(end, _)| end);
    let mut pieces = ends.filter(|end| text.len().is_multiple_of(*end));
    let piece = pieces.find(|end| text[..*end].repeat(text.len() / end) == text);
    piece.map_or(text, |end| &text[..end])
}

/// Are its digits too few, or do they repeat, or count up or down?
fn is_simple_number(password: &str) -> bool {
    let digits: Vec<_> = password.bytes().filter(u8::is_ascii_digit).collect();
    let counts = |step: u8| {
        let mut pairs = digits.windows(2);
        pairs.all(|pair| (pair[0] - b'0' + step) % 10 == pair[1] - b'0')
    };
    let digits = String::from_utf8_lossy(&digits).into_owned();
    let piece = repeated_piece(&digits);
    piece.len() < digits.len() || digits.len() < MIN_CHARS || counts(1) || counts(9)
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
        let checked = |length: usize| {
            let password: String = "příliš žluťoučký kůň "
                .chars()
                .cycle()
                .take(length)
                .collect();
            check_new(&password, "eva").is_ok()
        };
        assert!(!checked(11));
        assert!(checked(12));
        assert!(checked(200));
        assert!(!checked(201));
    }

    #[test]
    fn what_everybody_tries_first_is_refused() {
        for common in [
            "heslo1234567",
            "Heslo-Heslo-1",
            "HESLO heslo heslo",
            "Tajné heslo 1",
            "Password1234!",
            "123456789012",
            "98765432109876",
            "000000000000",
            "123123123123",
            "121212 121212",
            "aaaaaaaaaaaa",
            "abc123456789",
            "abcabcabcabc",
            "Miluju tě 2026",
            "qwertzuiop12",
            "1q2w3e4r5t6y",
            "............",
            "2026........",
            "Petr Novák 1",
            "petrnovak2026",
            "PETR NOVAK PETR NOVAK",
        ] {
            assert!(check_new(common, "Petr Novák").is_err(), "{common}");
        }
        for good in [
            "modrá lampa svítí",
            "zkusebni heslo",
            "482915703648",
            "4829157ab0364812",
            "jine-heslo-1",
        ] {
            assert!(check_new(good, "Petr Novák").is_ok(), "{good}");
        }
        // Nothing is left of such a name.
        assert!(check_new("482915703648", "007").is_ok());
        for word in COMMON {
            assert_eq!(core(word), word, "is never found");
        }
    }
}
