//! What the model is asked and what it may answer. The words shared by the
//! store, the worker and the client of the API.

use serde::{Deserialize, Serialize};

use crate::models::Setting;
use crate::nutrition::{Flags, Item, Values};
use crate::price::Paid;
use crate::product::Product;
use crate::unknown::Unknown;

pub const MAX_DISHES: usize = 20;
pub const MAX_TITLE_CHARS: usize = 100;
pub const MAX_NOTE_CHARS: usize = 500;
/// The text of a recipe with how it is cooked.
pub const MAX_RECIPE_CHARS: usize = 3000;
pub const MAX_ANSWER_CHARS: usize = 100;
pub const MAX_CORRECTION_CHARS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    /// One meal that somebody eats.
    Meal,
    /// Dishes to choose from, perhaps a whole menu.
    Dishes,
    /// What is cooked at once for more portions.
    Recipe,
    /// Only the table of values on a package.
    Label,
}

/// Of one meal. More of them would need too much memory at once.
pub const MAX_PHOTOS: usize = 4;

impl Task {
    /// How many photos show one thing. Only a meal is worth more of them.
    pub fn most_photos(self) -> usize {
        match self {
            Self::Meal => MAX_PHOTOS,
            Self::Dishes | Self::Recipe | Self::Label => 1,
        }
    }
}

/// Everything that is sent, and nothing else about the user.
#[derive(Debug)]
pub struct Request {
    pub task: Task,
    /// Asked for once more, more precisely.
    pub precise: bool,
    /// Which models work for this account.
    pub models: Setting,
    /// All of one meal.
    pub photos: Vec<Vec<u8>>,
    pub note: String,
    pub hand_cm: Option<f64>,
    /// Are the flags for the diet wanted?
    pub diet: bool,
    pub answered: Option<Answered>,
    /// With it nothing is estimated anew: neither a photo nor a note is sent.
    pub amendment: Option<Amendment>,
}

/// What is wrong with a meal, in the user's words, and the meal as it is.
#[derive(Debug, Clone)]
pub struct Amendment {
    pub sentence: String,
    pub title: String,
    pub items: Vec<Item>,
    pub flags: Option<Flags>,
}

/// The question of an earlier estimate and what the user said to it.
#[derive(Debug, Clone)]
pub struct Answered {
    pub question: String,
    pub answer: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Estimate {
    Meal(MealEstimate),
    Dishes(Vec<DishEstimate>),
    Recipe(RecipeEstimate),
    Label(Product),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MealEstimate {
    pub title: String,
    pub items: Vec<Item>,
    /// Asked for only with the diet.
    pub flags: Option<Flags>,
    pub confidence: Confidence,
    pub question: Option<Question>,
    pub label: Option<Label>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DishEstimate {
    pub title: String,
    pub items: Vec<Item>,
    /// Asked for only with the diet.
    pub flags: Option<Flags>,
    /// How to make the dish suit better.
    pub tip: Option<String>,
    /// The values are only usual for a dish of this name.
    pub typical: bool,
}

/// All that goes into the pot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeEstimate {
    pub title: String,
    pub items: Vec<Item>,
    /// Asked for only with the diet.
    pub flags: Option<Flags>,
    /// Ingredients without usable values.
    pub unknown: Unknown,
    /// Only when the recipe says for how many it is.
    pub portions: Option<u32>,
    /// Only when the recipe says what the finished food weighs.
    pub cooked_grams: Option<f64>,
    pub confidence: Confidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub text: String,
    pub options: Vec<String>,
}

/// A product read from its package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub name: String,
    /// In 100 g.
    pub per_100: Values,
}

/// What came of one request to the model.
#[derive(Debug)]
pub struct Reply {
    pub outcome: Result<Estimate, Failure>,
    /// `None` without an answer: then nobody knows of any price.
    pub paid: Option<Paid>,
}

/// Why there is no estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    /// The app has no key to the API.
    Disabled,
    DailyLimit,
    /// An administrator lets the account ask nothing at all.
    NotAllowed,
    /// The server stopped during the call, which may have been paid for.
    Interrupted,
    BadKey,
    /// Whoever runs the app has spent what they allow the API for a month.
    SpendingLimit,
    Busy,
    Unavailable,
    Timeout,
    /// The app asks wrongly, for example for a model that does not exist.
    Misconfigured,
    /// The photo is not acceptable.
    BadRequest,
    Refused,
    TooLong,
    Unusable,
    NoFood,
    /// There is no table of values, or it cannot be read.
    NoLabel,
}

impl Failure {
    pub fn message(self) -> &'static str {
        match self {
            Self::Disabled => "Rozbor není zapnutý, na serveru chybí klíč k API.",
            Self::DailyLimit => {
                "Dnešní počet rozborů je vyčerpaný. Jídlo zůstane uložené, rozbor zkus zítra."
            }
            Self::NotAllowed => {
                "Rozbory má tvůj účet vypnuté, zapnout je může správce. Jídlo zůstane uložené, hodnoty doplň ručně."
            }
            Self::Interrupted => "Rozbor přerušil restart serveru. Spusť ho znovu.",
            Self::BadKey => "Klíč k API neplatí nebo na účtu došel kredit. Řekni to správci.",
            Self::SpendingLimit => {
                "Rozbory teď nejdou, jejich měsíční limit útraty je vyčerpaný. Co je zapsané, zůstane. Zkus to později, nebo jídlo zapiš ručně."
            }
            Self::Busy => "Claude je teď přetížený. Zkus to za chvíli.",
            Self::Unavailable => "Claude teď neodpovídá. Zkus to za chvíli.",
            Self::Timeout => "Rozbor trval moc dlouho. Zkus to znovu.",
            Self::Misconfigured => {
                "Rozbor je na serveru špatně nastavený, jiná fotka nepomůže. Řekni to správci."
            }
            Self::BadRequest => "Claude tuhle fotku nepřijal. Zkus jinou nebo jídlo popiš.",
            Self::Refused => "Claude tohle odmítl rozebrat. Zkus jinou fotku nebo popis.",
            Self::TooLong => "Odpověď byla moc dlouhá. Zkus vyfotit menší část.",
            Self::Unusable => "Rozbor vrátil nesmyslné hodnoty. Zkus ho znovu.",
            Self::NoFood => "Žádné jídlo jsem nenašel. Zkus jinou fotku nebo přidej popis.",
            Self::NoLabel => {
                "Tabulku hodnot jsem na fotce nepřečetl. Vyfoť ji zblízka a rovně, nebo hodnoty opiš."
            }
        }
    }

    /// For a correction by a sentence, which has no photo and loses nothing.
    pub fn message_of_correction(self) -> &'static str {
        match self {
            Self::BadRequest
            | Self::Refused
            | Self::TooLong
            | Self::Unusable
            | Self::NoFood
            | Self::NoLabel => {
                "Podle téhle věty to opravit nešlo, hodnoty zůstaly, jak byly. Napiš ji jinak."
            }
            Self::Interrupted => "Opravu přerušil restart serveru. Pošli ji znovu.",
            Self::Timeout => "Oprava trvala moc dlouho, hodnoty zůstaly, jak byly. Zkus to znovu.",
            Self::DailyLimit => {
                "Dnešní počet rozborů je vyčerpaný, hodnoty zůstaly, jak byly. Opravu zkus zítra."
            }
            Self::NotAllowed => {
                "Rozbory má tvůj účet vypnuté, zapnout je může správce. Hodnoty zůstaly, jak byly, změnit je můžeš ručně."
            }
            Self::SpendingLimit => {
                "Rozbory teď nejdou, jejich měsíční limit útraty je vyčerpaný. Hodnoty zůstaly, jak byly. Zkus to později, nebo je změň ručně."
            }
            Self::Misconfigured => {
                "Rozbor je na serveru špatně nastavený, hodnoty zůstaly, jak byly. Řekni to správci."
            }
            // These say nothing of a photo or of what is written.
            Self::Disabled | Self::BadKey | Self::Busy | Self::Unavailable => self.message(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_correction_is_not_told_as_a_meal_without_values() {
        for failure in [
            Failure::Disabled,
            Failure::DailyLimit,
            Failure::NotAllowed,
            Failure::Interrupted,
            Failure::BadKey,
            Failure::SpendingLimit,
            Failure::Busy,
            Failure::Unavailable,
            Failure::Timeout,
            Failure::Misconfigured,
            Failure::BadRequest,
            Failure::Refused,
            Failure::TooLong,
            Failure::Unusable,
            Failure::NoFood,
            Failure::NoLabel,
        ] {
            let said = failure.message_of_correction().to_lowercase();
            // It has no photo, and its meal has values already.
            for wrong in ["fot", "jídlo", "doplň", "zapiš"] {
                assert!(!said.contains(wrong), "{failure:?}: {said}");
            }
        }
    }
}
