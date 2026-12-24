//! Jídelníček: a food diary that estimates meals from photos.

mod allowance;
mod analyst;
mod app;
mod assets;
mod auth;
mod barcode;
mod chance;
mod claude;
pub mod config;
mod days;
#[cfg(test)]
mod dice;
mod diet;
mod error;
mod estimate;
mod export;
mod habits;
mod http;
mod lookup;
mod meal;
mod need;
mod nutrition;
mod open_food_facts;
mod overview;
mod password;
mod patterns;
mod photo;
mod product;
mod profile;
mod recipe;
mod report;
mod scan;
pub mod server;
mod serving;
mod sitting;
mod store;
mod suggestions;
mod summary;
mod target;
mod text;
mod throttle;
mod trend;
mod trouble;
mod unknown;
mod week;

pub use app::{Background, Service, reset_password};
