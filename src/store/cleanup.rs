//! Forgetting what is not needed any more.

use jiff::civil::Date;
use rusqlite::params;

use super::Store;
use super::columns::Word;
use crate::error::AppError;

const DAY: i64 = 24 * 3600;
/// Large photos of what is in the diary; the thumbnails stay.
const PHOTO_DAYS: i64 = 90;
/// Whole queries and drafts of recipes, with their photos.
const QUERY_DAYS: i64 = 30;
/// Keys only have to outlive a request that a phone sends late.
const KEY_DAYS: i64 = 60;

impl Store {
    /// Deletes what is too old. Cheap when there is nothing to delete.
    pub fn clean_up(&self, now: i64, today: Date) -> Result<(), AppError> {
        self.atomically(|store| {
            let db = &store.db;
            store.forget_large_photos(now - PHOTO_DAYS * DAY)?;
            for delete in [
                "DELETE FROM query WHERE created < ?1 RETURNING analysis_id",
                "DELETE FROM draft WHERE created < ?1 RETURNING analysis_id",
            ] {
                let analyses = db
                    .prepare_cached(delete)?
                    .query_map([now - QUERY_DAYS * DAY], |row| row.get(0))?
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
            store.forget_model_calls(today)?;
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

    fn photo(seed: u8) -> Photo {
        Photo {
            small: vec![1],
            large: vec![seed; 10],
        }
    }

    fn input() -> Input {
        Input {
            note: String::new(),
            photos: vec![photo(2)],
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
        let two = Input {
            note: String::new(),
            photos: vec![photo(2), photo(3)],
        };
        store
            .add_entry_to_analyse(user, "entry-key", when, &two, budget, NOW)
            .expect("an entry");
        store
            .add_query(user, "query-key", &question, budget, NOW)
            .expect("a query");
        store
            .add_draft(user, "draft-key", &input(), budget, NOW)
            .expect("a draft");
        let first = store
            .next_job(budget, None)
            .expect("a job")
            .job
            .expect("the entry");
        let second = store
            .next_job(budget, None)
            .expect("a job")
            .job
            .expect("the query");
        let dishes = vec![DishEstimate {
            title: "Kaše".to_owned(),
            items: Vec::new(),
            flags: None,
            tip: None,
            typical: false,
        }];
        store
            .finish_job(&second.id, &Ok(Estimate::Dishes(dishes)))
            .expect("stored");

        store.clean_up(NOW + 30 * DAY, day).expect("cleaned");
        assert!(store.query(user, 1).is_ok());
        assert!(store.draft(user, 1).is_ok());
        let bytes = |id, seed, size| {
            let found = store.photo(user, id, &photo(seed).version(), size);
            found.map(|photo| photo.bytes).ok()
        };
        for seed in [2, 3] {
            assert_eq!(bytes(1, seed, Size::Large), Some(10));
        }

        store.clean_up(NOW + 30 * DAY + 1, day).expect("cleaned");
        assert!(store.query(user, 1).is_err());
        assert!(store.draft(user, 1).is_err());
        assert_eq!(bytes(3, 2, Size::Small), None);
        assert_eq!(bytes(2, 2, Size::Small), None);
        store.clean_up(NOW + 90 * DAY, day).expect("cleaned");
        for seed in [2, 3] {
            assert_eq!(
                bytes(1, seed, Size::Large),
                Some(10),
                "90 days in the diary"
            );
        }
        assert_eq!(store.photo_bytes().expect("a size"), 22);

        store.clean_up(NOW + 90 * DAY + 1, day).expect("cleaned");
        assert_eq!(store.photo_bytes().expect("a size"), 2);
        for seed in [2, 3] {
            assert_eq!(bytes(1, seed, Size::Large), None);
            assert_eq!(bytes(1, seed, Size::Small), Some(1));
        }
        let photo = store.entry(user, 1).expect("an entry").analysis;
        let view = serde_json::to_string(&photo).expect("JSON");
        assert_eq!(view.matches("\"large\":false").count(), 2, "{view}");
        drop(first);
    }
}
