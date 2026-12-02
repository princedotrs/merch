//! Task management API: email 2FA login, JWT auth, role-based access,
//! task assignment and per-user cached task views.

pub mod app;
pub mod auth;
pub mod cache;
pub mod config;
pub mod dev;
pub mod email;
pub mod error;
pub mod models;
pub mod seed;
pub mod state;
pub mod tasks;
pub mod users;

pub use app::build_router;
pub use state::AppState;
