//! A note for a meal: what the user says about it after it was given to the
//! model. This is the one place that decides whether the meal is estimated
//! anew with it or only corrected by it.

use serde::{Deserialize, Serialize};

use super::{AnalysisView, Budget, Entry, Restart, Store};
use crate::error::AppError;
use crate::text::tidy;

#[derive(Debug, Deserialize)]
pub struct Note {
    note: String,
    /// Estimate the meal anew also when the user has changed its values.
    #[serde(default)]
    anew: bool,
}

/// What becomes of a meal by a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OnNote {
    /// It is estimated anew with the note, and what is found replaces the food:
    /// a wrong food would only be added to by a correction.
    Estimate,
    /// The values are the user's in part, and an estimate would throw that away.
    /// So the note corrects them, unless the user asks for a new estimate.
    Either,
    /// There is nothing to estimate from.
    Correction,
}

impl Entry {
    pub fn on_note(&self) -> OnNote {
        let input = self.analysis.as_ref().map(AnalysisView::check_input);
        match input {
            // Whatever is missing for an estimate, there is nothing to correct.
            Some(_) if self.items.is_empty() => OnNote::Estimate,
            Some(Ok(())) if self.is_estimate() => OnNote::Estimate,
            Some(Ok(())) => OnNote::Either,
            Some(Err(_)) | None => OnNote::Correction,
        }
    }

    /// Is all of it still what the model found?
    fn is_estimate(&self) -> bool {
        self.is_as_found()
            && self.added_fat.is_none()
            && !self.flags_said
            && self.unknown.is_empty()
    }

    /// The same, but for what may have been said before the last estimate too.
    fn is_as_found(&self) -> bool {
        let analysis = self.analysis.as_ref();
        self.confidence.is_some()
            && self.portion == 1.0
            && !analysis.is_some_and(AnalysisView::has_corrected)
    }

    /// Has the meal got this note already? A request may come again when its
    /// answer got lost, and must not be done nor paid twice.
    fn has(&self, words: &str, anew: bool) -> bool {
        let Some(analysis) = &self.analysis else {
            return false;
        };
        let is_noted = analysis.note == words;
        if !anew {
            return is_noted || analysis.correction.as_deref() == Some(words);
        }
        let is_tried = analysis.is_under_way() || analysis.failure().is_some();
        is_noted && analysis.correction.is_none() && (is_tried || self.is_as_found())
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
        Note { note, anew }: &Note,
        budget: Result<Budget, AppError>,
        now: i64,
    ) -> Result<(), AppError> {
        let entry = self.entry(user, id)?;
        let words = tidy(note);
        if entry.has(&words, *anew) {
            return Ok(());
        }
        if entry
            .analysis
            .as_ref()
            .is_some_and(AnalysisView::is_under_way)
        {
            let analysis = self.touch_entry(user, id, entry.revision)?;
            let noted = analysis.map(|analysis| self.change_note(analysis, &words));
            let noted = noted.transpose()?.flatten();
            return noted.ok_or_else(|| AppError::conflict("Rozbor už začal."));
        }
        let restart = if *anew || entry.on_note() == OnNote::Estimate {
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
}
