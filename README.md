<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/perishables/main/docs/media/perishables-lockup-dark.svg">
    <img alt="perishables" src="https://raw.githubusercontent.com/david-engelmann/perishables/main/docs/media/perishables-lockup-light.svg" height="58">
  </picture>
  <p><strong>Point-in-time trust auditor for Open Knowledge Format bundles and seven analytics semantic layers, written in pure Rust over <code>std</code> with zero external crates.</strong></p>
  <p>
    <a href="https://github.com/david-engelmann/perishables/actions/workflows/ci.yml"><img src="https://github.com/david-engelmann/perishables/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
    <a href="https://crates.io/crates/perishables"><img src="https://img.shields.io/crates/v/perishables?label=perishables" alt="perishables on crates.io"></a>
    <a href="https://crates.io/crates/perishables-core"><img src="https://img.shields.io/crates/v/perishables-core?label=perishables-core" alt="perishables-core on crates.io"></a>
    <a href="https://crates.io/crates/perishables-semantic"><img src="https://img.shields.io/crates/v/perishables-semantic?label=perishables-semantic" alt="perishables-semantic on crates.io"></a>
    <a href="https://pypi.org/project/perishables/"><img src="https://img.shields.io/pypi/v/perishables?label=pypi%20perishables" alt="perishables on PyPI"></a>
    <a href="https://docs.rs/perishables-core"><img src="https://img.shields.io/docsrs/perishables-core?label=docs.rs" alt="docs.rs"></a>
    <a href="https://github.com/david-engelmann/perishables/blob/main/LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="MIT OR Apache-2.0"></a>
  </p>
  <p>
    <a href="https://david-engelmann.github.io/perishables/">Documentation Book</a> ·
    <a href="https://david-engelmann.github.io/perishables/playground.html">WASM Playground</a> ·
    <a href="https://github.com/david-engelmann/perishables/blob/main/docs/DESIGN.md">OKF Trust Model</a> ·
    <a href="https://github.com/david-engelmann/perishables/blob/main/docs/CROSS-ECOSYSTEM.md">7 Semantic Layers</a> ·
    <a href="https://github.com/david-engelmann/perishables/blob/main/docs/LOOKML.md">Native LookML</a> ·
    <a href="https://github.com/david-engelmann/perishables/blob/main/docs/CLAIMS.md">Claims &amp; Corpus</a> ·
    <a href="https://github.com/david-engelmann/perishables/tree/main/examples">Examples</a>
  </p>
</div>

<p align="center">
  <img src="https://raw.githubusercontent.com/david-engelmann/perishables/main/docs/media/money-shot.gif" alt="perishables auditing lapsed verifications, sandboxed Python attestation mismatches, SHA-256 source drift, native LookML semantic errors, and all 21 reference corpus fixtures" width="880">
</p>

Verified analytics docs and BI metric models rot silently. A concept edited after its last CFO review keeps a stale `human-reviewed` badge, a cited CSV extract changes by one digit, an attested Python calculation no longer matches its prose, or a LookML measure queries a deleted view field. YAML, JSON, and LookML linters report green on every one of those commits because syntax is still valid.

`perishables` is the zero-dependency Rust CI gate that fails when truth claims decay at a pinned `--as-of` clock or cross-ecosystem semantic graphs break.

Try it in 10 seconds with zero clone or Rust toolchain:

```sh
uvx perishables audit-osi ./model.yaml
uvx perishables grade-looker views/*.view.lkml models/*.model.lkml
uvx perishables audit ./bundle --as-of 2026-11-20 --no-exec
```

## Run it from a clone

Build the CLI, then audit one clean fixture bundle and one with a planted lapsed review, both pinned to the same date:

```sh
git clone https://github.com/david-engelmann/perishables
cd perishables
cargo build --locked -p perishables --bin perishables
target/debug/perishables audit corpus/fixtures/clean-team-verified --as-of 2026-11-20 --no-exec
target/debug/perishables audit corpus/fixtures/t1-lapsed --as-of 2026-11-20 --no-exec
```

Real output of the two audits. The first exits `0`. The second exits `1`, because `metrics/revenue` recomputes down to `unverified`: its last review predates its last regeneration.

```text
BUNDLE corpus/fixtures/clean-team-verified as-of 2026-11-20 concepts=1
  TIER metrics/team-metric raw=machine-confirmed recomputed=machine-confirmed
RESULT PASS findings=0
BUNDLE corpus/fixtures/t1-lapsed as-of 2026-11-20 concepts=1
  TIER metrics/revenue raw=human-reviewed recomputed=unverified
  FINDING metrics/revenue LAPSED_VERIFICATION verified at 2026-06-25T09:00:00Z predates generated at 2026-10-01T14:00:00Z
RESULT FAIL findings=1
```

## Scope and boundaries

| perishables does | perishables does not |
| --- | --- |
| Recompute each concept's tier from its verification events | Trust a self-reported tier label |
| Judge freshness against the `--as-of` date you pass | Read the system clock or file `mtime` |
| Hash in-bundle source files and compare recorded SHA-256 digests | Write into the audited directory |
| Run deterministic Python attestation blocks in an isolated scratch directory | Start any subprocess under `--no-exec` (emits `UNATTESTED_CLAIM` on claimed outputs) |
| Grade seven semantic layer formats through one `Definition` graph | Need a network connection or third-party crates |
| Audit an Apache Ossie model against its own declarations with `audit-osi` | Edit the model it audits |
| Print in-toto attestation statements with `audit --attest`, or DSSE envelopes with `--attest-dsse` | Write a statement into the bundle: carrying it is the author's step |

---

## Why Syntax Validation Passes Decayed Truth

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/perishables/main/docs/media/syntax-vs-truth-dark.svg">
    <img alt="Side-by-side comparison showing five structurally valid OKF and LookML lines that pass syntax linters while failing perishables point-in-time verification" src="https://raw.githubusercontent.com/david-engelmann/perishables/main/docs/media/syntax-vs-truth-light.svg" width="920">
  </picture>
</p>

Every planted-defect bundle in [`corpus/fixtures/`](https://github.com/david-engelmann/perishables/tree/main/corpus/fixtures) is well-formed Markdown and YAML. `perishables` never reads `SystemTime::now()` or filesystem `mtime` metadata: you pass `--as-of YYYY-MM-DD` (or `--changed-at` on semantic views), and the auditor computes a byte-identical verdict across `text`, `json`, OASIS `sarif` 2.1.0, and `github` workflow annotations without writing a single byte into the audited directory.

---

## Point-in-Time Bundle Audit & Seven-Ecosystem Semantic Graph

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/perishables/main/docs/media/audit-timeline-and-graph-dark.svg">
    <img alt="How perishables evaluates OKF bundle decay against an explicit AuditClock and grades seven semantic ecosystems through one Definition graph" src="https://raw.githubusercontent.com/david-engelmann/perishables/main/docs/media/audit-timeline-and-graph-light.svg" width="920">
  </picture>
</p>

The workspace contains two pure-`std` analysis engines behind one CLI and Python SDK, with **zero third-party runtime or build dependencies** in `Cargo.lock`:

1. **OKF v0.3 epistemic bundle engine (`perishables-core` + `perishables` attestation runner):**
   - **Tier recomputation (`recompute_tier`):** Ignores self-reported tier labels and derives `unverified`, `machine-confirmed`, or `human-reviewed` strictly from well-formed verification events where `verified[].at >= generated.at`.
   - **Freshness & supersession graphs:** Checks `stale_after` against `AuditClock` using Howard Hinnant civil-day arithmetic, and walks multi-hop `superseded_by` links to convict cycles (>64 hops or revisited nodes), bundle-root `../` escapes, external URIs, and non-deprecated supersessions.
   - **Provenance & AST-screened `Attested Computation`:** Matches Markdown `[^id]` citations outside code spans to `sources`, hashes in-bundle files with in-tree FIPS 180-4 SHA-256 (`SOURCE_DRIFT`), and pre-screens deterministic Python blocks via `ast.parse` allowlists before running `python3 -I -B` inside an isolated `0700` scratch directory (under `--no-exec`, zero subprocesses run and claimed values fail closed with `UNATTESTED_CLAIM`).
2. **Cross-ecosystem semantic-layer engine (`perishables-semantic`):**
   - Hand-written zero-dependency parsers normalize **dbt** (`manifest.json`, `semantic_manifest.json`), **Apache Ossie** (YAML/JSON), **Snowflake** (Semantic View YAML), **Databricks Genie** (`serialized_space` JSON), **Cube** (`.js` `cube()`/`view()`, `.yaml`, `/v1/meta` JSON), **Looker / native LookML** (`.view.lookml`, `.model.lookml`, `.view.lkml`, `.model.lkml` with `extends` inheritance, `+view` refinements, and `include` globs, plus API JSON), and **AtScale** (model JSON) into a single `Definition` graph.
   - Runs six format-blind graph rules over `Definition` to convict broken `${view.field}` / metric references, case-insensitive display-name and synonym collisions, lapsed verified queries, missing join or `extends` targets, empty benchmark answers, and multi-grain join fan-traps.

---

## Quickstart: CLI, Python SDK, and SARIF 2.1.0 CI Gate

```sh
# Python wheel (bundles native perishables binary + typed Python SDK)
pip install perishables

# Prebuilt Linux / macOS tarball verified against SHA256SUMS
curl -fsSL https://raw.githubusercontent.com/david-engelmann/perishables/main/install.sh | sh

# Prebuilt Windows archive in PowerShell, verified against SHA256SUMS
irm https://raw.githubusercontent.com/david-engelmann/perishables/main/install.ps1 | iex

# Build from source via crates.io (0 external crates to download)
cargo install perishables
```

### Audit bundles and grade semantic layers from the CLI

```sh
# Audit an OKF bundle at a pinned date (pass --no-exec on untrusted inputs)
perishables audit ./knowledge-bundle --as-of 2026-11-20 --format json
perishables audit ./untrusted-bundle --as-of 2026-11-20 --no-exec --format json
perishables drift ./knowledge-bundle --format json

# Emit re-execution verdicts as an in-toto Statement, or a DSSE envelope around it
perishables audit ./knowledge-bundle --as-of 2026-11-20 --attest
perishables audit ./knowledge-bundle --as-of 2026-11-20 --attest-dsse

# Audit an OSI (Apache Ossie) semantic model against its own declarations
perishables audit-osi ./model.yaml

# Grade LookML, dbt, Snowflake, Databricks, Cube, Ossie, or AtScale offline
perishables grade-looker views/orders.view.lookml models/sales.model.lookml
perishables grade-dbt target/manifest.json
perishables grade model.yaml views/orders.view.lookml --format sarif --output semantic.sarif

# Run the built-in 22-fixture self-verification gate
perishables corpus --format json
```

| Exit code | Meaning | Typical action |
| --- | --- | --- |
| `0` | Clean pass | Zero trust or semantic findings (informational `Note` coverage items never fail the gate). |
| `1` | Gate failure | One or more deterministic `FindingCode` items emitted in stdout `text`, `json`, `sarif`, or `github`. |
| `2` | Usage, I/O, or syntax error | Invalid CLI flags, missing input path, or malformed YAML / JSON / LookML / JS syntax on stderr. |

### Drive from Python (`perishables`) or GitHub Actions

```python
import perishables

audit = perishables.audit("corpus/fixtures/clean-team-verified", as_of="2026-11-20", no_exec=True)
audit.raise_for_findings()

lookml = perishables.grade_looker(["orders.view.lookml", "sales.model.lookml"])
sarif_doc = perishables.grade_sarif(["orders.view.lookml"], ecosystem="looker")
```

```yaml
- uses: david-engelmann/perishables@v0.4.0
  with:
    command: grade-looker
    path: "views/orders.view.lookml models/sales.model.lookml"
    format: github
```

### Scaffolding, Pre-commit, and MCP Server

```sh
# Scaffold a clean OKF v0.3 bundle with pinned verification date
perishables init ./my-bundle --as-of 2026-12-09

# Verify or refresh recorded source SHA-256 hashes (usable via .pre-commit-hooks.yaml)
perishables refresh-hashes ./my-bundle --check

# Serve 6 MCP tools (perishables_audit, perishables_drift, perishables_grade,
# perishables_audit_osi, perishables_refresh_hashes, perishables_init)
# and the perishables://taxonomy resource over JSON-RPC 2.0 stdio
perishables mcp
```

All JSON outputs carry `"schema_version": "1"` and sort findings deterministically for byte-identical output across repeated runs. Add this snippet to Claude Desktop, Cursor, or Antigravity MCP config:

```json
{
  "mcpServers": {
    "perishables": {
      "command": "perishables",
      "args": ["mcp"]
    }
  }
}
```

---

## Complete Finding Taxonomy (42 Deterministic Codes)

All finding codes are closed under semantic versioning and mapped 1-to-1 to fixtures in [`docs/CLAIMS.md`](https://github.com/david-engelmann/perishables/blob/main/docs/CLAIMS.md):

### OKF Bundle Findings (`perishables-core` & `perishables`)

| Code | Trigger condition |
| --- | --- |
| `LAPSED_VERIFICATION` | A verification event timestamp `at` predates `generated.at` on the same concept. |
| `MALFORMED_VERIFICATION` | A verification entry is missing `by` or `at`, or carries an unparseable `at` timestamp. |
| `STALE_BUT_STABLE` | `AuditClock >= stale_after` while the concept still declares (or defaults to) `status: stable`. |
| `UNPARSEABLE_STALE_AFTER` | `stale_after` contains an invalid calendar date or malformed timestamp (never treated as fresh). |
| `SUPERSESSION_CYCLE` | Walking `superseded_by` revisits a concept or exceeds 64 hops. |
| `DANGLING_SUPERSEDED_BY` | `superseded_by` points to a missing concept, an external URI, or a `../` path escaping the bundle root. |
| `SUPERSEDED_WITHOUT_DEPRECATED` | Concept carries `superseded_by` while `status` is not `deprecated`. |
| `UNRESOLVED_CITATION` | Markdown body footnote `[^label]` outside code blocks matches no `sources[].id`. |
| `MISSING_SOURCE` | In-bundle `sources[].resource` file is absent from the bundle inventory or escapes the root. |
| `SOURCE_DRIFT` | On-disk FIPS 180-4 SHA-256 digest of a bundled source file differs from recorded `sources[].sha256`. |
| `ATTESTED_RESULT_MISMATCH` | Sandboxed Python `Attested Computation` output differs from `claimed_result`. |
| `UNATTESTED_CLAIM` | Concept claims an attested result whose computation is missing, outside the deterministic profile, non-deterministic, failed at execution, or skipped via `--no-exec`. |
| `EMPTY_BUNDLE` | Audited OKF bundle contains zero parsed concept files (bypassable only with explicit `--allow-empty`). |

### Cross-Ecosystem Semantic Findings (`perishables-semantic`)

| Code | Trigger condition |
| --- | --- |
| `DANGLING_METRIC_REFERENCE` | Metric, LookML `${field}` / `${view.field}`, Cube `view`, or AtScale hierarchy references an undefined target. |
| `NAME_COLLISION` | Two or more metrics, measures, dimensions, or `synonyms` claim the same case-folded display name. |
| `LAPSED_VERIFIED_QUERY` | Stored `verified_at` timestamp on a verified query predates `--changed-at`. |
| `DANGLING_RELATIONSHIP` | Join, relationship, or LookML `extends` parent names a missing model, view, table, or cube. |
| `BENCHMARK_WITHOUT_ANSWER` | Ground-truth benchmark or verified query has an empty natural-language question or empty expected SQL. |
| `AMBIGUOUS_JOIN_PATH` | Two models connect both directly and via a 2- or 3-edge alternate join route at a different grain (fan-trap). |

### OSI Audit Findings (`perishables-semantic`, via `audit-osi`)

| Code | Trigger condition |
| --- | --- |
| `LEGACY_DOCUMENT_SHAPE` | Document carries a construct the current OSI core specification removed (`custom_extensions`, the `semantic_model` array shape, root-level `dialects` or `vendors` declarations) or declares a superseded version. |
| `DANGLING_KEY_FIELD` | A primary or unique key names a field the dataset does not declare. |
| `DUPLICATE_KEY_FIELD` | A key names one field twice, compared case-insensitively. |
| `DANGLING_RELATIONSHIP_ENDPOINT` | A relationship names an undeclared endpoint dataset, a column naming an undeclared field, or mismatched from/to column counts. |
| `METRIC_SCOPE_VIOLATION` | A metric expression references what its scope forbids under the OSI Metric Scoping rules (another dataset's field from dataset scope, an unqualified field or metric name in model scope, a malformed `AGG` call, a `FILTER` clause directly after an `AGG` call, or a shadowed `source` reference). |
| `SHARED_NAMESPACE_COLLISION` | Two fields, two dataset-scoped metrics, or a field and a dataset-scoped metric share a name in one dataset, or dataset names or model-scoped metric names repeat, compared case-insensitively. |
| `SYNONYM_CLAIM_CONFLICT` | An `ai_context` synonym names a different declared dataset, field, or metric, or two distinct bearers claim the same synonym. |

### OSI Mapping Audit Findings (`perishables-semantic`, via `audit-osi-mapping`)

| Code | Trigger condition |
| --- | --- |
| `DOCUMENT_REFERENCE_MISMATCH` | A mapping document's `ontology_ref` or `semantic_model_ref` name differs from the referenced document's own name. |
| `DANGLING_CONCEPT_MAPPING` | A concept mapping names a concept the ontology does not declare, or an object mapping names an undeclared concept. |
| `DANGLING_REFERENT_RELATIONSHIP` | A referent mapping names a relationship that is not one of the identified concept's `identify_by` relationships (resolved through the supertype chain), prefixes it with a concept outside that chain, or carries neither an expression nor referent mappings. |
| `DANGLING_LINK_RELATIONSHIP` | A link mapping names a relationship not grouped under the concept its mapping covers. |
| `LINK_LEVEL_MISMATCH` | A link mapping names a relationship whose arity differs from the mapping's tree level. |
| `DANGLING_MAPPING_FIELD` | A mapping expression references a dataset the semantic model does not declare, or a field the dataset does not declare. |

### OSI Ontology Audit Findings (`perishables-semantic`, via `audit-osi-ontology`)

| Code | Trigger condition |
| --- | --- |
| `DANGLING_EXTENDS` | An `extends` entry names neither a declared concept nor a built-in concept. |
| `EXTENDS_CYCLE` | A concept reaches itself through its `extends` chain. |
| `EXTENDS_TYPE_MISMATCH` | An entity type extends a value type, or a value type extends an entity type. |
| `VALUE_TYPE_WITHOUT_BUILTIN_ROOT` | A value type has no `extends` path to a built-in value type. |
| `DANGLING_IDENTIFY_BY` | An `identify_by` entry names a relationship neither the concept nor its supertypes declare. |
| `DANGLING_ROLE_CONCEPT` | A relationship role names neither a declared concept nor a built-in concept. |
| `UNDECLARED_PREFIX` | An `iri` is a QName whose prefix the ontology's `prefixes` do not declare. |
| `REPEATED_ENTRY` | A list the specification marks as listed once repeats an entry. |
| `EMPTY_ENTRY` | An expression list (`requires`, `derived_by`, or `verbalizes`) carries an empty entry. |
| `NON_BINARY_ONE_TO_ONE` | A relationship with multiplicity `OneToOne` is not binary. |

---

## Zero-Dependency Workspace & Specifications

| Crate | External crates | Scope |
| --- | --- | --- |
| [`perishables-core`](https://github.com/david-engelmann/perishables/blob/main/crates/perishables-core/README.md) | `0` (`std` only) | OKF v0.3 parser, civil-day calendar math, FIPS 180-4 SHA-256, `recompute_tier`, currency, supersession, and drift checks. |
| [`perishables-semantic`](https://github.com/david-engelmann/perishables/blob/main/crates/perishables-semantic/README.md) | `0` (`std` only) | Native JSON, YAML, JS `cube()`/`view()`, and LookML lexers/parsers plus format-blind `Definition` grading. |
| [`perishables`](https://github.com/david-engelmann/perishables/blob/main/crates/perishables/README.md) | `0` (`std` only) | CLI binary (`audit`, `drift`, `init`, `refresh-hashes`, `mcp`, `grade*`, `audit-osi`, `audit-osi-mapping`, `audit-osi-ontology`), AST Python runner, JSON & SARIF 2.1.0 renderers, and shell completions. |

- **Specifications:** [Published Documentation Book](https://david-engelmann.github.io/perishables/) · [Interactive WASM Playground](https://david-engelmann.github.io/perishables/playground.html) · [`docs/DESIGN-NOTES.md`](https://github.com/david-engelmann/perishables/blob/main/docs/DESIGN-NOTES.md) · [`docs/ARCHITECTURE.md`](https://github.com/david-engelmann/perishables/blob/main/docs/ARCHITECTURE.md) · [`docs/DESIGN.md`](https://github.com/david-engelmann/perishables/blob/main/docs/DESIGN.md) · [`docs/ATTESTATION.md`](https://github.com/david-engelmann/perishables/blob/main/docs/ATTESTATION.md) · [`docs/DESIGN-OSI.md`](https://github.com/david-engelmann/perishables/blob/main/docs/DESIGN-OSI.md) · [`docs/CROSS-ECOSYSTEM.md`](https://github.com/david-engelmann/perishables/blob/main/docs/CROSS-ECOSYSTEM.md) · [`docs/LOOKML.md`](https://github.com/david-engelmann/perishables/blob/main/docs/LOOKML.md) · [`docs/CLAIMS.md`](https://github.com/david-engelmann/perishables/blob/main/docs/CLAIMS.md)
- **Guides & Policies:** [`docs/COMPARISON.md`](https://github.com/david-engelmann/perishables/blob/main/docs/COMPARISON.md) · [`docs/FAQ.md`](https://github.com/david-engelmann/perishables/blob/main/docs/FAQ.md) · [`examples/`](https://github.com/david-engelmann/perishables/tree/main/examples) · [`fuzz/`](https://github.com/david-engelmann/perishables/tree/main/fuzz) · [`AGENTS.md`](https://github.com/david-engelmann/perishables/blob/main/AGENTS.md) · [`SECURITY.md`](https://github.com/david-engelmann/perishables/blob/main/SECURITY.md)

## Related repos

- [anchorwatch](https://github.com/david-engelmann/anchorwatch), an upkeep engine for OKF v0.3 bundles whose core consumes the perishables core library through its auditor contract.
- [verirun](https://github.com/david-engelmann/verirun), a hermetic task-DAG runner, crash-safe SHA-256 content-addressed store, and RFC 8785 Merkle manifest verifier.
- [chronicle-lob](https://github.com/david-engelmann/chronicle-lob), a zero-allocation deterministic limit order book with a CRC32C write-ahead log and bounded-memory crash recovery.
- [simraft-kv](https://github.com/david-engelmann/simraft-kv), a sans-I/O Raft consensus engine, single-seed chaos simulator, and durable TCP key-value store.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/david-engelmann/perishables/blob/main/LICENSE-APACHE) or [MIT License](https://github.com/david-engelmann/perishables/blob/main/LICENSE-MIT), at your option.
