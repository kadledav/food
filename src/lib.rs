//! Jídelníček: a food diary that estimates meals from photos.

mod allowance;
mod analyst;
mod app;
mod assets;
mod auth;
mod claude;
pub mod config;
mod diet;
mod error;
mod estimate;
mod export;
mod http;
mod meal;
mod nutrition;
mod overview;
mod password;
mod photo;
mod profile;
pub mod server;
mod store;
mod target;
mod text;
mod throttle;
mod trend;
mod week;

pub use app::{Background, Service, reset_password};
