# Design notes

This page is the short version of why `perishables` is built the way it is and what it has been measured to verify. The full trust-tier rules live in [DESIGN.md](DESIGN.md), the Python attestation sandbox is specified in [ATTESTATION.md](ATTESTATION.md), and the seven-ecosystem semantic normalization model is documented in [CROSS-ECOSYSTEM.md](CROSS-ECOSYSTEM.md) and [LOOKML.md](LOOKML.md).

## The problem

Metric definitions, semantic views, and institutional knowledge bundles decay silently. An agent or data pipeline rewrites a concept file or updates a semantic YAML model while leaving an older `verified` timestamp, a stale self-reported trust tier, a broken supersession link, a drifted source CSV, or an `Attested Computation` block whose claimed number no longer matches what the script computes. Ordinary schema linters check syntax only: a bundle whose verification predates its last generation passes JSON Schema or YAML validation without warning.

## Why it matters now

Analytics agents and automated semantic pipelines increasingly read and author definitions across Open Knowledge Format (OKF) bundles, dbt, Apache Ossie (OSI), Snowflake Semantic Views, Databricks Genie, Cube, Looker LookML, and AtScale. When a pull request modifies a metric or cites a knowledge bundle, CI needs a deterministic point-in-time gate that recomputes trust from evidence rather than trusting self-reported metadata, and produces identical verdicts on any machine years later.

## The mechanism

1. **Pinned `AuditClock` with zero ambient clock reads.** Every time-dependent check threads an explicit `--as-of YYYY-MM-DD` date (or `--changed-at` instant). The auditor never calls `SystemTime::now()` or inspects filesystem `mtime`, so a bundle audited at a pinned date gives the exact same findings across clones and operating systems.
2. **Evidence-based tier recomputation.** `perishables-core` ignores a concept's self-reported `tier` field and recomputes trust (`unverified`, `human-reviewed`, `machine-confirmed`, or `attested`) from verification currency (`verified.at >= generated.at`), supersession chains, freshness windows, footnote citations, and SHA-256 source-file digests.
3. **AST-screened Python attestation sandbox.** For concepts carrying an `Attested Computation` block, `perishables` pre-screens the Python AST against forbidden imports and non-deterministic calls, executes `python3 -I -B` inside an isolated `0700` scratch directory (or emits `UNATTESTED_CLAIM` with zero subprocesses under `--no-exec`), and compares the recomputed output against `claimed_result`.
4. **Format-blind cross-ecosystem semantic grading.** `perishables-semantic` normalizes dbt manifests, Apache Ossie models, Snowflake semantic views, Databricks Genie spaces, Cube schemas (JSON, YAML, and JS), native LookML projects (including `extends` inheritance and `${view.field}` resolution), and AtScale models into one `Definition` graph, plus a dedicated structural `audit-osi` checker.
5. **Pure Rust over `std` with zero external crates.** Every YAML frontmatter reader, JSON parser, LookML lexer and block-tree parser, SHA-256 implementation, calendar validator, and OASIS SARIF 2.1.0 serializer is implemented in safe Rust (`#![forbid(unsafe_code)]`) with zero third-party crates in `Cargo.lock`.

## Measured results

Each result below comes from the command shown beside it, run on `perishables` `0.2.2` with the pinned Rust `1.100.0` toolchain on macOS `aarch64`. Build the release binary once from a clone:

```sh
cargo build --locked --release
```

### All 21 reference corpus bundles verify cleanly

```sh
./target/release/perishables corpus
```

```text
CORPUS version=0.2.2 auditor=0.2.2 as-of=2026-11-20
FIXTURE clean-healthy-chain set=gate PASS findings=0 unchanged=true
FIXTURE clean-machine-confirmed set=gate PASS findings=0 unchanged=true
FIXTURE clean-no-trust-fields set=gate PASS findings=0 unchanged=true
FIXTURE clean-team-verified set=gate PASS findings=0 unchanged=true
FIXTURE clean-wrapped-description set=gate PASS findings=0 unchanged=true
FIXTURE t1-flow-generated set=gate PASS findings=1 unchanged=true
  FINDING metrics/revenue LAPSED_VERIFICATION verified at 2026-06-25T09:00:00Z predates generated at 2026-10-01T14:00:00Z
FIXTURE t1-lapsed set=gate PASS findings=1 unchanged=true
  FINDING metrics/revenue LAPSED_VERIFICATION verified at 2026-06-25T09:00:00Z predates generated at 2026-10-01T14:00:00Z
...
FIXTURE t5-attested-mismatch set=gate PASS findings=1 unchanged=true
  FINDING computations/row-count ATTESTED_RESULT_MISMATCH claimed result 42 does not recompute, the computation gives 3
...
FIXTURE t9-source-drift set=gate PASS findings=1 unchanged=true
  FINDING metrics/revenue SOURCE_DRIFT source raw-extract records sha256 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08 but the bytes in the bundle hash to 93bb66e3006738a7c09381328b12aa954fbca05410fca12b07d984eadf0b80bc
CORPUS fixtures=21 failures=0
```

Five healthy bundles pass with zero findings and sixteen planted-defect bundles fire their exact expected finding codes (`LAPSED_VERIFICATION`, `SUPERSESSION_CYCLE`, `DANGLING_SUPERSEDED_BY`, `STALE_BUT_STABLE`, `ATTESTED_RESULT_MISMATCH`, `UNATTESTED_CLAIM`, `UNRESOLVED_CITATION`, `MISSING_SOURCE`, `SUPERSEDED_WITHOUT_DEPRECATED`, `UNPARSEABLE_STALE_AFTER`, `MALFORMED_VERIFICATION`, and `SOURCE_DRIFT`), while leaving every fixture directory byte-unchanged (`unchanged=true`).

### Stale self-reported tiers are downgraded on evidence

```sh
./target/release/perishables audit corpus/fixtures/t1-lapsed --as-of 2026-11-20
```

```text
BUNDLE corpus/fixtures/t1-lapsed as-of 2026-11-20 concepts=1
  TIER metrics/revenue raw=human-reviewed recomputed=unverified
  FINDING metrics/revenue LAPSED_VERIFICATION verified at 2026-06-25T09:00:00Z predates generated at 2026-10-01T14:00:00Z
RESULT FAIL findings=1
```

The concept claims `tier: human-reviewed`, but its `generated.at` timestamp (`2026-10-01T14:00:00Z`) is newer than its `verified.at` timestamp (`2026-06-25T09:00:00Z`). The auditor downgrades the tier to `unverified`, reports `LAPSED_VERIFICATION`, and exits with code `1`.

### Native LookML and Apache Ossie semantic models fail closed on structural defects

```sh
./target/release/perishables grade --ecosystem looker crates/perishables-semantic/tests/fixtures/lookml-defects.lookml
```

```text
FINDING DANGLING_RELATIONSHIP orders_to_shipments relationship orders_to_shipments names right table shipments, which the definition does not carry
FINDING NAME_COLLISION revenue the name revenue is claimed by dimension orders.region, metric total_revenue
NOTE total_revenue metric total_revenue carries no synonyms
GRADE-LOOKER models=1 measures=0 dimensions=1 metrics=1 findings=2
```

Running the checked-in Apache Ossie walkthrough script (`PERISHABLES_BIN=./target/release/perishables sh examples/osi_audit_walkthrough.sh`) exercises clean and defective OSI specifications (`DANGLING_RELATIONSHIP_ENDPOINT`, `SHARED_NAMESPACE_COLLISION`, and `DANGLING_KEY_FIELD`) and matches [`examples/osi_audit_walkthrough.out`](../examples/osi_audit_walkthrough.out) byte for byte.

## Talking points

- Why syntax validation is insufficient for agent-maintained knowledge and semantic layers when timestamps, citations, and recomputed results drift out of sync.
- How threading an explicit `AuditClock` (`--as-of`) eliminates flaky date-dependent tests and makes historical compliance audits reproducible.
- Why keeping `Cargo.lock` free of third-party crates removes transitive supply-chain churn for a security and trust gate that runs inside CI.
- How one normalized `Definition` graph catches the same classes of dangling joins, fan-out risks, and synonym collisions across seven BI and semantic ecosystems.
