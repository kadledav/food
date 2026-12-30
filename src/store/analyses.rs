//! Requests to the model: their input, their state and the daily limit. The
//! same for diary entries and for queries; only the last step, storing the
//! estimate, differs.

use jiff::civil::Date;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::Store;
use super::columns::{Json, Word};
use super::model_calls::{Asked, CallId};
use super::photos::PhotoView;
use crate::error::AppError;
use crate::estimate::{
    Answered, Estimate, Failure, MAX_ANSWER_CHARS, MAX_CORRECTION_CHARS, MAX_NOTE_CHARS,
    MAX_RECIPE_CHARS, Question, Request, Task,
};
use crate::models::Setting;
use crate::photo::Photo;
use crate::text::{fits, tidy, tidy_lines};

const DAY: i64 = 24 * 3600;
/// Most inputs of one user kept from the last 24 hours when no estimate is
/// left for them. Far more than anybody eats; without it one could fill the
/// disk with photos.
const MAX_WITHOUT_ESTIMATE: u32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Waits for the worker; nothing was sent yet.
    Pending,
    Running,
    Done,
    Failed,
}

/// What the user gives the model to look at.
#[derive(Debug)]
pub struct Input {
    pub note: String,
    /// In the order in which they are shown.
    pub photos: Vec<Photo>,
}

/// The daily limit and the day it is counted for.
#[derive(Debug, Clone, Copy)]
pub struct Budget {
    pub day: Date,
    /// For accounts without one of their own.
    pub limit: u32,
}

/// Another go, always asked for by the user.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Restart {
    /// Use the stronger model? Without it an answer goes to the model that
    /// asked, and everything else to the usual one.
    pub precise: Option<bool>,
    /// To the question of the last estimate.
    pub answer: Option<String>,
    /// Instead of the old one.
    pub note: Option<String>,
    /// What is wrong with the entry as it is, in one sentence. Then only this
    /// is changed and nothing is estimated from the photo and the note.
    pub correction: Option<String>,
}

impl Restart {
    fn checked_correction(&self) -> Result<Option<String>, AppError> {
        let Some(sentence) = &self.correction else {
            return Ok(None);
        };
        if self.answer.is_some() || self.note.is_some() {
            return Err(AppError::invalid("Požadavek nemá správný tvar."));
        }
        let sentence = tidy(sentence);
        if sentence.is_empty() || !fits(&sentence, MAX_CORRECTION_CHARS) {
            return Err(AppError::invalid(format!(
                "Oprava musí mít 1 až {MAX_CORRECTION_CHARS} znaků."
            )));
        }
        Ok(Some(sentence))
    }
}

/// One request to be sent.
#[derive(Debug)]
pub struct Job {
    pub id: JobId,
    pub request: Request,
}

/// What the worker is to do next.
#[derive(Debug)]
pub struct Next {
    pub job: Option<Job>,
    /// Some that waited are over instead: their account may ask nothing now.
    pub refused: bool,
}

/// Says which request an answer belongs to.
#[derive(Debug)]
pub struct JobId {
    pub(super) id: i64,
    /// One more with every run and with every change of the values by hand.
    pub(super) attempt: i64,
    /// Of an entry by a sentence.
    pub(super) is_correction: bool,
    /// The sentence of a correction, else the note. The analysis may have another
    /// one before the answer comes.
    pub(super) words: String,
    /// Where to write what it cost; `None` when nobody is asked.
    pub call: Option<CallId>,
}

#[derive(Debug, Serialize)]
pub struct AnalysisView {
    #[serde(skip)]
    task: Task,
    pub state: State,
    pub precise: bool,
    pub note: String,
    /// The one that the present values were estimated from, `None` when nobody
    /// knows.
    #[serde(skip)]
    pub(super) found_by: Option<String>,
    pub failure: Option<FailureView>,
    pub question: Option<Question>,
    /// An earlier question that was answered.
    #[serde(skip)]
    pub asked: Option<String>,
    /// What the user said to it.
    pub answer: Option<String>,
    /// The sentence of the last run, when it was a correction.
    pub correction: Option<String>,
    /// The first one, which stands for all of them.
    pub photo: Option<PhotoView>,
    /// The others of the same meal.
    pub more_photos: Vec<PhotoView>,
}

impl AnalysisView {
    /// Is there anything to estimate from again?
    pub(super) fn check_input(&self) -> Result<(), AppError> {
        match &self.photo {
            Some(photo) if !photo.large => Err(AppError::invalid(
                "Původní fotka už je smazaná, hodnoty jde jen opravit.",
            )),
            None if self.note.is_empty() => Err(AppError::invalid(
                "Tenhle záznam je zapsaný ručně, hodnoty jde jen opravit.",
            )),
            _ => Ok(()),
        }
    }

    pub fn failure(&self) -> Option<Failure> {
        self.failure.as_ref().map(|failure| failure.code)
    }

    /// Will there be another estimate?
    pub fn is_under_way(&self) -> bool {
        matches!(self.state, State::Pending | State::Running)
    }
}

#[derive(Debug, Serialize)]
pub struct FailureView {
    code: Failure,
    message: &'static str,
}

/// Why nothing came of a request, in words that are true of what it was for.
fn said(failure: Failure, task: Task, is_correction: bool) -> &'static str {
    if is_correction {
        failure.message_of_correction()
    } else {
        failure.message(task)
    }
}

/// What the user wrote about the food; without a photo it is needed.
fn checked_note(task: Task, note: &str, has_photo: bool) -> Result<String, AppError> {
    // The lines of a recipe are its ingredients.
    let (note, what, limit) = match task {
        Task::Recipe => (tidy_lines(note), "Recept", MAX_RECIPE_CHARS),
        Task::Meal | Task::Dishes | Task::Label => (tidy(note), "Poznámka", MAX_NOTE_CHARS),
    };
    if !fits(&note, limit) {
        return Err(AppError::invalid(format!(
            "{what} může mít nejvýš {limit} znaků."
        )));
    }
    if note.is_empty() && !has_photo {
        return Err(AppError::invalid("Přidej fotku nebo napiš, co to je."));
    }
    Ok(note)
}

impl Store {
    /// Counts one more request, or says why there may be none.
    fn spend(&self, user: i64, budget: Budget) -> Result<Result<(), Failure>, AppError> {
        let limit = self.account(user)?.daily_analyses.unwrap_or(budget.limit);
        if limit == 0 {
            return Ok(Err(Failure::NotAllowed));
        }
        // One statement, so of two at once only one can be the last.
        let counted = self.db.execute(
            "INSERT INTO usage (user_id, day, count) VALUES (?1, ?2, 1)
             ON CONFLICT DO UPDATE SET count = count + 1 WHERE count < ?3",
            params![user, Word(budget.day), limit],
        )?;
        Ok(if counted > 0 {
            Ok(())
        } else {
            Err(Failure::DailyLimit)
        })
    }

    pub fn analyses_spent(&self, user: i64, day: Date) -> Result<u32, AppError> {
        Ok(self
            .db
            .query_row(
                "SELECT count FROM usage WHERE user_id = ?1 AND day = ?2",
                params![user, Word(day)],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0))
    }

    fn check_space(&self, user: i64, now: i64) -> Result<(), AppError> {
        let stored: u32 = self.db.query_row(
            "SELECT count(*) FROM analysis WHERE user_id = ?1 AND queued > ?2",
            [user, now - DAY],
            |row| row.get(0),
        )?;
        // A meal of more photos takes the place of so many.
        let stored = stored + self.count_further_photos(user, now - DAY)?;
        if stored < MAX_WITHOUT_ESTIMATE {
            return Ok(());
        }
        Err(AppError::TooMany(format!(
            "Za jeden den jde poslat nejvýš {MAX_WITHOUT_ESTIMATE} fotek a popisů. \
             Tohle zůstane v telefonu a odešle se později."
        )))
    }

    /// Stores the input and queues it. Over the daily limit it is stored too,
    /// as failed: what somebody ate must not get lost. Only when there is far
    /// too much of it, it has to wait where it is.
    pub(super) fn add_analysis(
        &self,
        user: i64,
        task: Task,
        input: &Input,
        budget: Budget,
        now: i64,
    ) -> Result<i64, AppError> {
        let most = task.most_photos();
        if input.photos.len() > most {
            return Err(AppError::invalid(match most {
                1 => "Tady jde poslat jen jednu fotku.".to_owned(),
                _ => format!("K jednomu jídlu jdou nejvýš {most} fotky."),
            }));
        }
        let note = checked_note(task, &input.note, !input.photos.is_empty())?;
        let (state, failure) = match self.spend(user, budget)? {
            Ok(()) => (State::Pending, None),
            Err(failure) => {
                self.check_space(user, now)?;
                (State::Failed, Some(Word(failure)))
            }
        };
        self.db.execute(
            "INSERT INTO analysis (user_id, task, state, failure, note, queued, answers_kept)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)",
            params![user, Word(task), Word(state), failure, note, now],
        )?;
        let id = self.db.last_insert_rowid();
        self.add_photos(id, &input.photos, now)?;
        Ok(id)
    }

    /// Queues the same input again. The caller has checked whose it is.
    pub(super) fn restart_analysis(
        &self,
        user: i64,
        id: i64,
        restart: &Restart,
        budget: Budget,
        now: i64,
    ) -> Result<(), AppError> {
        let view = self.analysis(id)?;
        if view.is_under_way() {
            return Err(AppError::conflict("Rozbor už běží."));
        }
        let correction = restart.checked_correction()?;
        if correction.is_none() {
            view.check_input()?;
        }
        let note = match &restart.note {
            None => view.note,
            Some(note) => checked_note(view.task, note, view.photo.is_some())?,
        };
        let precise = restart
            .precise
            .unwrap_or(restart.answer.is_some() && view.precise);
        let answered = match &restart.answer {
            None => None,
            Some(answer) => {
                let answer = tidy(answer);
                if answer.is_empty() || !fits(&answer, MAX_ANSWER_CHARS) {
                    return Err(AppError::invalid(format!(
                        "Odpověď musí mít 1 až {MAX_ANSWER_CHARS} znaků."
                    )));
                }
                let question = view.question.ok_or_else(AppError::stale)?;
                Some((question.text, answer))
            }
        };
        if let Err(failure) = self.spend(user, budget)? {
            return Err(AppError::invalid(said(
                failure,
                view.task,
                correction.is_some(),
            )));
        }
        let (asked, answer) = answered.unzip();
        self.db.execute(
            "UPDATE analysis SET state = 'pending', attempt = attempt + 1, precise = ?2,
                failure = NULL, queued = ?3, asked = coalesce(?4, asked), answer = coalesce(?5, answer), note = ?6,
                correction = ?7
             WHERE id = ?1",
            params![id, precise, now, asked, answer, note, correction],
        )?;
        Ok(())
    }

    /// Something to correct an entry by that was written without the model.
    pub(super) fn add_empty_analysis(&self, user: i64, now: i64) -> Result<i64, AppError> {
        self.db.execute(
            "INSERT INTO analysis (user_id, task, state, note, queued, answers_kept)
             VALUES (?1, ?2, ?3, '', ?4, 1)",
            params![user, Word(Task::Meal), Word(State::Done), now],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    /// The user gave the values by hand: an answer on its way is not wanted
    /// any more, nor is the question.
    pub(super) fn settle_analysis(&self, id: i64) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE analysis SET state = 'done', attempt = attempt + 1, failure = NULL,
                question = NULL
             WHERE id = ?1",
            [id],
        )?;
        Ok(())
    }

    /// The last run was taken back, so the question before it is open again.
    pub(super) fn forget_run(&self, id: i64, question: Option<&Question>) -> Result<(), AppError> {
        self.settle_analysis(id)?;
        self.db.execute(
            "UPDATE analysis SET correction = NULL, question = ?2,
                asked = CASE WHEN ?2 IS NULL THEN asked END,
                answer = CASE WHEN ?2 IS NULL THEN answer END
             WHERE id = ?1",
            params![id, question.map(Json)],
        )?;
        Ok(())
    }

    /// The values are those that this note has found, not a later one.
    pub(super) fn bring_note_back(&self, id: i64, note: &str) -> Result<(), AppError> {
        self.db.execute(
            "UPDATE analysis SET note = ?2, found_by = ?2 WHERE id = ?1",
            params![id, note],
        )?;
        Ok(())
    }

    /// Another note for an analysis that has not started yet, `None` as soon as
    /// it has: then the model does not see it any more.
    pub(super) fn change_note(&self, id: i64, note: &str) -> Result<Option<()>, AppError> {
        let note = checked_note(Task::Meal, note, self.analysis(id)?.photo.is_some())?;
        let changed = self.db.execute(
            "UPDATE analysis SET note = ?2
             WHERE id = ?1 AND state = 'pending' AND correction IS NULL",
            params![id, note],
        )?;
        Ok((changed > 0).then_some(()))
    }

    pub(super) fn drop_question(&self, id: i64) -> Result<(), AppError> {
        self.db
            .execute("UPDATE analysis SET question = NULL WHERE id = ?1", [id])?;
        Ok(())
    }

    /// With all of its photos.
    pub(super) fn remove_analysis(&self, id: i64) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM analysis WHERE id = ?1", [id])?;
        Ok(())
    }

    pub(super) fn analysis(&self, id: i64) -> Result<AnalysisView, AppError> {
        let mut view = self
            .db
            // `large IS NOT NULL` would read all of the photo here.
            .prepare_cached(
                "SELECT state, precise, note, failure, question, answer, version,
                    typeof(large) <> 'null', correction, task, asked, found_by
                 FROM analysis LEFT JOIN photo ON analysis_id = id WHERE id = ?1",
            )?
            .query_row([id], |row| {
                let state = row.get::<_, Word<State>>(0)?.0;
                let task = row.get::<_, Word<Task>>(9)?.0;
                let correction: Option<String> = row.get(8)?;
                let failure = row.get::<_, Option<Word<Failure>>>(3)?;
                Ok(AnalysisView {
                    task,
                    state,
                    precise: row.get(1)?,
                    note: row.get(2)?,
                    found_by: row.get(11)?,
                    failure: failure.map(|Word(code)| FailureView {
                        code,
                        message: said(code, task, correction.is_some()),
                    }),
                    question: row
                        .get::<_, Option<Json<_>>>(4)?
                        .map(|Json(question)| question)
                        // It is of the values, and waits with them for the end.
                        .filter(|_| matches!(state, State::Done | State::Failed)),
                    asked: row.get(10)?,
                    answer: row.get(5)?,
                    correction,
                    photo: PhotoView::read(row, id, 6)?,
                    more_photos: Vec::new(),
                })
            })?;
        if view.photo.is_some() {
            view.more_photos = self.further_photos(id)?;
        }
        Ok(view)
    }

    // ── for the worker ─────────────────────────────────────────────────────

    /// After a start: requests that were on their way may have been paid for,
    /// so they are not sent again without asking. Their answers never came.
    /// Returns how many.
    pub fn fail_interrupted(&self) -> Result<usize, AppError> {
        self.atomically(|store| {
            store.fail_sent_calls()?;
            Ok(store.db.execute(
                "UPDATE analysis SET state = 'failed', failure = ?1 WHERE state = 'running'",
                [Word(Failure::Interrupted)],
            )?)
        })
    }

    /// What waits is not sent any more once its account may ask nothing. A
    /// limit that is only lower than before changes nothing for it.
    /// Returns whether any waited.
    pub fn refuse_waiting(&self, usual_limit: u32) -> Result<bool, AppError> {
        let refused = self
            .db
            .prepare_cached(
                "UPDATE analysis SET state = 'failed', failure = ?1
                 WHERE state = 'pending' AND user_id IN
                    (SELECT id FROM user WHERE coalesce(daily_analyses, ?2) = 0)",
            )?
            .execute(params![Word(Failure::NotAllowed), usual_limit])?;
        Ok(refused > 0)
    }

    /// Claims the oldest waiting request. `sent` is the time of the call of the
    /// model, `None` when there is no model to call.
    pub fn next_job(&self, budget: Budget, sent: Option<i64>) -> Result<Next, AppError> {
        self.atomically(|store| {
            Ok(Next {
                refused: store.refuse_waiting(budget.limit)?,
                job: store.claim_job(budget.day, sent)?,
            })
        })
    }

    fn claim_job(&self, day: Date, sent: Option<i64>) -> Result<Option<Job>, AppError> {
        let claimed = self
            .db
            .prepare_cached(
                "UPDATE analysis SET state = 'running' WHERE id = (
                    SELECT id FROM analysis WHERE state = 'pending' ORDER BY queued, id LIMIT 1
                 ) RETURNING id, attempt, user_id, task, precise, note, asked, answer,
                    correction",
            )?
            .query_row([], |row| {
                let answered = row.get::<_, Option<String>>(6)?.zip(row.get(7)?);
                let note: String = row.get(5)?;
                let correction: Option<String> = row.get(8)?;
                Ok((
                    correction.clone(),
                    row.get::<_, i64>(2)?,
                    Job {
                        id: JobId {
                            id: row.get(0)?,
                            attempt: row.get(1)?,
                            is_correction: correction.is_some(),
                            words: correction.unwrap_or_else(|| note.clone()),
                            call: None,
                        },
                        request: Request {
                            task: row.get::<_, Word<_>>(3)?.0,
                            precise: row.get(4)?,
                            models: Setting::default(),
                            photos: Vec::new(),
                            note,
                            hand_cm: None,
                            diet: false,
                            answered: answered
                                .map(|(question, answer)| Answered { question, answer }),
                            amendment: None,
                        },
                    },
                ))
            })
            .optional()?;
        let Some((correction, user, mut job)) = claimed else {
            return Ok(None);
        };
        job.request.models = self.models(user)?.setting;
        let (_, profile) = self.profile(user)?;
        // Nothing in a recipe is measured by a hand.
        let is_recipe = job.request.task == Task::Recipe;
        job.request.hand_cm = profile.hand_cm.filter(|_| !is_recipe);
        job.request.diet = profile.diet.enabled;
        match correction {
            Some(sentence) => {
                job.request.amendment = Some(self.amendment(job.id.id, sentence)?);
            }
            None => job.request.photos = self.photos_to_send(job.id.id)?,
        }
        if let Some(now) = sent {
            let asked = Asked {
                user,
                task: job.request.task,
                precise: job.request.precise,
            };
            job.id.call = Some(self.begin_model_call(asked, now, day)?);
        }
        Ok(Some(job))
    }

    /// Stores the answer. When the user deleted or changed the entry meanwhile,
    /// it changes nothing and is only kept as what the model said. Returns whether it was stored. After an error nothing was,
    /// and it can be tried again. The call is to be ended before: that says
    /// which model it was.
    pub fn finish_job(
        &self,
        id: &JobId,
        outcome: &Result<Estimate, Failure>,
    ) -> Result<bool, AppError> {
        self.atomically(|store| {
            let (state, failure) = match outcome {
                Ok(_) => (State::Done, None),
                Err(failure) => (State::Failed, Some(Word(*failure))),
            };
            let waiting = store
                .db
                .query_row(
                    "UPDATE analysis SET state = ?3, failure = ?4
                     WHERE id = ?1 AND attempt = ?2 AND state = 'running'
                     RETURNING user_id",
                    params![id.id, id.attempt, Word(state), failure],
                    |row| row.get(0),
                )
                .optional()?;
            // Here all answers pass, whatever they were asked for.
            if let Ok(Estimate::Meal(meal)) = outcome {
                store.keep_answer(id, meal)?;
            }
            let Some(user) = waiting else {
                return Ok(false);
            };
            match outcome {
                Ok(Estimate::Meal(meal)) if id.is_correction => store.amend_entry(id.id, meal)?,
                Ok(Estimate::Meal(meal)) => {
                    store.fill_entry(user, id.id, meal)?;
                    // One question at most.
                    store.db.execute(
                        "UPDATE analysis SET question = CASE WHEN answer IS NULL THEN ?2 END,
                            found_by = note
                         WHERE id = ?1",
                        params![id.id, meal.question.as_ref().map(Json)],
                    )?;
                }
                Ok(Estimate::Dishes(dishes)) => store.fill_query(id.id, dishes, None)?,
                Ok(Estimate::Label(label)) => store.fill_query(id.id, &[], Some(label))?,
                Ok(Estimate::Recipe(recipe)) => store.fill_draft(id.id, recipe)?,
                Err(_) => {}
            }
            Ok(true)
        })
    }
}
