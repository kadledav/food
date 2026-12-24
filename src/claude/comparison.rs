//! The prompt without hidden fat beside the one that asks how much of the fat
//! it is, on the same photos. The model says something else every time, so the
//! old one is asked twice: only what differs more than that is a change. It
//! asks the real model, three times a photo, which costs money, so it runs
//! only on purpose:
//!
//!     FOOD_COMPARE_PHOTOS=folder cargo test --lib comparison::comparison -- \
//!         --ignored --nocapture
//!
//! The folder has photos as the app sends them, `*.jpg` of at most 1600 px
//! and 600 kB, and maybe a note for `soup.jpg` in `soup.txt`. The key, the
//! models and the address come from the environment as for the server;
//! `FOOD_COMPARE_PRECISE=1` asks the stronger model. The key is never printed.

use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};

use super::prompt::HiddenFat;
use super::{Claude, answer, output};
use crate::config::Config;
use crate::estimate::{Estimate, MealEstimate, Request, Task};
use crate::nutrition::total;
use crate::photo::without_metadata;

/// So that a wrong folder does not cost much.
const MAX_PHOTOS: usize = 25;
/// How much the new prompt may differ from the old one, which is the mean of
/// its two answers.
const TOLERANCE: f64 = 0.1;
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

/// The fat of one photo by the old prompt, by the same once more, and by the
/// new one.
struct Triple {
    old: Fat,
    again: Fat,
    new: Fat,
}

/// Of one number of all photos.
struct Differences {
    median: f64,
    /// Of their sizes.
    mean: f64,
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

impl Differences {
    fn new(values: impl Iterator<Item = f64>) -> Self {
        let values: Vec<_> = values.collect();
        let sizes: f64 = values.iter().map(|value| value.abs()).sum();
        Self {
            median: median(values.iter().copied()),
            mean: sizes / values.len().max(1) as f64,
        }
    }
}

impl Display for Differences {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let Self { median, mean } = self;
        write!(f, "median {median:+.1}, mean of sizes {mean:.1} g")
    }
}

/// What the new prompt must keep, and whether it does.
fn conditions(photos: &[Triple]) -> [(String, bool); 2] {
    let old = |photo: &Triple, of: fn(&Fat) -> f64| (of(&photo.old) + of(&photo.again)) / 2.0;
    let old_likely = median(photos.iter().map(|photo| old(photo, |fat| fat.likely)));
    let new_likely = median(photos.iter().map(|photo| photo.new.likely));
    let old_high: f64 = photos.iter().map(|photo| old(photo, |fat| fat.high)).sum();
    let new_high: f64 = photos.iter().map(|photo| photo.new.high).sum();
    [
        (
            format!("median of the likely fat {old_likely:.1} -> {new_likely:.1} g"),
            (new_likely - old_likely).abs() <= old_likely * TOLERANCE,
        ),
        (
            format!("sum of the upper estimates {old_high:.1} -> {new_high:.1} g"),
            new_high >= old_high * (1.0 - TOLERANCE),
        ),
    ]
}

/// The noise and the change, for the likely fat and for the upper estimate.
fn print_differences(photos: &[Triple]) {
    type Number = fn(&Fat) -> f64;
    let numbers: [(&str, Number); 2] = [("likely", |fat| fat.likely), ("upper", |fat| fat.high)];
    for (name, of) in numbers {
        let noise = photos.iter().map(|photo| of(&photo.again) - of(&photo.old));
        println!("{name}: old - old  {}", Differences::new(noise));
        // Against each of the old ones, so that both lines have the same noise.
        let change = photos.iter().flat_map(|photo| {
            let new = of(&photo.new);
            [new - of(&photo.old), new - of(&photo.again)]
        });
        println!("{name}: new - old  {}", Differences::new(change));
    }
}

/// The upper estimate protects the user, so the range must not get narrower.
fn print_ranges(photos: &[Triple]) {
    let mean = |ranges: Vec<f64>| ranges.iter().sum::<f64>() / ranges.len().max(1) as f64;
    let range = |fat: Fat| fat.high - fat.likely;
    let old = photos
        .iter()
        .flat_map(|photo| [range(photo.old), range(photo.again)]);
    let new = photos.iter().map(|photo| range(photo.new));
    let (old, new) = (mean(old.collect()), mean(new.collect()));
    println!("mean of upper minus likely {old:.1} -> {new:.1} g");
}

#[tokio::test]
#[ignore = "asks the real model, only for choosing the prompt"]
async fn comparison() {
    const PROMPTS: [HiddenFat; 3] = [HiddenFat::InItems, HiddenFat::Marked, HiddenFat::InItems];
    let folder = std::env::var_os("FOOD_COMPARE_PHOTOS").expect("FOOD_COMPARE_PHOTOS");
    let precise = std::env::var("FOOD_COMPARE_PRECISE").is_ok_and(|value| value == "1");
    let settings = Config::from_env().expect("the settings").analysis;
    let claude = Claude::new(settings.expect("FOOD_ANTHROPIC_API_KEY")).expect("a client");
    let photos = photos(Path::new(&folder));
    println!("{} photos, at most {MAX_PHOTOS} are used", photos.len());
    let (mut old_tokens, mut new_tokens) = (Tokens::default(), Tokens::default());
    let mut compared = Vec::new();
    let (mut failed, mut split) = (0, 0);
    for photo in photos.iter().take(MAX_PHOTOS) {
        println!("{}", photo.file_name().unwrap_or_default().display());
        let mut fats = Vec::new();
        for hidden in PROMPTS {
            let tokens = match hidden {
                HiddenFat::InItems => &mut old_tokens,
                _ => &mut new_tokens,
            };
            if let Some(meal) = ask(&claude, request(photo, precise), hidden, tokens).await {
                show(hidden, &meal);
                fats.push(fat(&meal));
                split += u32::from(meal.added_fat.is_some());
            }
        }
        match fats[..] {
            [old, new, again] => compared.push(Triple { old, again, new }),
            _ => failed += 1,
        }
    }
    println!(
        "\n{} photos compared, {failed} failed, {split} with added fat",
        compared.len()
    );
    print_differences(&compared);
    print_ranges(&compared);
    for (what, is_kept) in conditions(&compared) {
        println!("{}  {what}", if is_kept { "ok " } else { "BAD" });
    }
    for (name, tokens) in [("old, twice", old_tokens), ("new", new_tokens)] {
        let Tokens { input, output } = tokens;
        println!("{name}: {input} input and {output} output tokens");
    }
}

#[test]
fn conditions_of_a_new_prompt() {
    let photo = |old: (f64, f64), again: (f64, f64), new: (f64, f64)| {
        let fat = |(likely, high)| Fat { likely, high };
        Triple {
            old: fat(old),
            again: fat(again),
            new: fat(new),
        }
    };
    let kept = |photos: &[Triple]| conditions(photos).map(|(_, is_kept)| is_kept);
    // Between two answers that differ a lot.
    let same = photo((8.0, 10.0), (12.0, 30.0), (10.9, 18.1));
    let less = photo((30.0, 40.0), (30.0, 40.0), (20.0, 25.0));
    assert_eq!(kept(&[same]), [true; 2]);
    assert_eq!(kept(&[less]), [false; 2]);
    let differences = Differences::new([3.0, -1.0, -2.0, 10.0].into_iter());
    assert_eq!((differences.median, differences.mean), (1.0, 4.0));
}
