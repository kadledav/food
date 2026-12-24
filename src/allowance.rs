//! What a user may eat in a day and how much of it is left.

use jiff::civil::Date;
use serde::Serialize;

use crate::diet::Limits;
use crate::error::AppError;
use crate::nutrition::{Values, tenths};
use crate::store::Store;
use crate::target::Target;
use crate::trend;

/// Less than this part of the need is far too little energy for a day.
const LOW_SHARE: f64 = 2.0 / 3.0;
/// Under this it is far too little for anybody: diets with less energy are
/// only for people whom a doctor watches.
const LOW_KCAL: f64 = 800.0;

/// Fat of a day against its limits, by the upper estimates.
#[derive(Debug, Serialize)]
pub struct FatView {
    limits: Limits,
    eaten: f64,
    /// Never below zero.
    left: f64,
    /// Entries of the day whose fat nobody knows.
    missing: usize,
}

/// Energy of a day against its target.
#[derive(Debug, Serialize)]
pub struct EnergyView {
    target: f64,
    eaten: f64,
    /// Never below zero.
    left: f64,
    /// Entries of the day whose energy nobody knows.
    missing: usize,
}

/// What is left of a day after something was eaten, never below zero.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Left {
    /// Only with the diet.
    pub fat: Option<f64>,
    /// Only with a target.
    pub kcal: Option<f64>,
}

pub struct Allowance {
    /// Of the diet.
    pub limits: Option<Limits>,
    pub target: Option<Target>,
    /// Energy that keeps the weight by the formula. The one from the diary may
    /// be too low, and little food must not look fine because of little food.
    need: Option<f64>,
}

impl Allowance {
    pub fn new(store: &Store, user: i64, day: Date) -> Result<Self, AppError> {
        let (_, profile) = store.profile(user)?;
        let weight = trend::weight_on(store, user, day)?;
        Ok(Self {
            limits: profile.limits(),
            target: profile.target(weight, day),
            need: profile.usual_need(weight, day),
        })
    }

    pub fn left(&self, eaten: &Values) -> Left {
        let kcal = |target: Target| (target.kcal - eaten.kcal).max(0.0).round();
        Left {
            fat: self.limits.map(|limits| limits.left(eaten.fat_high)),
            kcal: self.target.map(kcal),
        }
    }

    pub fn fat(&self, eaten: &Values, missing: usize) -> Option<FatView> {
        self.limits.map(|limits| FatView {
            limits,
            eaten: tenths(eaten.fat_high),
            left: limits.left(eaten.fat_high),
            missing,
        })
    }

    pub fn energy(&self, eaten: &Values, missing: usize) -> Option<EnergyView> {
        let left = self.left(eaten).kcal?;
        Some(EnergyView {
            target: self.target?.kcal,
            eaten: eaten.kcal.round(),
            left,
            missing,
        })
    }

    /// The most fat for a day: the limit of the diet, or else the target.
    pub fn fat_goal(&self) -> Option<f64> {
        let limit = self.limits.map(|limits| limits.day);
        limit.or(self.target.map(|target| target.fat))
    }

    /// The fat to compare with `fat_goal`: a limit is kept by the upper
    /// estimate, a target by the likely fat.
    pub fn fat_of(&self, values: &Values) -> f64 {
        if self.limits.is_some() {
            values.fat_high
        } else {
            values.fat
        }
    }

    /// Under this a day has far too little energy. A target set by hand does
    /// not make it less.
    pub fn low_energy(&self) -> f64 {
        let usual = self.need.or(self.target.map(|target| target.kcal));
        let low = usual.map_or(LOW_KCAL, |kcal| kcal * LOW_SHARE);
        low.max(LOW_KCAL).round()
    }
}
