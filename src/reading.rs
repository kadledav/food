//! The diary for a program of its owner: each entry with what is needed to
//! judge what a model made of the photo and the note. Nothing about the body
//! and the health of the owner: that is read only by the pages.

use jiff::civil::Date;
use serde::Serialize;

use crate::error::AppError;
use crate::estimate::{Confidence, Question};
use crate::export::CREDIT;
use crate::meal::{Clock, Meal};
use crate::nutrition::{Flags, Item, Values, total};
use crate::store::Store;
use crate::store::{
    AnalysisView, BeforeCorrection, Entry, EntryPlace, FailureView, ModelAnswer, ModelAnswers,
    PhotoView, State,
};
use crate::unknown::Unknown;

/// How many entries are in one answer, and so in memory.
const PAGE: u32 = 20;

#[derive(Serialize)]
pub struct Page {
    /// Whose entries they are: stays the same with every key of the account.
    account: i64,
    /// Of some of the values.
    open_food_facts: &'static str,
    entries: Vec<Read>,
    /// Where the next page begins; `null` on the last one.
    next: Option<EntryPlace>,
}

/// An entry as a program gets it. Troubles after it are left out on purpose.
#[derive(Serialize)]
struct Read {
    id: i64,
    /// Goes up with every change of the entry.
    revision: i64,
    date: Date,
    time: Clock,
    meal: Meal,
    title: String,
    items: Vec<Item>,
    totals: Values,
    /// In it besides the items, with values that nobody knows.
    unknown: Unknown,
    /// How many times the estimated amount it is.
    portion: f64,
    /// `null` when nobody knows.
    flags: Option<Flags>,
    /// See `Entry::changed_by_hand`.
    changed_by_hand: Option<bool>,
    /// `null` when no model was asked: written by hand, copied or from a meal
    /// that was saved.
    estimate: Option<Estimated>,
    /// What the last sentence of the user replaced.
    before_correction: Option<Before>,
}

/// What was asked and what came of it.
#[derive(Serialize)]
struct Estimated {
    state: State,
    /// By the stronger model?
    precise: bool,
    note: String,
    /// Of the values that a model gave last.
    confidence: Option<Confidence>,
    failure: Option<FailureView>,
    /// Still without an answer.
    question: Option<Question>,
    answered: Option<Answered>,
    /// The sentence of the last run, when it was a correction.
    correction: Option<String>,
    photos: Vec<PhotoView>,
    /// See `ModelAnswers`: whatever became of the entry since.
    first_answer: Option<ModelAnswer>,
    last_answer: Option<ModelAnswer>,
}

#[derive(Serialize)]
struct Answered {
    question: String,
    answer: String,
}

#[derive(Serialize)]
struct Before {
    title: String,
    totals: Values,
    items: Vec<Item>,
}

impl Page {
    /// Entries of the days, after the place where the page before ended.
    pub fn read(
        store: &Store,
        user: i64,
        from: Date,
        to: Date,
        after: Option<EntryPlace>,
    ) -> Result<Self, AppError> {
        let entries = store.entries(user, from, to, after, PAGE)?;
        let is_full = entries.len() == PAGE as usize;
        Ok(Self {
            account: user,
            open_food_facts: CREDIT,
            next: entries.last().filter(|_| is_full).map(EntryPlace::from),
            entries: entries
                .into_iter()
                .map(|entry| Ok(Read::new(store.model_answers(user, entry.id)?, entry)))
                .collect::<Result<_, AppError>>()?,
        })
    }
}

impl Read {
    fn new(answers: ModelAnswers, entry: Entry) -> Self {
        let confidence = entry.confidence;
        Self {
            changed_by_hand: entry.changed_by_hand(),
            id: entry.id,
            revision: entry.revision,
            date: entry.when.date(),
            time: entry.when.time(),
            meal: entry.when.meal(),
            title: entry.title,
            totals: total(&entry.items),
            items: entry.items,
            unknown: entry.unknown,
            portion: entry.portion,
            flags: entry.flags,
            estimate: entry
                .analysis
                .map(|analysis| Estimated::new(analysis, confidence, answers)),
            before_correction: entry.before_correction.map(Before::from),
        }
    }
}

impl Estimated {
    fn new(analysis: AnalysisView, confidence: Option<Confidence>, answers: ModelAnswers) -> Self {
        let answered = analysis.asked.zip(analysis.answer);
        Self {
            state: analysis.state,
            precise: analysis.precise,
            note: analysis.note,
            confidence,
            failure: analysis.failure,
            question: analysis.question,
            answered: answered.map(|(question, answer)| Answered { question, answer }),
            correction: analysis.correction,
            photos: analysis
                .photo
                .into_iter()
                .chain(analysis.more_photos)
                .collect(),
            first_answer: answers.first,
            last_answer: answers.last,
        }
    }
}

impl From<BeforeCorrection> for Before {
    fn from(before: BeforeCorrection) -> Self {
        Self {
            title: before.title,
            totals: total(&before.items),
            items: before.items,
        }
    }
}
