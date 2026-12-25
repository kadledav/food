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

/// About as many as a photo of a usual meal needs, with the thinking.
const USUAL: Tokens = Tokens {
    input: 3_300,
    cache_written: 0,
    cache_read: 0,
    output: 700,
};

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

/// Who works on a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Worker {
    pub model: String,
    pub effort: Effort,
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

fn is_offered(model: &str) -> bool {
    KNOWN.contains(&model) && usual_price(model).is_some()
}

/// Models to choose from, with what a usual meal costs with each.
pub fn offered() -> impl Iterator<Item = (&'static str, MicroDollars)> {
    KNOWN
        .into_iter()
        .filter_map(|model| Some((model, usual_price(model)?)))
}

/// What a photo of a usual meal costs. `None` when nobody knows.
pub fn usual_price(model: &str) -> Option<MicroDollars> {
    price(model, USUAL)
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

    /// The kinds of work for which "more precisely" means more: a stronger
    /// model, or the same one with more effort. Elsewhere whoever asks should
    /// not be promised a better answer.
    pub fn thorough(&self, setting: &Setting) -> Vec<Task> {
        let is_more = |task: &Task| {
            let usual = self.worker(setting, *task, false);
            let precise = self.worker(setting, *task, true);
            if precise.model == usual.model {
                precise.effort > usual.effort
            } else {
                is_stronger(&precise.model, &usual.model)
            }
        };
        TASKS.into_iter().filter(is_more).collect()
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
            offered,
            [
                ("claude-haiku-5-5", 680),
                ("claude-sonnet-5-6", 13_600),
                ("claude-opus-5-6", 27_200)
            ]
        );
    }

    #[test]
    fn more_is_promised_only_where_there_is_more() {
        let presets = |usual: &str, precise: &str| Presets {
            usual: usual.to_owned(),
            precise: precise.to_owned(),
        };
        let haiku = presets("claude-haiku-5-5", "claude-sonnet-5-6");
        assert_eq!(haiku.thorough(&Setting::Cheap), TASKS);
        assert_eq!(haiku.thorough(&Setting::Cheapest), []);
        // The same model with less effort, a weaker one, one of long ago, and
        // one that nobody knows.
        for (usual, precise) in [
            ("claude-sonnet-5-6", "claude-sonnet-5-6"),
            ("claude-sonnet-5-6", "claude-haiku-5-5"),
            ("claude-sonnet-5-6", "claude-opus-4-8"),
            ("claude-haiku-5-5", "my-model"),
        ] {
            let presets = presets(usual, precise);
            assert_eq!(presets.thorough(&Setting::Cheap), [], "{precise}");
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
        assert_eq!(haiku.thorough(&own), [Task::Meal, Task::Recipe]);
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
