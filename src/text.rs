//! Tidying of short texts that people and the model write.

/// One line: runs of white space become one space, control characters go.
pub fn tidy(text: &str) -> String {
    let words = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

/// The tidied text, cut to at most `limit` characters.
pub fn tidy_within(text: &str, limit: usize) -> String {
    let tidy = tidy(text);
    match tidy.char_indices().nth(limit) {
        Some((end, _)) => tidy[..end].trim_end().to_owned(),
        None => tidy,
    }
}

pub fn fits(text: &str, limit: usize) -> bool {
    text.chars().nth(limit).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_one_line_and_cuts_whole_characters() {
        assert_eq!(
            tidy("  dva\n\trohlíky\u{0}\r\n s máslem "),
            "dva rohlíky s máslem"
        );
        assert_eq!(tidy_within("řízek", 3), "říz");
        assert_eq!(tidy_within("a b", 2), "a");
        assert!(fits("řízek", 5) && !fits("řízek", 4));
    }
}
