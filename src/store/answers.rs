//! What a model said about an entry, before anybody changed it: the first
//! answer and the last one. Only for judging the model; the diary itself never
//! reads it.

use rusqlite::{Row, params};
use serde::Serialize;

use super::Store;
use super::analyses::JobId;
use super::columns::{Json, Word};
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
    /// What it was asked with: the sentence of a correction, else the note. `None`
    /// for an answer from before this was kept.
    note: Option<String>,
    title: String,
    confidence: Confidence,
    items: Vec<Item>,
}

impl ModelAnswer {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            model: row.get(1)?,
            correction: row.get(2)?,
            note: row.get(3)?,
            title: row.get(4)?,
            confidence: row.get::<_, Word<_>>(5)?.0,
            items: row.get::<_, Json<_>>(6)?.0,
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
    /// Keeps an answer about a meal, and of all of them only the first and the
    /// last one that was asked for. Nothing is kept once the analysis is gone.
    pub(super) fn keep_answer(&self, id: &JobId, meal: &MealEstimate) -> Result<(), AppError> {
        let model = id.call.map(|call| self.model_of_call(call)).transpose()?;
        self.db.execute(
            "INSERT OR REPLACE INTO model_answer
                (analysis_id, attempt, model, correction, note, title, confidence, items)
             SELECT id, ?2, ?3, ?4, ?5, ?6, ?7, ?8 FROM analysis WHERE id = ?1",
            params![
                id.id,
                id.attempt,
                model.flatten(),
                id.is_correction,
                id.words,
                meal.title,
                Word(meal.confidence),
                Json(&meal.items)
            ],
        )?;
        self.db.execute(
            "DELETE FROM model_answer WHERE analysis_id = ?1
                AND attempt <> (SELECT max(attempt) FROM model_answer WHERE analysis_id = ?1)
                AND (attempt <> (SELECT min(attempt) FROM model_answer WHERE analysis_id = ?1)
                    OR NOT (SELECT answers_kept FROM analysis WHERE id = ?1))",
            [id.id],
        )?;
        Ok(())
    }

    /// What the model said about this entry of the user.
    pub fn model_answers(&self, user: i64, entry: i64) -> Result<ModelAnswers, AppError> {
        let mut found = self.db.prepare_cached(
            "SELECT answers_kept, model, model_answer.correction, model_answer.note, model_answer.title,
                model_answer.confidence, items
             FROM entry JOIN model_answer USING (analysis_id)
                JOIN analysis ON analysis.id = analysis_id
             WHERE entry.id = ?1 AND entry.user_id = ?2 ORDER BY model_answer.attempt",
        )?;
        let mut answers = ModelAnswers::default();
        let mut rows = found.query([entry, user])?;
        while let Some(row) = rows.next()? {
            let answer = Some(ModelAnswer::read(row)?);
            if row.get(0)? && answers.first.is_none() {
                answers.first = answer;
            } else {
                answers.last = answer;
            }
        }
        Ok(answers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_and_the_last_are_by_the_order_of_the_questions() {
        let meal = |title: &str| MealEstimate {
            title: title.to_owned(),
            items: Vec::new(),
            flags: None,
            confidence: Confidence::High,
            question: None,
            label: None,
        };
        for (answers_kept, expected) in [(true, [Some("1"), Some("4")]), (false, [None, Some("4")])]
        {
            let store = Store::in_memory().expect("a store");
            let user = store.add_first_admin("eva", "-", 0).expect("a user");
            store
                .db
                .execute_batch(&format!(
                    "INSERT INTO analysis (id, user_id, task, state, note, queued, answers_kept)
                     VALUES (1, 1, 'meal', 'done', '', 0, {answers_kept});
                     INSERT INTO entry (id, user_id, date, time, meal, title, flags, analysis_id)
                     VALUES (1, 1, '2026-03-10', '12:00', 'lunch', '', '[]', 1);"
                ))
                .expect("an entry");
            // As they may come: the second was asked after a change by hand.
            for attempt in [3, 1, 4, 2] {
                let id = JobId {
                    id: 1,
                    attempt,
                    is_correction: false,
                    words: String::new(),
                    call: None,
                };
                store
                    .keep_answer(&id, &meal(&attempt.to_string()))
                    .expect("kept");
            }
            let ModelAnswers { first, last } = store.model_answers(user, 1).expect("answers");
            let titles = [&first, &last].map(|one| one.as_ref().map(|one| one.title.as_str()));
            assert_eq!(titles, expected);
        }
    }
}
