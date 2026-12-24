//! The prompt that has hidden fat in the items beside the one that has it
//! apart, on the same photos. It asks the real model, which costs money, so
//! it runs only on purpose:
//!
//!     FOOD_COMPARE_PHOTOS=folder cargo test --lib comparison::comparison -- \
//!         --ignored --nocapture
//!
//! The folder has photos as the app sends them, `*.jpg` of at most 1600 px
//! and 600 kB, and maybe a note for `soup.jpg` in `soup.txt`. The key, the
//! models and the address come from the environment as for the server;
//! `FOOD_COMPARE_PRECISE=1` asks the stronger model. The key is never printed.

use std::path::{Path, PathBuf};

use super::prompt::HiddenFat;
use super::{Claude, answer, output};
use crate::config::Config;
use crate::estimate::{Estimate, MealEstimate, Request, Task};
use crate::nutrition::total;
use crate::photo::without_metadata;

/// So that a wrong folder does not cost much.
const MAX_PHOTOS: usize = 25;
/// How much the new prompt may differ from the old one.
const TOLERANCE: f64 = 0.1;
/// In the name of an item that may be the same fat once more.
const FATS: [&str; 6] = ["olej", "másl", "sádl", "zálivk", "dresink", "tuk"];

/// Fat of a whole meal in grams, the likely one and the upper estimate.
#[derive(Clone, Copy)]
struct Fat {
    likely: f64,
    high: f64,
}

/// What one of the prompts cost.
#[derive(Default)]
struct Tokens {
    input: i64,
    output: i64,
}

/// The fat of one photo by both prompts.
struct Pair {
    old: Fat,
    new: Fat,
    /// Items that may have the added fat in them too.
    twice: Vec<String>,
}

fn photos(folder: &Path) -> Vec<PathBuf> {
    let files = std::fs::read_dir(folder).expect("the folder of FOOD_COMPARE_PHOTOS");
    let files = files.map(|file| file.expect("a file").path());
    let is_photo = |path: &PathBuf| {
        let kind = path.extension().and_then(|kind| kind.to_str());
        kind.is_some_and(|kind| ["jpg", "jpeg"].contains(&kind.to_lowercase().as_str()))
    };
    let mut photos: Vec<_> = files.filter(is_photo).collect();
    photos.sort();
    photos
}

fn request(photo: &Path, precise: bool) -> Request {
    let bytes = std::fs::read(photo).expect("a photo");
    let bytes = without_metadata(&bytes).expect("a photo as the app sends it");
    let note = std::fs::read_to_string(photo.with_extension("txt")).unwrap_or_default();
    Request {
        task: Task::Meal,
        precise,
        photo: Some(bytes),
        note: note.trim().to_owned(),
        hand_cm: None,
        diet: true,
        answered: None,
        amendment: None,
    }
}

async fn ask(
    claude: &Claude,
    request: Request,
    hidden: HiddenFat,
    tokens: &mut Tokens,
) -> Option<MealEstimate> {
    let message = claude.ask(request, hidden).await;
    let message = message.inspect_err(|failure| println!("  {hidden:?}: {failure:?}"));
    let message = message.ok()?;
    let usage = &message.usage;
    let cached = [
        usage.cache_creation_input_tokens,
        usage.cache_read_input_tokens,
    ];
    tokens.input += usage.input_tokens + cached.into_iter().flatten().sum::<i64>();
    tokens.output += usage.output_tokens;
    let read = answer(&message).and_then(|text| output::read(Task::Meal, true, &text));
    match read {
        Ok(Estimate::Meal(meal)) => Some(meal),
        other => {
            println!("  {hidden:?}: {other:?}");
            None
        }
    }
}

/// All of the fat, wherever it is.
fn fat(meal: &MealEstimate) -> Fat {
    let mut items = meal.items.clone();
    items.extend(meal.added_fat.map(|fat| fat.item()));
    let all = total(&items);
    Fat {
        likely: all.fat,
        high: all.fat_high,
    }
}

fn show(hidden: HiddenFat, meal: &MealEstimate) {
    let all = fat(meal);
    println!(
        "  {hidden:?}: {:.1} to {:.1} g, {}, {:?}",
        all.likely, all.high, meal.title, meal.confidence
    );
    for item in &meal.items {
        let values = item.values;
        println!(
            "    {:5.0} g  {:5.1} to {:5.1}  {}",
            item.grams, values.fat, values.fat_high, item.name
        );
    }
    if let Some(added) = meal.added_fat.map(|fat| fat.item().values) {
        println!("    added    {:5.1} to {:5.1}", added.fat, added.fat_high);
    }
}

/// Names of items that look like the added fat, when there is some.
fn twice(meal: &MealEstimate) -> Vec<String> {
    let names = meal.items.iter().map(|item| item.name.clone());
    let is_fat = |name: &String| {
        let name = name.to_lowercase();
        FATS.iter().any(|fat| name.contains(fat))
    };
    let names = names.filter(|_| meal.added_fat.is_some());
    names.filter(is_fat).collect()
}

fn median(values: impl Iterator<Item = f64>) -> f64 {
    let mut values: Vec<_> = values.collect();
    values.sort_by(f64::total_cmp);
    let half = values.len() / 2;
    match values.len() {
        0 => 0.0,
        count if count % 2 == 1 => values[half],
        _ => (values[half - 1] + values[half]) / 2.0,
    }
}

/// What the new prompt must keep, and whether it does.
fn conditions(pairs: &[Pair]) -> [(String, bool); 3] {
    let old = median(pairs.iter().map(|pair| pair.old.likely));
    let new = median(pairs.iter().map(|pair| pair.new.likely));
    let old_high: f64 = pairs.iter().map(|pair| pair.old.high).sum();
    let new_high: f64 = pairs.iter().map(|pair| pair.new.high).sum();
    let twice: Vec<_> = pairs.iter().flat_map(|pair| &pair.twice).collect();
    [
        (
            format!("median of the likely fat {old:.1} -> {new:.1} g"),
            (new - old).abs() <= old * TOLERANCE,
        ),
        (
            format!("sum of the upper estimates {old_high:.1} -> {new_high:.1} g"),
            new_high >= old_high * (1.0 - TOLERANCE),
        ),
        (
            format!("items that may have the added fat too: {twice:?}"),
            twice.is_empty(),
        ),
    ]
}

#[tokio::test]
#[ignore = "asks the real model, only for choosing the prompt"]
async fn comparison() {
    let folder = std::env::var_os("FOOD_COMPARE_PHOTOS").expect("FOOD_COMPARE_PHOTOS");
    let precise = std::env::var("FOOD_COMPARE_PRECISE").is_ok_and(|value| value == "1");
    let settings = Config::from_env().expect("the settings").analysis;
    let claude = Claude::new(settings.expect("FOOD_ANTHROPIC_API_KEY")).expect("a client");
    let photos = photos(Path::new(&folder));
    println!("{} photos, at most {MAX_PHOTOS} are used", photos.len());
    let (mut old_tokens, mut new_tokens) = (Tokens::default(), Tokens::default());
    let mut pairs = Vec::new();
    let mut failed = 0;
    for photo in photos.iter().take(MAX_PHOTOS) {
        println!("{}", photo.file_name().unwrap_or_default().display());
        let request = || request(photo, precise);
        let old = ask(&claude, request(), HiddenFat::InItems, &mut old_tokens).await;
        let new = ask(&claude, request(), HiddenFat::Apart, &mut new_tokens).await;
        for (hidden, meal) in [(HiddenFat::InItems, &old), (HiddenFat::Apart, &new)] {
            if let Some(meal) = meal {
                show(hidden, meal);
            }
        }
        match old.zip(new) {
            Some((old, new)) => pairs.push(Pair {
                old: fat(&old),
                new: fat(&new),
                twice: twice(&new),
            }),
            None => failed += 1,
        }
    }
    println!("\n{} photos compared, {failed} failed", pairs.len());
    for (what, is_kept) in conditions(&pairs) {
        println!("{}  {what}", if is_kept { "ok " } else { "BAD" });
    }
    for (hidden, tokens) in [
        (HiddenFat::InItems, old_tokens),
        (HiddenFat::Apart, new_tokens),
    ] {
        let Tokens { input, output } = tokens;
        println!("{hidden:?}: {input} input and {output} output tokens");
    }
}

#[test]
fn conditions_of_a_new_prompt() {
    let pair = |old: (f64, f64), new: (f64, f64), twice: &[&str]| {
        let fat = |(likely, high)| Fat { likely, high };
        Pair {
            old: fat(old),
            new: fat(new),
            twice: twice.iter().map(|name| (*name).to_owned()).collect(),
        }
    };
    let kept = |pairs: &[Pair]| conditions(pairs).map(|(_, is_kept)| is_kept);
    let same = pair((10.0, 20.0), (10.9, 18.1), &[]);
    let less = pair((30.0, 40.0), (20.0, 25.0), &["olej"]);
    assert_eq!(kept(&[same]), [true; 3]);
    assert_eq!(kept(&[less]), [false; 3]);
    assert_eq!(median([3.0, 1.0, 2.0, 10.0].into_iter()), 2.5);
}
