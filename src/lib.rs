//! Jídelníček: a food diary that estimates meals from photos.

mod allowance;
mod analyst;
mod app;
mod assets;
mod auth;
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
mod meal;
mod need;
mod nutrition;
mod overview;
mod password;
mod patterns;
mod photo;
mod profile;
mod report;
pub mod server;
mod sitting;
mod store;
mod suggestions;
mod summary;
mod target;
mod text;
mod throttle;
mod trend;
mod trouble;
mod week;

pub use app::{Background, Service, reset_password};
