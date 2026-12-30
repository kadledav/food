//! A note for a meal: what the user says about it after it was given to the
//! model. This is the one place that decides whether the meal is estimated
//! anew with it or only corrected by it.

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::by_hand::Whose;
use super::keys::check_request_key;
use super::{AnalysisView, Budget, Entry, Restart, State, Store};
use crate::error::AppError;
use crate::text::tidy;

#[derive(Debug, Deserialize)]
pub struct Note {
    note: String,
    /// Of this one note, however many times it comes. Neither it nor the mode
    /// has a page that knows only a note for an analysis that has not started.
    key: Option<String>,
    mode: Option<Mode>,
}

/// What the page has told the user that the note would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    /// The words are all there is to say about the meal, instead of its note.
    /// Only while the values are the model's own, else a correction.
    Estimate,
    /// The words say what is different.
    Correction,
    /// Like `Estimate`, and the changes of the user may go.
    Anew,
}

/// What becomes of a meal by a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OnNote {
    /// It is estimated anew with the note, and what is found replaces the food:
    /// a wrong food would only be added to by a correction.
    Estimate,
    /// The same, but the user may have changed the values in an older version.
    Unsure,
    /// The values are the user's in part, and an estimate would throw that away.
    /// So the note corrects them, unless the user asks for a new estimate.
    Either,
    /// There is nothing to estimate from.
    Correction,
}

impl Entry {
    pub fn on_note(&self) -> OnNote {
        let Some(analysis) = &self.analysis else {
            return OnNote::Correction;
        };
        if self.items.is_empty() {
            // Whatever is missing for an estimate, there is nothing to correct.
            return OnNote::Estimate;
        }
        if analysis.check_input().is_err() {
            return OnNote::Correction;
        }
        let is_corrected_now = analysis.is_under_way() && analysis.correction.is_some();
        if is_corrected_now || self.portion != 1.0 || self.added_fat.is_some() {
            return OnNote::Either;
        }
        match self.whose {
            Some(Whose::Found) => OnNote::Estimate,
            None => OnNote::Unsure,
            Some(Whose::Corrected | Whose::ByHand | Whose::Changed) => OnNote::Either,
        }
    }

    /// Does it wait for its first estimate?
    fn is_new(&self) -> bool {
        self.items.is_empty() && self.is_waiting_for_estimate()
    }

    /// Can the note still be a part of the estimate that was asked for?
    fn is_waiting_for_estimate(&self) -> bool {
        self.analysis.as_ref().is_some_and(|analysis| {
            analysis.state == State::Pending && analysis.correction.is_none()
        })
    }
}

impl Store {
    /// Tells the model more about an entry: in the analysis that waits for its
    /// turn, else in another one, for which there must be a `budget`. An error
    /// of a conflict while one runs. To be run atomically.
    pub fn note_entry(
        &self,
        user: i64,
        id: i64,
        Note { note, key, mode }: &Note,
        budget: Result<Budget, AppError>,
        now: i64,
    ) -> Result<(), AppError> {
        let entry = self.entry(user, id)?;
        let words = tidy(note);
        let (key, mode) = match (key, mode) {
            (Some(key), Some(mode)) => (key, *mode),
            (None, None) if entry.is_new() => {
                return self.change_waiting(user, &entry, &words);
            }
            // Later such a page asks for a correction by itself.
            (None, None) => return Err(has_begun()),
            _ => return Err(AppError::invalid("Požadavek nemá správný tvar.")),
        };
        if !self.is_first(id, key)? {
            return Ok(());
        }
        let is_whole = mode != Mode::Correction;
        if is_whole && entry.is_waiting_for_estimate() {
            return self.change_waiting(user, &entry, &words);
        }
        if entry
            .analysis
            .as_ref()
            .is_some_and(AnalysisView::is_under_way)
        {
            return Err(has_begun());
        }
        let is_own = matches!(entry.on_note(), OnNote::Estimate | OnNote::Unsure);
        let restart = if mode == Mode::Anew || (is_whole && is_own) {
            Restart {
                note: Some(words),
                // As the user has chosen for this meal.
                precise: entry.analysis.as_ref().map(|analysis| analysis.precise),
                ..Restart::default()
            }
        } else {
            Restart {
                correction: Some(words),
                ..Restart::default()
            }
        };
        self.analyse_entry_again(user, id, entry.revision, &restart, budget?, now)
    }

    /// Gives the analysis that has not started another note.
    fn change_waiting(&self, user: i64, entry: &Entry, words: &str) -> Result<(), AppError> {
        let analysis = self.touch_entry(user, entry.id, entry.revision)?;
        let changed = analysis.map(|analysis| self.change_note(analysis, words));
        changed.transpose()?.flatten().ok_or_else(has_begun)
    }

    /// Has the entry not got the note with this key yet? From now on it has.
    fn is_first(&self, entry: i64, key: &str) -> Result<bool, AppError> {
        check_request_key(key)?;
        let added = self.db.execute(
            "INSERT INTO note_key (entry_id, key) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            params![entry, key],
        )?;
        Ok(added > 0)
    }
}

fn has_begun() -> AppError {
    AppError::conflict("Rozbor už začal.")
}
