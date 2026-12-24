//! Forgetting what is not needed any more.

use jiff::civil::Date;
use rusqlite::params;

use super::Store;
use super::columns::Word;
use crate::error::AppError;

const DAY: i64 = 24 * 3600;
/// Large photos, whole queries and drafts of recipes.
const PHOTO_DAYS: i64 = 30;
/// Keys only have to outlive a request that a phone sends late.
const KEY_DAYS: i64 = 60;

impl Store {
    /// Deletes what is too old. Cheap when there is nothing to delete.
    pub fn clean_up(&self, now: i64, today: Date) -> Result<(), AppError> {
        self.atomically(|store| {
            let too_old = now - PHOTO_DAYS * DAY;
            let db = &store.db;
            db.execute(
                "UPDATE photo SET large = NULL WHERE created < ?1 AND large IS NOT NULL",
                [too_old],
            )?;
            for delete in [
                "DELETE FROM query WHERE created < ?1 RETURNING analysis_id",
                "DELETE FROM draft WHERE created < ?1 RETURNING analysis_id",
            ] {
                let analyses = db
                    .prepare_cached(delete)?
                    .query_map([too_old], |row| row.get(0))?
                    .collect::<Result<Vec<_>, _>>()?;
                for analysis in analyses {
                    store.remove_analysis(analysis)?;
                }
            }
            db.execute("DELETE FROM session WHERE expires <= ?1", [now])?;
            db.execute("DELETE FROM device WHERE expires <= ?1", [now])?;
            db.execute(
                "DELETE FROM request_key WHERE created < ?1",
                [now - KEY_DAYS * DAY],
            )?;
            db.execute("DELETE FROM usage WHERE day < ?1", params![Word(today)])?;
            Ok(())
        })?;
        // Deleted data stay in the write-ahead log until it is emptied.
        self.db
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::estimate::{DishEstimate, Estimate, Task};
    use crate::photo::{Photo, Size};
    use crate::store::{Budget, Input, Question, When};

    const NOW: i64 = 1_800_000_000;

    fn input() -> Input {
        Input {
            note: String::new(),
            photo: Some(Photo {
                small: vec![1],
                large: vec![2; 10],
            }),
        }
    }

    #[test]
    fn old_queries_and_drafts_go_and_entries_keep_the_thumbnail() {
        let store = Store::in_memory().expect("a store");
        let user = store.add_first_admin("eva", "-", NOW).expect("a user");
        let day = Date::constant(2027, 1, 15);
        let budget = Budget { day, limit: 10 };
        let noon = "12:00".parse().expect("a time");
        let when = When::new(day, noon, crate::meal::Meal::Lunch, day).expect("a date");
        let question = Question {
            reads: Task::Dishes,
            input: input(),
            asked: NOW,
        };
        store
            .add_entry_to_analyse(user, "entry-key", when, &input(), budget, NOW)
            .expect("an entry");
        store
            .add_query(user, "query-key", &question, budget, NOW)
            .expect("a query");
        store
            .add_draft(user, "draft-key", &input(), budget, NOW)
            .expect("a draft");
        let first = store.next_job().expect("a job").expect("the entry");
        let second = store.next_job().expect("a job").expect("the query");
        let dishes = vec![DishEstimate {
            title: "Kaše".to_owned(),
            items: Vec::new(),
            flags: None,
            tip: None,
            typical: false,
        }];
        store
            .finish_job(second.id, &Ok(Estimate::Dishes(dishes)))
            .expect("stored");

        store.clean_up(NOW + 30 * DAY, day).expect("cleaned");
        assert!(store.query(user, 1).is_ok());
        assert!(store.draft(user, 1).is_ok());
        assert_eq!(
            store.photo(user, 1, Size::Large).expect("a photo").bytes,
            10
        );

        store.clean_up(NOW + 30 * DAY + 1, day).expect("cleaned");
        assert!(store.query(user, 1).is_err());
        assert!(store.draft(user, 1).is_err());
        assert!(store.photo(user, 3, Size::Small).is_err());
        assert!(store.photo(user, 2, Size::Small).is_err());
        assert!(store.photo(user, 1, Size::Large).is_err());
        assert!(store.photo(user, 1, Size::Small).is_ok());
        let photo = store.entry(user, 1).expect("an entry").analysis;
        assert!(serde_json::to_string(&photo).is_ok_and(|view| view.contains("\"large\":false")));
        drop(first);
    }
}
