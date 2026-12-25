//! Which model does what and with how much effort. An administrator chooses
//! that for each account; this is the only place that decides by it.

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

/// What an account may expect of its analyses, without saying who does them.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Expected {
    /// The kinds of work that are done just the same when asked for more
    /// precisely: whoever asks should not be promised more.
    same_again: Vec<Task>,
    /// Does another and dearer model look at a meal then?
    stronger_again: bool,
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
        let is_same =
            |task: &Task| self.worker(setting, *task, true) == self.worker(setting, *task, false);
        let cost = |task: Task| self.worker(setting, task, false).usual_price();
        let meal = self.worker(setting, Task::Meal, false);
        let precise = self.worker(setting, Task::Meal, true);
        let costs = ExpectedCosts {
            meal: meal.usual_price(),
            label: cost(Task::Label),
            dishes: cost(Task::Dishes),
            recipe: cost(Task::Recipe),
            precise: precise.usual_price(),
        };
        let is_dearer = |(precise, meal)| precise > meal;
        let stronger_again =
            precise.model != meal.model && costs.precise.zip(costs.meal).is_some_and(is_dearer);
        Expected {
            same_again: TASKS.into_iter().filter(is_same).collect(),
            stronger_again,
            costs,
        }
    }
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
    fn it_is_known_where_more_precisely_means_the_same() {
        let presets = Presets {
            usual: "claude-haiku-5-5".to_owned(),
            precise: "claude-sonnet-5-6".to_owned(),
        };
        let cheap = presets.expected(&Setting::Cheap);
        assert_eq!(cheap.same_again, []);
        assert!(cheap.stronger_again);
        assert_eq!(
            (cheap.costs.meal, cheap.costs.recipe, cheap.costs.precise),
            (Some(600), Some(600), Some(11_000))
        );
        let cheapest = presets.expected(&Setting::Cheapest);
        assert_eq!(cheapest.same_again, TASKS);
        assert!(!cheapest.stronger_again);
        assert_eq!(cheapest.costs.precise, Some(600));
        // The same model with another effort is not the same.
        let mut own = Own {
            meal: presets.usual(),
            label: presets.precise(),
            dishes: presets.usual(),
            recipe: presets.usual(),
            precise: presets.usual(),
        };
        own.recipe.effort = Effort::Low;
        let expected = |own: &Own| presets.expected(&Setting::Own(Box::new(own.clone())));
        assert_eq!(expected(&own).same_again, [Task::Meal, Task::Dishes]);
        assert_eq!(expected(&own).costs.label, Some(11_000));
        // More thinking of the same one is no stronger model, nor is a cheaper one.
        own.precise.effort = Effort::High;
        assert!(!expected(&own).stronger_again);
        own.meal = presets.precise();
        assert!(!expected(&own).stronger_again);
        // Nobody knows the price of a model that only the server has set.
        let presets = Presets {
            usual: "claude-new-9".to_owned(),
            precise: "claude-sonnet-5-6".to_owned(),
        };
        let unknown = presets.expected(&Setting::Cheapest);
        assert_eq!((unknown.costs.meal, unknown.costs.precise), (None, None));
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
