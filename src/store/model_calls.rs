//! What was asked of the model and what it cost. Only numbers are kept, and
//! deleting a meal or a question deletes none of them.

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::Store;
use super::columns::Word;
use crate::error::AppError;
use crate::estimate::Task;
use crate::price::{MicroDollars, Paid};

/// So many whole months before the present one are kept: two years to compare.
const MONTHS: i32 = 24;

/// The first day whose calls are kept.
pub fn kept_from(today: Date) -> Date {
    today.first_of_month().saturating_sub(MONTHS.months())
}

/// Who asks for what.
#[derive(Debug, Clone, Copy)]
pub(super) struct Asked {
    pub user: i64,
    pub task: Task,
    pub precise: bool,
}

/// How a call goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Written {
    /// It is not over yet.
    Sent,
    Used,
    Unusable,
    Failed,
}

/// How a call ended.
#[derive(Debug)]
pub enum CallResult {
    /// With an answer that said what was asked.
    Used(Paid),
    /// With one that is of no use, but was paid.
    Unusable(Paid),
    /// Without any.
    Failed,
}

/// Says which call an answer belongs to.
#[derive(Debug, Clone, Copy)]
pub struct CallId(i64);

/// A call that is over.
#[derive(Debug)]
pub struct EndedCall {
    pub id: CallId,
    pub result: CallResult,
    pub ended: i64,
    pub day: Date,
}

/// The calls of one day or of more of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Calls {
    pub requests: u32,
    /// Of them those whose answer was of no use.
    pub unusable: u32,
    /// Of them those without an answer.
    pub failed: u32,
    /// In millionths of a dollar, of those whose price is known.
    pub cost: MicroDollars,
    /// Of how many answers it is not: then all cost at least so much.
    pub unpriced: u32,
}

impl std::ops::AddAssign for Calls {
    fn add_assign(&mut self, other: Self) {
        self.requests += other.requests;
        self.unusable += other.unusable;
        self.failed += other.failed;
        self.cost = self.cost.saturating_add(other.cost);
        self.unpriced += other.unpriced;
    }
}

/// Those of one account that are over, by days.
const SUMS: &str = "SELECT day, count(*), sum(result = 'unusable'), sum(result = 'failed'),
        coalesce(sum(cost), 0), sum(result <> 'failed' AND cost IS NULL)
     FROM model_call WHERE user_id = ?1 AND day BETWEEN ?2 AND ?3 AND result <> 'sent'
     GROUP BY day";
/// By the accounts, as the index is.
const FORGET: &str = "DELETE FROM model_call WHERE user_id IN (SELECT id FROM user) AND day < ?1";

impl Store {
    /// Written when it is sent, so that each has one row whatever happens to
    /// the server or to what it is about.
    pub(super) fn begin_model_call(
        &self,
        asked: Asked,
        now: i64,
        day: Date,
    ) -> Result<CallId, AppError> {
        self.db.execute(
            "INSERT INTO model_call (user_id, ended, day, task, precise, result)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                asked.user,
                now,
                Word(day),
                Word(asked.task),
                asked.precise,
                Word(Written::Sent)
            ],
        )?;
        Ok(CallId(self.db.last_insert_rowid()))
    }

    /// Only the first end of a call counts.
    pub fn end_model_call(&self, call: &EndedCall) -> Result<(), AppError> {
        let (result, paid) = match &call.result {
            CallResult::Used(paid) => (Written::Used, Some(paid)),
            CallResult::Unusable(paid) => (Written::Unusable, Some(paid)),
            CallResult::Failed => (Written::Failed, None),
        };
        let tokens = paid.map(|paid| paid.tokens).unwrap_or_default();
        self.db.execute(
            "UPDATE model_call SET ended = ?2, day = ?3, result = ?4, model = ?5, input = ?6,
                cache_written = ?7, cache_read = ?8, output = ?9, cost = ?10
             WHERE id = ?1 AND result = 'sent'",
            params![
                call.id.0,
                call.ended,
                Word(call.day),
                Word(result),
                paid.map(|paid| &paid.model),
                tokens.input,
                tokens.cache_written,
                tokens.cache_read,
                tokens.output,
                paid.and_then(|paid| paid.cost),
            ],
        )?;
        Ok(())
    }

    /// Which model answered, once the call is over.
    pub(super) fn model_of_call(&self, call: CallId) -> Result<Option<String>, AppError> {
        Ok(self.db.query_row(
            "SELECT model FROM model_call WHERE id = ?1",
            [call.0],
            |row| row.get(0),
        )?)
    }

    /// After a start: nobody waits for their answers any more.
    pub(super) fn fail_sent_calls(&self) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE model_call SET result = 'failed' WHERE result = 'sent'",
            [],
        )?;
        Ok(())
    }

    /// Only days with a call.
    pub fn model_calls(
        &self,
        user: i64,
        from: Date,
        to: Date,
    ) -> Result<Vec<(Date, Calls)>, AppError> {
        Ok(self
            .db
            .prepare_cached(SUMS)?
            .query_map(params![user, Word(from), Word(to)], |row| {
                let calls = Calls {
                    requests: row.get(1)?,
                    unusable: row.get(2)?,
                    failed: row.get(3)?,
                    cost: row.get(4)?,
                    unpriced: row.get(5)?,
                };
                Ok((row.get::<_, Word<_>>(0)?.0, calls))
            })?
            .collect::<Result<_, _>>()?)
    }

    /// To be called at every start; only the first one counts.
    pub fn start_counting(&self, today: Date) -> Result<(), AppError> {
        self.db.execute(
            "INSERT INTO counting (id, since) VALUES (1, ?1) ON CONFLICT DO NOTHING",
            [Word(today)],
        )?;
        Ok(())
    }

    /// The first day of which the calls and the use of accounts are known.
    pub fn counting_since(&self) -> Result<Date, AppError> {
        Ok(self
            .db
            .query_row("SELECT since FROM counting", [], |row| {
                row.get::<_, Word<_>>(0)
            })?
            .0)
    }

    pub(super) fn forget_model_calls(&self, today: Date) -> Result<(), AppError> {
        self.db.execute(FORGET, [Word(kept_from(today))])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::price::Tokens;

    fn paid(cost: Option<i64>) -> Paid {
        Paid {
            model: "claude-haiku-5-5".to_owned(),
            tokens: Tokens::default(),
            cost,
        }
    }

    fn begin(store: &Store, user: i64, day: Date) -> CallId {
        let asked = Asked {
            user,
            task: Task::Meal,
            precise: false,
        };
        store.begin_model_call(asked, 0, day).expect("a call")
    }

    fn end(store: &Store, id: CallId, day: Date, result: CallResult) {
        let ended = EndedCall {
            id,
            result,
            ended: 0,
            day,
        };
        store.end_model_call(&ended).expect("stored");
    }

    #[test]
    fn calls_are_kept_for_two_whole_years_and_this_month() {
        let store = Store::in_memory().expect("a store");
        let eva = store.add_first_admin("eva", "-", 0).expect("a user");
        let jan = store.add_account("jan", super::super::Role::User, "-", 0);
        let jan = jan.expect("a user").id;
        let day = |text: &str| text.parse::<Date>().expect("a day");
        for user in [eva, jan] {
            for one in ["2025-02-28", "2025-03-01", "2027-03-31"] {
                let call = begin(&store, user, day(one));
                end(&store, call, day(one), CallResult::Used(paid(Some(7))));
            }
        }
        store
            .clean_up(1_800_000_000, day("2027-03-31"))
            .expect("cleaned");
        for user in [eva, jan] {
            let left = store.model_calls(user, day("2020-01-01"), day("2030-01-01"));
            let left: Vec<_> = left.expect("calls").iter().map(|(day, _)| *day).collect();
            assert_eq!(left, [day("2025-03-01"), day("2027-03-31")]);
        }
    }

    #[test]
    fn an_unknown_price_is_none_and_a_failed_call_has_none() {
        let store = Store::in_memory().expect("a store");
        let eva = store.add_first_admin("eva", "-", 0).expect("a user");
        let day = Date::constant(2027, 3, 1);
        for result in [
            CallResult::Used(paid(Some(1_200))),
            CallResult::Used(paid(None)),
            CallResult::Unusable(paid(Some(300))),
            CallResult::Failed,
        ] {
            end(&store, begin(&store, eva, day), day, result);
        }
        // This one is not over.
        begin(&store, eva, day);
        let expected = Calls {
            requests: 4,
            unusable: 1,
            failed: 1,
            cost: 1_500,
            unpriced: 1,
        };
        let found = store.model_calls(eva, day, day).expect("calls");
        assert_eq!(found, [(day, expected)]);
    }

    #[test]
    fn an_attempt_counts_once() {
        let store = Store::in_memory().expect("a store");
        let eva = store.add_first_admin("eva", "-", 0).expect("a user");
        let day = Date::constant(2027, 3, 1);
        let answered = begin(&store, eva, day);
        end(&store, answered, day, CallResult::Used(paid(Some(7))));
        begin(&store, eva, day);
        // The server ended between the two steps of storing the first one.
        store.fail_sent_calls().expect("failed");
        end(&store, answered, day, CallResult::Failed);
        let expected = Calls {
            requests: 2,
            failed: 1,
            cost: 7,
            ..Calls::default()
        };
        let found = store.model_calls(eva, day, day).expect("calls");
        assert_eq!(found, [(day, expected)]);
    }

    #[test]
    fn sums_read_only_indexes() {
        let store = Store::in_memory().expect("a store");
        let sums = store.plan(SUMS);
        assert!(
            sums.contains("USING COVERING INDEX model_call_day"),
            "{sums}"
        );
        let old = store.plan(FORGET);
        assert!(old.contains("INDEX model_call_day"), "{old}");
    }
}
