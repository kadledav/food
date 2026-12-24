//! One-time codes of an authenticator app: TOTP of RFC 6238 with the values
//! that every such app knows, SHA-1, six digits and steps of 30 seconds.
//! That SHA-1 has collisions does not matter in an HMAC.

use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use subtle::ConstantTimeEq;

use crate::error::AppError;

/// As long as the hash, see RFC 4226.
pub const SECRET_BYTES: usize = 20;
const STEP_SECONDS: i64 = 30;
/// A code is good this many steps before and after its own.
const TOLERANCE: i64 = 1;
const DIGITS: usize = 6;

/// What the server and the authenticator app share. No `Debug`: it must not
/// end up in a log.
pub struct Secret([u8; SECRET_BYTES]);

/// Six digits, as somebody typed them.
pub struct Code([u8; DIGITS]);

impl Code {
    /// `None` for anything but six digits, with spaces or without.
    pub fn read(text: &str) -> Option<Self> {
        let digits: Vec<_> = text.bytes().filter(|byte| *byte != b' ').collect();
        let digits: [u8; DIGITS] = digits.try_into().ok()?;
        digits
            .iter()
            .all(u8::is_ascii_digit)
            .then_some(Self(digits))
    }
}

impl Secret {
    pub fn random() -> Result<Self, AppError> {
        let mut bytes = [0; SECRET_BYTES];
        getrandom::fill(&mut bytes).map_err(AppError::internal)?;
        Ok(Self(bytes))
    }

    pub fn from_bytes(bytes: [u8; SECRET_BYTES]) -> Self {
        Self(bytes)
    }

    pub fn bytes(&self) -> &[u8; SECRET_BYTES] {
        &self.0
    }

    /// As authenticator apps take it.
    pub fn text(&self) -> String {
        base32(&self.0)
    }

    /// The step the code belongs to, when it is good now and younger than
    /// `used`, the last one that was used. It takes as long for every code.
    pub fn step_of(&self, code: &Code, used: i64, now: i64) -> Result<Option<i64>, AppError> {
        let present = now.div_euclid(STEP_SECONDS);
        let mut found = None;
        for step in present - TOLERANCE..=present + TOLERANCE {
            let matches = bool::from(self.code(step)?.0.ct_eq(&code.0));
            if matches && step > used && found.is_none() {
                found = Some(step);
            }
        }
        Ok(found)
    }

    fn code(&self, step: i64) -> Result<Code, AppError> {
        let mut mac = Hmac::<Sha1>::new_from_slice(&self.0).map_err(AppError::internal)?;
        mac.update(&step.to_be_bytes());
        let hash = mac.finalize().into_bytes();
        // Four bytes from a place that the last one tells, without the sign.
        let place = usize::from(hash[hash.len() - 1] & 15);
        let number = hash[place..place + 4]
            .iter()
            .fold(0_u32, |number, byte| number << 8 | u32::from(*byte))
            & 0x7fff_ffff;
        let mut rest = number;
        let mut digits = [b'0'; DIGITS];
        for digit in digits.iter_mut().rev() {
            *digit += (rest % 10) as u8;
            rest /= 10;
        }
        Ok(Code(digits))
    }
}

/// RFC 4648 without padding: five bits for a character.
pub fn base32(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let bit = |place: usize| {
        bytes
            .get(place / 8)
            .map_or(0, |byte| byte >> (7 - place % 8) & 1)
    };
    (0..(bytes.len() * 8).div_ceil(5))
        .map(|character| {
            let value = (0..5).fold(0, |value, place| value << 1 | bit(character * 5 + place));
            char::from(ALPHABET[usize::from(value)])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Of appendix B of RFC 6238.
    const SECRET: Secret = Secret(*b"12345678901234567890");

    fn code(text: &str) -> Code {
        Code::read(text).expect("six digits")
    }

    #[test]
    fn has_the_values_of_rfc_6238() {
        // The RFC has eight digits; six are their end.
        for (time, digits) in [
            (59, "94287082"),
            (1_111_111_109, "07081804"),
            (1_111_111_111, "14050471"),
            (1_234_567_890, "89005924"),
            (2_000_000_000, "69279037"),
            (20_000_000_000, "65353130"),
        ] {
            let made = SECRET.code(time / STEP_SECONDS).expect("a code");
            assert_eq!(made.0, digits.as_bytes()[2..], "at {time}");
            let step = SECRET.step_of(&code(&digits[2..]), 0, time);
            assert_eq!(step.expect("an answer"), Some(time / STEP_SECONDS));
        }
    }

    #[test]
    fn has_the_values_of_rfc_4226() {
        // Appendix D: the first ten steps.
        let codes = [
            "755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583",
            "399871", "520489",
        ];
        for (step, digits) in (0..).zip(codes) {
            assert_eq!(SECRET.code(step).expect("a code").0, digits.as_bytes());
        }
    }

    #[test]
    fn a_code_is_good_one_step_around_and_once() {
        let of_five = code("254676");
        let step = |used, now| SECRET.step_of(&of_five, used, now).expect("an answer");
        // Its own time is from 150 to 179.
        for (now, found) in [
            (119, None),
            (120, Some(5)),
            (179, Some(5)),
            (209, Some(5)),
            (210, None),
        ] {
            assert_eq!(step(0, now), found, "at {now}");
        }
        assert_eq!(step(4, 150), Some(5));
        assert_eq!(step(5, 150), None);
        assert_eq!(step(6, 150), None);
    }

    #[test]
    fn a_code_is_six_digits() {
        assert_eq!(code(" 254 676 ").0, *b"254676");
        for text in [
            "",
            "25467",
            "2546766",
            "25467a",
            "٢٥٤٦٧٦",
            "254-676",
            "+54676",
        ] {
            assert!(Code::read(text).is_none(), "{text}");
        }
    }

    #[test]
    fn base32_has_the_values_of_rfc_4648() {
        for (bytes, text) in [
            ("", ""),
            ("f", "MY"),
            ("fo", "MZXQ"),
            ("foo", "MZXW6"),
            ("foob", "MZXW6YQ"),
            ("fooba", "MZXW6YTB"),
            ("foobar", "MZXW6YTBOI"),
        ] {
            assert_eq!(base32(bytes.as_bytes()), text);
        }
        assert_eq!(SECRET.text(), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
    }
}
