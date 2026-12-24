//! Synra text and file exchange. All system operations go through Synra.
#![forbid(unsafe_code)]
#![cfg(any(target_arch = "wasm32", test))]
#![cfg_attr(test, allow(dead_code))]

mod exchange;
mod files;
#[cfg(target_arch = "wasm32")]
mod guest;
mod page;
mod pull;
mod receiver;
#[cfg(test)]
mod tests;
