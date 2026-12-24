//! The prompt of a meal beside the released one, on the same photos. The model
//! says something else every time, so the released one is asked twice: only
//! what differs more than that is a change. It asks the real model, three
//! times a photo, which costs money, so it runs only on purpose:
//!
//!     FOOD_COMPARE_PHOTOS=folder cargo test --lib comparison::comparison -- \
//!         --ignored --nocapture
//!
//! The folder has photos as the app sends them, `*.jpg` of at most 1600 px
//! and 600 kB, and maybe a note for `soup.jpg` in `soup.txt`. The key, the
//! models and the address come from the environment as for the server;
//! `FOOD_COMPARE_PRECISE=1` asks the stronger model. The key is never printed.
//!
//! `released` has the prompt that people use. A test holds the present one to
//! it, so that no change of the estimates comes unnoticed. After a comparison
//! where all conditions hold, `comparison::release -- --ignored` writes the
//! present one there.

use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};

use super::{Claude, Instructions, answer, output};
use crate::config::Config;
use crate::estimate::{Estimate, MealEstimate, Request, Task};
use crate::nutrition::total;
use crate::photo::without_metadata;
use serde_json::Value;

/// So that a wrong folder does not cost much.
const MAX_PHOTOS: usize = 25;
/// What the new prompt may do, written down before it was measured. A median of
/// all photos is not among them: it moved by 10 g between two runs of the same
/// prompt.
const MAX_SHIFT_GRAMS: f64 = 2.0;
const MAX_MORE_NOISE_GRAMS: f64 = 1.5;
const MAX_CHANGE: f64 = 0.1;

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
        precise,
        photos: vec![bytes],
        note: note.trim().to_owned(),
        ..meal()
    }
}

async fn ask(
    claude: &Claude,
    request: Request,
    (name, told): (&str, &Instructions),
    tokens: &mut Tokens,
) -> Option<MealEstimate> {
    let message = claude.ask(request, told.clone()).await;
    let message = message.inspect_err(|failure| println!("  {name}: {failure:?}"));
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
            println!("  {name}: {other:?}");
            None
        }
    }
}

fn fat(meal: &MealEstimate) -> Fat {
    let all = total(&meal.items);
    Fat {
        likely: all.fat,
        high: all.fat_high,
    }
}

fn show(name: &str, meal: &MealEstimate) {
    let all = fat(meal);
    println!(
        "  {name}: {:.1} to {:.1} g, {}, {:?}",
        all.likely, all.high, meal.title, meal.confidence
    );
    for item in &meal.items {
        let values = item.values;
        println!(
            "    {:5.0} g  {:5.1} to {:5.1}  {}",
            item.grams, values.fat, values.fat_high, item.name
        );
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

impl Triple {
    /// The old prompt against itself.
    fn noise(photos: &[Self], of: fn(&Fat) -> f64) -> Differences {
        Differences::new(photos.iter().map(|photo| of(&photo.again) - of(&photo.old)))
    }

    /// The new prompt against each of the old answers, so that both have the
    /// same noise.
    fn change(photos: &[Self], of: fn(&Fat) -> f64) -> Differences {
        Differences::new(photos.iter().flat_map(|photo| {
            let new = of(&photo.new);
            [new - of(&photo.old), new - of(&photo.again)]
        }))
    }

    /// Of all photos, by the old prompt and by the new one.
    fn sums(photos: &[Self], of: fn(&Fat) -> f64) -> (f64, f64) {
        let old = photos.iter().map(|photo| of(&photo.old) + of(&photo.again));
        let new = photos.iter().map(|photo| of(&photo.new));
        (old.sum::<f64>() / 2.0, new.sum())
    }
}

/// What the new prompt must keep, and whether it does.
fn conditions(photos: &[Triple]) -> [(String, bool); 4] {
    let likely: fn(&Fat) -> f64 = |fat| fat.likely;
    let (noise, change) = (
        Triple::noise(photos, likely),
        Triple::change(photos, likely),
    );
    let (old_high, new_high) = Triple::sums(photos, |fat| fat.high);
    // The upper estimate protects the user, so the range must not get
    // narrower.
    let (old_range, new_range) = Triple::sums(photos, |fat| fat.high - fat.likely);
    let count = photos.len() as f64;
    [
        (
            format!("likely fat moved by {:+.1} g in the median", change.median),
            change.median.abs() <= MAX_SHIFT_GRAMS,
        ),
        (
            format!(
                "likely fat differs by {:.1} g in the mean, the old prompt from itself by {:.1} g",
                change.mean, noise.mean
            ),
            change.mean <= noise.mean + MAX_MORE_NOISE_GRAMS,
        ),
        (
            format!("sum of the upper estimates {old_high:.1} -> {new_high:.1} g"),
            (new_high - old_high).abs() <= old_high * MAX_CHANGE,
        ),
        (
            format!(
                "mean of upper minus likely {:.1} -> {:.1} g",
                old_range / count,
                new_range / count
            ),
            new_range >= old_range * (1.0 - MAX_CHANGE),
        ),
    ]
}

/// The noise and the change, for the likely fat and for the upper estimate.
fn print_differences(photos: &[Triple]) {
    type Number = fn(&Fat) -> f64;
    let numbers: [(&str, Number); 2] = [("likely", |fat| fat.likely), ("upper", |fat| fat.high)];
    for (name, of) in numbers {
        println!("{name}: old - old  {}", Triple::noise(photos, of));
        println!("{name}: new - old  {}", Triple::change(photos, of));
    }
}

/// The folder with the released prompt.
const RELEASED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/claude/released");

/// With the diet it is the longest: it has all the rest in it.
fn meal() -> Request {
    Request {
        task: Task::Meal,
        precise: false,
        photos: Vec::new(),
        note: String::new(),
        hand_cm: None,
        diet: true,
        answered: None,
        amendment: None,
    }
}

fn released() -> Instructions {
    let schema: Value = serde_json::from_str(include_str!("released/meal.json")).expect("JSON");
    let system = include_str!("released/meal.txt");
    let system = system.strip_suffix('\n').expect("whole lines");
    Instructions {
        system: system.to_owned(),
        schema,
    }
}

#[test]
fn the_prompt_of_a_meal_is_the_released_one() {
    let (now, released) = (Instructions::of(&meal()), released());
    let how = "compare the prompts first, see the top of comparison.rs";
    assert_eq!(now.system, released.system, "{how}");
    // As text: the model writes the fields in the order of the schema.
    let (now, released) = (now.schema.to_string(), released.schema.to_string());
    assert_eq!(now, released, "{how}");
}

#[test]
#[ignore = "only after a comparison where all conditions hold"]
fn release() {
    let Instructions { system, schema } = Instructions::of(&meal());
    let folder = Path::new(RELEASED);
    std::fs::write(folder.join("meal.txt"), system + "\n").expect("the prompt");
    std::fs::write(folder.join("meal.json"), format!("{schema:#}\n")).expect("the schema");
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
    let mut compared = Vec::new();
    let mut failed = 0;
    let (old, new) = (released(), Instructions::of(&meal()));
    for photo in photos.iter().take(MAX_PHOTOS) {
        println!("{}", photo.file_name().unwrap_or_default().display());
        let mut fats = Vec::new();
        for (name, told) in [("old", &old), ("new", &new), ("old", &old)] {
            let tokens = match name {
                "old" => &mut old_tokens,
                _ => &mut new_tokens,
            };
            let request = request(photo, precise);
            if let Some(meal) = ask(&claude, request, (name, told), tokens).await {
                show(name, &meal);
                fats.push(fat(&meal));
            }
        }
        match fats[..] {
            [old, new, again] => compared.push(Triple { old, again, new }),
            _ => failed += 1,
        }
    }
    println!("\n{} photos compared, {failed} failed", compared.len());
    assert!(!compared.is_empty(), "nothing to judge by");
    print_differences(&compared);
    let conditions = conditions(&compared);
    for (what, is_kept) in &conditions {
        println!("{}  {what}", if *is_kept { "ok " } else { "BAD" });
    }
    let all = conditions.iter().all(|(_, is_kept)| *is_kept);
    println!("the new prompt {}", if all { "PASSED" } else { "FAILED" });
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
    let same = || photo((8.0, 10.0), (12.0, 30.0), (10.9, 20.9));
    assert_eq!(kept(&[same()]), [true; 4]);
    let less = photo((30.0, 40.0), (30.0, 40.0), (20.0, 25.0));
    assert_eq!(kept(&[less]), [false; 4]);
    // All of it up or down is a change, up and down is noise of the new one.
    let moved = photo((30.0, 40.0), (33.0, 43.0), (34.0, 44.0));
    assert_eq!(kept(&[moved]), [false, true, true, true]);
    let up = photo((30.0, 40.0), (30.0, 40.0), (36.0, 46.0));
    let down = photo((30.0, 40.0), (30.0, 40.0), (24.0, 34.0));
    assert_eq!(kept(&[up, down]), [true, false, true, true]);
    // A higher sum is a change too, and a narrower range alone is enough.
    let higher = photo((10.0, 20.0), (10.0, 20.0), (10.0, 23.0));
    assert_eq!(kept(&[higher]), [true, true, false, true]);
    let narrower = photo((30.0, 40.0), (30.0, 40.0), (31.0, 39.0));
    assert_eq!(kept(&[narrower]), [true, true, true, false]);
    let differences = Differences::new([3.0, -1.0, -2.0, 10.0].into_iter());
    assert_eq!((differences.median, differences.mean), (1.0, 4.0));
}
