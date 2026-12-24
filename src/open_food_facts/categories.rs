//! What the categories of a product settle about its flags. Only a list of
//! what is known counts: no category, or one that is not here, settles
//! nothing, because it may be the one that matters. People add categories by
//! hand, and also wrong ones.

use std::ops::RangeInclusive;

use crate::nutrition::{Flag, Flags};

/// They say nothing about what a product is.
const VAGUE: [&str; 4] = [
    "en:beverages",
    "en:beverages-and-beverages-preparations",
    "en:groceries",
    "en:undefined",
];

/// Of anything that is made of plants. That says a lot about milk: a drink of
/// coconuts is none.
const PLANTS: [&str; 2] = ["en:plant-based-foods", "en:plant-based-foods-and-beverages"];

/// Food that always has the same flags.
struct Kind {
    /// One of these must be there.
    settling: &'static [&'static str],
    /// Besides them and the vague ones only these may be.
    fitting: &'static [&'static str],
    /// Is it made of plants?
    is_plant: bool,
    flag: Option<Flag>,
    /// Fat that such food has in 100: with other fat it is something else.
    fat: RangeInclusive<f64>,
}

/// No crisps: `fried` is sure, but many are spicy as well, and a settled list
/// says that nothing else applies.
const KINDS: [Kind; 9] = [
    // Plain yogurt. Not every yogurt: some are of cream.
    Kind {
        settling: &["en:plain-yogurts", "en:natural-yogurts"],
        fitting: &[
            "en:dairies",
            "en:desserts",
            "en:dairy-desserts",
            "en:fermented-dairy-desserts",
            "en:fermented-foods",
            "en:fermented-milk-products",
            "en:yogurts",
            "en:cow-milk-yogurts",
            "en:low-fat-yogurts",
            "en:whole-milk-yogurts",
            "en:skyrs",
        ],
        is_plant: false,
        flag: None,
        fat: 0.0..=5.0,
    },
    // Milk.
    Kind {
        settling: &["en:milks"],
        fitting: &[
            "en:dairies",
            "en:milks-liquid-and-powder",
            "en:cow-milks",
            "en:goat-milks",
            "en:skimmed-milks",
            "en:semi-skimmed-milks",
            "en:whole-milks",
            "en:fresh-milks",
            "en:pasteurised-milks",
            "en:homogenized-milks",
            "en:uht-milks",
            "en:lactose-free-milk",
            "en:lactose-free-milks",
        ],
        is_plant: false,
        flag: None,
        fat: 0.0..=5.0,
    },
    // Water, lemonade and fruit juice.
    Kind {
        settling: &[
            "en:waters",
            "en:lemonades",
            "en:lemonade",
            "en:sodas",
            "en:colas",
            "en:fruit-juices",
            "en:orange-juices",
            "en:apple-juices",
        ],
        fitting: &[
            "en:non-alcoholic-beverages",
            "en:unsweetened-beverages",
            "en:sweetened-beverages",
            "en:artificially-sweetened-beverages",
            "en:carbonated-drinks",
            "en:diet-beverages",
            "en:diet-sodas",
            "en:fruit-sodas",
            "en:orange-soft-drinks",
            "en:lemon-soft-drinks",
            "en:spring-waters",
            "en:mineral-waters",
            "en:natural-mineral-waters",
            "en:carbonated-waters",
            "en:fruit-based-beverages",
            "en:juices-and-nectars",
            "en:concentrated-fruit-juices",
            "en:squeezed-juices",
            "en:squeezed-orange-juices",
            "en:squeezed-apple-juices",
            "en:grape-juices",
            "en:multifruit-juices",
        ],
        is_plant: true,
        flag: None,
        fat: 0.0..=0.5,
    },
    // Fresh fruit.
    Kind {
        settling: &["en:fresh-fruits"],
        fitting: &[
            "en:fresh-foods",
            "en:fresh-plant-based-foods",
            "en:fruits-and-vegetables-based-foods",
            "en:fruits-based-foods",
            "en:fruits",
            "en:tropical-fruits",
            "en:citrus",
            "en:berries",
            "en:apples",
            "en:apricots",
            "en:bananas",
            "en:blueberries",
            "en:cherries",
            "en:grapes",
            "en:kiwifruits",
            "en:kiwis",
            "en:lemons",
            "en:mandarin-oranges",
            "en:mangoes",
            "en:melons",
            "en:oranges",
            "en:peaches",
            "en:pears",
            "en:pineapples",
            "en:plums",
            "en:raspberries",
            "en:strawberries",
        ],
        is_plant: true,
        flag: None,
        fat: 0.0..=1.0,
    },
    // Fresh vegetables that are named: others are cabbage, onions or chili.
    Kind {
        settling: &[
            "en:beetroots",
            "en:carrots",
            "en:courgettes",
            "en:cucumbers",
            "en:lettuces",
            "en:pumpkins",
            "en:spinachs",
            "en:tomatoes",
            "en:cherry-tomatoes",
        ],
        fitting: &[
            "en:fresh-foods",
            "en:fresh-plant-based-foods",
            "en:fruits-and-vegetables-based-foods",
            "en:vegetables-based-foods",
            "en:vegetables",
            "en:fresh-vegetables",
            "en:root-vegetables",
            "en:leaf-vegetables",
            "en:tomatoes-and-their-products",
        ],
        is_plant: true,
        flag: None,
        fat: 0.0..=1.0,
    },
    // Plain rice. Only "rice" may be a spiced one.
    Kind {
        settling: &[
            "en:white-rices",
            "en:brown-rices",
            "en:long-grain-rices",
            "en:round-grain-rices",
            "en:basmati-rices",
            "en:jasmine-rices",
        ],
        fitting: &[
            "en:cereals-and-potatoes",
            "en:cereals-and-their-products",
            "en:cereal-grains",
            "en:seeds",
            "en:rices",
            "en:aromatic-rices",
            "en:indica-rices",
            "en:parboiled-rices",
        ],
        is_plant: true,
        flag: None,
        fat: 0.0..=4.0,
    },
    // Flour of cereals. Only "flour" may be of chickpeas.
    Kind {
        settling: &[
            "en:cereal-flours",
            "en:wheat-flours",
            "en:white-wheat-flours",
            "en:rye-flours",
            "en:spelt-flours",
        ],
        fitting: &[
            "en:cereals-and-potatoes",
            "en:cereals-and-their-products",
            "en:flours",
        ],
        is_plant: true,
        flag: None,
        fat: 0.0..=4.0,
    },
    // Beer and wine. Beer without alcohol has a category that is not here.
    Kind {
        settling: &["en:beers", "en:wines"],
        fitting: &[
            "en:alcoholic-beverages",
            "en:lagers",
            "en:pale-lagers",
            "en:ales",
            "en:country-specific-beers",
            "en:belgian-beers",
            "en:czech-beers",
            "en:german-beers",
            "en:red-wines",
            "en:rose-wines",
            "en:white-wines",
            "en:sparkling-wines",
        ],
        is_plant: true,
        flag: Some(Flag::Alcohol),
        fat: 0.0..=0.5,
    },
    // Cream.
    Kind {
        settling: &["en:creams"],
        fitting: &[
            "en:dairies",
            "en:fermented-foods",
            "en:fermented-milk-products",
            "en:fresh-creams",
            "en:sour-creams",
            "en:whipping-creams",
            "en:liquid-creams",
            "en:uht-creams",
        ],
        is_plant: false,
        flag: Some(Flag::Cream),
        fat: 8.0..=50.0,
    },
];

/// Is there any category that says what it is?
pub fn are_known(tags: &[&str]) -> bool {
    tags.iter()
        .any(|tag| !VAGUE.contains(tag) && !PLANTS.contains(tag))
}

/// What the alcohol of a product, in percent, says about it.
enum Alcohol {
    /// Juice and kefir have a little of their own.
    Trace,
    /// Too much for a trace and too little for a drink with alcohol.
    Unclear,
    Real,
}

impl Alcohol {
    fn of(percent: f64) -> Self {
        match percent {
            0.0..0.5 => Self::Trace,
            // From here on a label in the EU has to tell it.
            percent if percent > 1.2 && percent <= 100.0 => Self::Real,
            // Also what cannot be.
            _ => Self::Unclear,
        }
    }
}

/// Flags of a product with all these categories, so much fat in 100 and so
/// many percent of alcohol, `None` when they are not certain.
pub fn settled_flags(tags: &[&str], fat: Option<f64>, alcohol: Option<f64>) -> Option<Flags> {
    let fat = fat?;
    let is_of = |kind: &&Kind| {
        let fits = |tag: &&str| {
            VAGUE.contains(tag)
                || kind.is_plant && PLANTS.contains(tag)
                || kind.settling.contains(tag)
                || kind.fitting.contains(tag)
        };
        kind.fat.contains(&fat)
            && tags.iter().all(fits)
            && tags.iter().any(|tag| kind.settling.contains(tag))
    };
    let kind = KINDS.iter().find(is_of)?;
    let mut flags: Flags = kind.flag.into_iter().collect();
    match alcohol.map(Alcohol::of) {
        None => {}
        // A beer without alcohol, or a mistake.
        Some(Alcohol::Trace) if flags.contains(&Flag::Alcohol) => return None,
        Some(Alcohol::Trace) => {}
        Some(Alcohol::Unclear) => return None,
        Some(Alcohol::Real) => {
            flags.insert(Flag::Alcohol);
        }
    }
    Some(flags)
}

#[cfg(test)]
mod tests {
    use super::*;

    const YOGURT: [&str; 4] = [
        "en:dairies",
        "en:fermented-foods",
        "en:yogurts",
        "en:plain-yogurts",
    ];

    #[test]
    fn known_categories_settle_the_flags() {
        let cases: [(&[&str], f64, Option<Flag>); 8] = [
            (&YOGURT, 3.0, None),
            (&["en:milks", "en:semi-skimmed-milks"], 1.5, None),
            (&["en:beverages", "en:waters"], 0.0, None),
            (&["en:carbonated-drinks", "en:lemonades"], 0.0, None),
            (&["en:fresh-fruits", "en:strawberries"], 0.3, None),
            (&["en:fresh-vegetables", "en:tomatoes"], 0.2, None),
            (&["en:rices", "en:basmati-rices"], 0.9, None),
            (&["en:dairies", "en:creams"], 33.0, Some(Flag::Cream)),
        ];
        for (tags, fat, flag) in cases {
            let flags = Some(flag.into_iter().collect());
            assert_eq!(settled_flags(tags, Some(fat), None), flags, "{tags:?}");
        }
        for kind in [
            "en:apple-juices",
            "en:fresh-fruits",
            "en:tomatoes",
            "en:white-rices",
            "en:wheat-flours",
        ] {
            let tags = [&PLANTS[..], &[kind]].concat();
            let nothing = Some(Flags::new());
            assert_eq!(settled_flags(&tags, Some(0.3), None), nothing, "{kind}");
        }
        let beer = ["en:beverages", "en:alcoholic-beverages", "en:beers"];
        let alcohol = Some(Flags::from([Flag::Alcohol]));
        assert_eq!(settled_flags(&beer, Some(0.0), None), alcohol);
    }

    #[test]
    fn declared_alcohol_counts_more_than_the_category() {
        let lemonade: &[&str] = &["en:beverages", "en:lemonades"];
        let juice: &[&str] = &["en:beverages", "en:fruit-juices"];
        let beer: &[&str] = &["en:beverages", "en:beers"];
        let nothing = Some(Flags::new());
        let flagged = Some(Flags::from([Flag::Alcohol]));
        for (tags, percent, flags) in [
            (lemonade, 0.0, &nothing),
            (juice, 0.4, &nothing),
            (juice, 0.5, &None),
            (lemonade, 1.2, &None),
            (lemonade, 1.3, &flagged),
            (lemonade, 4.5, &flagged),
            (juice, 11.0, &flagged),
            (beer, 5.0, &flagged),
            (beer, 1.0, &None),
            (beer, 0.0, &None),
            (lemonade, -1.0, &None),
            (lemonade, 450.0, &None),
            (lemonade, f64::NAN, &None),
        ] {
            let settled = settled_flags(tags, Some(0.0), Some(percent));
            assert_eq!(&settled, flags, "{tags:?} {percent}");
        }
        // What is not known stays so: there may be cream in it as well.
        assert_eq!(settled_flags(&["en:liqueurs"], Some(0.0), Some(17.0)), None);
    }

    #[test]
    fn whatever_is_not_known_settles_nothing() {
        let with_crisps = [YOGURT.as_slice(), &["en:crisps"]].concat();
        let cases: [(&[&str], Option<f64>); 17] = [
            (&[], Some(0.0)),
            // Too general.
            (&["en:beverages"], Some(0.0)),
            (&["en:dairies", "en:yogurts"], Some(3.0)),
            (&["en:rices"], Some(1.0)),
            (&["en:flours"], Some(2.0)),
            (&["en:fresh-vegetables"], Some(0.2)),
            // Two things that cannot be one, or something unknown.
            (&with_crisps, Some(3.0)),
            (&with_crisps, Some(30.0)),
            (&["en:tomatoes", "en:onions"], Some(0.2)),
            (&["en:beers", "en:non-alcoholic-beers"], Some(0.0)),
            (&["en:beers", "en:non-alcoholic-beverages"], Some(0.0)),
            // Coconut milk, and a yogurt of soya.
            (&["en:milks", "en:plant-based-foods"], Some(1.5)),
            (&["en:plain-yogurts", PLANTS[1]], Some(2.0)),
            // They may be spicy as well.
            (&["en:snacks", "en:crisps"], Some(33.0)),
            // The fat is of something else, or unknown.
            (&YOGURT, Some(10.0)),
            (&["en:creams"], Some(3.0)),
            (&YOGURT, None),
        ];
        for (tags, fat) in cases {
            assert_eq!(settled_flags(tags, fat, None), None, "{tags:?} {fat:?}");
        }
        assert!(!are_known(&["en:beverages"]) && !are_known(&[]));
        assert!(!are_known(&PLANTS) && are_known(&YOGURT));
    }
}
