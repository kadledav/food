//! What a barcode stands for and whether it suits, before it is eaten.

use axum::extract::{Path, Query, State};
use axum::{Extension, Json};
use jiff::Timestamp;
use serde::Deserialize;

use super::{Answer, Me, Moment, Shared, now};
use crate::barcode::Barcode;
use crate::error::AppError;
use crate::nutrition::flags_of_names;
use crate::scan::{self, Question, Scan};

/// What to judge instead of what is suggested. With any of it nobody outside
/// is asked: the product was found before.
#[derive(Deserialize)]
pub struct Instead {
    amount: Option<f64>,
    /// Names separated by commas; empty for none of them.
    flags: Option<String>,
}

pub async fn show(
    State(app): Shared,
    Extension(me): Me,
    Path(code): Path<String>,
    Query(moment): Query<Moment>,
    Query(Instead { amount, flags }): Query<Instead>,
) -> Answer<Scan> {
    let user = me.account.id;
    let code: Barcode = code.parse().map_err(AppError::invalid)?;
    let when = moment.when(&app.now())?;
    let flags = flags.as_deref().map(flags_of_names).transpose();
    let flags = flags.map_err(AppError::Invalid)?;
    let found = if amount.is_some() || flags.is_some() {
        Ok(app.lookup.known(user, &code)?.ok_or(AppError::NotFound)?)
    } else {
        app.lookup.find(user, &code, now()).await?
    };
    let store = app.store.lock()?;
    let question = Question {
        store: &store,
        user,
        code,
        when,
        amount,
        flags,
    };
    let date_of = |second| {
        let moment = Timestamp::from_second(second).map_err(AppError::internal)?;
        Ok(moment.to_zoned(app.time_zone.clone()).date())
    };
    Ok(Json(scan::scan(question, found, date_of)?))
}
