//! Which flags a packaged food evidently has, by its fat and its name, so that
//! nobody is asked. It is said only when every word of the name is known here:
//! a list of what may matter can never be whole, one of what does not can only
//! be too short, and then the person is asked. Categories alone never say it.

use crate::nutrition::{Flag, Flags, Unit, Values};
use crate::product::{Declared, Nutrients, Product};
use crate::text::letters_and_digits;

/// With at most so much in 100 there is nothing fried or creamy in it.
const NO_FAT: f64 = 0.5;
/// Baked ones have less, and nuts among them more.
const FAT_OF_CRISPS: std::ops::RangeInclusive<f64> = 20.0..=45.0;
/// From here on a label has to tell it or it is a drink with some.
const NO_ALCOHOL: f64 = 0.5;

/// The harmless kinds, without accents.
const KINDS: &[&str] = &[
    "dzem",
    "dzemy",
    "jam",
    "marmelada",
    "marmelady",
    "marmalade",
    "med",
    "honey",
    "cukr",
    "cukor",
    "sugar",
    "sirup",
    "sirupy",
    "syrup",
    "limonada",
    "limonady",
    "lemonade",
    "mineralka",
    "dzus",
    "dzusy",
    "juice",
    "bonbon",
    "bonbony",
    "lizatko",
    "lizatka",
    "candy",
    "candies",
    "lollipop",
    "lollipops",
];
/// Those that only two words say together.
const PAIRS: &[(&[&str], &[&str])] = &[
    (
        &["mineralni", "pramenita", "mineral", "spring"],
        &["voda", "water"],
    ),
    (
        &["ryzove", "ryzovy", "rice"],
        &["chlebicky", "chlebicek", "cake", "cakes"],
    ),
];
/// Whole words that change nothing about them.
const PLAIN: &[&str] = &[
    "a", "i", "z", "ze", "s", "se", "and", "with", "extra", "vyber", "bio", "organic", "natural",
    "original", "classic", "voda", "ovoce", "fruit", "moucka", "krupice", "krystal", "kostky",
    "zele", "kiwi", "mint", "cola", "kola", "kolovy", "kolove", "kolova", "mata", "matovy",
    "matove", "matova", "lipovy", "pastovy",
];
/// Fruits, plain flavours, colours and other words of harmless food, without
/// the ends that change with the word: "merunkovice" is not one of them.
const STEMS: &[&str] = &[
    "merunk",
    "jahod",
    "malin",
    "boruvk",
    "ostruzin",
    "rybiz",
    "tresn",
    "visn",
    "jablk",
    "jablec",
    "broskv",
    "broskev",
    "pomeranc",
    "citron",
    "limetk",
    "mandarink",
    "grapefruit",
    "hrozn",
    "ananas",
    "mang",
    "marakuj",
    "banan",
    "meloun",
    "angrest",
    "brusink",
    "bezink",
    "sipk",
    "rakytnik",
    "fik",
    "ovoc",
    "lesn",
    "tropick",
    "vanilk",
    "javor",
    "agav",
    "kvet",
    "akat",
    "medovic",
    "trtin",
    "repn",
    "krystal",
    "krupic",
    "mouck",
    "kostk",
    "gumov",
    "bil",
    "cern",
    "cerven",
    "zlut",
    "zelen",
    "hned",
    "ruz",
    "oranz",
    "fialov",
    "modr",
    "domac",
    "prirodn",
    "tradicn",
    "klasick",
    "vyber",
    "cist",
    "prav",
    "perliv",
    "neperliv",
    "jemn",
    "sycen",
    "nesycen",
    "pitn",
    // English ones, with the plural.
    "apricot",
    "strawberr",
    "raspberr",
    "blackberr",
    "blueberr",
    "cherr",
    "apple",
    "peach",
    "orange",
    "lemon",
    "lime",
    "grape",
    "pineapple",
    "banana",
    "blackcurrant",
];
const ENDS: &[&str] = &[
    "", "a", "e", "i", "y", "o", "u", "ou", "ie", "ies", "s", "es", "ami", "em", "ny", "na", "ne",
    "ni", "ovy", "ova", "ove", "ovou", "ovym", "ovych", "eho",
];
/// All words that potato crisps may have in their name to be only fried.
const CRISPS: &[&str] = &[
    "bramburky",
    "chips",
    "chipsy",
    "crisps",
    "lupinky",
    "lupienky",
    "bramborove",
    "zemiakove",
    "potato",
    "solene",
    "slane",
    "salted",
    "s",
    "soli",
    "se",
    "morskou",
    "sea",
    "salt",
    "with",
    "jemne",
    "tenke",
    "krupave",
    "vroubkovane",
    "klasicke",
    "prirodni",
    "original",
    "classic",
    "extra",
];
/// Plain milk and what is made only of it.
const DAIRY: &[&str] = &[
    "jogurt", "yogurt", "yoghurt", "joghurt", "mleko", "mlieko", "milk", "tvaroh", "kefir",
    "podmasli",
];
/// Whole words that say nothing else than how fat or fresh it is.
const PLAIN_DAIRY: &[&str] = &[
    "bily",
    "bile",
    "biely",
    "biele",
    "white",
    "plain",
    "selsky",
    "selske",
    "farmarsky",
    "farmarske",
    "recky",
    "recke",
    "cerstvy",
    "cerstve",
    "trvanlive",
    "polotucny",
    "polotucne",
    "plnotucny",
    "plnotucne",
    "nizkotucny",
    "nizkotucne",
    "odtucneny",
    "odtucnene",
    "tucny",
    "tucne",
    "tuku",
    "mekky",
    "jemny",
    "kravsky",
    "kravske",
    "prirodni",
    "natural",
    "tradicni",
    "klasicky",
    "klasicke",
    "bio",
    "bezlaktozovy",
    "bezlaktozove",
];
/// From here on it is cream, whatever it is called.
const FAT_OF_CREAM: f64 = 11.0;
const UNITS: &[&str] = &["", "g", "kg", "ml", "cl", "dl", "l", "ks"];

/// Beginnings of words by which food may be spicy, bloating or with alcohol: for
/// its categories and brand, of which not every word can be known.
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

fn hints(text: &str) -> bool {
    let is_hint = |word: &String| {
        WHOLE_HINTS.contains(&word.as_str()) || HINTS.iter().any(|hint| word.starts_with(hint))
    };
    words(text).iter().any(is_hint)
}

/// "330ml", or the number and the unit apart.
fn is_amount(word: &str) -> bool {
    UNITS.contains(&word.trim_start_matches(|letter: char| letter.is_ascii_digit()))
}

/// Per cent may be of alcohol, unless it is all of it; so may degrees.
fn has_strength(name: &str) -> bool {
    let is_part = |before: &str| {
        let number = before.trim_end();
        let from = number
            .trim_end_matches(|letter: char| letter.is_ascii_digit() || ",.".contains(letter));
        &number[from.len()..] != "100"
    };
    let parts: Vec<_> = name.split('%').collect();
    name.contains('°') || parts[..parts.len() - 1].iter().any(|part| is_part(part))
}

/// What a name says when all of its words are known.
#[derive(Clone, Copy, PartialEq)]
enum Named {
    Harmless,
    Crisps,
    Dairy,
}

fn named(name: &str, brand: &str) -> Option<Named> {
    if hints(brand) {
        return None;
    }
    let is_strong = has_strength(name);
    // Its per cent are of fat, degrees are of nothing that is known.
    let has_degrees = name.contains('°');
    let name = words(name);
    let has = |some: &[&str]| name.iter().any(|word| some.contains(&word.as_str()));
    let are_all =
        |is_known: &dyn Fn(&str) -> bool| name.iter().all(|word| is_amount(word) || is_known(word));
    let is_dairy = |word: &str| DAIRY.contains(&word) || PLAIN_DAIRY.contains(&word);
    if has(DAIRY) && !has_degrees && are_all(&is_dairy) {
        return Some(Named::Dairy);
    }
    if is_strong {
        return None;
    }
    let is_stem = |word: &str| {
        let ends = STEMS.iter().filter_map(|stem| word.strip_prefix(stem));
        ends.into_iter().any(|end| ENDS.contains(&end))
    };
    let is_in_pair = |word: &str| {
        PAIRS
            .iter()
            .any(|(one, other)| one.contains(&word) || other.contains(&word))
    };
    let is_harmless = |word: &str| {
        KINDS.contains(&word) || PLAIN.contains(&word) || is_in_pair(word) || is_stem(word)
    };
    let is_kind = has(KINDS) || PAIRS.iter().any(|(one, other)| has(one) && has(other));
    if is_kind && are_all(&is_harmless) {
        return Some(Named::Harmless);
    }
    let of_potatoes = has(&["bramborove", "zemiakove", "potato"])
        && has(&["chips", "chipsy", "crisps", "lupinky", "lupienky"]);
    let are_crisps = has(&["bramburky"]) || of_potatoes;
    (are_crisps && are_all(&|word| CRISPS.contains(&word))).then_some(Named::Crisps)
}

/// Is it only plain milk, yogurt or curd by its name, with so much fat in 100?
/// Then nothing else has to be known to tell its flags: it has none.
pub fn is_dairy(name: &str, brand: &str, fat: Option<f64>) -> bool {
    named(name, brand) == Some(Named::Dairy)
        && fat.is_some_and(|fat| (0.0..FAT_OF_CREAM).contains(&fat))
}

/// Flags that this name alone tells, when all else is as such food has it.
fn by_name(name: &str, brand: &str) -> Option<Flags> {
    named(name, brand).map(|kind| match kind {
        Named::Harmless | Named::Dairy => Flags::new(),
        Named::Crisps => Flags::from([Flag::Fried]),
    })
}

/// May food with this name have flags that another name of it does not tell?
pub fn is_open(name: &str, brand: &str) -> bool {
    by_name(name, brand).is_none()
}

/// Are these the flags that the name alone tells? When not, something else
/// speaks about them: a category, another brand, alcohol or the fat.
pub fn are_told(flags: Option<&Flags>, name: &str, brand: &str) -> bool {
    flags.is_some() && flags == by_name(name, brand).as_ref()
}

/// Flags of food with this name and these categories, with so much fat in 100
/// and so many percent of alcohol, when they are evident.
pub fn flags(
    name: &str,
    brand: &str,
    tags: &[&str],
    fat: Option<f64>,
    alcohol: Option<f64>,
) -> Option<Flags> {
    let fat = fat?;
    let has_alcohol = alcohol.is_some_and(|percent| !(0.0..NO_ALCOHOL).contains(&percent));
    if has_alcohol || tags.iter().any(|tag| hints(tag)) {
        return None;
    }
    match named(name, brand)? {
        Named::Harmless => (0.0..=NO_FAT).contains(&fat).then(Flags::new),
        // How fat it is, the number says.
        Named::Dairy => (0.0..FAT_OF_CREAM).contains(&fat).then(Flags::new),
        Named::Crisps => (FAT_OF_CRISPS.contains(&fat)).then(|| Flags::from([Flag::Fried])),
    }
}

/// The same of an own food, by its values in 100 of `unit`. When they do not
/// fit together, as with a spirit whose energy nothing explains, they tell
/// nothing, just as with a product. `brand` as it is known for its code.
pub fn flags_of_own(name: &str, brand: &str, values: &Values, unit: Unit) -> Option<Flags> {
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
        flags: flags(name, brand, &[], per_100.fat, None),
        ..Declared::default()
    };
    Product::new(declared).settled_flags()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(name: &str, fat: f64) -> Option<Flags> {
        flags(name, "", &[], Some(fat), None)
    }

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
            "Limonáda malina 330ml",
            "Pramenitá voda neperlivá 1,5 l",
            "Džem extra z černého rybízu",
            "Vanilkový cukr",
            "Lemon candies",
        ] {
            assert_eq!(told(name, 0.1), Some([].into()), "{name}");
        }
        // A brand is no word of the name that is known, a category alone not enough.
        let of = |name: &str, brand: &str| flags(name, brand, &["en:jams"], Some(0.1), None);
        assert_eq!(of("Džem", "Luční, Mlýnek"), Some([].into()));
        for (name, brand) in [
            ("Luční džem", "Luční, Mlýnek"),
            ("Baileys džem", "Baileys"),
            ("Tuzemák bonbony", "Tuzemák"),
            ("Bonbony zero", "Zero"),
        ] {
            assert_eq!(of(name, brand), None, "{name}");
        }
        assert_eq!((of("Luční džem", ""), of("Višeň", "")), (None, None));
        assert_eq!(of("Džem", "Pivovar"), None);
        assert_eq!(
            flags("Limonáda", "", &[], Some(0.0), Some(0.0)),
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
            "Fíkový chutney džem",
            "Tuzemák bonbony",
            "Griotka",
            "Džem amaretto",
            "Pickle juice",
            "Bonbony zero",
            "Bonbony light",
            "Sugarfree candy",
            "Kebab chléb",
            "Chléb",
            "Rohlík",
            "Limonáda 4 % vol.",
            "Limonáda 4 %",
            "Limonáda 12°",
            // They have sorbitol.
            "Švestkový džem",
            "Hruškový džus",
            "Plum jam",
            "Pear juice",
            "Prune juice",
            "Merunkovice med",
            "Becherovka",
            "",
        ] {
            assert_eq!(told(name, 0.1), None, "{name}");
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
            assert_eq!(told(name, 0.1), None, "{name}");
        }
        let of = |tag: &str| flags("Džem", "", &["en:jams", tag], Some(0.1), None);
        assert_eq!(
            (of("en:chili-jams"), of("en:spreads")),
            (None, Some([].into()))
        );
        for alcohol in [4.5, f64::NAN] {
            assert_eq!(flags("Limonáda", "", &[], Some(0.0), Some(alcohol)), None);
        }
        // Enough for a spoon of cream, or not known.
        assert_eq!(flags("Džem", "", &[], Some(0.6), None), None);
        assert_eq!(flags("Džem", "", &[], None, None), None);
    }

    #[test]
    fn plain_dairy_is_neither_fried_nor_spicy() {
        for (name, fat) in [
            ("Bílý jogurt", 3.0),
            ("Selský jogurt bílý", 4.5),
            ("Selský jogurt bílý 200 g", 4.5),
            ("Mléko", 3.5),
            ("Čerstvé mléko plnotučné 3,5 % tuku 1 l", 3.5),
            ("Tvaroh", 0.3),
            ("Tvaroh polotučný", 4.6),
            ("Kefír", 1.1),
            ("Podmáslí", 0.5),
        ] {
            assert_eq!(told(name, fat), Some([].into()), "{name}");
        }
        for (name, fat) in [
            ("Smetanový jogurt", 8.0),
            ("Jogurt s ořechy", 6.0),
            ("Jogurt s chilli", 3.0),
            ("Kokosové mléko", 4.0),
            ("Ovesné mléko", 1.5),
            ("Mléko 12°", 3.5),
            ("Tvaroh s pažitkou", 4.0),
            ("Tzatziki", 4.0),
            ("Bílý", 3.0),
            ("Bílý jogurt", 15.0),
        ] {
            assert_eq!(told(name, fat), None, "{name}");
        }
        assert_eq!(flags("Kefír", "", &[], Some(1.0), Some(0.8)), None);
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
            assert_eq!(told(name, 34.0), fried, "{name}");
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
            ("Bramborové chipsy v čokoládě", 34.0),
            ("Apple crisps", 25.0),
            ("Caramel crisps", 25.0),
            ("Baked potato crisps", 21.0),
            ("Brambůrky", 10.0),
            ("Sušenky s kousky čokolády", 25.0),
        ] {
            assert_eq!(told(name, fat), None, "{name}");
        }
    }
}
