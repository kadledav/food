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

// What is true whatever was asked for.
pub const DISABLED: &str = "Rozbor není zapnutý, na serveru chybí klíč k API.";
const BAD_KEY: &str = "Klíč k API neplatí nebo na účtu došel kredit. Řekni to správci.";
const BUSY: &str = "Claude je teď přetížený. Zkus to za chvíli.";
const UNAVAILABLE: &str = "Claude teď neodpovídá. Zkus to za chvíli.";
const MISCONFIGURED: &str =
    "Rozbor je na serveru špatně nastavený, nový pokus nepomůže. Řekni to správci.";

/// Each kind of work has a sentence of its own for each reason, or one of those
/// above, and no arm for the rest: what becomes of a meal is not true of a
/// question. A kind never fails for some of the reasons, those stand with a
/// similar one. The sentences may be read on another day too.
impl Failure {
    pub fn message(self, task: Task) -> &'static str {
        match task {
            Task::Meal => self.of_meal(),
            Task::Dishes => self.of_question(),
            Task::Recipe => self.of_recipe(),
            Task::Label => self.of_table(),
        }
    }

    /// The meal is written also without its values.
    fn of_meal(self) -> &'static str {
        match self {
            Self::Disabled => DISABLED,
            Self::DailyLimit => {
                "Dnešní počet rozborů je vyčerpaný. Jídlo zůstane uložené, rozbor zkus zítra."
            }
            Self::NotAllowed => {
                "Rozbory má tvůj účet vypnuté, zapnout je může správce. Jídlo zůstane uložené, hodnoty doplň ručně."
            }
            Self::Interrupted => "Rozbor přerušil restart serveru. Spusť ho znovu.",
            Self::BadKey => BAD_KEY,
            Self::SpendingLimit => {
                "Rozbory teď nejdou, jejich měsíční limit útraty je vyčerpaný. Co je zapsané, zůstane. Zkus to později, nebo jídlo zapiš ručně."
            }
            Self::Busy => BUSY,
            Self::Unavailable => UNAVAILABLE,
            Self::Timeout => "Rozbor trval moc dlouho. Zkus to znovu.",
            Self::Misconfigured => MISCONFIGURED,
            Self::BadRequest => "Claude tuhle fotku nepřijal. Zkus jinou nebo jídlo popiš.",
            Self::Refused => "Claude tohle odmítl rozebrat. Zkus jinou fotku nebo popis.",
            Self::TooLong => "Odpověď byla moc dlouhá. Zkus vyfotit menší část.",
            Self::Unusable => "Rozbor vrátil nesmyslné hodnoty. Zkus ho znovu.",
            Self::NoFood | Self::NoLabel => {
                "Žádné jídlo jsem nenašel. Zkus jinou fotku nebo přidej popis."
            }
        }
    }

    /// Whoever asks before a meal has written nothing.
    fn of_question(self) -> &'static str {
        match self {
            Self::Disabled => DISABLED,
            Self::DailyLimit => {
                "Denní počet rozborů byl vyčerpaný. Nic se nezapsalo, zeptej se znovu další den, nebo jídlo zapiš ručně."
            }
            Self::NotAllowed => {
                "Rozbory má tvůj účet vypnuté, zapnout je může správce. Nic se nezapsalo, jídlo můžeš zapsat ručně."
            }
            Self::Interrupted => "Dotaz přerušil restart serveru. Zeptej se znovu.",
            Self::BadKey => BAD_KEY,
            Self::SpendingLimit => {
                "Rozbory teď nejdou, jejich měsíční limit útraty je vyčerpaný. Nic se nezapsalo, zeptej se později, nebo jídlo zapiš ručně."
            }
            Self::Busy => BUSY,
            Self::Unavailable => UNAVAILABLE,
            Self::Timeout => "Odpověď trvala moc dlouho. Zeptej se znovu.",
            Self::Misconfigured => MISCONFIGURED,
            Self::BadRequest => "Claude tuhle fotku nepřijal. Zkus jinou nebo jídlo popiš.",
            Self::Refused => "Claude na tohle odmítl odpovědět. Zkus jinou fotku nebo popis.",
            Self::TooLong => "Odpověď byla moc dlouhá. Zeptej se na menší část.",
            Self::Unusable => "Odpověď nedávala smysl. Zeptej se znovu.",
            Self::NoFood | Self::NoLabel => {
                "Žádné jídlo jsem nenašel. Zkus jinou fotku nebo přidej popis."
            }
        }
    }

    /// The text or the photo stays, but there is no recipe yet.
    fn of_recipe(self) -> &'static str {
        match self {
            Self::Disabled => DISABLED,
            Self::DailyLimit => {
                "Denní počet rozborů byl vyčerpaný. Recept zůstane uložený, přečíst ho zkus další den."
            }
            Self::NotAllowed => {
                "Rozbory má tvůj účet vypnuté, zapnout je může správce. Recept zůstane uložený."
            }
            Self::Interrupted => "Čtení přerušil restart serveru. Spusť ho znovu.",
            Self::BadKey => BAD_KEY,
            Self::SpendingLimit => {
                "Rozbory teď nejdou, jejich měsíční limit útraty je vyčerpaný. Recept zůstane uložený, zkus to později."
            }
            Self::Busy => BUSY,
            Self::Unavailable => UNAVAILABLE,
            Self::Timeout => "Čtení trvalo moc dlouho. Zkus to znovu.",
            Self::Misconfigured => MISCONFIGURED,
            Self::BadRequest => "Claude tuhle fotku nepřijal. Zkus jinou nebo recept napiš.",
            Self::Refused => "Claude tohle odmítl přečíst. Zkus jinou fotku nebo text.",
            Self::TooLong => "Recept je moc dlouhý. Zkus jen suroviny.",
            Self::Unusable => "Čtení vrátilo nesmyslné hodnoty. Zkus to znovu.",
            Self::NoFood | Self::NoLabel => {
                "Žádné suroviny jsem nenašel. Zkus jinou fotku nebo je napiš."
            }
        }
    }

    /// The values can always be copied from the package.
    fn of_table(self) -> &'static str {
        match self {
            Self::Disabled => DISABLED,
            Self::DailyLimit => {
                "Denní počet rozborů byl vyčerpaný. Hodnoty opiš z obalu, nebo to zkus další den."
            }
            Self::NotAllowed => {
                "Rozbory má tvůj účet vypnuté, zapnout je může správce. Hodnoty opiš z obalu."
            }
            Self::Interrupted => "Čtení přerušil restart serveru. Spusť ho znovu.",
            Self::BadKey => BAD_KEY,
            Self::SpendingLimit => {
                "Rozbory teď nejdou, jejich měsíční limit útraty je vyčerpaný. Hodnoty opiš z obalu, nebo to zkus později."
            }
            Self::Busy => BUSY,
            Self::Unavailable => UNAVAILABLE,
            Self::Timeout => "Čtení trvalo moc dlouho. Zkus to znovu.",
            Self::Misconfigured => MISCONFIGURED,
            Self::BadRequest => "Claude tuhle fotku nepřijal. Zkus jinou nebo hodnoty opiš.",
            Self::Refused => "Claude tohle odmítl přečíst. Zkus jinou fotku nebo hodnoty opiš.",
            Self::TooLong => "Odpověď byla moc dlouhá. Zkus vyfotit jen tabulku.",
            Self::Unusable => "Čtení vrátilo nesmyslné hodnoty. Zkus to znovu.",
            Self::NoFood | Self::NoLabel => {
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
            Self::Disabled => DISABLED,
            Self::BadKey => BAD_KEY,
            Self::Busy => BUSY,
            Self::Unavailable => UNAVAILABLE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Failure; 16] = [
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
    ];

    #[test]
    fn only_a_meal_is_said_to_be_written() {
        for failure in ALL {
            for task in [Task::Dishes, Task::Recipe, Task::Label] {
                let said = failure.message(task);
                for wrong in ["Jídlo zůstane", "Co je zapsané", "hodnoty doplň"] {
                    assert!(!said.contains(wrong), "{failure:?} of {task:?}: {said}");
                }
            }
        }
    }

    #[test]
    fn a_failed_correction_is_not_told_as_a_meal_without_values() {
        for failure in ALL {
            let said = failure.message_of_correction().to_lowercase();
            // It has no photo, and its meal has values already.
            for wrong in ["fot", "jídlo", "doplň", "zapiš"] {
                assert!(!said.contains(wrong), "{failure:?}: {said}");
            }
        }
    }
}
