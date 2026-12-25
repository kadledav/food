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

/// Who asked for what.
#[derive(Debug, Clone, Copy)]
pub struct Asked {
    pub user: i64,
    pub task: Task,
    pub precise: bool,
}

/// How a call ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallResult {
    /// With an answer that said what was asked.
    Used,
    /// With one that is of no use, but was paid.
    Unusable,
    /// Without any.
    Failed,
}

/// A call that is over.
#[derive(Debug)]
pub struct ModelCall {
    pub asked: Asked,
    pub result: CallResult,
    /// `None` only for one that failed.
    pub paid: Option<Paid>,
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

impl Store {
    pub fn add_model_call(&self, call: &ModelCall) -> Result<(), AppError> {
        let ModelCall {
            asked,
            result,
            paid,
            ended,
            day,
        } = call;
        let tokens = paid.as_ref().map(|paid| paid.tokens).unwrap_or_default();
        self.db.execute(
            "INSERT INTO model_call (user_id, ended, day, task, precise, result, model,
                input, cache_written, cache_read, output, cost)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                asked.user,
                ended,
                Word(day),
                Word(asked.task),
                asked.precise,
                Word(result),
                paid.as_ref().map(|paid| &paid.model),
                tokens.input,
                tokens.cache_written,
                tokens.cache_read,
                tokens.output,
                paid.as_ref().and_then(|paid| paid.cost),
            ],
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
            .prepare_cached(
                "SELECT day, count(*), sum(result = 'unusable'), sum(result = 'failed'),
                    coalesce(sum(cost), 0), sum(result <> 'failed' AND cost IS NULL)
                 FROM model_call WHERE user_id = ?1 AND day BETWEEN ?2 AND ?3 GROUP BY day",
            )?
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
        // By the accounts, as the index is.
        self.db.execute(
            "DELETE FROM model_call WHERE user_id IN (SELECT id FROM user) AND day < ?1",
            [Word(kept_from(today))],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::price::Tokens;

    fn call(user: i64, day: Date, result: CallResult, cost: Option<i64>) -> ModelCall {
        ModelCall {
            asked: Asked {
                user,
                task: Task::Meal,
                precise: false,
            },
            result,
            paid: (result != CallResult::Failed).then(|| Paid {
                model: "claude-haiku-5-5".to_owned(),
                tokens: Tokens::default(),
                cost,
            }),
            ended: 0,
            day,
        }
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
                let call = call(user, day(one), CallResult::Used, Some(7));
                store.add_model_call(&call).expect("stored");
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
        for (result, cost) in [
            (CallResult::Used, Some(1_200)),
            (CallResult::Used, None),
            (CallResult::Unusable, Some(300)),
            (CallResult::Failed, None),
        ] {
            store
                .add_model_call(&call(eva, day, result, cost))
                .expect("stored");
        }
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
    fn sums_read_only_indexes() {
        let store = Store::in_memory().expect("a store");
        let plan = |query: &str| {
            let mut plan = store
                .db
                .prepare(&format!("EXPLAIN QUERY PLAN {query}"))
                .expect("a query");
            let steps = plan.query_map([], |row| row.get::<_, String>(3));
            let steps = steps.expect("a plan").collect::<Result<Vec<_>, _>>();
            steps.expect("a plan").join("; ")
        };
        let calls = plan(
            "SELECT day, count(*), sum(result = 'failed'), sum(cost) FROM model_call
             WHERE user_id = 1 AND day BETWEEN '2026' AND '2027' GROUP BY day",
        );
        assert!(
            calls.contains("USING COVERING INDEX model_call_day"),
            "{calls}"
        );
        let old =
            plan("DELETE FROM model_call WHERE user_id IN (SELECT id FROM user) AND day < '2026'");
        assert!(old.contains("INDEX model_call_day"), "{old}");
        let meals = plan(
            "SELECT date, count(*) FROM entry
             WHERE user_id = 1 AND date BETWEEN '2026' AND '2027' GROUP BY date",
        );
        assert!(meals.contains("USING COVERING INDEX entry_day"), "{meals}");
        for table in ["photo", "further_photo"] {
            let bytes = plan(&format!(
                "SELECT sum(length(small) + coalesce(length(large), 0)) FROM {table}"
            ));
            assert!(bytes.contains("USING COVERING INDEX"), "{bytes}");
        }
    }
}
