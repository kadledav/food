//! Tidying of short texts that people and the model write.

/// One line: runs of white space become one space, control characters go.
pub fn tidy(text: &str) -> String {
    let words = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

/// The tidied text of at most `limit` characters: a cut one ends with "…".
pub fn tidy_within(text: &str, limit: usize) -> String {
    let tidy = tidy(text);
    if fits(&tidy, limit) {
        return tidy;
    }
    let kept: String = tidy.chars().take(limit.saturating_sub(1)).collect();
    format!("{}…", kept.trim_end())
}

/// A number for a Czech sentence: a decimal comma, no useless zero.
pub fn decimal(tenths: f64) -> String {
    ((tenths * 10.0).round() / 10.0)
        .to_string()
        .replace('.', ",")
}

/// The same for nearly the same names of a food: without regard to case,
/// accents, marks, numbers, order of words and the vowels at their ends, which
/// is where Czech words change most.
pub fn food_key(name: &str) -> String {
    let plain: String = name.to_lowercase().chars().map(without_accent).collect();
    let mut words: Vec<_> = plain
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().any(char::is_alphabetic))
        .map(|word| {
            let stem = word.trim_end_matches(['a', 'e', 'i', 'o', 'u', 'y']);
            if stem.chars().count() >= MIN_STEM {
                stem
            } else {
                word
            }
        })
        .collect();
    words.sort_unstable();
    words.join(" ")
}

/// Shorter words have too little left without their ends.
const MIN_STEM: usize = 4;

fn without_accent(letter: char) -> char {
    match letter {
        'á' | 'ä' => 'a',
        'č' => 'c',
        'ď' => 'd',
        'é' | 'ě' | 'ë' => 'e',
        'í' => 'i',
        'ľ' | 'ĺ' => 'l',
        'ň' => 'n',
        'ó' | 'ô' | 'ö' => 'o',
        'ř' | 'ŕ' => 'r',
        'š' => 's',
        'ť' => 't',
        'ú' | 'ů' | 'ü' => 'u',
        'ý' => 'y',
        'ž' => 'z',
        other => other,
    }
}

pub fn fits(text: &str, limit: usize) -> bool {
    text.chars().nth(limit).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_numbers_as_czech_does() {
        assert_eq!(
            [15.0, 22.54, 0.04].map(decimal),
            ["15".to_owned(), "22,5".to_owned(), "0".to_owned()]
        );
    }

    #[test]
    fn nearly_the_same_names_have_one_key() {
        for (a, b) in [
            ("Rohlík", "2 rohlíky"),
            ("vařená rýže", "Rýže vařená"),
            ("Bramborová polévka", "bramborova polevka"),
            ("jogurt (bílý)", "bílý jogurt"),
        ] {
            assert_eq!(food_key(a), food_key(b), "{a}, {b}");
        }
        for (a, b) in [
            ("rýže", "řízek"),
            ("sýr", "syrovátka"),
            ("mléko", "mák"),
            ("káva s mlékem", "káva"),
            ("kaše", "kaš"),
        ] {
            assert_ne!(food_key(a), food_key(b), "{a}, {b}");
        }
        assert_eq!(food_key("100 %"), "");
    }

    #[test]
    fn makes_one_line_and_cuts_whole_characters() {
        assert_eq!(
            tidy("  dva\n\trohlíky\u{0}\r\n s máslem "),
            "dva rohlíky s máslem"
        );
        assert_eq!(tidy_within("řízek", 3), "ří…");
        assert_eq!(tidy_within("řízek", 5), "řízek");
        assert_eq!(tidy_within("a bcd", 3), "a…");
        assert!(fits("řízek", 5) && !fits("řízek", 4));
    }
}
