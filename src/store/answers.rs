//! What a model said about an entry, before anybody changed it: the first
//! answer and the last one. Only for judging the model; the diary itself never
//! reads it.

use rusqlite::{Row, params};
use serde::Serialize;

use super::Store;
use super::columns::{Json, Word};
use super::model_calls::CallId;
use crate::error::AppError;
use crate::estimate::{Confidence, MealEstimate};
use crate::nutrition::Item;

/// One answer, never changed once it is written.
#[derive(Debug, Serialize)]
pub struct ModelAnswer {
    /// `None` when it is not known which one it was.
    model: Option<String>,
    /// Was it to change the entry by a sentence of the user?
    correction: bool,
    title: String,
    confidence: Confidence,
    items: Vec<Item>,
}

impl ModelAnswer {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            model: row.get(1)?,
            correction: row.get(2)?,
            title: row.get(3)?,
            confidence: row.get::<_, Word<_>>(4)?.0,
            items: row.get::<_, Json<_>>(5)?.0,
        })
    }
}

/// What is kept of the answers about an entry.
#[derive(Debug, Default)]
pub struct ModelAnswers {
    /// `None` also when there was one before answers were kept.
    pub first: Option<ModelAnswer>,
    /// `None` when there was no other than the first one.
    pub last: Option<ModelAnswer>,
}

impl Store {
    /// Keeps an answer about a meal: as the first one, or instead of the last
    /// one. `call` is where the model is written.
    pub(super) fn keep_answer(
        &self,
        analysis: i64,
        call: Option<CallId>,
        correction: bool,
        meal: &MealEstimate,
    ) -> Result<(), AppError> {
        let model = call.map(|call| self.model_of_call(call)).transpose()?;
        self.db.execute(
            "INSERT OR REPLACE INTO model_answer
                (analysis_id, place, model, correction, title, confidence, items)
             SELECT id, CASE WHEN answers_kept AND NOT EXISTS
                    (SELECT 1 FROM model_answer WHERE analysis_id = ?1)
                    THEN 'first' ELSE 'last' END,
                ?2, ?3, ?4, ?5, ?6
             FROM analysis WHERE id = ?1",
            params![
                analysis,
                model.flatten(),
                correction,
                meal.title,
                Word(meal.confidence),
                Json(&meal.items)
            ],
        )?;
        Ok(())
    }

    /// What the model said about this entry of the user.
    pub fn model_answers(&self, user: i64, entry: i64) -> Result<ModelAnswers, AppError> {
        let mut answers = ModelAnswers::default();
        let mut found = self.db.prepare_cached(
            "SELECT place = 'first', model, correction, model_answer.title,
                model_answer.confidence, items
             FROM entry JOIN model_answer USING (analysis_id)
             WHERE entry.id = ?1 AND user_id = ?2",
        )?;
        let mut rows = found.query([entry, user])?;
        while let Some(row) = rows.next()? {
            let answer = Some(ModelAnswer::read(row)?);
            if row.get(0)? {
                answers.first = answer;
            } else {
                answers.last = answer;
            }
        }
        Ok(answers)
    }
}
