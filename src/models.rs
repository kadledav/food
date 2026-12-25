//! Which model does what and with how much effort. An administrator chooses
//! that for each account; this is the only place that decides by it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::Analysis;
use crate::error::AppError;
use crate::estimate::Task;
use crate::price::{MicroDollars, Tokens, price};

/// Models that an administrator may choose, a few on purpose: all take each `Effort`, a schema of
/// the answer and, unless it is a Haiku, a fallback for declined requests. One
/// without a price is not offered either, see `is_offered`.
const KNOWN: [&str; 3] = ["claude-haiku-5-5", "claude-sonnet-5-6", "claude-opus-5-6"];

/// All kinds of work.
const TASKS: [Task; 4] = [Task::Meal, Task::Label, Task::Dishes, Task::Recipe];

/// The models know higher ones too. With those the thinking alone may take more
/// than the server waits for, and what comes too late is paid all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effort {
    Low,
    Medium,
    High,
}

pub const EFFORTS: [Effort; 3] = [Effort::Low, Effort::Medium, Effort::High];

impl Effort {
    /// About as many as a photo of a usual meal needs, with the thinking: the
    /// only place that says what an analysis is expected to cost.
    fn usual_tokens(self) -> Tokens {
        let output = match self {
            // Measured with Sonnet 5.6.
            Self::Low => 440,
            // Measured with Haiku 5.5.
            Self::Medium => 540,
            // Never measured, only an estimate.
            Self::High => 900,
        };
        Tokens {
            input: 3_300,
            cache_written: 0,
            cache_read: 0,
            output,
        }
    }
}

/// Who works on a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Worker {
    pub model: String,
    pub effort: Effort,
}

impl Worker {
    /// What a photo of a usual meal costs. `None` when nobody knows.
    pub fn usual_price(&self) -> Option<MicroDollars> {
        price(&self.model, self.effort.usual_tokens())
    }

    /// `None` when it need not be any better than the other one.
    fn more_than(&self, other: &Self) -> Option<More> {
        if self.model == other.model {
            (self.effort > other.effort).then_some(More::Effort)
        } else {
            is_stronger(&self.model, &other.model).then_some(More::Model)
        }
    }
}

/// One for each kind of work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub meal: Worker,
    pub label: Worker,
    pub dishes: Worker,
    pub recipe: Worker,
    /// Whatever is asked for more precisely.
    pub precise: Worker,
}

/// What an account has set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "preset", rename_all = "snake_case")]
pub enum Setting {
    /// The usual model for everything.
    Cheapest,
    /// The usual model, and another one when asked for more precisely.
    #[default]
    Cheap,
    Own(Box<Own>),
}

impl Setting {
    /// The setting as it was stored, unless something in it is not offered any
    /// more: then nothing.
    pub fn stored(text: &str) -> Option<Self> {
        let setting: Self = serde_json::from_str(text).ok()?;
        setting.is_offered().then_some(setting)
    }

    fn is_offered(&self) -> bool {
        match self {
            Self::Cheapest | Self::Cheap => true,
            Self::Own(own) => {
                let Own {
                    meal,
                    label,
                    dishes,
                    recipe,
                    precise,
                } = own.as_ref();
                let all = [meal, label, dishes, recipe, precise];
                all.into_iter().all(|worker| is_offered(&worker.model))
            }
        }
    }

    pub fn check(&self) -> Result<(), AppError> {
        if self.is_offered() {
            Ok(())
        } else {
            Err(AppError::invalid("Tenhle model aplikace nenabízí."))
        }
    }

    /// The name alone.
    pub fn preset(&self) -> Preset {
        match self {
            Self::Cheapest => Preset::Cheapest,
            Self::Cheap => Preset::Cheap,
            Self::Own(_) => Preset::Own,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    Cheapest,
    Cheap,
    Own,
}

/// What a usual meal costs with each effort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Costs {
    low: MicroDollars,
    medium: MicroDollars,
    high: MicroDollars,
}

impl Costs {
    fn of(model: &str) -> Option<Self> {
        let cost = |effort: Effort| price(model, effort.usual_tokens());
        Some(Self {
            low: cost(Effort::Low)?,
            medium: cost(Effort::Medium)?,
            high: cost(Effort::High)?,
        })
    }
}

fn is_offered(model: &str) -> bool {
    KNOWN.contains(&model) && Costs::of(model).is_some()
}

/// Models to choose from, with what a usual meal costs with each.
pub fn offered() -> impl Iterator<Item = (&'static str, Costs)> {
    KNOWN
        .into_iter()
        .filter_map(|model| Some((model, Costs::of(model)?)))
}

/// What makes one worker more thorough than another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum More {
    /// A stronger model.
    Model,
    /// The same model with more effort.
    Effort,
}

/// What an account may expect of its analyses, without saying who does them.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Expected {
    /// The kinds of work for which "more precisely" means more. Elsewhere
    /// whoever asks should not be promised a better answer.
    thorough: BTreeMap<Task, More>,
    costs: ExpectedCosts,
}

/// Of a photo of a usual meal for each kind of work; `None` when nobody knows.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
struct ExpectedCosts {
    meal: Option<MicroDollars>,
    label: Option<MicroDollars>,
    dishes: Option<MicroDollars>,
    recipe: Option<MicroDollars>,
    precise: Option<MicroDollars>,
}

/// The models from the settings of the server, on which the presets stand.
#[derive(Debug, Clone)]
pub struct Presets {
    usual: String,
    precise: String,
}

impl From<&Analysis> for Presets {
    fn from(settings: &Analysis) -> Self {
        Self {
            usual: settings.model.clone(),
            precise: settings.precise_model.clone(),
        }
    }
}

impl Presets {
    /// Needs more thought to judge portions well.
    pub fn usual(&self) -> Worker {
        Worker {
            model: self.usual.clone(),
            effort: Effort::Medium,
        }
    }

    pub fn precise(&self) -> Worker {
        Worker {
            model: self.precise.clone(),
            effort: Effort::Low,
        }
    }

    pub fn worker(&self, setting: &Setting, task: Task, precise: bool) -> Worker {
        match setting {
            Setting::Cheap if precise => self.precise(),
            Setting::Cheap | Setting::Cheapest => self.usual(),
            Setting::Own(own) if precise => own.precise.clone(),
            Setting::Own(own) => match task {
                Task::Meal => own.meal.clone(),
                Task::Label => own.label.clone(),
                Task::Dishes => own.dishes.clone(),
                Task::Recipe => own.recipe.clone(),
            },
        }
    }

    pub fn expected(&self, setting: &Setting) -> Expected {
        let cost = |task: Task| self.worker(setting, task, false).usual_price();
        let more = |task: Task| {
            let usual = self.worker(setting, task, false);
            Some((task, self.worker(setting, task, true).more_than(&usual)?))
        };
        Expected {
            thorough: TASKS.into_iter().filter_map(more).collect(),
            costs: ExpectedCosts {
                meal: cost(Task::Meal),
                label: cost(Task::Label),
                dishes: cost(Task::Dishes),
                recipe: cost(Task::Recipe),
                precise: self.worker(setting, Task::Meal, true).usual_price(),
            },
        }
    }
}

/// By the names: of a higher family, and of no older generation. When in doubt
/// it is not.
fn is_stronger(model: &str, other: &str) -> bool {
    const FAMILIES: [&str; 5] = ["haiku", "sonnet", "opus", "fable", "mythos"];
    let read = |model: &str| {
        let (family, version) = model.strip_prefix("claude-")?.split_once('-')?;
        let generation: u32 = version.split('-').next()?.parse().ok()?;
        let family = FAMILIES.iter().position(|one| *one == family)?;
        Some((family, generation))
    };
    read(model)
        .zip(read(other))
        .is_some_and(|(one, other)| one.0 > other.0 && one.1 >= other.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_known_models_have_a_price() {
        let offered: Vec<_> = offered().collect();
        assert_eq!(
            offered.iter().map(|(model, _)| *model).collect::<Vec<_>>(),
            KNOWN
        );
        let costs = |low, medium, high| Costs { low, medium, high };
        // Measured are a Haiku with medium effort, 0.06 of a cent, and a Sonnet
        // with a low one, 1.1 cents.
        assert_eq!(offered[0].1, costs(550, 600, 780));
        assert_eq!(offered[1].1, costs(11_000, 12_000, 15_600));
        assert_eq!(offered[2].1, costs(22_000, 24_000, 31_200));
    }

    #[test]
    fn more_is_promised_only_where_there_is_more() {
        let presets = |usual: &str, precise: &str| Presets {
            usual: usual.to_owned(),
            precise: precise.to_owned(),
        };
        let haiku = presets("claude-haiku-5-5", "claude-sonnet-5-6");
        let of = |presets: &Presets, setting: &Setting| presets.expected(setting).thorough;
        let none = BTreeMap::new();
        let all = BTreeMap::from(TASKS.map(|task| (task, More::Model)));
        assert_eq!(of(&haiku, &Setting::Cheap), all);
        assert_eq!(of(&haiku, &Setting::Cheapest), none);
        // The same model with less effort, a weaker one, one of long ago, and
        // one that nobody knows.
        for (usual, precise) in [
            ("claude-sonnet-5-6", "claude-sonnet-5-6"),
            ("claude-sonnet-5-6", "claude-haiku-5-5"),
            ("claude-sonnet-5-6", "claude-opus-4-8"),
            ("claude-haiku-5-5", "my-model"),
        ] {
            let presets = presets(usual, precise);
            assert_eq!(of(&presets, &Setting::Cheap), none, "{precise}");
        }
        let worker = |model: &str, effort| Worker {
            model: model.to_owned(),
            effort,
        };
        let own = Setting::Own(Box::new(Own {
            meal: worker("claude-sonnet-5-6", Effort::Low),
            label: worker("claude-sonnet-5-6", Effort::High),
            dishes: worker("claude-opus-5-6", Effort::Low),
            recipe: worker("claude-haiku-5-5", Effort::High),
            precise: worker("claude-sonnet-5-6", Effort::Medium),
        }));
        let more = [(Task::Meal, More::Effort), (Task::Recipe, More::Model)];
        assert_eq!(of(&haiku, &own), BTreeMap::from(more));
    }

    #[test]
    fn costs_are_those_of_the_models_of_the_account() {
        let presets = |usual: &str| Presets {
            usual: usual.to_owned(),
            precise: "claude-sonnet-5-6".to_owned(),
        };
        let costs = |usual: &str, setting: &Setting| {
            let costs = presets(usual).expected(setting).costs;
            (costs.meal, costs.recipe, costs.precise)
        };
        let haiku = "claude-haiku-5-5";
        assert_eq!(
            costs(haiku, &Setting::Cheap),
            (Some(600), Some(600), Some(11_000))
        );
        assert_eq!(
            costs(haiku, &Setting::Cheapest),
            (Some(600), Some(600), Some(600))
        );
        // Nobody knows the price of a model that only the server has set.
        assert_eq!(
            costs("claude-new-9", &Setting::Cheap),
            (None, None, Some(11_000))
        );
    }

    #[test]
    fn what_is_not_offered_any_more_is_no_setting() {
        let own = |model: &str, effort: &str| {
            let worker = format!(r#"{{"model":"claude-haiku-5-5","effort":"{effort}"}}"#);
            format!(
                r#"{{"preset":"own","meal":{worker},"label":{worker},"dishes":{worker},
                    "recipe":{worker},"precise":{{"model":"{model}","effort":"low"}}}}"#
            )
        };
        let good = Setting::stored(&own("claude-opus-5-6", "high"));
        assert_eq!(good.map(|good| good.preset()), Some(Preset::Own));
        for bad in [
            own("claude-gone-1", "low"),
            // Has a price, but takes no effort.
            own("claude-haiku-4-5", "low"),
            own("claude-opus-5-6", "max"),
            r#"{"preset":"dear"}"#.to_owned(),
            "nothing".to_owned(),
        ] {
            assert_eq!(Setting::stored(&bad), None, "{bad}");
        }
    }
}
