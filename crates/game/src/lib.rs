//! Brass Heavens in the browser. Platform-independent pieces live in modules here so they can be
//! tested natively; `main.rs` mounts the Leptos app.

pub mod audio;
pub mod browser;
pub mod crank_governor;
pub mod format;
pub mod game;
pub mod harmonist_client;
pub mod helpers;
pub mod pacing;
pub mod playtest;
pub mod render;
pub mod saveguard;
pub mod store;
pub mod tablock;
pub mod telemetry;
pub mod ui;
