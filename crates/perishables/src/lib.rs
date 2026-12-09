//! Command-line adapter library for `perishables`.
//!
//! Exposes the attestation wire format in [`attest`], deterministic shell
//! completion scripts in [`completions`], bundle scaffolding/hash upkeep in
//! [`bundle_ops`], the Attested Computation execution engine in [`execute`],
//! the JSON-RPC 2.0 MCP server in [`mcp`], and structured report formatters
//! in [`render`].

pub mod attest;
pub mod bundle_ops;
pub mod completions;
pub mod execute;
pub mod mcp;
pub mod render;
