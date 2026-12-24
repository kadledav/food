//! Recipes that the model read from a text or a photo. They are no recipes
//! yet: the user confirms or corrects them first.

use rusqlite::{OptionalExtension, Row, params};
use serde::Serialize;

use super::columns::Json;
use super::corrections::ProposalView;
use super::keys::{Made, key_taken};
use super::{AnalysisView, Budget, Input, Restart, Store};
use crate::error::AppError;
use crate::estimate::{Confidence, RecipeEstimate, Task};
use crate::nutrition::{Flags, Item, Values, total};
use crate::recipe::Yield;
use crate::unknown::Unknown;

/// The latest ones; older ones are deleted soon anyway.
const SHOWN: u32 = 20;

#[derive(Debug, Serialize)]
pub struct Draft {
    id: i64,
    revision: i64,
    /// Seconds since 1970.
    created: i64,
    /// All to `confidence` are empty before the first estimate.
    title: String,
    flags: Option<Flags>,
    items: Vec<Item>,
    /// Ingredients that it could not read or does not know the values of.
    pub(super) unknown: Unknown,
    totals: Option<Values>,
    /// `None` also when the recipe does not say.
    portions: Option<u32>,
    cooked_grams: Option<f64>,
    per_portion: Option<Values>,
    per_100: Option<Values>,
    confidence: Option<Confidence>,
    proposals: Vec<ProposalView>,
    /// What it was saved as.
    pub(super) meal_id: Option<i64>,
    pub(super) analysis: AnalysisView,
}

/// What the columns of a draft hold.
struct DraftRow {
    id: i64,
    revision: i64,
    created: i64,
    recipe: Option<RecipeEstimate>,
    meal: Option<i64>,
    analysis: i64,
}

const DRAFT: &str = "id, revision, created, recipe, meal_id, analysis_id";

fn read_draft(row: &Row<'_>) -> rusqlite::Result<DraftRow> {
    Ok(DraftRow {
        id: row.get(0)?,
        revision: row.get(1)?,
        created: row.get(2)?,
        recipe: row.get::<_, Option<Json<_>>>(3)?.map(|Json(recipe)| recipe),
        meal: row.get(4)?,
        analysis: row.get(5)?,
    })
}

impl Store {
    pub fn draft(&self, user: i64, id: i64) -> Result<Draft, AppError> {
        let row = self
            .db
            .prepare_cached(&format!(
                "SELECT {DRAFT} FROM draft WHERE id = ?1 AND user_id = ?2"
            ))?
            .query_row([id, user], read_draft)
            .optional()?
            .ok_or(AppError::NotFound)?;
        self.complete_draft(user, row)
    }

    /// The latest ones that are not saved, from the newest.
    pub fn drafts(&self, user: i64) -> Result<Vec<Draft>, AppError> {
        let rows = self
            .db
            .prepare_cached(&format!(
                "SELECT {DRAFT} FROM draft WHERE user_id = ?1 AND meal_id IS NULL
                 ORDER BY id DESC LIMIT ?2"
            ))?
            .query_map(params![user, SHOWN], read_draft)?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|row| self.complete_draft(user, row))
            .collect()
    }

    fn complete_draft(&self, user: i64, row: DraftRow) -> Result<Draft, AppError> {
        let analysis = self.analysis(row.analysis)?;
        let (id, revision, created, meal_id) = (row.id, row.revision, row.created, row.meal);
        let Some(recipe) = row.recipe else {
            return Ok(Draft {
                id,
                revision,
                created,
                title: String::new(),
                flags: None,
                items: Vec::new(),
                unknown: Unknown::default(),
                totals: None,
                portions: None,
                cooked_grams: None,
                per_portion: None,
                per_100: None,
                confidence: None,
                proposals: Vec::new(),
                meal_id,
                analysis,
            });
        };
        let items = recipe.items;
        let proposals = self.proposals_for(user, &items)?;
        let proposals = proposals.iter().filter_map(|better| better.view(&items));
        let food = Yield {
            // Without portions only the weight is asked about.
            portions: recipe.portions.unwrap_or(1),
            cooked_grams: recipe.cooked_grams,
        };
        Ok(Draft {
            id,
            revision,
            created,
            title: recipe.title,
            flags: recipe.flags,
            unknown: recipe.unknown,
            totals: Some(total(&items)),
            portions: recipe.portions,
            cooked_grams: recipe.cooked_grams,
            per_portion: recipe.portions.map(|_| food.per_portion(&items)),
            per_100: food.per_100(&items),
            confidence: Some(recipe.confidence),
            proposals: proposals.collect(),
            meal_id,
            analysis,
            items,
        })
    }

    /// To be run atomically, like all that follow.
    pub fn add_draft(
        &self,
        user: i64,
        key: &str,
        input: &Input,
        budget: Budget,
        now: i64,
    ) -> Result<i64, AppError> {
        match self.made_by(user, key)? {
            None => {}
            Some(Made::Draft(id)) => return Ok(id),
            Some(_) => return Err(key_taken()),
        }
        let analysis = self.add_analysis(user, Task::Recipe, input, budget, now)?;
        self.db.execute(
            "INSERT INTO draft (user_id, created, analysis_id) VALUES (?1, ?2, ?3)",
            [user, now, analysis],
        )?;
        let id = self.db.last_insert_rowid();
        self.remember_key(user, key, Made::Draft(id), now)?;
        Ok(id)
    }

    pub fn analyse_draft_again(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        restart: &Restart,
        budget: Budget,
        now: i64,
    ) -> Result<(), AppError> {
        let draft = self.draft(user, id)?;
        if draft.revision != revision {
            return Err(AppError::stale());
        }
        if restart.correction.is_some() || restart.answer.is_some() {
            return Err(AppError::invalid("Recept oprav přímo, než ho uložíš."));
        }
        if draft.meal_id.is_some() {
            return Err(AppError::invalid(
                "Tenhle recept už je uložený, uprav ho mezi svými jídly.",
            ));
        }
        let analysis = self.db.query_row(
            "UPDATE draft SET revision = revision + 1 WHERE id = ?1 RETURNING analysis_id",
            [id],
            |row| row.get(0),
        )?;
        self.restart_analysis(user, analysis, restart, budget, now)
    }

    /// The recipe saved from it stays.
    pub fn remove_draft(&self, user: i64, id: i64) -> Result<(), AppError> {
        let analysis = self
            .db
            .query_row(
                "DELETE FROM draft WHERE id = ?1 AND user_id = ?2 RETURNING analysis_id",
                [id, user],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(AppError::NotFound)?;
        self.remove_analysis(analysis)
    }

    /// The draft that is to be saved as a recipe, only once.
    pub(super) fn draft_to_save(&self, user: i64, id: i64) -> Result<Draft, AppError> {
        let draft = self.draft(user, id)?;
        if draft.meal_id.is_some() {
            return Err(AppError::conflict("Tenhle recept už je uložený."));
        }
        if draft.analysis.is_under_way() {
            return Err(AppError::conflict("Rozbor ještě běží. Počkej, až skončí."));
        }
        Ok(draft)
    }

    pub(super) fn draft_became(&self, draft: i64, meal: i64) -> Result<(), AppError> {
        self.db
            .execute("UPDATE draft SET meal_id = ?2 WHERE id = ?1", [draft, meal])?;
        Ok(())
    }

    /// Stores an estimate in the draft that waits for it.
    pub(super) fn fill_draft(
        &self,
        analysis: i64,
        recipe: &RecipeEstimate,
    ) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE draft SET revision = revision + 1, recipe = ?2 WHERE analysis_id = ?1",
            params![analysis, Json(recipe)],
        )?;
        Ok(())
    }
}
