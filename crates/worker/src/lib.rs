//! Brass Heavens playtest API on Cloudflare Workers: the Rust port of `worker/index.ts`.
//!
//! [`api`] is the handler, generic over the runtime; [`schema`] validates ingest batches; [`js`]
//! reproduces the JavaScript semantics both relied on. The Workers glue lives in `wasm.rs`.

pub mod api;
#[cfg(test)]
mod differential;
pub mod js;
#[cfg(test)]
mod mock;
pub mod schema;
#[cfg(target_arch = "wasm32")]
mod wasm;
