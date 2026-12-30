//! Corrections of an entry by a sentence, and the way back from the last one or
//! from a new estimate.

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::Store;
use super::by_hand::Whose;
use super::columns::{Json, Word};
use super::corrections::{Proposal, still_valid};
use super::entries::Entry;
use crate::added_fat::{self, AddedFat};
use crate::error::AppError;
use crate::estimate::{Amendment, Confidence, Label, MealEstimate, Question};
use crate::nutrition::{Flags, Item};
use crate::unknown::Unknown;

/// What a correction or a new estimate replaced.
#[derive(Debug, Serialize, Deserialize)]
pub struct BeforeCorrection {
    pub title: String,
    pub items: Vec<Item>,
    flags: Option<Flags>,
    #[serde(default)]
    flags_said: bool,
    #[serde(default)]
    unknown: Unknown,
    #[serde(default)]
    added_fat: Option<AddedFat>,
    confidence: Option<Confidence>,
    portion: f64,
    proposals: Vec<Proposal>,
    /// Of the estimate, when it was not answered.
    question: Option<Question>,
    /// Was it a new estimate? Older versions stored only corrections.
    #[serde(default)]
    pub anew: bool,
    /// Only for a new estimate: a correction leaves it.
    #[serde(default)]
    label: Option<Label>,
    /// The note of the values, only for a new estimate, and `None` when it is
    /// not known.
    #[serde(default)]
    note: Option<String>,
    /// As in the entry. Older versions did not know.
    #[serde(default)]
    whose: Option<Whose>,
}

impl BeforeCorrection {
    fn of(entry: Entry, anew: bool) -> Self {
        let (question, note) = entry
            .analysis
            .map(|analysis| (analysis.question, analysis.found_by))
            .unwrap_or_default();
        Self {
            title: entry.title,
            items: entry.items,
            flags: entry.flags,
            flags_said: entry.flags_said,
            unknown: entry.unknown,
            added_fat: entry.added_fat,
            confidence: entry.confidence,
            portion: entry.portion,
            proposals: entry.proposals,
            question,
            anew,
            label: entry.label.filter(|_| anew),
            note: note.filter(|_| anew),
            whose: entry.whose,
        }
    }

    /// What was refused is not offered again when the correction is undone.
    pub fn refuse(&mut self, refused: &Proposal) {
        self.proposals.retain(|proposal| proposal != refused);
    }
}

impl Store {
    /// The entry of a request to the model, for a correction of it.
    pub(super) fn amendment(&self, analysis: i64, sentence: String) -> Result<Amendment, AppError> {
        let entry = self.entry_of_analysis(analysis)?;
        Ok(Amendment {
            sentence,
            title: entry.title,
            items: added_fat::as_ingredients(entry.items),
            flags: entry.flags,
        })
    }

    /// Stores the entry as the model corrected it. What it was not asked
    /// about stays.
    pub(super) fn amend_entry(&self, analysis: i64, meal: &MealEstimate) -> Result<(), AppError> {
        let old = self.entry_of_analysis(analysis)?;
        let flags = meal.flags.as_ref().or(old.flags.as_ref());
        // The model does not know where the values came from.
        let mut meal = meal.clone();
        let mut fat = None;
        if let Some(old_fat) = &old.added_fat {
            (meal.items, fat) = old_fat.corrected(old.portion, meal.items);
        }
        let new: Vec<_> = meal.items.iter().map(|item| (item, None)).collect();
        let old_items = added_fat::others(&old.items);
        let units = Item::units_among(&old_items, &new);
        for (place, (item, unit)) in meal.items.iter_mut().zip(units).enumerate() {
            item.unit = unit.unwrap_or_default();
            item.inherit_source(&old_items, place);
            item.inherit_details(&old_items, place);
        }
        self.set_estimate(old.id, &meal, flags, old.label.as_ref(), fat.as_ref())?;
        let has_lost_fat = old.added_fat.is_some() && fat.is_none();
        self.set_whose(old.id, Some(old.whose_after_sentence(has_lost_fat)))?;
        let proposals = still_valid(old.proposals.clone(), &old_items, &meal.items);
        self.set_proposals(old.id, &proposals)?;
        self.set_unknown(old.id, &old.unknown.after(&old_items, &meal.items))?;
        self.offer_way_back(old, false)?;
        self.drop_question(analysis)
    }

    /// The entry was just filled anew and `old` is what it was before.
    pub(super) fn offer_way_back(&self, old: Entry, anew: bool) -> Result<(), AppError> {
        // A meal without values is nothing to go back to.
        if old.items.is_empty() {
            return Ok(());
        }
        let id = old.id;
        self.set_before_correction(id, Some(&BeforeCorrection::of(old, anew)))
    }

    pub(super) fn set_before_correction(
        &self,
        entry: i64,
        before: Option<&BeforeCorrection>,
    ) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE entry SET before_correction = ?2 WHERE id = ?1",
            params![entry, before.map(Json)],
        )?;
        Ok(())
    }

    /// Takes the last correction or the last new estimate back, with the note
    /// that found the values before it. To be run atomically.
    pub fn undo_correction(&self, user: i64, id: i64, revision: i64) -> Result<(), AppError> {
        self.touch_entry(user, id, revision)?;
        let entry = self.entry(user, id)?;
        let (Some(analysis), Some(before)) = (entry.analysis, entry.before_correction) else {
            return Err(AppError::stale());
        };
        if analysis.is_under_way() {
            return Err(AppError::conflict("Rozbor ještě běží. Počkej, až skončí."));
        }
        let analysis = self.db.query_row(
            "UPDATE entry SET title = ?2, flags = ?3, confidence = ?4, before_correction = NULL
             WHERE id = ?1 RETURNING analysis_id",
            params![
                id,
                before.title,
                Json(&before.flags),
                before.confidence.map(Word)
            ],
            |row| row.get(0),
        )?;
        if before.anew {
            self.set_label(id, before.label.as_ref())?;
        }
        if let Some(note) = &before.note {
            self.bring_note_back(analysis, note)?;
        }
        self.set_whose(id, before.whose)?;
        self.set_flags_said(id, before.flags_said)?;
        self.set_items(id, &before.items)?;
        self.set_unknown(id, &before.unknown)?;
        self.set_added_fat(id, before.added_fat.as_ref())?;
        self.set_portion(id, before.portion)?;
        self.set_proposals(id, &before.proposals)?;
        self.forget_run(analysis, before.question.as_ref())
    }
}
