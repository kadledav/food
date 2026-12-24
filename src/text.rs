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
