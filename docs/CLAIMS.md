# Claims and evidence

Every load-bearing promise in `README.md` and `docs/` maps directly to a CI guard, a planted-defect fixture in `corpus/fixtures/`, or a named test suite in the workspace.

## Workspace guarantees

| Claim | Enforcement |
| --- | --- |
| Zero external runtime or build crates in the dependency tree | `.github/workflows/ci.yml` (`Verify zero external dependencies in Cargo.lock` asserts `Cargo.lock` lists only `perishables`, `perishables-core`, and `perishables-semantic`). |
| Zero ambient wall-clock or host filesystem `mtime` reads | `AuditClock` required explicitly on `recompute_tier`, `check_currency`, and `check_freshness`, plus sorted directory traversal in `crates/perishables-core/src/bundle.rs`. |
| Zero mutation of audited bundle directories | `perishables corpus` computes recursive pre-audit and post-audit SHA-256 digests of every fixture directory and asserts `unchanged=true` across all 22 fixtures. |
| Untrusted bundles can be audited with zero subprocess spawns | `--no-exec` CLI flag tested in `crates/perishables/tests/cli.rs`, emitting `UNATTESTED_CLAIM` (`execution skipped (--no-exec)`) whenever an attested result is claimed. |
| Deterministic byte-for-byte JSON output with `"schema_version": "1"` | Canonical finding and note sorting in `crates/perishables/src/render.rs`, emitting `"schema_version": "1"` across `audit`, `drift`, `grade`, `audit-osi`, and `corpus`, verified byte-identical in `crates/perishables/tests/cli.rs`. |

## OKF finding codes (`perishables-core` and `corpus/`)

| Finding code | Planted-defect fixture(s) | What the gate proves |
| --- | --- | --- |
| `LAPSED_VERIFICATION` | `corpus/fixtures/t1-lapsed` | Downgrades `raw=human-reviewed` to `recomputed=unverified` and fails when `generated_at` is newer than `verified_at`. |
| `SUPERSESSION_CYCLE` | `corpus/fixtures/t2-cycle-two`, `corpus/fixtures/t2-cycle-three` | Detects 2-node and 3-node cycles in `superseded_by` chains without looping. |
| `DANGLING_SUPERSEDED_BY` | `corpus/fixtures/t3-dangling-missing`, `t3-dangling-external`, `t3-dangling-escape` | Rejects missing targets, external URLs, and bundle-escaping `../../` paths in `superseded_by`. |
| `STALE_BUT_STABLE` | `corpus/fixtures/t4-stale-stable` | Flags `status: stable` concepts whose `stale_after` timestamp has passed at the pinned `AuditClock`. |
| `ATTESTED_RESULT_MISMATCH` | `corpus/fixtures/t5-attested-mismatch` | Re-runs deterministic Python `Attested Computation` in an isolated scratch directory and fails when output differs from `claimed_result`. |
| `UNATTESTED_CLAIM` | `corpus/fixtures/t5-unattested-claim` | Rejects attested result claims backed by non-local or disallowed runtimes (such as `bigquery`) or skipped under `--no-exec`. |
| `UNRESOLVED_CITATION` | `corpus/fixtures/t6-provenance-footnote` | Flags Markdown body `[^id]` citations outside code blocks that match no declared `sources` entry. |
| `MISSING_SOURCE` | `corpus/fixtures/t6-provenance-missing-file` | Flags in-bundle `sources.resource` paths missing from disk or escaping the bundle root. |
| `SUPERSEDED_WITHOUT_DEPRECATED` | `corpus/fixtures/t7-superseded-without-deprecated` | Flags concepts carrying `superseded_by` while still declaring `status: stable`. |
| `UNPARSEABLE_STALE_AFTER` | `corpus/fixtures/t8-malformed-stale-after` | Rejects unparseable or invalid calendar dates on `stale_after` so malformed dates never silently pass as fresh. |
| `MALFORMED_VERIFICATION` | `corpus/fixtures/t8-malformed-verification` | Rejects verification events missing timestamps or carrying invalid metadata. |
| `SOURCE_DRIFT` | `corpus/fixtures/t9-source-drift` | Hashes bundled source files with FIPS 180-4 SHA-256 and fails when on-disk bytes diverge from recorded digests. |
| `EMPTY_BUNDLE` | `corpus/fixtures/t10-empty-bundle` | Fails closed with exit code `1` when an OKF bundle contains zero parsed concepts unless `--allow-empty` is explicitly supplied. |
| Clean controls (`0` findings) | `clean-healthy-chain`, `clean-machine-confirmed`, `clean-no-trust-fields`, `clean-team-verified` | Proves zero false positives across healthy supersession chains, machine and team verifications, and plain unverified notes. |

## Cross-ecosystem semantic grading (`perishables-semantic`)

| Finding code | Planted-defect fixture(s) | What the gate proves |
| --- | --- | --- |
| `DANGLING_METRIC_REFERENCE` | `crates/perishables-semantic/tests/fixtures/dangling.json` (dbt), `atscale-dangling.json`, `lookml-field.lookml`, `lookml-dimension-field.lookml`, `cube-view-dangling.js` | One finding per reference to an undefined measure, dimension, or field, across every reader. |
| `NAME_COLLISION` | `crates/perishables-semantic/tests/fixtures/collision.json` (dbt), `ossie-collision.json`, `looker-defects.json`, `lookml-defects.lookml` | One finding per case-folded display name or synonym claimed by two or more fields. |
| `LAPSED_VERIFIED_QUERY` | `crates/perishables-semantic/tests/fixtures/snowflake-lapsed.yaml` | A stored verified query whose verification predates the definition change is flagged, never re-credited. |
| `DANGLING_RELATIONSHIP` | `crates/perishables-semantic/tests/fixtures/cube-dangling.json`, `looker-defects.json`, `lookml-defects.lookml` | Joins, relationships, and `extends` parents naming missing targets are flagged per reference. |
| `BENCHMARK_WITHOUT_ANSWER` | `crates/perishables-semantic/tests/fixtures/databricks-benchmark.json` | A stored benchmark whose question or expected SQL is empty cannot be graded and is flagged. |
| `AMBIGUOUS_JOIN_PATH` | `crates/perishables-semantic/tests/fixtures/cube-fan.json` | Two models joined by both a direct route and a longer alternate route are flagged as a fan trap. |

## OSI audit finding codes (`audit-osi`)

The OSI audit checks an Apache Ossie document in the current core specification shape against its own declarations. Its codes live in their own closed set beside the grading codes above. Fixtures are in `crates/perishables-semantic/tests/fixtures/` and the enforcing suite is `crates/perishables-semantic/tests/osi.rs`.

| Finding code | Planted-defect fixture(s) | What the gate proves |
| --- | --- | --- |
| `LEGACY_DOCUMENT_SHAPE` | `osi-legacy-extensions.yaml`, `osi-legacy-array.yaml`, `osi-version-legacy.yaml`, `osi-legacy-below-dataset.yaml`, `osi-legacy-root-declarations.yaml` | A document carrying a construct the current spec removed (the `custom_extensions` name, the `semantic_model` array shape, root level `dialects` and `vendors` declarations) or declaring a superseded version is flagged at each level it appears. |
| `DANGLING_KEY_FIELD` | `osi-dangling-key.yaml` | A primary or unique key naming a field the dataset does not declare is flagged per reference. |
| `DUPLICATE_KEY_FIELD` | `osi-duplicate-key.yaml` | A key naming one field twice, case-insensitively, is flagged. |
| `DANGLING_RELATIONSHIP_ENDPOINT` | `osi-dangling-relationship.yaml` | A relationship column naming a field its endpoint dataset does not declare is flagged per reference. |
| `METRIC_SCOPE_VIOLATION` | `osi-metric-scope-dataset.yaml`, `osi-metric-scope-model.yaml`, `osi-agg-field.yaml`, `osi-dialect-scope.yaml`, `osi-source-field.yaml` | A metric expression referencing what its scope forbids (another dataset's field, an unqualified name in model scope, `AGG` of a field, a dialects-only expression, a `source` reference where a field named `source` shadows it) is flagged per reference. |
| `SHARED_NAMESPACE_COLLISION` | `osi-namespace-collision.yaml`, `osi-duplicate-dataset.yaml` | Two fields, two dataset-scoped metrics, or a field and a dataset-scoped metric sharing one name inside a dataset's shared namespace is flagged, as are duplicate dataset names and duplicate model-scoped metric names, both of which their schemas define as unique identifiers. |
| `SYNONYM_CLAIM_CONFLICT` | `osi-synonym-names-another.yaml`, `osi-synonym-shared.yaml`, `osi-relationship-synonym.yaml` | A synonym naming a different declared entity, or claimed by two entities, is flagged per claim, at every bearer level including relationships. |

## OSI mapping audit finding codes (`audit-osi-mapping`)

The OSI mapping audit checks a mapping document against the ontology and the semantic model it references. Its codes live in their own closed set beside the OSI audit codes above. Fixtures share the trio files `osi-mapping-ontology.yaml` and `osi-mapping-model.yaml` in `crates/perishables-semantic/tests/fixtures/` and the enforcing suite is `crates/perishables-semantic/tests/osi_mapping.rs`. The design record is `docs/DESIGN-OSI-ONTOLOGY.md`.

| Finding code | Planted-defect fixture(s) | What the gate proves |
| --- | --- | --- |
| `DOCUMENT_REFERENCE_MISMATCH` | `osi-mapping-ref-mismatch.yaml`, plus the model-side variant pinned in `crates/perishables-semantic/tests/osi_mapping.rs` | A mapping whose `ontology_ref` name differs from the ontology document's own name, or whose `semantic_model_ref` name differs from the semantic model's own name, is flagged. |
| `DANGLING_CONCEPT_MAPPING` | `osi-mapping-dangling-concept.yaml` | A concept mapping naming a concept the ontology does not declare is flagged, and its own checks are not cascaded. The built-in concepts are implicitly declared, so a mapping naming one draws no finding and only its expressions are checked. |
| `DANGLING_REFERENT_RELATIONSHIP` | `osi-mapping-dangling-referent.yaml`, `osi-mapping-dangling-referent-prefix.yaml` | A referent mapping naming a relationship outside the identified concept's `identify_by`, or prefixing it with a concept outside the supertype chain, is flagged. The clean fixture pins the inherited form (a subtype identified through its supertype's relationship). |
| `DANGLING_LINK_RELATIONSHIP` | `osi-mapping-dangling-link.yaml` | A link mapping naming a relationship not grouped under the mapped concept is flagged. |
| `LINK_LEVEL_MISMATCH` | `osi-mapping-link-level.yaml` | A link mapping naming a relationship whose arity differs from the mapping's tree level is flagged. |
| `DANGLING_MAPPING_FIELD` | `osi-mapping-dangling-field.yaml` | A mapping expression referencing an undeclared dataset, or a field its dataset does not declare, is flagged per reference. |

## OSI ontology audit finding codes (`audit-osi-ontology`)

The OSI ontology audit checks one ontology document's internal consistency. Its codes live in their own closed set beside the mapping codes above. The enforcing suite is `crates/perishables-semantic/tests/osi_ontology.rs`. The design record is `docs/DESIGN-OSI-ONTOLOGY.md`.

| Finding code | Planted-defect fixture(s) | What the gate proves |
| --- | --- | --- |
| `DANGLING_EXTENDS` | `osi-ontology-dangling-extends.yaml` | An extends entry naming neither a declared concept nor a built-in is flagged. |
| `EXTENDS_CYCLE` | `osi-ontology-extends-cycle.yaml` | Both members of a two-concept extends cycle are flagged. |
| `EXTENDS_TYPE_MISMATCH` | `osi-ontology-type-mismatch.yaml`, `osi-ontology-type-mismatch-value.yaml`, `osi-ontology-value-extends-any.yaml` | An entity type extending a value type, and a value type extending an entity type, are flagged. A value type extending Any is flagged too, since the specification calls Any the most general entity type. |
| `VALUE_TYPE_WITHOUT_BUILTIN_ROOT` | `osi-ontology-value-no-root.yaml`, `osi-ontology-type-mismatch-value.yaml`, `osi-ontology-value-extends-any.yaml` | A value type with no extends path to a built-in value type is flagged, directly and through a chain. |
| `DANGLING_IDENTIFY_BY` | `osi-ontology-dangling-identify.yaml` | An identify_by entry naming a relationship neither the concept nor its supertypes declare is flagged. The clean fixture pins the inherited form, identified through a supertype's relationship. |
| `DANGLING_ROLE_CONCEPT` | `osi-ontology-dangling-role.yaml`, `osi-ontology-braceless-roles.yaml` | A relationship role naming neither a declared concept nor a built-in is flagged. The specification's brace-less role form names its concept and draws no finding. |
| `UNDECLARED_PREFIX` | `osi-ontology-undeclared-prefix.yaml`, `osi-ontology-opaque-iris.yaml` | An iri written as a QName whose prefix is not declared is flagged. A full IRI on the neighbouring concept draws no finding, and URN, mailto, and tel IRIs draw none either, pinning the QName distinction from both sides. |
| `REPEATED_ENTRY` | `osi-ontology-repeated-entry.yaml` | A repeated entry in a listed-once list is flagged once per repeated value, at concept and relationship level. |
| `EMPTY_ENTRY` | `osi-ontology-empty-entry.yaml` | An empty entry in an expression list is flagged once per list, at concept and relationship level. Name bearing lists are not covered, since an empty extends or identify_by entry already draws its dangling finding. |
| `NON_BINARY_ONE_TO_ONE` | `osi-ontology-one-to-one.yaml` | A OneToOne relationship with two additional roles, and one with none, are both flagged. |

| Ecosystem | Input shapes | Enforcing test suites |
| --- | --- | --- |
| dbt Semantic Layer | `semantic_manifest.json` and full `manifest.json` | `crates/perishables-semantic/tests/` and `crates/perishables/tests/cli.rs` |
| Apache Ossie | JSON and YAML semantic models | `crates/perishables-semantic/src/ossie.rs` and integration tests |
| Snowflake | Exported Semantic View YAML (`--changed-at`) | `crates/perishables-semantic/src/snowflake.rs` and CLI tests |
| Databricks Genie | Serialized Genie space JSON | `crates/perishables-semantic/src/databricks.rs` and CLI tests |
| Cube | REST `/v1/meta` JSON, `.yaml` models, and `.js` `cube(...)` / `view(...)` files | `crates/perishables-semantic/src/cube.rs`, `js.rs`, and CLI tests |
| Looker and native LookML | Assembled API JSON and `.view.lookml` / `.model.lookml` files (`extends`, `include` globs) | `crates/perishables-semantic/src/looker.rs`, `lookml.rs`, and CLI tests |
| AtScale | Exported model JSON | `crates/perishables-semantic/src/atscale.rs` and CLI tests |
