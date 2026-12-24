//! Questions before eating. They never count as eaten; only a dish that the
//! user decides for is copied to the diary.

use rusqlite::{OptionalExtension, Row, params};

use super::columns::{Json, Word};
use super::entries::{Entry, Served, When};
use super::keys::{Made, key_taken};
use super::{AnalysisView, Budget, Input, Restart, Store};
use crate::error::AppError;
use crate::estimate::{DishEstimate, Task};
use crate::nutrition::{Flags, Item};
use crate::product::Product;
use crate::recipe::Part;
use crate::unknown::Unknown;

#[derive(Debug)]
pub struct Query {
    pub id: i64,
    pub revision: i64,
    /// Seconds since 1970.
    pub created: i64,
    pub reads: Task,
    pub analysis: AnalysisView,
    pub dishes: Vec<Dish>,
    /// Only when it reads a label.
    pub label: Option<Product>,
}

/// What is asked before eating.
#[derive(Debug)]
pub struct Question {
    /// Dishes or a label.
    pub reads: Task,
    pub input: Input,
    /// Seconds since 1970, when it waited in the phone.
    pub asked: i64,
}

#[derive(Debug)]
pub struct Dish {
    pub position: i64,
    pub title: String,
    pub items: Vec<Item>,
    pub flags: Option<Flags>,
    pub tip: Option<String>,
    pub typical: bool,
    /// What it was eaten as.
    pub entry: Option<Entry>,
}

/// What the columns of a dish hold.
struct DishRow {
    dish: Dish,
    entry: Option<i64>,
}

const DISH: &str = "position, title, items, flags, tip, typical, entry_id";

fn read_dish(row: &Row<'_>) -> rusqlite::Result<DishRow> {
    let dish = Dish {
        position: row.get(0)?,
        title: row.get(1)?,
        items: row.get::<_, Json<_>>(2)?.0,
        flags: row.get::<_, Json<_>>(3)?.0,
        tip: row.get(4)?,
        typical: row.get(5)?,
        entry: None,
    };
    Ok(DishRow {
        dish,
        entry: row.get(6)?,
    })
}

impl Store {
    pub fn query(&self, user: i64, id: i64) -> Result<Query, AppError> {
        let (revision, created, analysis, reads, label) = self
            .db
            .prepare_cached(
                "SELECT revision, created, analysis_id, task, label
                 FROM query JOIN analysis ON analysis.id = analysis_id
                 WHERE query.id = ?1 AND query.user_id = ?2",
            )?
            .query_row([id, user], |row| {
                let (task, label): (Word<_>, Option<Json<_>>) = (row.get(3)?, row.get(4)?);
                let label = label.map(|Json(label)| label);
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get::<_, i64>(2)?,
                    task.0,
                    label,
                ))
            })
            .optional()?
            .ok_or(AppError::NotFound)?;
        let rows = self
            .db
            .prepare_cached(&format!(
                "SELECT {DISH} FROM dish WHERE query_id = ?1 ORDER BY position"
            ))?
            .query_map([id], read_dish)?
            .collect::<Result<Vec<_>, _>>()?;
        let dishes = rows.into_iter().map(|DishRow { mut dish, entry }| {
            dish.entry = entry.map(|entry| self.entry(user, entry)).transpose()?;
            Ok(dish)
        });
        let dishes = dishes.collect::<Result<_, AppError>>()?;
        Ok(Query {
            id,
            revision,
            created,
            reads,
            analysis: self.analysis(analysis)?,
            dishes,
            label,
        })
    }

    /// The latest queries about dishes, older than the query `before`.
    pub fn queries(
        &self,
        user: i64,
        before: Option<i64>,
        limit: u32,
    ) -> Result<Vec<Query>, AppError> {
        let ids = self
            .db
            .prepare_cached(
                "SELECT query.id FROM query JOIN analysis ON analysis.id = analysis_id
                 WHERE query.user_id = ?1 AND query.id < coalesce(?2, query.id + 1)
                    AND task = ?4
                 ORDER BY query.id DESC LIMIT ?3",
            )?
            .query_map(params![user, before, limit, Word(Task::Dishes)], |row| {
                row.get(0)
            })?
            .collect::<Result<Vec<i64>, _>>()?;
        ids.into_iter().map(|id| self.query(user, id)).collect()
    }

    /// To be run atomically, like all that follow.
    pub fn add_query(
        &self,
        user: i64,
        key: &str,
        question: &Question,
        budget: Budget,
        now: i64,
    ) -> Result<i64, AppError> {
        match self.made_by(user, key)? {
            None => {}
            Some(Made::Query(id)) => return Ok(id),
            Some(_) => return Err(key_taken()),
        }
        let Question {
            reads,
            input,
            asked,
        } = question;
        if *reads == Task::Label && input.photos.is_empty() {
            return Err(AppError::invalid("Vyfoť tabulku hodnot na obalu."));
        }
        let analysis = self.add_analysis(user, *reads, input, budget, now)?;
        self.db.execute(
            "INSERT INTO query (user_id, created, analysis_id) VALUES (?1, ?2, ?3)",
            [user, *asked, analysis],
        )?;
        let id = self.db.last_insert_rowid();
        self.remember_key(user, key, Made::Query(id), now)?;
        Ok(id)
    }

    pub fn analyse_query_again(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        restart: &Restart,
        budget: Budget,
        now: i64,
    ) -> Result<(), AppError> {
        let analysis = self.touch_query(user, id, revision)?;
        // New dishes would forget what was eaten.
        let eaten = self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM dish WHERE query_id = ?1 AND entry_id IS NOT NULL)",
            [id],
            |row| row.get(0),
        )?;
        if restart.correction.is_some() {
            return Err(AppError::invalid("Opravit jde jen jídlo v jídelníčku."));
        }
        if eaten {
            return Err(AppError::invalid(
                "Jídlo z tohohle dotazu už je v jídelníčku. Polož nový dotaz.",
            ));
        }
        self.restart_analysis(user, analysis, restart, budget, now)
    }

    /// The one that the page showed: its dishes may be others by now.
    pub fn query_at(&self, user: i64, id: i64, revision: i64) -> Result<Query, AppError> {
        let query = self.query(user, id)?;
        if query.revision == revision {
            Ok(query)
        } else {
            Err(AppError::stale())
        }
    }

    fn touch_query(&self, user: i64, id: i64, revision: i64) -> Result<i64, AppError> {
        self.query_at(user, id, revision)?;
        Ok(self.db.query_row(
            "UPDATE query SET revision = revision + 1 WHERE id = ?1 RETURNING analysis_id",
            [id],
            |row| row.get(0),
        )?)
    }

    /// Entries made from its dishes stay.
    pub fn remove_query(&self, user: i64, id: i64) -> Result<(), AppError> {
        let analysis = self
            .db
            .query_row(
                "DELETE FROM query WHERE id = ?1 AND user_id = ?2 RETURNING analysis_id",
                [id, user],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(AppError::NotFound)?;
        self.remove_analysis(analysis)
    }

    /// Writes `portion` times a dish to the diary and returns the entry. A dish that
    /// is already there is not written twice.
    pub fn eat_dish(
        &self,
        user: i64,
        id: i64,
        revision: i64,
        position: i64,
        when: When,
        portion: Option<f64>,
    ) -> Result<i64, AppError> {
        let query = self.query_at(user, id, revision)?;
        let dish = query
            .dishes
            .into_iter()
            .find(|dish| dish.position == position)
            .ok_or(AppError::NotFound)?;
        if let Some(entry) = dish.entry {
            return Ok(entry.id);
        }
        if query.analysis.is_under_way() {
            return Err(AppError::conflict(
                "Rozbor zrovna běží znovu. Počkej na nová jídla.",
            ));
        }
        let part = Part::of_one_portion(portion.unwrap_or(1.0)).map_err(AppError::Invalid)?;
        let served = Served {
            title: &dish.title,
            flags: dish.flags.as_ref(),
            items: &dish.items,
            unknown: &Unknown::default(),
        };
        let entry = self.serve(user, when, &served, &part)?;
        self.db.execute(
            "UPDATE dish SET entry_id = ?3 WHERE query_id = ?1 AND position = ?2",
            [id, position, entry],
        )?;
        Ok(entry)
    }

    /// Stores an estimate in the query that waits for it.
    pub(super) fn fill_query(
        &self,
        analysis: i64,
        dishes: &[DishEstimate],
        label: Option<&Product>,
    ) -> Result<(), AppError> {
        let id: i64 = self.db.query_row(
            "UPDATE query SET revision = revision + 1, label = ?2 WHERE analysis_id = ?1
             RETURNING id",
            params![analysis, label.map(Json)],
            |row| row.get(0),
        )?;
        self.db
            .execute("DELETE FROM dish WHERE query_id = ?1", [id])?;
        let mut insert = self.db.prepare_cached(
            "INSERT INTO dish (query_id, position, title, items, flags, tip, typical)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for (position, dish) in (0_i64..).zip(dishes) {
            insert.execute(params![
                id,
                position,
                dish.title,
                Json(&dish.items),
                Json(&dish.flags),
                dish.tip,
                dish.typical
            ])?;
        }
        Ok(())
    }
}
