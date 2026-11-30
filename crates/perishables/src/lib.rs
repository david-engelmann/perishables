//! Command-line adapter library for `perishables`.
//!
//! Exposes the attestation wire format in [`attest`], deterministic shell
//! completion scripts in [`completions`], the Attested Computation execution
//! engine in [`execute`], and structured report formatters in [`render`].

pub mod attest;
pub mod completions;
pub mod execute;
pub mod render;
