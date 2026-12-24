//! What a barcode stands for and whether it suits, before it is eaten.

use axum::extract::{Path, Query, State};
use axum::{Extension, Json};
use jiff::Timestamp;
use serde::Deserialize;

use super::{Answer, Me, Moment, Shared, now};
use crate::barcode::Barcode;
use crate::error::AppError;
use crate::scan::{self, Question, Scan};

#[derive(Deserialize)]
pub struct HowMuch {
    /// With it nobody outside is asked: the product was found before.
    amount: Option<f64>,
}

pub async fn show(
    State(app): Shared,
    Extension(me): Me,
    Path(code): Path<String>,
    Query(moment): Query<Moment>,
    Query(HowMuch { amount }): Query<HowMuch>,
) -> Answer<Scan> {
    let user = me.account.id;
    let code: Barcode = code.parse().map_err(AppError::invalid)?;
    let when = moment.when(&app.now())?;
    let found = match amount {
        Some(_) => Ok(app.lookup.known(user, &code)?.ok_or(AppError::NotFound)?),
        None => app.lookup.find(user, &code, now()).await?,
    };
    let store = app.store.lock()?;
    let question = Question {
        store: &store,
        user,
        code,
        when,
        amount,
    };
    let date_of = |second| {
        let moment = Timestamp::from_second(second).map_err(AppError::internal)?;
        Ok(moment.to_zoned(app.time_zone.clone()).date())
    };
    Ok(Json(scan::scan(question, found, date_of)?))
}
