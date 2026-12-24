//! How estimates are shown in a sentence of the server: in whole grams, with
//! the same rounding as on the pages (`web/js/format.js`), so that a
//! notification and the app never say two numbers. Everywhere else values
//! keep their tenths and the pages round them.
//!
//! Change both or none: `range`, `gramsLeft` and `roundedReason` there are
//! `range`, `left` and `reason` here, and the tests below hold what both say.

/// "6 až 8 g", from what is likely to the upper estimate, or one number when
/// both look the same. `limit` is the one they are compared with.
pub fn range(likely: f64, high: f64, limit: Option<f64>) -> String {
    let (from, to) = (rounded(likely, limit), rounded(high, limit));
    if is_tiny(high) {
        "do 1 g".to_owned()
    } else if from >= to {
        format!("{to} g")
    } else if likely < 1.0 {
        format!("do {to} g")
    } else {
        format!("{from} až {to} g")
    }
}

/// What is left: a half goes down, as the eaten half next to it goes up.
/// `None` for less than a gram.
pub fn left(fat: f64) -> Option<f64> {
    (fat >= 1.0).then(|| (fat - 0.5).ceil())
}

/// The reason of a verdict with its estimates in whole grams. Limits are
/// chosen numbers and stay as they are.
pub fn reason(text: &str) -> String {
    let words: Vec<_> = text.split(' ').collect();
    let shown = words.iter().enumerate().map(|(at, word)| {
        let next = words.get(at + 1).and_then(|next| number(next));
        match (estimate(&words, at), next) {
            (Some((fat, limit)), _) if at > 0 && is_vague(words[at - 1]) => {
                rounded(fat, limit).max(1.0).to_string()
            }
            (Some((fat, _)), _) if is_tiny(fat) => {
                format!("{} 1", if at == 0 { "Do" } else { "do" })
            }
            (Some((fat, limit)), _) => rounded(fat, limit).to_string(),
            (None, Some(limit)) if *word == "z" => out_of(limit).to_owned(),
            _ => (*word).to_owned(),
        }
    });
    shown.collect::<Vec<_>>().join(" ")
}

/// The estimate at this place and the limit after it. "12,5 g tuku" is one,
/// unless it is "limit 50 g tuku"; then may come "z 15 g" or "limit na jídlo
/// je 15 g", also "na den".
fn estimate(words: &[&str], at: usize) -> Option<(f64, Option<f64>)> {
    let fat = number(words[at])?;
    if at > 0 && words[at - 1] == "limit" {
        return None;
    }
    let limit = match words[at + 1..] {
        ["g", "tuku", "z", limit, ..]
        | [
            "g",
            "tuku,",
            "limit",
            "na",
            "jídlo" | "den",
            "je",
            limit,
            ..,
        ] => number(limit),
        ["g", fat, ..] if fat.starts_with("tuku") => None,
        _ => return None,
    };
    Some((fat, limit))
}

fn number(word: &str) -> Option<f64> {
    let is_number = word.starts_with(|c: char| c.is_ascii_digit());
    is_number.then(|| word.replace(',', ".").parse().ok())?
}

fn is_vague(word: &str) -> bool {
    ["až", "Až", "asi", "Asi", "nejvýš", "Nejvýš"].contains(&word)
}

/// "z" 15, "ze" 7: the first word of the number decides.
fn out_of(limit: f64) -> &'static str {
    // Limits have at most three digits.
    let first = match limit.trunc() {
        hundreds if hundreds >= 100.0 => (hundreds / 100.0).trunc(),
        tens if tens >= 20.0 => (tens / 10.0).trunc(),
        few => few % 10.0,
    };
    let is_hundred = (100.0..200.0).contains(&limit);
    if is_hundred || [2.0, 3.0, 4.0, 6.0, 7.0].contains(&first) {
        "ze"
    } else {
        "z"
    }
}

/// Whole grams that stay on the side of the limit where the value is.
fn rounded(fat: f64, limit: Option<f64>) -> f64 {
    let near = fat.round();
    match limit {
        Some(limit) if fat > limit && near <= limit => fat.ceil(),
        Some(limit) if fat <= limit && near > limit => fat.floor(),
        _ => near,
    }
}

fn is_tiny(fat: f64) -> bool {
    fat > 0.0 && fat < 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected texts are what `range`, `gramsLeft` and `roundedReason` of
    // the pages give for the same input.

    #[test]
    fn estimates_are_in_whole_grams() {
        for (likely, high, limit, expected) in [
            (6.0, 8.0, None, "6 až 8 g"),
            (6.4, 7.5, None, "6 až 8 g"),
            (7.6, 8.4, None, "8 g"),
            (8.0, 8.0, None, "8 g"),
            (0.0, 0.0, None, "0 g"),
            (0.2, 0.9, None, "do 1 g"),
            (0.5, 2.2, None, "do 2 g"),
            (0.6, 1.4, None, "1 g"),
            (1.0, 2.0, None, "1 až 2 g"),
            // Never on the other side of the limit.
            (12.0, 15.2, Some(15.0), "12 až 16 g"),
            (12.0, 15.2, None, "12 až 15 g"),
            (15.1, 15.4, Some(15.0), "16 g"),
            (14.0, 17.5, Some(17.5), "14 až 17 g"),
        ] {
            assert_eq!(range(likely, high, limit), expected);
        }
    }

    #[test]
    fn a_half_that_is_left_goes_down() {
        for (fat, expected) in [
            (0.4, None),
            (1.0, Some(1.0)),
            (2.5, Some(2.0)),
            (2.6, Some(3.0)),
            (21.0, Some(21.0)),
        ] {
            assert_eq!(left(fat), expected);
        }
    }

    #[test]
    fn a_reason_keeps_its_limits() {
        for (text, expected) in [
            ("Nejvýš 7,5 g tuku.", "Nejvýš 8 g tuku."),
            ("Nejvýš 0,4 g tuku.", "Nejvýš 1 g tuku."),
            ("0,4 g tuku.", "Do 1 g tuku."),
            ("7,4 g tuku.", "7 g tuku."),
            (
                "Až 12,5 g tuku z 15 g na jídlo.",
                "Až 13 g tuku z 15 g na jídlo.",
            ),
            (
                "Až 17,4 g tuku z 17,4 g na jídlo; ostré.",
                "Až 17 g tuku ze 17,4 g na jídlo; ostré.",
            ),
            (
                "S tím, co už bylo k obědu, až 5,2 g tuku z 7 g na jídlo.",
                "S tím, co už bylo k obědu, až 5 g tuku ze 7 g na jídlo.",
            ),
            (
                "Asi 15,3 g tuku, limit na jídlo je 15 g; je to až 60,4 g tuku, limit na den je 60 g.",
                "Asi 16 g tuku, limit na jídlo je 15 g; je to až 61 g tuku, limit na den je 60 g.",
            ),
            ("Smažené, tučné maso.", "Smažené, tučné maso."),
        ] {
            assert_eq!(reason(text), expected);
        }
        for (limit, expected) in [
            (1.0, "z"),
            (12.0, "ze"),
            (15.0, "z"),
            (20.0, "ze"),
            (55.0, "z"),
            (100.0, "ze"),
            (500.0, "z"),
        ] {
            assert_eq!(out_of(limit), expected);
        }
    }
}
