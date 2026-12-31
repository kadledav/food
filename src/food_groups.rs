//! Which foods the name of an item is of, and the groups they belong to: by the
//! words of a table, without the model. An estimate that is good enough to
//! describe what is in the diary, not to advise anything: there will always be
//! a fish that the table does not know.

use std::sync::LazyLock;

use serde::de::value::{Error, StrDeserializer};
use serde::{Deserialize, Serialize};

use crate::text::letters_and_digits;

const TABLE: &str = include_str!("food_groups.txt");
/// "Čočka nebo kroupy": nobody knows whether the other one was there.
const OR: [&str; 5] = ["nebo", "anebo", "či", "případně", "popřípadě"];
/// The next word is not there, nor those joined to it.
const WITHOUT: &str = "bez";
/// How the beginnings of adjectives after "bez" end; then what they belong to
/// is not there either: "bez kuřecího masa".
const ADJECTIVES: [&str; 11] = [
    "ého", "ího", "ých", "ích", "é", "cí", "čí", "bí", "tí", "zí", "sí",
];
/// No food, so what is joined to it is there: "Kuře bez kosti a rýže".
const NO_FOOD: [&str; 10] = [
    "kost", "kůž", "lep", "laktóz", "cukr", "sol", "peck", "slup", "tuk", "koře",
];
/// Words that join what is in a food.
const AND: [&str; 4] = ["a", "i", "ani", "plus"];
const OF: [&str; 2] = ["z", "ze"];
const IN: [&str; 2] = ["v", "ve"];
const OTHER_LINKS: [&str; 9] = ["s", "se", "na", "k", "ke", "do", "od", "po", "pod"];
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

    fn is_of_animals(self) -> bool {
        matches!(self, Self::Dairy | Self::Eggs | Self::Fish | Self::Meat)
    }
}

/// A food of the table.
#[derive(Debug)]
pub struct Food {
    pub group: Group,
    pub name: &'static str,
    /// Only a word for any food of the group, like "zelenina".
    pub is_general: bool,
    words: Vec<Phrase>,
    /// Words of a shape or a preparation, like "řízek": it is this food only
    /// when nothing more exact is said.
    shapes: Vec<Phrase>,
}

/// What ends a part of a name.
const MARKS: [char; 7] = [',', ';', '/', '+', ':', '(', ')'];

/// Words of a name up to a mark.
struct Part<'a> {
    words: Vec<&'a str>,
    mark: Option<char>,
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

#[derive(Default)]
struct Table {
    foods: Vec<Food>,
    /// Those of more words first.
    exceptions: Vec<Exception>,
    /// Drinks, oil and sweets, which are in no group whatever they are made of.
    products: Vec<Phrase>,
    /// What makes a sweet of the food that is in it.
    coats: Vec<Phrase>,
    /// Words for something that only looks like meat, fish, milk or eggs.
    substitutes: Vec<Phrase>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Link {
    /// The first words, or those after a comma.
    None,
    And,
    Of,
    In,
    Other,
}

/// Words of a name that belong together: "s jahodovou zmrzlinou".
#[derive(Debug)]
struct Chunk {
    link: Link,
    words: Vec<String>,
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

    fn place(&self, words: &[String]) -> Option<usize> {
        (0..words.len()).find(|at| self.starts(&words[*at..]))
    }
}

fn place(phrases: &[Phrase], words: &[String]) -> Option<usize> {
    phrases.iter().find_map(|phrase| phrase.place(words))
}

fn is_any_in(phrases: &[Phrase], words: &[String]) -> bool {
    place(phrases, words).is_some()
}

static WORDS: LazyLock<Table> = LazyLock::new(|| Table::read(TABLE));

impl Table {
    /// The table is a part of the program, so a mistake in it is found by any
    /// test.
    fn read(text: &'static str) -> Self {
        let mut table = Self::default();
        let lines = text.lines();
        for line in lines.filter(|line| !line.is_empty() && !line.starts_with('#')) {
            let cells: Vec<_> = line.split('|').map(str::trim).collect();
            match cells[..] {
                ["not", exceptions] => {
                    let exceptions = exceptions.split(',').map(Exception::read);
                    table.exceptions.extend(exceptions);
                }
                ["product", words] => table.products.extend(phrases(words)),
                ["coat", words] => table.coats.extend(phrases(words)),
                ["substitute", words] => table.substitutes.extend(phrases(words)),
                [group, name, words] => {
                    let words = words.split_whitespace();
                    let (shapes, words): (Vec<_>, Vec<_>) =
                        words.partition(|word| word.starts_with('~'));
                    table.foods.push(Food {
                        group: group_named(group),
                        name: name.trim_start_matches('*'),
                        is_general: name.starts_with('*'),
                        words: words.into_iter().map(phrase).collect(),
                        shapes: shapes.into_iter().map(phrase).collect(),
                    });
                }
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

    /// Leaves out drinks, oil and sweets with all that is in them. What they
    /// are in stays: "Kuře na víně" is chicken.
    fn without_products(&self, chunks: Vec<Chunk>) -> Vec<Chunk> {
        let mut left: Vec<Chunk> = Vec::new();
        let mut is_product = false;
        // Does "a" only go on with what is in it? "Koláč s tvarohem a jahodami".
        let mut is_inside = false;
        for chunk in chunks {
            if chunk.link == Link::In && is_any_in(&self.coats, &chunk.words) {
                left.clear();
            }
            if is_product && (chunk.link != Link::And || is_inside) {
                is_inside = true;
                continue;
            }
            is_inside = false;
            is_product = is_any_in(&self.products, &chunk.words);
            if !is_product {
                left.push(chunk);
            }
        }
        left
    }

    /// The foods of each chunk, with what it is made of right behind it.
    fn foods(&'static self, chunks: &[Chunk]) -> Vec<&'static Food> {
        let mut found = Vec::new();
        for (at, chunk) in chunks.iter().enumerate() {
            let material = chunks.get(at + 1).filter(|next| next.link == Link::Of);
            let is_substitute = is_any_in(&self.substitutes, &chunk.words);
            let foods = self.foods.iter().filter(|food| {
                if is_substitute && food.group.is_of_animals() {
                    return false;
                }
                if is_any_in(&food.words, &chunk.words) {
                    return true;
                }
                place(&food.shapes, &chunk.words).is_some_and(|shape| {
                    let is_replaced = match food.group {
                        Group::Sides => self.is_of_a_plant(&chunk.words[..shape]),
                        _ => self.is_exact(&chunk.words, shape),
                    };
                    let is_of = |of: &Chunk| self.is_exact(&of.words, usize::MAX);
                    !is_replaced && !material.is_some_and(is_of)
                })
            });
            found.extend(foods);
        }
        found
    }

    /// Do the words around that of a shape say what it is of? Any meat does not,
    /// and a side dish only before it: "Guláš knedlík" is both.
    fn is_exact(&self, words: &[String], shape: usize) -> bool {
        self.foods.iter().any(|food| {
            let mut places = food.words.iter().filter_map(|phrase| phrase.place(words));
            match food.group {
                Group::Meat if food.is_general => false,
                Group::Sides => places.any(|place| place < shape),
                _ => places.next().is_some(),
            }
        })
    }

    /// Does the last word before that of a side dish make another one of it?
    /// "Celerové hranolky" are no potatoes, but "Kuře rýže" and "Kuřecí nudle"
    /// are both.
    fn is_of_a_plant(&self, before: &[String]) -> bool {
        let Some(last) = before
            .last_chunk::<1>()
            .filter(|[word]| word.contains("ov"))
        else {
            return false;
        };
        self.foods.iter().any(|food| {
            matches!(
                food.group,
                Group::Vegetables | Group::Legumes | Group::Sides
            ) && !food.is_general
                && is_any_in(&food.words, last)
        })
    }

    /// Reads the parts of a name between its commas and brackets.
    fn read_name(&'static self, name: &str) -> Vec<&'static Food> {
        let name = name.to_lowercase();
        let mut parts: Vec<_> = name.split_inclusive(MARKS).map(Part::new).collect();
        leave_out_missing(&mut parts);
        let mut foods = Vec::new();
        // What a bracket after "Zmrzlina" says is about it.
        let mut is_about_product = false;
        for part in &parts {
            let chunks = chunks(self.meaning(&part.telling()));
            let is_something = !chunks.is_empty();
            let chunks = self.without_products(chunks);
            if is_about_product {
                is_about_product = part.mark != Some(')');
                continue;
            }
            is_about_product = part.mark == Some('(') && is_something && chunks.is_empty();
            foods.extend(self.foods(&chunks));
        }
        // In the order of the table, each of them once.
        foods.sort_unstable_by_key(|food| std::ptr::from_ref::<Food>(food));
        foods.dedup_by(|a, b| std::ptr::eq(*a, *b));
        foods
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

/// A plus joins the words of one phrase.
fn phrase(word: &str) -> Phrase {
    Phrase::new(word.trim_start_matches('~').split('+'))
}

fn phrases(words: &str) -> impl Iterator<Item = Phrase> {
    words.split_whitespace().map(phrase)
}

fn group_named(name: &str) -> Group {
    Group::deserialize(StrDeserializer::<Error>::new(name)).expect("a group of foods")
}

fn link(word: &str) -> Option<Link> {
    let kinds = [
        (&AND[..], Link::And),
        (&OF, Link::Of),
        (&IN, Link::In),
        (&OTHER_LINKS, Link::Other),
    ];
    let mut kinds = kinds.into_iter();
    kinds.find_map(|(words, link)| words.contains(&word).then_some(link))
}

impl<'a> Part<'a> {
    fn new(text: &'a str) -> Self {
        let words = text.split(|letter: char| !letter.is_alphanumeric());
        Self {
            words: words.filter(|word| !word.is_empty()).collect(),
            mark: text.chars().last().filter(|last| MARKS.contains(last)),
        }
    }

    /// The words that say what is in it, plain.
    fn telling(&self) -> Vec<String> {
        let sure = self.words.iter().take_while(|word| !OR.contains(word));
        let is_raw = |word: &str| word.starts_with(RAW) && !word.starts_with(WHEY);
        let telling = sure.filter(|word| !is_raw(word));
        telling.map(|word| letters_and_digits(word)).collect()
    }
}

/// Takes away the word after "bez" and those joined to it, also over a comma:
/// "Pizza bez rajčat, oliv a tuňáka".
fn leave_out_missing(parts: &mut [Part]) {
    // Is the next word not there? And was the last one not?
    let (mut is_next, mut was_last) = (false, false);
    for part in parts {
        // "Kuře bez másla, salát bez oleje": the salad is there.
        if part.words.iter().skip(1).any(|word| *word == WITHOUT) {
            (is_next, was_last) = (false, false);
        }
        part.words.retain(|word| {
            if *word == WITHOUT {
                (is_next, was_last) = (true, false);
                return false;
            }
            let joins = AND.contains(word) || OR.contains(word);
            if was_last {
                (is_next, was_last) = (joins, false);
                return !joins;
            }
            if !is_next || (!joins && link(word).is_some()) {
                is_next = false;
                return true;
            }
            let is_no_food = NO_FOOD.iter().any(|begin| word.starts_with(begin));
            let goes_on = joins || ADJECTIVES.iter().any(|end| word.ends_with(end));
            is_next = goes_on && !is_no_food;
            was_last = !goes_on && !is_no_food;
            false
        });
        is_next = match part.mark {
            Some(',' | '/') => is_next || was_last,
            Some('(') => is_next,
            _ => false,
        };
        was_last = false;
    }
}

fn chunks(words: Vec<String>) -> Vec<Chunk> {
    let mut chunks: Vec<Chunk> = Vec::new();
    for word in words {
        if let Some(link) = link(&word) {
            let words = Vec::new();
            chunks.push(Chunk { link, words });
        } else if let Some(last) = chunks.last_mut() {
            last.words.push(word);
        } else {
            let (link, words) = (Link::None, vec![word]);
            chunks.push(Chunk { link, words });
        }
    }
    chunks.retain(|chunk| !chunk.words.is_empty());
    chunks
}

/// The foods that an item of this name surely is of, in the order of the table;
/// none when the name does not tell. A mixed one is of all of them.
pub fn foods(name: &str) -> Vec<&'static Food> {
    WORDS.read_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASIC_FOODS: &str = include_str!("../tools/basic-foods/list.tsv");

    /// Those that are in no group on purpose: fat, cream, sweets, drinks, spices,
    /// flour, and dishes whose name does not tell what is in them.
    const IN_NO_GROUP: &str = "\
Smetana na vaření 12 %; Smetana 20 %; Smetana ke šlehání 31 %; Smetana ke šlehání 36 %;
Šlehačka ve spreji; Zakysaná smetana 12 %; Zakysaná smetana 19 %; Máslo;
Máslo přepuštěné (ghí); Olej slunečnicový; Olej řepkový; Olej olivový; Olej kokosový;
Olej lněný; Olej sezamový; Olej sójový; Olej arašídový; Olej z vlašských ořechů;
Margarín 80 % tuku; Margarín roztíratelný 60 % tuku; Margarín roztíratelný 45 % tuku;
Majonéza; Majonéza light; Dresink caesar; Dresink tisíc ostrovů; Dresink francouzský;
Zálivka s olejem a octem; Müsli tyčinka mléčná; Pšeničné otruby; Pšeničné klíčky;
Česnek; Petrželka; Pažitka; Kopr čerstvý; Bazalka čerstvá; Koriandr čerstvý; Zázvor;
Chilli paprička; Kapary; Miso pasta; Citron; Limetka; Kaštany pečené; Kokos strouhaný;
Kokos čerstvý; Kaviár; Cukr krystal; Cukr moučka; Cukr třtinový hnědý; Med; Džem;
Džem meruňkový; Marmeláda pomerančová; Mléčná čokoláda; Hořká čokoláda (70 % a víc);
Hořká čokoláda (45 až 59 %); Bílá čokoláda; Čokoláda s mandlemi;
Čokoládová tyčinka s karamelem a oříšky; Lískooříškový krém; Kakao (prášek);
Arašídy v čokoládě; Rozinky v čokoládě; Bonbony tvrdé; Želé bonbony; Karamely;
Marshmallow; Chalva; Zmrzlina vanilková; Zmrzlina čokoládová; Zmrzlina jahodová;
Zmrzlina jogurtová; Nanuk vodový; Nanuk v čokoládě; Ovocné želé; Čokoládová pěna;
Javorový sirup; Agávový sirup; Máslové sušenky; Ovesné sušenky;
Sušenky s kousky čokolády; Kakaové sušenky s krémem; Oplatky plněné; Zázvorky; Brownies;
Muffin borůvkový; Kobliha s marmeládou; Donut s polevou; Jablečný závin; Cheesecake;
Čokoládový dort s polevou; Piškotový korpus; Věneček nebo větrník s krémem;
Šneček se skořicí; Listové těsto syrové; Listové těsto upečené;
Slané tyčinky a preclíky; Bramborové lupínky; Tortillové chipsy; Popcorn bez tuku;
Popcorn na oleji; Voda; Káva černá; Espresso; Čaj černý; Čaj zelený; Čaj bylinkový;
Čaj heřmánkový; Pomerančový džus; Pomerančová šťáva čerstvá; Jablečný džus;
Hroznový džus; Ananasový džus; Rajčatový džus; Mrkvová šťáva; Citronová šťáva;
Zeleninový džus; Kola; Limonáda citronová; Limonáda pomerančová; Tonik; Ginger ale;
Energetický nápoj; Kokosová voda; Mandlový nápoj neslazený; Rýžový nápoj; Pivo světlé;
Víno červené; Víno bílé; Víno růžové; Víno dezertní sladké; Destilát 40 %; Kávový likér;
Smetanový likér; Kečup; Hořčice; Sójová omáčka; Worcesterová omáčka; Barbecue omáčka;
Sriracha; Omáčka teriyaki; Rybí omáčka; Pesto bazalkové; Bešamel; Křen nastrouhaný;
Ocet; Hladká mouka; Celozrnná pšeničná mouka; Žitná mouka; Rýžová mouka;
Kukuřičný škrob; Droždí čerstvé; Droždí sušené; Želatina; Paprika mletá;
Pepř černý mletý; Kmín; Skořice mletá; Kari koření; Majoránka sušená; Sůl;
Zeleninový vývar; Bujón z kostky; Zakysaná smetana 15 %; Kapučíno s polotučným mlékem;
Latte s polotučným mlékem; Káva s polotučným mlékem; Vídeňská káva;
Horká čokoláda z plnotučného mléka; Čaj s medem; Čaj s citronem a cukrem;
Buchta s povidly; Buchta s tvarohem; Koláč s ovocem; Koláč s tvarohem; Bábovka třená;
Perník na plech; Linecké cukroví; Vanilkové rohlíčky; Piškoty dětské; Kulajda;
Svíčková omáčka bez masa a knedlíku; Koprová omáčka; Tatarská omáčka; Svařené víno";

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
        let foods = table.foods.iter();
        let foods = foods.flat_map(|food| food.words.iter().chain(&food.shapes));
        let exceptions = table.exceptions.iter().map(|one| &one.phrase);
        let lists = [&table.products, &table.coats, &table.substitutes];
        for phrase in foods.chain(exceptions).chain(lists.into_iter().flatten()) {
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
            ("Koláč s tvarohem a jahodami", &[]),
            ("Zmrzlina (jahody, vanilka)", &[]),
            ("Kukuřičné lupínky", &[Sides]),
            ("Malinovka", &[]),
            ("Rybízová šťáva", &[]),
            ("Slunečnicový olej", &[]),
            ("Meruňkovice", &[]),
            ("Lískooříškový krém", &[]),
            ("Bramborové lupínky", &[]),
            ("Káva s mlékem", &[]),
            ("Cappuccino", &[]),
            ("Latte macchiato", &[]),
            ("Kafe s mlékem", &[]),
            ("Kafíčko s mlékem", &[]),
            ("Minerálka", &[]),
            ("Minerálka malina", &[]),
            ("Minerální voda s citronem", &[]),
            ("Voda s jahodami", &[]),
            ("Fanta pomeranč", &[]),
            ("Sprite s limetkou", &[]),
            ("Rohlík a kafe s mlékem", &[Sides]),
            ("Makovec s tvarohem", &[]),
            ("Tvarohová roláda", &[]),
            ("Kuřecí roláda", &[Meat]),
            ("Trdelník s ořechy", &[]),
            ("Štola s mandlemi", &[]),
            ("Jahodové lízátko", &[]),
            ("Žvýkačky jahodové", &[]),
            ("Arašídové křupky", &[]),
            ("Banánový chlebíček", &[]),
            ("Obložený chlebíček se šunkou", &[Meat, Sides]),
            ("Pribináček", &[Dairy]),
            ("Termix", &[Dairy]),
            ("Lipánek", &[Dairy]),
            ("Vaječné těstoviny", &[Sides]),
            ("Těstoviny vaječné", &[Sides]),
            ("Těstoviny s vejcem", &[Eggs, Sides]),
            ("Kompot broskvový", &[Fruit]),
            ("Přesnídávka", &[Fruit]),
            // But what they are in or next to is still food.
            ("Mušle na víně", &[Fish]),
            ("Tuňák ve vlastní šťávě", &[Fish]),
            ("Jogurt s čokoládou", &[Dairy]),
            ("Čokoládový jogurt", &[Dairy]),
            ("Arašídy v čokoládě", &[]),
            ("Dort a jahody", &[Fruit]),
            ("Dort, jahody", &[Fruit]),
            ("Zelný závin", &[Vegetables]),
            ("Slaný koláč s pórkem", &[Vegetables]),
            // What is not there.
            ("Salát bez tuňáka", &[Vegetables]),
            ("Pizza bez šunky", &[Sides]),
            ("Kuře bez kosti a kůže, rýže", &[Meat, Sides]),
            ("Kuře bez kosti a rýže", &[Meat, Sides]),
            ("Kuře bez zeleniny a rýže", &[Meat]),
            ("Salát bez vajec a tuňáka", &[Vegetables]),
            ("Salát bez vajec, tuňáka ani sýra", &[Vegetables]),
            ("Salát bez vajec/tuňáka", &[Vegetables]),
            ("Salát bez (vajec, tuňáka)", &[Vegetables]),
            ("Salát (bez vajec, sýra nebo ryby)", &[Vegetables]),
            ("Salát bez okurky i tuňáka s kuřetem", &[Vegetables, Meat]),
            ("Salát bez kuřecího masa", &[Vegetables]),
            ("Těstoviny bez lepku lososové", &[Fish, Sides]),
            ("Jogurt bez cukru jahodový", &[Fruit, Dairy]),
            ("Bez laktózy jogurt", &[Dairy]),
            ("Bez masa: čočka", &[Legumes]),
            ("Kaše bez cukru a bez mléka s jablkem", &[Fruit, Sides]),
            ("Kuře bez másla, salát bez oleje", &[Vegetables, Meat]),
            ("Těstoviny bez masa se sýrem", &[Dairy, Sides]),
            ("Bezlaktózové mléko", &[Dairy]),
            ("Bezinky", &[Fruit]),
            // The beginning of another word.
            ("Rybíz", &[Fruit]),
            ("Krutony", &[Sides]),
            ("Fazole z plechovky", &[Legumes]),
            ("Lískové ořechy", &[Nuts]),
            ("Lišky na másle", &[Vegetables]),
            ("Ryzlink", &[]),
            // Shapes and preparations.
            ("Řízek", &[Meat]),
            ("Květákový řízek", &[Vegetables]),
            ("Sýrový řízek", &[Dairy]),
            ("Rybí řízek", &[Fish]),
            ("Tofu steak", &[Legumes]),
            ("Steak z lososa", &[Fish]),
            ("Uzený losos", &[Fish]),
            ("Uzené maso", &[Meat]),
            ("Kuřecí nudličky", &[Meat]),
            ("Těstovinový salát", &[Sides]),
            ("Krabí salát", &[Fish]),
            ("Pařížský salát", &[Meat]),
            ("Guláš s knedlíkem", &[Meat, Sides]),
            ("Guláš knedlík", &[Meat, Sides]),
            ("Celerové hranolky", &[Vegetables]),
            ("Hranolky z batátů", &[Vegetables, Sides]),
            ("Hranolky", &[Sides]),
            ("Cuketové špagety", &[Vegetables]),
            ("Špagety s cuketou", &[Vegetables, Sides]),
            ("Květáková rýže", &[Vegetables]),
            ("Kuře rýže", &[Meat, Sides]),
            ("Cuketa hranolky", &[Vegetables, Sides]),
            ("Kuřecí nudle", &[Meat, Sides]),
            ("Vepřové kolínko", &[Meat]),
            ("Kolínka", &[Sides]),
            ("Žralok steak", &[Fish]),
            // What only looks like it.
            ("Veganský sýr", &[]),
            ("Vege řízek", &[]),
            ("Rostlinný burger", &[]),
            ("Vegetariánský burger se sýrem", &[Dairy]),
            ("Sójové mléko", &[Legumes]),
            ("Mandlové mléko", &[]),
            // Fish by all their names.
            ("Pražma na grilu", &[Fish]),
            ("Krabí tyčinky", &[Fish]),
            ("Filé na másle", &[Fish]),
            ("Kuřecí filé", &[Meat]),
            ("Fish and chips", &[Fish, Sides]),
            ("Škeble", &[Fish]),
            ("Ústřice", &[Fish]),
            ("Garnáti", &[Fish]),
            ("Mořčák", &[Fish]),
            ("Šproty", &[Fish]),
            ("Sardelová pasta", &[Fish]),
            ("Nigiri", &[Fish, Sides]),
            ("Halászlé", &[Fish]),
            // Others that were missing.
            ("Ředkev", &[Vegetables]),
            ("Ajvar", &[Vegetables]),
            ("Caprese", &[Vegetables, Dairy]),
            ("Baklažán", &[Vegetables]),
            ("Chilli con carne", &[Legumes, Meat]),
            ("Dhal", &[Legumes]),
            ("Hrstková polévka", &[Legumes]),
            ("Roštěná", &[Meat]),
            ("Žebírka", &[Meat]),
            ("Buřt", &[Meat]),
            ("Krocan", &[Meat]),
            ("Mozarela", &[Dairy]),
            ("Makaróny", &[Sides]),
            ("Taco", &[Sides]),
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
