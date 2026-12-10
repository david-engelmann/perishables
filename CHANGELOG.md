# Changelog

All notable changes to `perishables` and its published planted-defect corpus are recorded in this file.

## [0.4.0] - 2026-12-10

### Added

- `EMPTY_BUNDLE` finding and planted-defect fixture (`corpus/fixtures/t10-empty-bundle`) so bundles with zero OKF concepts fail closed unless `--allow-empty` (`allow-empty: "true"` in `action.yml`) is explicitly supplied.
- Multi-file Cube directory/glob support alongside richer semantic extractors (dbt SQL/semantic graph checks, LookML `extends` / view-field / derived-table / nested fan-trap checks, Databricks Genie, Snowflake, and AtScale).
- MCP server parity (`--allow-empty`, `drift`, `grade`) matching the CLI and Python SDK (`allow_empty`, `refresh_hashes`, `init`, `grade_cube` multi-file input).
- Composite GitHub Action SHA-256 checksum verification (`SHA256SUMS` fail-closed download check) and `allow-empty` input.

### Changed

- Interactive WebAssembly playground upgraded with 6 curated presets (OKF, LookML, dbt, Apache OSI, Snowflake, Databricks), live SVG concept/dependency diagrams, inline findings/SARIF/GitHub-annotation tabs, and fail-closed `Attested Computation` sandbox reporting.
- Fail-closed `Attested Computation` execution checking declared Python helpers and strict sandbox constraints.

## [0.3.0] - 2026-12-09

### Added

- Zero-dependency JSON-RPC 2.0 MCP stdio server (`perishables mcp`, module `perishables::mcp`) exposing `perishables_audit`, `perishables_drift`, and `perishables_grade` over `perishables_semantic::parse_json` without external crates or ambient clock reads.
- `perishables init <DIR> --as-of <YYYY-MM-DD>` bundle scaffolder and `perishables refresh-hashes <BUNDLE> [--check]` SHA-256 verification and upkeep command, plus `.pre-commit-hooks.yaml` hooks (`perishables-drift`, `perishables-refresh-hashes`, `perishables-grade`) and updated Bash, Zsh, Fish, and PowerShell completions.
- In-memory `Bundle::from_entries` constructor in `perishables-core` and interactive WebAssembly Trust-Decay and Semantic Grader playground (`playground/`, hosted in the documentation book).
- GitHub Linguist `.gitattributes` classifications keeping Rust as primary language and monthly grouped `github-actions` Dependabot updates.

## [0.2.2] - 2026-12-08

### Added

- Added `docs/DESIGN-NOTES.md` covering the point-in-time trust problem, zero-dependency architecture, and measured verification outputs across the 21-fixture OKF corpus, LookML project grading, and Apache Ossie (`audit-osi`) checks, and published it in the mdBook handbook and documentation index.

### Changed

- Updated SHA-pinned `taiki-e/install-action` to `v2.90.14` and bumped default `v0.2.2` version pins across `action.yml`, `install.sh`, `install.ps1`, and published-artifact verification workflows.

## [0.2.1] - 2026-12-03

### YAML frontmatter folding and flow collections (`perishables-core`, `corpus/`)

- Taught the OKF YAML frontmatter parser plain-scalar line folding (space joins across continuation lines, line feeds across blank-line separations), eliminating false-positive `UNRESOLVED_CITATION` findings on producer bundles whose `description` spans multiple lines (`#41`, `corpus` `0.2.1`, `clean-wrapped-description`).
- Taught the frontmatter reader to accumulate multi-line YAML flow collections (`{...}` and `[...]`) in both mapping-value and list-item positions with incremental linear-time bracket balancing before parsing, closing a false-pass class where wrapped flow `generated` blocks hid timestamps from currency checks (`#42`, `corpus` `0.2.2`, 21 fixtures with `t1-flow-generated`).

### Documentation, examples, and CI gates (`README.md`, `docs/`, `examples/`, `.github/workflows/`)

- Added a `Run it from a clone` walkthrough with real output, a `Scope and boundaries` table, a PowerShell `install.ps1` quickstart snippet, and related repository links to `README.md`, plus surface audit refinements across `README.md`, `book/`, `AGENTS.md`, and `docs/CLAIMS.md` (`#32`, `#35`).
- Added `examples/osi_audit_walkthrough.sh` and its captured output `examples/osi_audit_walkthrough.out` exercising `perishables audit-osi` on every pull request alongside `shellcheck`, completed `docs/README.md`, refreshed the upstream OSI interop record at `a12b9e4`, and scoped the OSI ontology and mapping layer in `docs/DESIGN-OSI-ONTOLOGY.md` (`#34`, `#36`, `#37`).
- Updated SHA-pinned GitHub Actions (`taiki-e/install-action` `v2.90.11`, `actions/setup-python` `v7.1.0`, `actions/attest-build-provenance` `v4.2.2`) and default `v0.2.1` pins across `action.yml`, `install.sh`, `install.ps1`, and verification workflows.

## [0.2.0] - 2026-11-30

### OSI audit surface (`perishables-semantic`, `perishables`)

- Added `audit-osi`, a structural audit of OSI (Open Semantic Interchange) semantic model documents beside the existing `grade-ossie` reader: key integrity, relationship endpoints, shared-namespace collisions, synonym claim conflicts, legacy document shapes, and the full Metric Scoping rule set over every expression form a document carries. The audit reads the current flat document shape and returns findings from a closed seven-code set. Its design record, including the interop run against the upstream project's examples and compliance ladder, is `docs/DESIGN-OSI.md`.
- Fixed a false positive the interop refresh caught on the upstream Scott model, where a CAST type name was read as a field reference. A linear type mask over expression tokens now excludes cast type specifications from reference scanning, and casting an undeclared field still draws its finding.

### Attestation wire format (`perishables`, `python/perishables`)

- Added `--attest` and `--attest-dsse` to the audit command: re-execution verdicts are emitted as in-toto Statements, and with the second flag as DSSE envelopes carrying the exact statement bytes with an empty signature list, following the shared fleet envelope discipline recorded in `docs/ATTESTATION.md`. Statements are emitted only for computations that bound an artifact, and the flags refuse to share stdout with a structured report format. The Python SDK gains an `attest()` function returning the parsed statements or envelopes.

### Design records (`docs/`)

- Recorded the COGX origin-header grading (`docs/DESIGN-COGX.md`): headers in a real Cognee export carry provenance with no verification event behind them, and are worth a source citation, not a tier.
- Recorded the Graphiti supersession reference comparison (`docs/DESIGN-GRAPHITI.md`): an end date is a truth boundary in Graphiti and a review boundary here, and the two are never mapped onto each other.
- Recorded the RDF 1.2 triple-term interchange mapping for claim-level provenance (`docs/DESIGN-TRIPLE-TERMS.md`) and the Lemma-signed bundle evidence class (`docs/DESIGN-LEMMA-EVIDENCE.md`).

## [0.1.4] - 2026-11-29

### Windows installer, workflow pinning, and surface audit fixes (`install.ps1`, `.github/workflows/`, `README.md`, `docs/`)

- Added `install.ps1`, the PowerShell counterpart of `install.sh`, giving the shipped Windows release zip the installer it lacked: latest-release resolution with a pinned fallback, mandatory `SHA256SUMS` verification before extraction, fail-closed behavior on a missing, malformed, or mismatched digest, and a version check of the staged binary before it replaces an existing install. `clean-install.yml` gains a `windows-latest` leg, and `verify-published.yml` gains `install-script` and `install-script-windows` jobs so the release install path is exercised by the weekly published-artifact proof.
- Pinned every GitHub Actions reference in the workflows to a full commit SHA with a version comment, including the two references that floated on moving branches (`pypa/gh-action-pypi-publish` `release/v1` and `rust-lang/crates-io-auth-action` `v1`). No action version changed. The parity assessment against verirun, including what was declined and why, is recorded in `docs/HARDENING-PARITY-2026-11-28.md`.
- Closed the whole-surface audit of `README.md`, the documentation book, and the SVG diagrams (record in `docs/AUDIT-SURFACE-2026-11-28.md`): two README finding-trigger lines that understated their rules now match the implementation, `docs/CLAIMS.md` maps all six cross-ecosystem finding codes to the fixtures that plant them, and the architecture diagrams' ground-truth row names both of its codes.
- Brought the Python SDK's embedded shell completion scripts back to byte parity with the Rust library after the `completions` subcommand wiring, pinned by tests on both sides.
- Added `docs/BUILD-ROUNDS.md` indexing the eighteen maintainer build round records, and corrected the installers' stale default version pins.

## [0.1.3] - 2026-11-27

### Documentation site, guides, and runnable examples (`book/`, `docs/`, `examples/`, `AGENTS.md`)

- Added themed `mdBook` documentation site (`book/book.toml`, `book/theme/`, `book/sync-docs.sh`, `book/src/`) with `mdbook-mermaid`, `mdbook-linkcheck` dead-link enforcement, and GitHub Pages deployment in `.github/workflows/docs.yml`.
- Added `docs/FAQ.md`, `docs/COMPARISON.md`, and root `AGENTS.md` covering determinism rules, `--no-exec` untrusted bundle auditing, CLI exit codes, Python SDK workflows, and comparisons against schema validators, `dbt parse`, `spectacles`, and warehouse monitors.
- Added top-level runnable `examples/` (`examples/audit_and_semantic_gate.py` and `examples/ci_gate_walkthrough.sh`) exercised in `.github/workflows/ci.yml` and `Makefile`.
- Updated `README.md` and `.github/ISSUE_TEMPLATE/config.yml` with links to the published documentation site, runnable examples, agent guide, FAQ, Comparison, and GitHub Discussions.

### Parser fuzzing, release provenance, and clean-install gates (`fuzz/`, `.github/workflows/`)

- Added standalone out-of-workspace `libfuzzer-sys` crate `fuzz/` (`semantic_readers` and `okf_frontmatter_and_clock` plus seed corpora) checked on stable Rust in `.github/workflows/ci.yml` while keeping root `Cargo.lock` at zero external crates.
- Added `.github/workflows/clean-install.yml` verifying `install.sh` on fresh Ubuntu and macOS runners without repository checkout or a Rust toolchain.
- Added SLSA build provenance attestation (`actions/attest-build-provenance@v2`) over release archives and `SHA256SUMS` in `.github/workflows/release.yml`, and updated default version pins across workflows, `action.yml`, `CITATION.cff`, Rust crates, and the Python SDK to `0.1.3`.

## [0.1.2] - 2026-11-27

### Semantic grading and CLI (`perishables-semantic`, `perishables`)

- Graded `${field}` references inside LookML `dimension` and `dimension_group` SQL blocks alongside measure SQL under `DANGLING_METRIC_REFERENCE` (`#15`).
- Updated `perishables corpus` to resolve either a corpus root directory (containing `manifest.toml` and `fixtures/`) or a `fixtures/` directory directly (`#14`).
- Added zero-dependency shell completion script generation in `perishables::completions` (`Shell`, `completions_script`, `write_completions`) covering all subcommands and flags across `bash`, `zsh`, `fish`, and `powershell`.

### Python SDK and distribution (`python/perishables`, `install.sh`)

- Added pure-Python `perishables.completions(shell)` and module entrypoint `python -m perishables completions <bash|zsh|fish|powershell>` (with CLI argument delegation via `python -m perishables`).
- Added POSIX `install.sh` (`--version`, `--install-dir`, `--base-url`, `--target`, `--help`) verifying prebuilt GitHub Release tarballs against `SHA256SUMS` before extraction.

### Supply chain, governance, and developer tooling

- Added `deny.toml` (`cargo-deny` v2) enforcing zero external dependencies and `MIT OR Apache-2.0` licensing, plus `cargo deny check` in the `hygiene` job of `.github/workflows/ci.yml`.
- Added `CITATION.cff` (CFF 1.2.0), `CODE_OF_CONDUCT.md` (Contributor Covenant v2.1), `.github/ISSUE_TEMPLATE/config.yml`, `Makefile`, and `.editorconfig`, and updated default version pins across `action.yml`, `.github/workflows/release.yml`, and `.github/workflows/verify-published.yml` to `0.1.2`.

## [0.1.1] - 2026-11-26

### Python SDK (`python/perishables`)

- Added typed ecosystem-specific grading wrappers `grade_dbt`, `grade_ossie`, `grade_snowflake`, `grade_databricks`, `grade_cube`, `grade_looker`, and `grade_atscale`.
- Added SARIF 2.1.0 pipeline helpers `audit_sarif` and `grade_sarif` with optional `output` file writing, returning parsed SARIF 2.1.0 dictionaries across both clean (`0`) and finding-producing (`1`) exit codes while raising `PerishablesError` on usage or parse errors (`2`).

### Packaging, documentation, and CI

- Replaced relative media sources and repository links in root `README.md` with canonical GitHub URLs so images and documentation links render cleanly on PyPI and crates.io.
- Updated composite GitHub Action `action.yml` default `version` input to `v0.1.1` and pinned `actions/checkout` to `v7.0.1` across workflow definitions.
- Added `.github/workflows/verify-published.yml` to verify published `0.1.1` crates.io libraries, CLI binary, and PyPI wheel on clean runner environments.

## v0.1.0 (2026-11-25)

### Workspace and packaging

- Published the three-crate workspace comprising `perishables-core`, `perishables-semantic`, and `perishables` with zero external runtime dependencies.
- Enforced `#![forbid(unsafe_code)]`, `missing_docs = "deny"`, and `clippy::all = "deny"` across all workspace crates on Rust `1.100`.
- Added composite GitHub Action `action.yml`, `.pre-commit-hooks.yaml`, `cargo-binstall` metadata, a typed Python SDK and precompiled `perishables` PyPI wheels (`pyproject.toml`, `python/perishables`), and GitHub Actions OIDC release automation for crates.io, PyPI, and five-platform GitHub Releases.

### OKF trust auditing (`perishables-core`)

- Implemented the four locked library calls `recompute_tier`, `check_currency`, `walk_supersession`, and `check_supersession`, plus `check_freshness`, `check_provenance`, `check_drift`, and `info_notes`.
- Added exact Gregorian leap-year calendar validation and RFC 3339 date-time parsing and formatting on `AuditClock`.
- Hardened Markdown and YAML frontmatter parsing for multi-byte UTF-8 bodies, YAML `#` comments, fenced and inline code exclusion during footnote citation scanning, info-string attributes on fenced blocks, and symlink-safe directory traversal.
- Deduplicated multi-hop and cyclic supersession findings to canonical chain heads and surfaced SPEC 12.1 root-relative fallbacks through `info_notes`.

### Attested Computation sandbox and CLI (`perishables`)

- Implemented cross-platform Python re-execution with `ast.parse` determinism pre-screening, concurrent bounded pipe readers, exclusive scratch directories, safe memory-limit negotiation across Linux, macOS, and Windows, typed parameter binding, and `--no-exec` static audit mode.
- Closed the attestation gate so failed or non-deterministic computations on concepts claiming an attested result emit `UNATTESTED_CLAIM`.
- Added `--help`, `--version`, `--flag=value` parsing, `--timing`, `--output`, unified `perishables grade`, and zero-dependency `text`, `json`, `sarif`, and `github` output formats.

### Cross-ecosystem semantic grading (`perishables-semantic`)

- Shipped format-blind grading rules `DANGLING_METRIC_REFERENCE`, `NAME_COLLISION`, `LAPSED_VERIFIED_QUERY`, `DANGLING_RELATIONSHIP`, `BENCHMARK_WITHOUT_ANSWER`, and `AMBIGUOUS_JOIN_PATH`, alongside coverage and orphan notes.
- Shipped readers for dbt semantic manifests, Apache Ossie JSON and YAML, Snowflake semantic views with epoch and RFC 3339 `verified_at` support, Databricks Genie serialized spaces, Cube JSON, YAML, and JS models, Looker API JSON and project-scoped native LookML, and AtScale JSON exports.

### Planted-defect corpus `v0.2.0`

- Incremented `corpus_version` from `0.1.0` to `0.2.0` on adding `t5-unattested-claim`, completing planted-defect coverage across all twelve `FindingCode` variants alongside the four clean control bundles.
- Hardened `perishables corpus` to cross-check `manifest.toml` against directories on disk and validate `LABEL.toml` tier and computation assertions.
- Added `docs/README.md`, `docs/CLAIMS.md`, light and dark SVG lockups, architecture and shelf-life comparison diagrams, a `1200x630` social preview card, and a real-output `docs/media/money-shot.gif` demonstration.
