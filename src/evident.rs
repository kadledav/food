//! Which flags a packaged food evidently has, by its fat and the words about
//! it, so that nobody is asked. "None" is said only of a few kinds of food that
//! are known to be harmless; what is not known is asked about. A word that
//! hints at anything else leaves the question open even then.

use crate::nutrition::{Flag, Flags, Unit, Values};
use crate::product::{Declared, Nutrients, Product};
use crate::text::letters_and_digits;

/// With at most so much in 100 there is nothing fried or creamy in it.
const NO_FAT: f64 = 0.5;
/// Baked ones have less, and nuts among them more.
const FAT_OF_CRISPS: std::ops::RangeInclusive<f64> = 20.0..=45.0;
/// From here on a label has to tell it or it is a drink with some.
const NO_ALCOHOL: f64 = 0.5;

/// Whole words of a name, without accents, that say one of the harmless kinds.
const HARMLESS: [&str; 33] = [
    "dzem",
    "dzemy",
    "jam",
    "marmelada",
    "med",
    "honey",
    "cukr",
    "cukor",
    "sugar",
    "sirup",
    "syrup",
    "limonada",
    "lemonade",
    "mineralka",
    "dzus",
    "juice",
    "bonbon",
    "bonbony",
    "lizatko",
    "lizatka",
    "candy",
    "candies",
    "lollipop",
    "chleb",
    "chleba",
    "chlieb",
    "bread",
    "rohlik",
    "rohliky",
    "houska",
    "housky",
    "bageta",
    "baguette",
];
/// Beginnings of two words that say it only together.
const HARMLESS_PAIRS: [(&str, &str); 6] = [
    ("ryzov", "chlebic"),
    ("rice", "cake"),
    ("mineral", "vod"),
    ("pramen", "vod"),
    ("mineral", "water"),
    ("spring", "water"),
];
/// The same as categories.
const HARMLESS_TAGS: [&str; 14] = [
    "en:jams",
    "en:marmalades",
    "en:honeys",
    "en:sugars",
    "en:syrups",
    "en:lemonades",
    "en:waters",
    "en:mineral-waters",
    "en:spring-waters",
    "en:fruit-juices",
    "en:puffed-rice-cakes",
    "en:candies",
    "en:breads",
    "en:baguettes",
];

/// Beginnings of words by which food may be spicy, bloating or with alcohol.
const HINTS: &[&str] = &[
    // Spicy.
    "chil",
    "cili",
    "cilli",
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
    "senf",
    "kren",
    "chren",
    "meerret",
    "horserad",
    "feferon",
    "pepper",
    "pepr",
    "papri",
    "spic",
    "pikant",
    "picant",
    "pical",
    "piri",
    "peri",
    "gochu",
    "dabel",
    "ohniv",
    "stiplav",
    "scharf",
    "zazvor",
    "ginger",
    "ingwer",
    "salsa",
    "mexi",
    "masala",
    "tikka",
    "vindal",
    "adzik",
    "ajvar",
    "cayen",
    "kajen",
    "redkv",
    "redkev",
    "radish",
    "wurzig",
    // Bloating.
    "zeli",
    "zelny",
    "zelna",
    "zelne",
    "kysan",
    "kapust",
    "cibul",
    "cesnek",
    "cesnak",
    "porek",
    "porkov",
    "fazol",
    "fazul",
    "cocka",
    "cocky",
    "cocko",
    "sosovic",
    "hrach",
    "hras",
    "cizrn",
    "cicer",
    "lusten",
    "strukov",
    "soj",
    "brokol",
    "kvetak",
    "karfiol",
    "kukuric",
    "kedlub",
    "kalerab",
    "topinamb",
    "salotk",
    "shallot",
    "schalot",
    "lecso",
    "calamad",
    "minestr",
    "cabbage",
    "sauerkraut",
    "kraut",
    "kohl",
    "onion",
    "zwiebel",
    "garlic",
    "knobl",
    "bean",
    "bohn",
    "linse",
    "erbse",
    "lentil",
    "chickpea",
    "legum",
    "pulses",
    "soy",
    "brocc",
    "caulif",
    "cekank",
    "chicor",
    "inulin",
    "sorbit",
    "xylit",
    "maltit",
    "isomalt",
    "erythrit",
    "polyol",
    // With alcohol.
    "piv",
    "beer",
    "bier",
    "vino",
    "vinn",
    "wine",
    "wein",
    "liker",
    "liqueur",
    "vodk",
    "whisk",
    "bourbon",
    "brand",
    "konak",
    "cognac",
    "tequil",
    "slivov",
    "cider",
    "alko",
    "alcohol",
    "spirit",
    "destil",
    "palen",
    "medovin",
    "punc",
    "grog",
    "svar",
    "rumov",
    "sampan",
    "champ",
    "prosec",
    "aperit",
    "aperol",
    "becher",
    "fernet",
    "absint",
    "radler",
    "burcak",
    "cocktail",
    "koktejl",
    "mojit",
    "spritz",
];
/// The same as whole words: more words begin so.
const WHOLE_HINTS: &[&str] = &[
    "hot", "pea", "peas", "rohy", "leco", "kel", "por", "rum", "rumu", "rumem", "gin", "ginem",
    "sekt", "mead", "sake", "hard",
];
/// Beginnings of words of a name for food of another kind, in which the
/// harmless one may be only a part. Categories say them of whole shelves.
const OTHER_KINDS: &[&str] = &[
    "omac", "sauce", "sosse", "polev", "polie", "soup", "suppe", "smes", "zmes", "zelenin",
    "vegetab", "salat", "salad", "marinad", "zalivk", "dresin", "dressing", "pomaz", "natier",
    "dip", "krem", "cream", "smetan", "sahne", "maso", "masa", "sunk", "salam", "smaz", "vyprazan",
    "fried",
];
/// "Tea with honey" is no honey, and what is without sugar has something else.
const LINKING: &[&str] = &[
    "s", "se", "so", "v", "ve", "vo", "na", "pro", "pre", "bez", "k", "ke", "do", "with", "in",
    "on", "for", "without", "free", "mit", "ohne", "fur",
];
/// Beginnings of words of crisps that are not fried, or not of potatoes.
const OTHER_CRISPS: &[&str] = &[
    "pecen", "baked", "oven", "troub", "nesmaz", "horkovzd", "popped", "susen", "karamel",
    "caramel", "jable", "jablk", "apple", "banan", "ovoc", "fruit", "mrkv", "batat", "sweet",
    "repov", "zelenin", "vegetab",
];

/// Small letters without accents, also of a text whose accents are characters
/// of their own.
fn words(text: &str) -> Vec<String> {
    let is_accent = |letter: &char| ('\u{300}'..='\u{36f}').contains(letter);
    let text: String = text.chars().filter(|letter| !is_accent(letter)).collect();
    text.split(|letter: char| !letter.is_alphanumeric())
        .map(letters_and_digits)
        .filter(|word| !word.is_empty())
        .collect()
}

fn begins(words: &[String], starts: &[&str]) -> bool {
    let is_one = |word: &String| starts.iter().any(|start| word.starts_with(start));
    words.iter().any(is_one)
}

fn is_among(words: &[String], whole: &[&str]) -> bool {
    words.iter().any(|word| whole.contains(&word.as_str()))
}

fn hints(words: &[String]) -> bool {
    begins(words, HINTS) || is_among(words, WHOLE_HINTS)
}

/// Does a name hint at something for which the person has to be asked, whatever
/// else is known?
pub fn is_open(name: &str) -> bool {
    let words = words(name);
    hints(&words) || begins(&words, OTHER_KINDS)
}

fn is_harmless(name: &[String], tags: &[&str]) -> bool {
    let has_pair = |(one, other): &(&str, &str)| begins(name, &[one]) && begins(name, &[other]);
    let is_named = is_among(name, &HARMLESS) || HARMLESS_PAIRS.iter().any(has_pair);
    let is_told = tags.iter().any(|tag| HARMLESS_TAGS.contains(tag));
    (is_named || is_told) && !is_among(name, LINKING)
}

fn are_crisps(name: &[String]) -> bool {
    let of_potatoes = begins(name, &["brambor", "zemiak", "potato"])
        && begins(name, &["chips", "crisps", "lupink", "lupienk"]);
    (begins(name, &["brambur"]) || of_potatoes) && !begins(name, OTHER_CRISPS)
}

/// Flags of food with this name and these categories, with so much fat in 100
/// and so many percent of alcohol, when they are evident.
pub fn flags(name: &str, tags: &[&str], fat: Option<f64>, alcohol: Option<f64>) -> Option<Flags> {
    let fat = fat?;
    let has_alcohol = alcohol.is_some_and(|percent| !(0.0..NO_ALCOHOL).contains(&percent));
    let is_hinted = is_open(name) || tags.iter().any(|tag| hints(&words(tag)));
    let name = words(name);
    if name.is_empty() || has_alcohol || is_hinted {
        return None;
    }
    if (0.0..=NO_FAT).contains(&fat) && is_harmless(&name, tags) {
        return Some(Flags::new());
    }
    (FAT_OF_CRISPS.contains(&fat) && are_crisps(&name)).then(|| Flags::from([Flag::Fried]))
}

/// The same of an own food, by its values in 100 of `unit`. When they do not
/// fit together, as with a spirit whose energy nothing explains, they tell
/// nothing, just as with a product.
pub fn flags_of_own(name: &str, values: &Values, unit: Unit) -> Option<Flags> {
    let per_100 = Nutrients {
        kcal: Some(values.kcal),
        protein: Some(values.protein),
        carbs: Some(values.carbs),
        fat: Some(values.fat_high),
        // An own food does not tell none from unknown.
        fiber: Some(values.fiber).filter(|fiber| *fiber > 0.0),
        ..Nutrients::default()
    };
    let declared = Declared {
        name: name.to_owned(),
        unit,
        per_100,
        are_zeros_true: true,
        flags: flags(name, &[], per_100.fat, None),
        ..Declared::default()
    };
    Product::new(declared).settled_flags().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_kinds_are_harmless() {
        for name in [
            "Meruňkový džem",
            "Rýžové chlebíčky",
            "Ostružinový sirup",
            "Med květový",
            "Cukr krupice",
            "Limonáda",
            "Přírodní minerální voda",
            "Jablečný džus 100%",
            "Ovocné bonbony",
            "Chléb",
        ] {
            assert_eq!(flags(name, &[], Some(0.1), None), Some([].into()), "{name}");
        }
        let jam = ["en:fruit-and-vegetable-preserves", "en:jams"];
        assert_eq!(flags("Višeň", &jam, Some(0.1), None), Some([].into()));
        assert_eq!(
            flags("Limonáda", &[], Some(0.0), Some(0.0)),
            Some([].into())
        );
    }

    #[test]
    fn anything_else_with_little_fat_is_asked_about() {
        for name in [
            "Sladká čili omáčka",
            "Čili omáčka",
            "Čilli",
            "Chilli omáčka",
            "Salsa picante",
            "Piri piri",
            "Gochujang",
            "Ďábelská omáčka",
            "Beraní rohy",
            "Kozí rohy",
            "Meerrettich",
            "Lečo",
            "Čalamáda",
            "Mexická směs",
            "Zeleninová směs",
            "Minestrone",
            "Kedlubna",
            "Topinambur",
            "Šalotka",
            "Smetanová omáčka light",
            "Krémová polévka",
            "Pálivá paprika",
            "Kysané zelí",
            "Čočka",
            "C\u{30c}oc\u{30c}ka",
            "Světlé pivo",
            "Hot sauce",
            "Fazuľa",
            "Kyslá kapusta",
            "Sauerkraut",
            "Rote Linsen",
            "Nápoj",
            "Tofu",
            "Becherovka",
            "",
        ] {
            assert_eq!(flags(name, &[], Some(0.1), None), None, "{name}");
        }
    }

    #[test]
    fn a_hint_opens_also_a_harmless_kind() {
        for name in [
            "Čili džem",
            "C\u{30c}ili dz\u{30c}em",
            "Cibulový džem",
            "Zázvorový sirup",
            "Hard lemonade",
            "Med s ořechy",
            "Čaj s medem a med",
            "Kuře v marinádě med a chilli",
            "Bonbony bez cukru",
            "Pomazánka na chléb",
            "Džem s rumem",
            "Honey mustard",
            "Chléb se zelím",
            "Sirup z čekanky",
            "Zeleninový džus",
            "Rumové bonbony",
        ] {
            assert_eq!(flags(name, &[], Some(0.1), None), None, "{name}");
        }
        let of = |tag: &str| flags("Džem", &["en:jams", tag], Some(0.1), None);
        assert_eq!(
            (of("en:chili-jams"), of("en:spreads")),
            (None, Some([].into()))
        );
        for alcohol in [4.5, f64::NAN] {
            assert_eq!(flags("Limonáda", &[], Some(0.0), Some(alcohol)), None);
        }
        // Enough for a spoon of cream, or not known.
        assert_eq!(flags("Džem", &[], Some(0.6), None), None);
        assert_eq!(flags("Džem", &[], None, None), None);
    }

    #[test]
    fn crisps_are_fried() {
        let fried = Some(Flags::from([Flag::Fried]));
        for name in [
            "Solené brambůrky",
            "Bramborové lupínky",
            "Bramborové chipsy",
            "Potato crisps",
        ] {
            assert_eq!(
                flags(name, &["en:crisps"], Some(34.0), None),
                fried,
                "{name}"
            );
        }
        for (name, fat) in [
            ("Brambůrky chilli", 34.0),
            ("Brambůrky čili", 34.0),
            ("Brambůrky cibulkové", 34.0),
            ("Pečené brambůrky", 21.0),
            ("Brambůrky pečené v troubě", 21.0),
            ("Nesmažené brambůrky", 21.0),
            ("Karamelové brambůrky", 30.0),
            ("Jablečné chipsy", 25.0),
            ("Apple crisps", 25.0),
            ("Caramel crisps", 25.0),
            ("Baked potato crisps", 21.0),
            ("Brambůrky", 10.0),
            ("Sušenky s kousky čokolády", 25.0),
        ] {
            assert_eq!(flags(name, &["en:crisps"], Some(fat), None), None, "{name}");
        }
    }
}
