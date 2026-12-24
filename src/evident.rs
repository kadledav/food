//! Which flags a packaged food evidently has, by its fat and the words about
//! it, so that nobody is asked. Without nearly any fat it cannot be fried, of
//! fatty meat or of cream; crisps are fried. The rest of the flags the fat does
//! not tell, so any word that hints at them leaves the question open.

use crate::nutrition::{Flag, Flags};
use crate::text::letters_and_digits;

/// With at most so much in 100 there is nothing fried or creamy in it.
const NO_FAT: f64 = 0.5;
/// Baked ones have less, and nuts among them more.
const FAT_OF_CRISPS: std::ops::RangeInclusive<f64> = 20.0..=45.0;
/// From here on a label has to tell it or it is a drink with some.
const NO_ALCOHOL: f64 = 0.5;

/// Beginnings of words, without accents, by which food may be spicy, bloating
/// or with alcohol.
const HINTS: [&str; 78] = [
    // Spicy.
    "chil",
    "jalap",
    "haban",
    "srirach",
    "wasab",
    "kimc",
    "haris",
    "sambal",
    "tabasc",
    "curry",
    "kari",
    "paliv",
    "ostry",
    "ostra",
    "ostre",
    "ostri",
    "horcic",
    "mustard",
    "kren",
    "horserad",
    "feferon",
    "pepper",
    "pepr",
    "papri",
    "spic",
    "pikant",
    "zazvor",
    "ginger",
    // Bloating.
    "zeli",
    "zelny",
    "zelna",
    "zelne",
    "kysane",
    "kapust",
    "cibul",
    "cesnek",
    "porek",
    "porkov",
    "fazol",
    "cocka",
    "cocky",
    "cocko",
    "hrach",
    "hras",
    "cizrn",
    "lusten",
    "soj",
    "brokol",
    "kvetak",
    "kukuric",
    "cabbage",
    "sauerkraut",
    "onion",
    "garlic",
    "bean",
    "lentil",
    "chickpea",
    "legum",
    "pulses",
    "soy",
    "brocc",
    "caulif",
    // With alcohol; what is energy without nutrients is in doubt already.
    "piv",
    "beer",
    "vino",
    "vinn",
    "wine",
    "liker",
    "liqueur",
    "vodk",
    "whisk",
    "slivov",
    "cider",
    "alko",
    "alcohol",
    "spirit",
    "medovin",
    "punc",
];
/// The same as whole words: more words begin so.
const WHOLE_HINTS: [&str; 6] = ["hot", "pea", "peas", "rum", "gin", "sekt"];

/// Small letters without accents.
fn words(texts: &[&str]) -> Vec<String> {
    let words = texts
        .iter()
        .flat_map(|text| text.split(|letter: char| !letter.is_alphanumeric()));
    words
        .map(letters_and_digits)
        .filter(|word| !word.is_empty())
        .collect()
}

fn is_hint(word: &String) -> bool {
    WHOLE_HINTS.contains(&word.as_str()) || HINTS.iter().any(|hint| word.starts_with(hint))
}

fn are_crisps(words: &[String]) -> bool {
    let begins = |start: &str| words.iter().any(|word| word.starts_with(start));
    let is_there = |whole: &str| words.iter().any(|word| word == whole);
    let of_potatoes = begins("brambor") && (is_there("chips") || begins("lupink"));
    (is_there("crisps") || begins("brambur") || of_potatoes) && !begins("pecen")
}

/// Flags of food that is called by `texts` (its name, its categories), has so
/// much fat in 100 and so many percent of alcohol, when they are evident.
/// Without a word nobody knows what it is.
pub fn flags(texts: &[&str], fat: Option<f64>, alcohol: Option<f64>) -> Option<Flags> {
    let fat = fat?;
    let words = words(texts);
    let has_alcohol = alcohol.is_some_and(|percent| !(0.0..NO_ALCOHOL).contains(&percent));
    if words.is_empty() || has_alcohol || words.iter().any(is_hint) {
        return None;
    }
    if (0.0..=NO_FAT).contains(&fat) {
        return Some(Flags::new());
    }
    (FAT_OF_CRISPS.contains(&fat) && are_crisps(&words)).then(|| Flags::from([Flag::Fried]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_to_no_fat_needs_no_question() {
        for name in ["Meruňkový džem", "Rýžové chlebíčky", "Ostružinový sirup"] {
            assert_eq!(flags(&[name], Some(0.1), None), Some([].into()), "{name}");
        }
        assert_eq!(flags(&["Limonáda"], Some(0.0), Some(0.0)), Some([].into()));
        // Something else than fat may matter, or nobody knows what it is.
        for name in [
            "Chilli omáčka",
            "Pálivá paprika",
            "Kysané zelí",
            "Čočka",
            "Světlé pivo",
            "Hot sauce",
            "",
        ] {
            assert_eq!(flags(&[name], Some(0.1), None), None, "{name}");
        }
        assert_eq!(flags(&["Omáčka", "en:hot-sauces"], Some(0.1), None), None);
        assert_eq!(flags(&["Nápoj"], Some(0.0), Some(4.5)), None);
        assert_eq!(flags(&["Nápoj"], Some(0.0), Some(f64::NAN)), None);
        // Enough for a spoon of cream, or not known.
        assert_eq!(flags(&["Polévka"], Some(0.6), None), None);
        assert_eq!(flags(&["Polévka"], None, None), None);
    }

    #[test]
    fn crisps_are_fried() {
        let fried = Some(Flags::from([Flag::Fried]));
        for texts in [
            &["Solené brambůrky"][..],
            &["Bramborové lupínky"],
            &["Bramborové chipsy", "en:crisps"],
        ] {
            assert_eq!(flags(texts, Some(34.0), None), fried, "{texts:?}");
        }
        for (name, fat) in [
            ("Brambůrky chilli", 34.0),
            ("Brambůrky cibulkové", 34.0),
            ("Pečené brambůrky", 21.0),
            ("Brambůrky", 10.0),
            ("Sušenky s kousky čokolády", 25.0),
        ] {
            assert_eq!(flags(&[name], Some(fat), None), None, "{name}");
        }
    }
}
