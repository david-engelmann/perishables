# CLI and Python SDK Reference

## CLI subcommands

| Command | Synopsis | Purpose |
| --- | --- | --- |
| `audit` | `perishables audit <BUNDLE> --as-of <TIMESTAMP> [OPTIONS]` | Recompute trust tiers, check currency, supersession, freshness, provenance, SHA-256 drift, and `Attested Computation` results |
| `init` | `perishables init <BUNDLE> [--as-of <TIMESTAMP>]` | Scaffold a clean OKF v0.3 bundle directory with starter config, concept, and source files |
| `refresh-hashes` | `perishables refresh-hashes <BUNDLE> [--check]` | Verify (`--check`) or update recorded `sources[].sha256` digests in Markdown frontmatter |
| `drift` | `perishables drift <BUNDLE> [OPTIONS]` | Verify recorded `sources[].sha256` digests against on-disk bundle files |
| `corpus` | `perishables corpus [CORPUS_DIR \| FIXTURES_DIR] [OPTIONS]` | Run all 22 reference fixtures against `LABEL.toml` expectations and verify zero directory mutation |
| `mcp` | `perishables mcp` | Serve 6 MCP tools (`perishables_audit`, `perishables_drift`, `perishables_grade`, `perishables_audit_osi`, `perishables_refresh_hashes`, `perishables_init`) and `perishables://taxonomy` over JSON-RPC 2.0 stdio |
| `completions` | `perishables completions <bash\|zsh\|fish\|powershell>` | Emit shell completion scripts for all CLI commands, ecosystems, and output formats |
| `grade` | `perishables grade <FILE>... [--ecosystem <NAME>] [OPTIONS]` | Grade one or more semantic-layer files with automatic or explicit ecosystem selection |
| `grade-dbt` | `perishables grade-dbt <MANIFEST.JSON> [OPTIONS]` | Grade dbt `manifest.json` or `semantic_manifest.json` |
| `grade-ossie` | `perishables grade-ossie <MODEL.JSON\|MODEL.YAML> [OPTIONS]` | Grade Apache Ossie JSON or YAML semantic models |
| `audit-osi` | `perishables audit-osi <MODEL.JSON\|MODEL.YAML> [OPTIONS]` | Audit an Apache Ossie model against its own declarations (`text`, `json`, `sarif`, `github`) |
| `audit-osi-mapping` | `perishables audit-osi-mapping <MAPPING.JSON\|MAPPING.YAML> [OPTIONS]` | Audit an Apache Ossie mapping document against the ontology and semantic model it references, resolved through the mapping's ref iris (`text`, `json`, `sarif`, `github`) |
| `audit-osi-ontology` | `perishables audit-osi-ontology <ONTOLOGY.JSON\|ONTOLOGY.YAML> [OPTIONS]` | Audit an Apache Ossie ontology document's internal consistency (`text`, `json`, `sarif`, `github`) |
| `grade-snowflake` | `perishables grade-snowflake <VIEW.YAML> [--changed-at <TS>] [OPTIONS]` | Grade Snowflake semantic view YAML exports |
| `grade-databricks` | `perishables grade-databricks <SPACE.JSON> [OPTIONS]` | Grade Databricks Genie `serialized_space` JSON |
| `grade-cube` | `perishables grade-cube <FILE...> [OPTIONS]` | Grade single or multi-file Cube `/v1/meta` JSON, `.yaml`, or declarative `.js` projects |
| `grade-looker` | `perishables grade-looker <MODEL.JSON\|FILE.LOOKML\|FILE.LKML...> [OPTIONS]` | Grade Looker API JSON or single/multi-file native `.lookml` / `.lkml` projects |
| `grade-atscale` | `perishables grade-atscale <MODEL.JSON> [OPTIONS]` | Grade AtScale JSON model exports |

### Common CLI flags

- `--as-of <YYYY-MM-DD|RFC3339>`: Required on `audit`. Sets the pinned evaluation instant (`AuditClock`).
- `--changed-at <YYYY-MM-DD|RFC3339|EPOCH>`: Optional on `grade` and `grade-snowflake`. Supplies the semantic view's last-altered timestamp for `LAPSED_VERIFIED_QUERY`.
- `--ecosystem <dbt|ossie|snowflake|databricks|cube|looker|atscale>`: Pins the reader used by `perishables grade`.
- `--format <text|json|sarif|github>`: Selects output format (`corpus` supports `text` and `json`; all other commands support all four).
- `--output <PATH>` / `-o <PATH>`: Writes the rendered report to `PATH`. For `audit` and `drift`, `PATH` must lie outside the audited bundle directory.
- `--no-exec`: Skips Python subprocess execution of `Attested Computation` blocks during `audit`. Concepts claiming an attested result emit `UNATTESTED_CLAIM`.
- `--allow-empty`: Allows `audit` to exit `0` on a bundle with zero parsed concepts instead of failing with `EMPTY_BUNDLE`.
- `--timing`: Includes wall-clock `elapsed_ms` on executed computations (omitted by default for byte-identical determinism). Every JSON command output carries `"schema_version": "1"`.
- `--attest`: Prints an in-toto Statement for each computation verdict after the report. Statements are deterministic and byte-identical across runs for the same verdict.
- `--attest-dsse`: Prints each Statement wrapped in a DSSE envelope (empty signature list, signing is the caller's step) instead of the bare Statement. Takes precedence over `--attest`. Both attest flags require the text format on stdout unless the report goes to an `--output` path.

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Clean pass (zero gate findings) |
| `1` | Gate failure (one or more trust findings, semantic findings, or corpus mismatches) |
| `2` | Usage error, unreadable path, or input syntax error |

## Finding code summary

### OKF bundle audit (`13` codes)

| Code | Trigger |
| --- | --- |
| `LAPSED_VERIFICATION` | Verification `at` predates `generated.at`, causing `recomputed_tier` to drop below `raw_tier` |
| `MALFORMED_VERIFICATION` | Verification entry lacks `by` actor or parseable `at` timestamp |
| `DANGLING_SUPERSEDED_BY` | `superseded_by` points to a missing concept, external URI, or root-escaping `../` path |
| `SUPERSESSION_CYCLE` | `superseded_by` chain revisits a concept or exceeds 64 hops |
| `SUPERSEDED_WITHOUT_DEPRECATED` | Concept carries `superseded_by` while `status` is not `deprecated` |
| `STALE_BUT_STABLE` | Pinned `AuditClock` is at or past `stale_after` while `status` is `stable` |
| `UNPARSEABLE_STALE_AFTER` | `stale_after` fails calendar or RFC 3339 parsing |
| `ATTESTED_RESULT_MISMATCH` | Deterministic Python re-execution succeeded and differed from `claimed_result` |
| `UNATTESTED_CLAIM` | Concept claims an attested result whose computation is missing, non-deterministic, failed, non-local, or skipped via `--no-exec` |
| `UNRESOLVED_CITATION` | Markdown body cites `[^label]` with no matching `sources[].id` |
| `MISSING_SOURCE` | In-bundle `sources[].resource` file does not exist in the bundle inventory |
| `SOURCE_DRIFT` | On-disk file SHA-256 digest differs from `sources[].sha256` |
| `EMPTY_BUNDLE` | Bundle contains zero parsed concepts (unless `--allow-empty` is supplied) |

### Cross-ecosystem semantic grading (`6` codes)

| Code | Trigger |
| --- | --- |
| `DANGLING_METRIC_REFERENCE` | Metric, LookML measure/dimension SQL, Cube view, or AtScale hierarchy references a missing field, measure, metric, or attribute |
| `NAME_COLLISION` | Two or more items or synonym aliases claim the same case-insensitive display name |
| `LAPSED_VERIFIED_QUERY` | Verified query `verified_at` predates `--changed-at` |
| `DANGLING_RELATIONSHIP` | Relationship, join, or LookML `extends` names a missing model, table, cube, or view |
| `BENCHMARK_WITHOUT_ANSWER` | Stored ground-truth benchmark or verified query has an empty question or empty SQL |
| `AMBIGUOUS_JOIN_PATH` | Direct and multi-hop relationships connect the same model pair at conflicting grains |

### OSI audit (`7` codes)

| Code | Trigger |
| --- | --- |
| `LEGACY_DOCUMENT_SHAPE` | Document carries a construct the current OSI core specification removed or declares a superseded version |
| `DANGLING_KEY_FIELD` | Primary or unique key names a field the dataset does not declare |
| `DUPLICATE_KEY_FIELD` | Key names one field twice, compared case-insensitively |
| `DANGLING_RELATIONSHIP_ENDPOINT` | Relationship names an undeclared endpoint dataset, a column naming an undeclared field, or mismatched from/to column counts |
| `METRIC_SCOPE_VIOLATION` | Metric expression references what its scope forbids under the OSI Metric Scoping rules |
| `SHARED_NAMESPACE_COLLISION` | Two fields, two dataset-scoped metrics, or a field and a dataset-scoped metric share a name in one dataset, or dataset or model-scoped metric names repeat |
| `SYNONYM_CLAIM_CONFLICT` | `ai_context` synonym names a different declared dataset, field, or metric, or is claimed by two distinct bearers |

### OSI mapping audit (`6` codes)

| Code | Trigger |
| --- | --- |
| `DOCUMENT_REFERENCE_MISMATCH` | A mapping's `ontology_ref` or `semantic_model_ref` name differs from the referenced document's own name |
| `DANGLING_CONCEPT_MAPPING` | Concept mapping or object mapping names a concept the ontology does not declare |
| `DANGLING_REFERENT_RELATIONSHIP` | Referent mapping names a relationship outside the identified concept's `identify_by`, resolved through the supertype chain, or carries neither an expression nor referent mappings |
| `DANGLING_LINK_RELATIONSHIP` | Link mapping names a relationship not grouped under the mapped concept |
| `LINK_LEVEL_MISMATCH` | Link mapping names a relationship whose arity differs from the mapping's tree level |
| `DANGLING_MAPPING_FIELD` | Mapping expression references an undeclared dataset or a field its dataset does not declare |

### OSI ontology audit (`10` codes)

| Code | Trigger |
| --- | --- |
| `DANGLING_EXTENDS` | `extends` names neither a declared concept nor a built-in |
| `EXTENDS_CYCLE` | A concept reaches itself through its `extends` chain |
| `EXTENDS_TYPE_MISMATCH` | An entity type extends a value type, or a value type extends an entity type |
| `VALUE_TYPE_WITHOUT_BUILTIN_ROOT` | A value type has no `extends` path to a built-in value type |
| `DANGLING_IDENTIFY_BY` | `identify_by` names a relationship neither the concept nor its supertypes declare |
| `DANGLING_ROLE_CONCEPT` | A relationship role names neither a declared concept nor a built-in |
| `UNDECLARED_PREFIX` | An `iri` is a QName whose prefix the `prefixes` map does not declare |
| `REPEATED_ENTRY` | A list the specification marks as listed once repeats an entry |
| `EMPTY_ENTRY` | An expression list (`requires`, `derived_by`, or `verbalizes`) carries an empty entry |
| `NON_BINARY_ONE_TO_ONE` | A `OneToOne` relationship is not binary |

## Python SDK reference (`perishables`)

All functions live at the top level of `import perishables` and rely exclusively on the Python standard library.

### Core functions

- `audit(bundle_path, *, as_of, no_exec=False, timing=False, binary=None) -> AuditReport`
- `audit_osi(model, *, binary=None) -> OsiReport`
- `audit_osi_mapping(mapping, *, binary=None) -> MappingReport`
- `audit_osi_ontology(ontology, *, binary=None) -> OntologyReport`
- `audit_sarif(bundle, *, as_of, no_exec=False, output=None, binary=None) -> dict[str, Any]`
- `attest(bundle_path, *, as_of, dsse=False, no_exec=False, binary=None) -> tuple[dict[str, Any], ...]`
- `drift(bundle_path, *, binary=None) -> DriftReport`
- `corpus(fixtures_dir=None, *, binary=None) -> CorpusReport`
- `grade(paths, *, ecosystem=None, changed_at=None, binary=None) -> GradeReport`
- `grade_dbt(manifest, *, binary=None) -> GradeReport`
- `grade_ossie(model, *, binary=None) -> GradeReport`
- `grade_snowflake(view, *, changed_at=None, binary=None) -> GradeReport`
- `grade_databricks(space, *, binary=None) -> GradeReport`
- `grade_cube(paths, *, binary=None) -> GradeReport`
- `grade_looker(paths, *, binary=None) -> GradeReport`
- `grade_atscale(model, *, binary=None) -> GradeReport`
- `grade_sarif(paths, *, ecosystem=None, changed_at=None, output=None, binary=None) -> dict[str, Any]`
- `completions(shell="bash") -> str` (`"bash"`, `"zsh"`, `"fish"`, `"powershell"`)
- `version(*, binary=None) -> str`
- `find_binary(binary=None) -> Path` (honors `PERISHABLES_BIN`)

### Report types and error handling

- `AuditReport.passed`, `GradeReport.passed`, `CorpusReport.passed`, `OsiReport.passed`, `MappingReport.passed`, `OntologyReport.passed`, and `DriftReport.clean` return `bool`.
- Calling `.raise_for_findings()` on an `AuditReport`, `GradeReport`, `OsiReport`, `MappingReport`, `OntologyReport`, or `DriftReport` raises `PerishablesError` (`exit_code=1`) when any gate finding is present.
- Invalid CLI arguments, missing files, or malformed JSON/YAML/LookML inputs raise `PerishablesError` with `exit_code=2`.
