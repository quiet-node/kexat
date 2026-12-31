//! Runs the published test vectors and the sealed bytes of `Vectors/known-answers/` against the
//! cryptography packages of ADR 0045 (ADR 0042, amendment of 2026-12-30, item 4).
//!
//! This crate has tests only. It holds no product code, and no other crate may depend on it.

#![cfg_attr(not(test), no_std)]

#[cfg(test)]
mod files;
#[cfg(test)]
mod json;
#[cfg(test)]
mod known_answers;
#[cfg(test)]
mod packages;
