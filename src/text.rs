//! Tidying of short texts that people and the model write.

use jiff::civil::Date;

/// Characters that nobody sees, or that turn the text around: a name with one
/// is not what it looks like.
fn is_hidden(letter: char) -> bool {
    matches!(letter,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}' | '\u{17b4}'..='\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}'
        | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// One line: runs of white space become one space, control characters and
/// hidden ones go.
pub fn tidy(text: &str) -> String {
    let text: String = text.chars().filter(|letter| !is_hidden(*letter)).collect();
    let words = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

/// The same line by line, without the empty ones.
pub fn tidy_lines(text: &str) -> String {
    let lines = text.lines().map(tidy).filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join("\n")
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

/// Whole kilocalories as the pages write them: "1 640", with a hard space.
pub fn energy(kcal: f64) -> String {
    let digits = kcal.round().to_string();
    match digits.len().checked_sub(3).filter(|split| *split > 0) {
        Some(split) => format!("{}\u{a0}{}", &digits[..split], &digits[split..]),
        None => digits,
    }
}

const MONTHS: [&str; 12] = [
    "leden",
    "únor",
    "březen",
    "duben",
    "květen",
    "červen",
    "červenec",
    "srpen",
    "září",
    "říjen",
    "listopad",
    "prosinec",
];

/// "duben 2027", which also fits after "na".
pub fn month_and_year(date: Date) -> String {
    let month = MONTHS[usize::from(date.month().unsigned_abs()) - 1];
    format!("{month} {}", date.year())
}

/// Small letters without accents, and digits; nothing else of it.
pub fn letters_and_digits(text: &str) -> String {
    let letters = text.to_lowercase();
    let letters = letters.chars().map(without_accent);
    letters.filter(|letter| letter.is_alphanumeric()).collect()
}

/// The same for nearly the same names of a food: without regard to case,
/// accents, marks, an amount in front, order of words and the vowels at their
/// ends, which is where Czech words change most. Other numbers count: a yogurt
/// with 0 % of fat is not one with 10 %. Empty for a name without a word.
pub fn food_key(name: &str) -> String {
    let plain: Vec<char> = name.to_lowercase().chars().map(without_accent).collect();
    let mut words = without_amount(&words(&plain));
    if !words.iter().any(|word| word.contains(char::is_alphabetic)) {
        return String::new();
    }
    for word in &mut words {
        if let Some(stem) = stem(word) {
            word.truncate(stem.len());
        }
    }
    words.sort_unstable();
    words.join(" ")
}

/// Without the vowels at its end, unless the word is too short.
fn stem(word: &str) -> Option<&str> {
    let stem = word.trim_end_matches(['a', 'e', 'i', 'o', 'u', 'y']);
    (stem.chars().count() >= MIN_STEM).then_some(stem)
}

/// Words as people type them to look for something, in small letters: at most
/// `most` different ones, without single letters, which are in every name.
pub fn typed_words(text: &str, most: usize) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let text = text.to_lowercase();
    for word in text.split(|letter: char| !letter.is_alphanumeric()) {
        let is_new = !words.iter().any(|before| before == word);
        if word.chars().nth(1).is_some() && is_new && words.len() < most {
            words.push(word.to_owned());
        }
    }
    words
}

/// Does some word of `text` begin with `word`? Accents and endings do not
/// matter: "jogurty" is found in "Bílý jogurt" and "párky" in "Párek v těstě".
pub fn has_word(text: &str, word: &str) -> bool {
    let word = letters_and_digits(word);
    let begin = beginning(&word);
    let plain: Vec<char> = text.to_lowercase().chars().map(without_accent).collect();
    let mut words = plain.split(|letter| !letter.is_alphanumeric());
    words.any(|one| {
        let one: String = one.iter().collect();
        one.starts_with(&begin) || beginning(&one).starts_with(&begin)
    })
}

/// A plain word without the vowels at its end and without the e that comes
/// and goes, but at least three letters of it.
fn beginning(word: &str) -> String {
    let vowels = ['a', 'e', 'i', 'o', 'u', 'y'];
    let mut letters: Vec<char> = word.chars().collect();
    while letters.len() > 3 && letters.last().is_some_and(|last| vowels.contains(last)) {
        letters.pop();
    }
    if let [.., before, 'e', 'k' | 'c' | 'v'] = letters[..]
        && letters.len() > 4
        && !vowels.contains(&before)
    {
        letters.remove(letters.len() - 2);
    }
    letters.into_iter().collect()
}

/// Is a longer word of one name in the other one too? "Smetana do kávy" may be
/// what "smetana" was before.
pub fn share_a_word(a: &str, b: &str) -> bool {
    let words = |name: &str| -> Vec<String> {
        let plain: Vec<char> = name.to_lowercase().chars().map(without_accent).collect();
        let mut words = words(&plain);
        words.retain(|word| word.starts_with(char::is_alphabetic));
        words
    };
    let (a, b) = (words(a), words(b));
    let mut stems = a.iter().filter_map(|word| stem(word));
    stems.any(|one| {
        b.iter()
            .filter_map(|word| stem(word))
            .any(|other| one == other)
    })
}

const PERCENT: &str = "%";

/// Words, numbers and percent signs of a name in small letters.
fn words(name: &[char]) -> Vec<String> {
    let mut words = Vec::new();
    let mut at = 0;
    while let Some(first) = name.get(at) {
        let digit = |at: usize| name.get(at).is_some_and(char::is_ascii_digit);
        let start = at;
        if first.is_ascii_digit() {
            // One decimal mark, and only between digits.
            let mut marked = false;
            while digit(at) || (!marked && matches!(name[at..], ['.' | ',', ..]) && digit(at + 1)) {
                marked |= !digit(at);
                at += 1;
            }
            words.push(number(&name[start..at]));
        } else if first.is_alphanumeric() {
            while name.get(at).is_some_and(|c| c.is_alphanumeric()) {
                at += 1;
            }
            words.push(name[start..at].iter().collect());
        } else {
            at += 1;
            if *first == '%' {
                words.push(PERCENT.to_owned());
            }
        }
    }
    words
}

/// The same for 1,5 and 1.50.
fn number(digits: &[char]) -> String {
    let text: String = digits.iter().collect();
    let text = text.replace(',', ".");
    let text = match text.split_once('.') {
        Some((whole, part)) => format!("{whole}.{}", part.trim_end_matches('0')),
        None => text,
    };
    let text = text.trim_end_matches('.').trim_start_matches('0');
    if text.is_empty() || text.starts_with('.') {
        format!("0{text}")
    } else {
        text.to_owned()
    }
}

const UNITS: [&str; 11] = [
    "g", "dkg", "dag", "kg", "ml", "cl", "dl", "l", "ks", "x", "krat",
];

/// Without "2", "2 ks" or "150 g" in front or "2 ks" at the end, and without
/// percent signs: the number says enough.
fn without_amount(words: &[String]) -> Vec<String> {
    let is_number = |word: &String| word.starts_with(|c: char| c.is_ascii_digit());
    let is_unit = |word: &String| UNITS.contains(&word.as_str());
    let rest = match words {
        [amount, unit, rest @ ..] if is_number(amount) && is_unit(unit) => rest,
        [amount, rest @ ..] if is_number(amount) && !rest.starts_with(&[PERCENT.to_owned()]) => {
            rest
        }
        [rest @ .., amount, unit] if is_number(amount) && is_unit(unit) => rest,
        rest => rest,
    };
    let rest = rest.iter().filter(|word| *word != PERCENT);
    rest.cloned().collect()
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
    fn lines_stay_lines() {
        let text = " 300 g  rýže\r\n\n\u{200b}\n\t2 lžíce\toleje \n";
        assert_eq!(tidy_lines(text), "300 g rýže\n2 lžíce oleje");
        assert_eq!(tidy_lines(" \n "), "");
    }

    #[test]
    fn writes_numbers_as_czech_does() {
        assert_eq!(
            [15.0, 22.54, 0.04].map(decimal),
            ["15".to_owned(), "22,5".to_owned(), "0".to_owned()]
        );
    }

    #[test]
    fn energy_has_no_tenths_and_a_space_after_thousands() {
        assert_eq!(
            [0.0, 434.5, 999.6, 12_345.0].map(energy),
            ["0", "435", "1\u{a0}000", "12\u{a0}345"]
        );
    }

    #[test]
    fn nearly_the_same_names_have_one_key() {
        for (a, b) in [
            ("Rohlík", "2 rohlíky"),
            ("vařená rýže", "Rýže vařená"),
            ("Bramborová polévka", "bramborova polevka"),
            ("jogurt (bílý)", "bílý jogurt"),
            ("Mléko 1,5 %", "mléko 1.50%"),
            ("Eidam 030", "eidam 30"),
            ("150 g rýže", "Rýže"),
            ("2x rohlík", "3 ks rohlíku"),
            ("Vejce", "Vejce 2 ks"),
            ("0,5 l mléka", "Mléko"),
        ] {
            assert_eq!(food_key(a), food_key(b), "{a}, {b}");
        }
        for (a, b) in [
            ("rýže", "řízek"),
            ("sýr", "syrovátka"),
            ("mléko", "mák"),
            ("káva s mlékem", "káva"),
            ("kaše", "kaš"),
            ("Jogurt 0 %", "Jogurt 10 %"),
            ("0 % jogurt", "10% jogurt"),
            ("Mléko 1,5 %", "Mléko 15 %"),
            ("Sýr 30 %", "Sýr"),
            ("Kola", "Kola 0"),
        ] {
            assert_ne!(food_key(a), food_key(b), "{a}, {b}");
        }
        for nothing in ["100 %", "2", "", "%,.", "1,2,3"] {
            assert_eq!(food_key(nothing), "", "{nothing}");
        }
        assert_eq!(food_key("1,"), food_key("1."));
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

    #[test]
    fn a_new_name_may_share_a_word() {
        assert!(share_a_word("Smetana", "Káva se smetanou, smetany 12 %"));
        assert!(share_a_word("MLÉKO polotučné", "trvanlivé mleko"));
        for (a, b) in [
            ("mléko", "rohlík"),
            ("sýr do polévky", "chléb do ruky"),
            ("jogurt 1000 ml", "sůl 1000 g"),
            ("", ""),
        ] {
            assert!(!share_a_word(a, b), "{a}, {b}");
        }
    }

    #[test]
    fn takes_typed_words_apart() {
        let words = |text| typed_words(text, 3);
        assert_eq!(words(" Bílý  JOGURT 3,5 % "), ["bílý", "jogurt"]);
        assert_eq!(words("(cola) OR \"zero\" cola 7up"), ["cola", "or", "zero"]);
        assert_eq!(words("a b * ~ :"), [""; 0]);
    }

    #[test]
    fn finds_words_whatever_their_ending() {
        for (text, word) in [
            ("Selský jogurt borůvka", "boruvky"),
            ("Jahodovy jogurt", "jahodový"),
            ("Párek v těstě", "párky"),
            ("Vídeňské párky", "párek"),
            ("mlekarna-kunin", "Kunín"),
            ("Sýr 30 %", "syr"),
            ("7up", "7UP"),
        ] {
            assert!(has_word(text, word), "{text}, {word}");
        }
        for (text, word) in [("Mleté maso", "mléko"), ("Kakao", "kaše"), ("", "sýr")] {
            assert!(!has_word(text, word), "{text}, {word}");
        }
    }

    #[test]
    fn hidden_characters_do_not_stay_in_names() {
        assert_eq!(tidy("Jo\u{200b}gurt \u{202e}% 0\u{202c}"), "Jogurt % 0");
        assert_eq!(tidy("\u{feff}\u{2066}\u{ad}\u{3164}"), "");
        assert_eq!(tidy("Žluťoučký kůň 🍎"), "Žluťoučký kůň 🍎");
    }
}
