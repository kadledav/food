//! Barcodes of packages in one form, whichever way they were read.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// The digits of an EAN-13, or of an EAN-8. The American codes are an EAN-13
/// too: UPC-A with a zero in front, UPC-E after it is written out.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Barcode(String);

impl Barcode {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Did a shop print it for one piece, with its weight or price in the
    /// digits? It means nothing anywhere else, and the next piece has another
    /// one. The short codes of a chain are not such: they stay the same.
    pub fn is_of_one_piece(&self) -> bool {
        self.0.len() == 13 && ["2", "02", "04"].iter().any(|own| self.0.starts_with(own))
    }
}

impl fmt::Display for Barcode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for Barcode {
    /// A Czech sentence.
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut digits = String::with_capacity(13);
        for letter in text.chars() {
            match letter {
                '0'..='9' if digits.len() < 13 => digits.push(letter),
                ' ' | '-' => {}
                _ => return Err("Čárový kód má jen číslice, 8, 12 nebo 13."),
            }
        }
        match digits.len() {
            13 => {}
            12 => digits.insert(0, '0'),
            // Both have 8 digits. A code of 8 that begins with a zero could
            // only be a shop's own, so it is rather the American one.
            8 => {
                let written_out = written_out(&digits).filter(|code| is_right(code));
                if let Some(code) =
                    written_out.filter(|_| digits.starts_with('0') || !is_right(&digits))
                {
                    digits = code;
                }
            }
            _ => {
                return Err(
                    "Čárový kód má 8, 12 nebo 13 číslic. Zkontroluj, jestli žádná nechybí.",
                );
            }
        }
        if is_right(&digits) {
            Ok(Self(digits))
        } else {
            Err("Tenhle kód nesedí, nejspíš je v něm špatná číslice. Načti ho znovu.")
        }
    }
}

impl From<Barcode> for String {
    fn from(code: Barcode) -> Self {
        code.0
    }
}

impl TryFrom<String> for Barcode {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

/// Does the last digit fit the others? All zeros do, but nothing has them.
fn is_right(digits: &str) -> bool {
    let from_the_end = digits.bytes().rev().map(|digit| u32::from(digit - b'0'));
    let sum: u32 = from_the_end
        .zip([1, 3].into_iter().cycle())
        .map(|(digit, weight)| digit * weight)
        .sum();
    sum > 0 && sum.is_multiple_of(10)
}

/// The EAN-13 of the 8 digits of a UPC-E, which leaves zeros out.
fn written_out(digits: &str) -> Option<String> {
    let (system, rest) = digits.split_at_checked(1)?;
    let (body, check) = rest.split_at_checked(6)?;
    if !matches!(system, "0" | "1") {
        return None;
    }
    let (maker, item) = match body.as_bytes()[5] {
        last @ b'0'..=b'2' => (
            format!("{}{}00", &body[..2], char::from(last)),
            format!("00{}", &body[2..5]),
        ),
        b'3' => (format!("{}00", &body[..3]), format!("000{}", &body[3..5])),
        b'4' => (format!("{}0", &body[..4]), format!("0000{}", &body[4..5])),
        _ => (body[..5].to_owned(), format!("0000{}", &body[5..])),
    };
    Some(format!("0{system}{maker}{item}{check}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<String, &'static str> {
        text.parse::<Barcode>().map(String::from)
    }

    #[test]
    fn every_kind_has_one_form() {
        for (text, code) in [
            ("4006381333931", "4006381333931"),
            (" 4 006381-333931 ", "4006381333931"),
            // EAN-8, also one of a chain.
            ("96385074", "96385074"),
            ("20000011", "20000011"),
            // UPC-A.
            ("036000291452", "0036000291452"),
            ("0036000291452", "0036000291452"),
            // UPC-E, one for each way of leaving zeros out.
            ("04252614", "0042100005264"),
            ("01234505", "0012000003455"),
            ("01234531", "0012300000451"),
            ("01234543", "0012340000053"),
            ("01234565", "0012345000065"),
        ] {
            assert_eq!(read(text).as_deref(), Ok(code), "{text}");
        }
    }

    #[test]
    fn wrong_digits_are_refused() {
        for wrong in [
            "4006381333932",
            "4006318333931",
            "96385075",
            "036000291453",
            "04252615",
            "",
            "40063813339",
            "40063813339311",
            "400638133393a",
            "４００６３８１３３３９３１",
            "00000000",
            "0000000000000",
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn knows_the_codes_that_a_shop_prints() {
        for (code, own) in [
            ("2012345012349", true),
            ("212345678909", true),
            ("4006381333931", false),
            ("20000011", false),
            ("036000291452", false),
        ] {
            let code: Barcode = code.parse().expect(code);
            assert_eq!(code.is_of_one_piece(), own, "{code}");
        }
    }
}
