//! Which foods the name of an item is of, and the groups they belong to: by the
//! words of a table, without the model. What the table cannot tell is nothing.

use std::sync::LazyLock;

use serde::de::value::{Error, StrDeserializer};
use serde::{Deserialize, Serialize};

use crate::text::letters_and_digits;

const TABLE: &str = include_str!("food_groups.txt");
/// "Čočka nebo kroupy": nobody knows whether the other one was there.
const OR: &str = "nebo";
/// "Syrový" is not "sýrový". Only the accent tells, so such words go before
/// the accents do.
const RAW: &str = "syrov";
/// Whey begins the same, but it is a food.
const WHEY: &str = "syrovát";

/// In the order they are always written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Vegetables,
    Fruit,
    Legumes,
    Nuts,
    Dairy,
    Eggs,
    Fish,
    Meat,
    /// Side dishes and bread.
    Sides,
}

impl Group {
    pub const ALL: [Self; 9] = [
        Self::Vegetables,
        Self::Fruit,
        Self::Legumes,
        Self::Nuts,
        Self::Dairy,
        Self::Eggs,
        Self::Fish,
        Self::Meat,
        Self::Sides,
    ];
}

/// A line of the table. One food may be in two groups, on two lines.
#[derive(Debug)]
pub struct Food {
    pub group: Group,
    pub name: &'static str,
    /// Only a word for any food of the group, like "zelenina".
    pub is_general: bool,
    words: Vec<Phrase>,
}

/// How words that follow each other begin.
#[derive(Debug)]
struct Phrase(Vec<Beginning>);

#[derive(Debug)]
struct Beginning {
    letters: String,
    /// Is it all of the word?
    is_whole: bool,
}

/// Words that do not mean what they look like.
struct Exception {
    phrase: Phrase,
    /// What to read instead of them.
    instead: Vec<String>,
}

struct Table {
    foods: Vec<Food>,
    /// Those of more words first.
    exceptions: Vec<Exception>,
    sweet: Vec<Phrase>,
}

impl Phrase {
    fn new<'a>(words: impl Iterator<Item = &'a str>) -> Self {
        let beginnings = words.map(|word| Beginning {
            letters: letters_and_digits(word),
            is_whole: word.ends_with('.'),
        });
        Self(beginnings.collect())
    }

    /// Do the words begin with it?
    fn starts(&self, words: &[String]) -> bool {
        let mut pairs = self.0.iter().zip(words);
        words.len() >= self.0.len()
            && pairs.all(|(beginning, word)| {
                if beginning.is_whole {
                    *word == beginning.letters
                } else {
                    word.starts_with(&beginning.letters)
                }
            })
    }

    fn is_in(&self, words: &[String]) -> bool {
        (0..words.len()).any(|at| self.starts(&words[at..]))
    }
}

static WORDS: LazyLock<Table> = LazyLock::new(|| Table::read(TABLE));

impl Table {
    /// The table is a part of the program, so a mistake in it is found by any
    /// test.
    fn read(text: &'static str) -> Self {
        let mut table = Self {
            foods: Vec::new(),
            exceptions: Vec::new(),
            sweet: Vec::new(),
        };
        let lines = text.lines();
        for line in lines.filter(|line| !line.is_empty() && !line.starts_with('#')) {
            let cells: Vec<_> = line.split('|').map(str::trim).collect();
            match cells[..] {
                ["not", exceptions] => {
                    let exceptions = exceptions.split(',').map(Exception::read);
                    table.exceptions.extend(exceptions);
                }
                ["sweet", words] => table.sweet.extend(phrases(words)),
                [group, name, words] => table.foods.push(Food {
                    group: group_named(group),
                    name: name.trim_start_matches('*'),
                    is_general: name.starts_with('*'),
                    words: phrases(words).collect(),
                }),
                _ => panic!("a line of the table of foods: {line}"),
            }
        }
        // Stable: of as many words by the table.
        let length = |exception: &Exception| std::cmp::Reverse(exception.phrase.0.len());
        table.exceptions.sort_by_key(length);
        table
    }

    /// The words of a name with what they mean instead of what they look like.
    fn meaning(&self, words: &[String]) -> Vec<String> {
        let mut meaning = Vec::with_capacity(words.len());
        let mut left = words;
        while let [first, rest @ ..] = left {
            let mut exceptions = self.exceptions.iter();
            if let Some(exception) = exceptions.find(|one| one.phrase.starts(left)) {
                meaning.extend_from_slice(&exception.instead);
                left = &left[exception.phrase.0.len()..];
            } else {
                meaning.push(first.clone());
                left = rest;
            }
        }
        meaning
    }
}

impl Exception {
    fn read(text: &str) -> Self {
        let (words, instead) = text.split_once('=').unwrap_or((text, ""));
        Self {
            phrase: Phrase::new(words.split_whitespace()),
            instead: instead.split_whitespace().map(str::to_owned).collect(),
        }
    }
}

/// Of words with spaces between them; a plus joins those of one phrase.
fn phrases(words: &str) -> impl Iterator<Item = Phrase> {
    let words = words.split_whitespace();
    words.map(|word| Phrase::new(word.split('+')))
}

fn group_named(name: &str) -> Group {
    Group::deserialize(StrDeserializer::<Error>::new(name)).expect("a group of foods")
}

/// The words of a name that say what is in it, plain.
fn words(name: &str) -> Vec<String> {
    let name = name.to_lowercase();
    let mut words = Vec::new();
    for part in name.split([',', '(', ')']) {
        let all = part.split(|letter: char| !letter.is_alphanumeric());
        let sure = all.take_while(|word| *word != OR);
        let is_raw = |word: &str| word.starts_with(RAW) && !word.starts_with(WHEY);
        let telling = sure.filter(|word| !word.is_empty() && !is_raw(word));
        words.extend(telling.map(letters_and_digits));
    }
    words
}

/// The foods in an item of this name, in the order of the table; none when the
/// name does not tell. A mixed one is of all of them.
pub fn foods(name: &str) -> Vec<&'static Food> {
    let table = &*WORDS;
    let words = table.meaning(&words(name));
    let is_sweet = table.sweet.iter().any(|sweet| sweet.is_in(&words));
    let counts = |food: &&Food| !(is_sweet && matches!(food.group, Group::Fruit | Group::Nuts));
    let foods = table.foods.iter().filter(counts);
    foods
        .filter(|food| food.words.iter().any(|phrase| phrase.is_in(&words)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASIC_FOODS: &str = include_str!("../tools/basic-foods/list.tsv");

    /// Those that are in no group on purpose: fat, cream, sweets, drinks, spices,
    /// flour, and dishes whose name does not tell what is in them.
    const IN_NO_GROUP: &str = "\
Smetana na vaření 12 %; Smetana 20 %; Smetana ke šlehání 31 %;
Smetana ke šlehání 36 %; Šlehačka ve spreji; Zakysaná smetana 12 %;
Zakysaná smetana 19 %; Máslo; Máslo přepuštěné (ghí); Olej řepkový; Olej kokosový;
Olej lněný; Margarín 80 % tuku; Margarín roztíratelný 60 % tuku;
Margarín roztíratelný 45 % tuku; Majonéza; Majonéza light; Dresink caesar;
Dresink tisíc ostrovů; Dresink francouzský; Zálivka s olejem a octem;
Pšeničné otruby; Pšeničné klíčky; Česnek; Petrželka; Pažitka; Kopr čerstvý;
Bazalka čerstvá; Koriandr čerstvý; Zázvor; Chilli paprička; Kapary; Miso pasta;
Citron; Kompot broskvový; Kompot hruškový; Kompot ananasový ve šťávě;
Kompot mandarinkový; Kompot višňový; Kaštany pečené; Kokos strouhaný; Kokos čerstvý;
Kaviár; Cukr krystal; Cukr moučka; Cukr třtinový hnědý; Med; Džem; Džem meruňkový;
Marmeláda pomerančová; Hořká čokoláda (70 % a víc); Hořká čokoláda (45 až 59 %);
Bílá čokoláda; Čokoláda s mandlemi; Čokoládová tyčinka s karamelem a oříšky;
Kakao (prášek); Arašídy v čokoládě; Rozinky v čokoládě; Bonbony tvrdé; Želé bonbony;
Karamely; Marshmallow; Chalva; Zmrzlina vanilková; Zmrzlina čokoládová;
Zmrzlina jahodová; Nanuk vodový; Nanuk v čokoládě; Čokoládová pěna; Javorový sirup;
Agávový sirup; Máslové sušenky; Ovesné sušenky; Sušenky s kousky čokolády;
Kakaové sušenky s krémem; Oplatky plněné; Zázvorky; Brownies; Muffin borůvkový;
Kobliha s marmeládou; Donut s polevou; Jablečný závin; Cheesecake;
Čokoládový dort s polevou; Piškotový korpus; Věneček nebo větrník s krémem;
Šneček se skořicí; Listové těsto syrové; Listové těsto upečené;
Slané tyčinky a preclíky; Popcorn bez tuku; Popcorn na oleji; Voda; Káva černá;
Espresso; Čaj černý; Čaj zelený; Čaj bylinkový; Čaj heřmánkový; Pomerančový džus;
Jablečný džus; Hroznový džus; Ananasový džus; Citronová šťáva; Kola;
Limonáda citronová; Limonáda pomerančová; Tonik; Ginger ale; Energetický nápoj;
Kokosová voda; Pivo světlé; Víno červené; Víno bílé; Víno růžové;
Víno dezertní sladké; Destilát 40 %; Kávový likér; Smetanový likér; Kečup; Hořčice;
Sójová omáčka; Worcesterová omáčka; Barbecue omáčka; Sriracha; Omáčka teriyaki;
Rybí omáčka; Pesto bazalkové; Bešamel; Křen nastrouhaný; Ocet; Hladká mouka;
Celozrnná pšeničná mouka; Žitná mouka; Kukuřičný škrob; Droždí čerstvé;
Droždí sušené; Želatina; Paprika mletá; Pepř černý mletý; Kmín; Skořice mletá;
Kari koření; Majoránka sušená; Sůl; Bujón z kostky; Zakysaná smetana 15 %;
Vídeňská káva; Čaj s medem; Čaj s citronem a cukrem; Buchta s povidly;
Koláč s ovocem; Bábovka třená; Perník na plech; Linecké cukroví; Vanilkové rohlíčky;
Piškoty dětské; Kulajda; Koprová omáčka; Tatarská omáčka; Svařené víno";

    fn groups(name: &str) -> Vec<Group> {
        let mut groups: Vec<_> = foods(name).iter().map(|food| food.group).collect();
        groups.sort_unstable();
        groups.dedup();
        groups
    }

    #[test]
    fn the_table_is_whole() {
        let table = &*WORDS;
        for group in Group::ALL {
            assert!(table.foods.iter().any(|food| food.group == group));
        }
        let phrases = table.foods.iter().flat_map(|food| &food.words);
        let exceptions = table.exceptions.iter().map(|one| &one.phrase);
        for phrase in phrases.chain(exceptions).chain(&table.sweet) {
            assert!(!phrase.0.is_empty(), "{phrase:?}");
            assert!(phrase.0.iter().all(|word| !word.letters.is_empty()));
        }
    }

    #[test]
    fn names_tell_their_groups() {
        use Group::{Dairy, Eggs, Fish, Fruit, Legumes, Meat, Nuts, Sides, Vegetables};
        for (name, expected) in [
            // The accent decides.
            ("Syrový květák", &[Vegetables][..]),
            ("Sýrová omáčka", &[Dairy]),
            ("Syrovátka", &[Dairy]),
            ("Syrovátkový protein", &[]),
            // The same beginning of another word.
            ("Mangold", &[Vegetables]),
            ("Mango", &[Fruit]),
            ("Špalda vařená", &[Sides]),
            ("Špaldové sušenky", &[]),
            ("Sušené švestky", &[Fruit]),
            ("Sušenky", &[]),
            // Two words mean something else than one of them.
            ("Zelené fazolky", &[Vegetables]),
            ("Fazole", &[Legumes]),
            ("Houskový knedlík", &[Sides]),
            ("Hroznové víno", &[Fruit]),
            ("Víno červené", &[]),
            ("Olivový olej", &[]),
            ("Volské oko", &[Eggs]),
            // Nothing healthy about something sweet.
            ("Ovocný dort", &[]),
            ("Tyčinka s ořechy", &[]),
            // Mixed ones are of all their groups.
            ("Šunka a eidam", &[Dairy, Meat]),
            ("Treska s bramborem", &[Fish, Sides]),
            ("Jogurt s ořechy", &[Nuts, Dairy]),
            ("Batát pečený", &[Vegetables, Sides]),
            // Only what is sure.
            ("Čočka nebo kroupy", &[Legumes]),
            ("Rýže (nebo brambory), okurka", &[Vegetables, Sides]),
            ("KUŘECÍ PRSA", &[Meat]),
            ("Omáčka", &[]),
            ("", &[]),
        ] {
            assert_eq!(groups(name), expected, "{name}");
        }
    }

    #[test]
    fn a_general_word_is_no_food_of_its_own() {
        let general = |name| foods(name).iter().all(|food| food.is_general);
        assert!(general("Zelenina") && general("Ovoce") && general("Rybí filé"));
        assert!(!general("Mrkev"));
        assert_eq!(foods("Zelenina")[0].name, "zelenina");
    }

    /// A new basic food has to come either to the table or to the list here.
    #[test]
    fn basic_foods_in_no_group_are_known() {
        let names = BASIC_FOODS.lines().skip(1);
        let names = names.filter_map(|line| line.split('\t').next());
        let found: Vec<_> = names.filter(|name| groups(name).is_empty()).collect();
        let known: Vec<_> = IN_NO_GROUP.split(';').map(str::trim).collect();
        assert_eq!(found, known);
    }
}
