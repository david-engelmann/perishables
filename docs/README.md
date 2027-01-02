# perishables Documentation Index

Specifications, corpus traceability, and ecosystem guides for `perishables`. The rendered documentation book is published at <https://david-engelmann.github.io/perishables/>.

## Core & Semantic Specifications

| Document | Contents |
| --- | --- |
| [DESIGN-NOTES.md](DESIGN-NOTES.md) | Short briefing on the problem, why it matters now, the zero-dependency mechanism, and measured corpus, LookML, and OSI results. |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Three-crate zero-external-dependency design, in-tree parsers, FIPS 180-4 SHA-256, Howard Hinnant civil-day calendar math, Python AST sandbox, and determinism rules. |
| [DESIGN.md](DESIGN.md) | Open Knowledge Format v0.3 trust model, `recompute_tier`, verification currency, `stale_after` freshness, supersession chains, and provenance rules. |
| [ATTESTATION.md](ATTESTATION.md) | `Attested Computation` execution contract, `ast.parse` pre-screening, `0700` scratch isolation, `--no-exec` untrusted mode, and in-toto mapping. |
| [CROSS-ECOSYSTEM.md](CROSS-ECOSYSTEM.md) | Normalized `Definition` graph and six finding rules across dbt, Apache Ossie, Snowflake, Databricks Genie, Cube, Looker, and AtScale. |
| [LOOKML.md](LOOKML.md) | Native LookML lexer, block-tree parser, `${...}` reference extraction, `extends` inheritance, and model `include` glob scoping. |
| [CLAIMS.md](CLAIMS.md) | 1-to-1 mapping from every public claim and every finding code to planted-defect fixtures in `corpus/` and test suites. |
| [COMPARISON.md](COMPARISON.md) · [FAQ.md](FAQ.md) | Comparison against JSON Schema linters, `dbt parse`, `spectacles`, and data monitors, plus operational FAQs. |
| [DESIGN-OSI.md](DESIGN-OSI.md) | Design record for Apache Ossie (OSI) support, the form it takes and why, from the primary source. The shipped check is `perishables audit-osi`. |
| [DESIGN-COGX.md](DESIGN-COGX.md) | COGX archive origin headers graded against the verification tiers, and what an unverified provenance header is worth. |
| [DESIGN-GRAPHITI.md](DESIGN-GRAPHITI.md) | Graphiti's bi-temporal invalidation compared with this auditor's supersession rules, traced over one shared episode set. |
| [DESIGN-LEMMA-EVIDENCE.md](DESIGN-LEMMA-EVIDENCE.md) | Design note on accepting Lemma-signed bundles (Verifiable OKF extension) as an evidence class. No build yet. |
| [DESIGN-TRIPLE-TERMS.md](DESIGN-TRIPLE-TERMS.md) | Design note on RDF 1.2 triple terms as the interchange form for claim-level provenance. No build yet. |
| [DESIGN-OSI-ONTOLOGY.md](DESIGN-OSI-ONTOLOGY.md) | Design record for the OSI ontology and mapping layer beside `audit-osi`. The mapping trio audit is built as `audit-osi-mapping`, and the ontology document's internal checks are built as `audit-osi-ontology`. |

## Crate, Corpus, and Agent Guides

| Document | Contents |
| --- | --- |
| [Root README](../README.md) | Decay timeline and semantic graph diagrams, CLI/Python/SARIF quickstart, and the finding reference. |
| [perishables CLI README](../crates/perishables/README.md) | CLI flags, exit codes (`0`, `1`, `2`), output formats (`text`, `json`, `sarif`, `github`), and shell completions. |
| [perishables-core README](../crates/perishables-core/README.md) · [perishables-semantic README](../crates/perishables-semantic/README.md) | Zero-dependency Rust library APIs for OKF auditing and semantic-layer grading. |
| [corpus/README.md](../corpus/README.md) · [examples/README.md](../examples/README.md) · [AGENTS.md](../AGENTS.md) | Reference 21-bundle test corpus, runnable Python/shell examples, and agent integration guide. |

## Governance & Build Records

| Document | Contents |
| --- | --- |
| [DECISIONS.md](../DECISIONS.md) · [SECURITY.md](../SECURITY.md) | Zero-dependency and explicit-clock decisions, subprocess sandbox boundaries, and vulnerability reporting. |
| [CONTRIBUTING.md](../CONTRIBUTING.md) · [CHANGELOG.md](../CHANGELOG.md) | Zero-external-crate `Cargo.lock` rule, local verification commands, and release history. |
| [BUILD-ROUNDS.md](archive/BUILD-ROUNDS.md) | Index of the maintainer build round records, rounds 7 through 24. |
| [AUDIT-SURFACE-2026-11-28.md](AUDIT-SURFACE-2026-11-28.md) | Whole-surface audit of the README, book, guides, and diagrams against the code. |
| [HARDENING-PARITY-2026-11-28.md](HARDENING-PARITY-2026-11-28.md) | CI hardening assessment: action pinning, published-artifact verification, and the Windows installer. |
| [AUDIT-SURFACE-2026-12-01.md](AUDIT-SURFACE-2026-12-01.md) | Whole-surface audit repeated against the shipped 0.2.0 surface, with the same method as the 2026-11-28 audit. |
| [INTEROP-PRODUCER-BUNDLES-2026-12-01.md](INTEROP-PRODUCER-BUNDLES-2026-12-01.md) | Interop record: the shipped 0.2.0 auditor run over the OKF producer's four sample bundles. |
| [FLOW-COLLECTIONS-2026-12-02.md](FLOW-COLLECTIONS-2026-12-02.md) | Repair record: frontmatter flow collections written across several lines are now parsed, so the trust fields inside them are checked. |
| [PARSER-DEPTH-2026-12-28.md](PARSER-DEPTH-2026-12-28.md) | Repair record: every recursive descent parser in the workspace (frontmatter flow and block, YAML flow and block, JSON, JavaScript subset, LookML) bounds nesting at 256 levels, where a crafted deeply nested input previously aborted the process outside the exit code contract. |
