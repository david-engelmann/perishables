# OSI support: design record

This record specifies `perishables audit-osi` support for Apache Ossie / the Open Semantic Interchange (OSI) specification (`0.3.0.dev0`), defining how declared datasets, keys, relationships, metric scoping rules, shared namespaces, and synonyms are validated against the primary upstream specification.

## The primary source

The OSI core specification was read firsthand from the project's own
repository, core-spec/spec.md, at commit
4d70c2a1e8ad6675fa8d0819a7c8bf061997e3d1. The two upstream routes,
github.com/apache/ossie and github.com/open-semantic-interchange/OSI,
resolve to the identical head and tree at that commit, verified by
cloning both. The version this build pins against is 0.3.0.dev0: the
spec header (spec.md line 24), the schema table, spec.yaml, and the
JSON schema's version constant all declare it at the pinned commit.
The only 0.2.0.dev0 text at that head is the version history note
stating that 0.3.0.dev0 replaces it and that documents declaring
0.2.0.dev0 must declare 0.3.0.dev0. The last released version is
0.1.1 (2025-12-11), whose documents use the earlier array shape the
migration section describes. The audit reports that shape as legacy
rather than grading it. 0.3.0.dev0 is unreleased and mutable, and it
is a breaking change from the earlier shapes:

- A document is one semantic model at the root (`version`, `name`,
  `datasets`). The earlier `semantic_model` array shape is removed and
  the migration section says the current schema does not accept it.
- `custom_extensions` is renamed `nonportable_extensions`. The old
  name is not accepted.
- There are no dataset-level measures. Metrics live on datasets or at
  the model root, and the Metric Scoping rules govern what each may
  reference.
- `primary_key`, `unique_keys`, relationship columns, and metric
  expressions name dataset FIELDS, not columns of a dataset's source.
  Source columns are never declared in the document.
- Field names and dataset-scoped metric names share one namespace per
  dataset and must all be unique across the two.
- `ai_context` (string or object with `instructions`, `synonyms`,
  `examples`) may appear on the model, a dataset, a relationship, a
  field, or a metric.

## Where the trust surface is

The OSI core spec defines no trust fields: no verification events, no
provenance, no freshness constructs. Nothing in the core document can
carry a trust tier, and this build invents none.

What the document does carry is claims, each mechanically checkable
against the document's own declarations, which is this auditor's
native shape:

- Keys claim to name declared fields of their dataset.
- Relationships claim endpoints and columns that must be declared
  fields of those endpoints, in matching counts.
- Metric expressions claim references the Metric Scoping rules
  (spec section Metrics, rules 1 to 9) either allow or forbid, scope
  by scope.
- The shared-namespace rule claims field and metric names do not
  collide inside a dataset, and that dataset names and
  model-scoped metric names are each unique across the model,
  since both schemas call their name a unique identifier.
- `ai_context` synonyms claim identity: that a term names this
  relationship, field, dataset, or metric. A synonym that names a
  different declared entity is a false identity claim, and a synonym
  two entities share makes agent resolution ambiguous.
- The `version` field and document shape claim conformance. A
  document in the removed array shape, or carrying the removed
  `custom_extensions` name, contradicts the current spec it will be
  read against.

## The form

A new audit surface in `perishables-semantic`, not an extension of the
existing Ossie grading reader:

- `osi.rs` reads the current document shape (JSON or YAML) into an
  OSI-native model that preserves scope: which dataset a metric
  belongs to, which dataset a field belongs to, and each bearer's
  synonyms. The grading `Definition` flattens exactly the scope the
  Metric Scoping rules turn on, so the audit does not reuse it. The
  existing grading reader maps datasets, fields, and synonyms into
  that flattened model and deliberately extracts no references from
  metric expressions, calling that a design question of its own in
  its module documentation. This audit is the answer to it.
- `audit_osi` checks the claims above and returns findings from a
  closed code set: LEGACY_DOCUMENT_SHAPE, DANGLING_KEY_FIELD,
  DUPLICATE_KEY_FIELD, DANGLING_RELATIONSHIP_ENDPOINT,
  METRIC_SCOPE_VIOLATION, SHARED_NAMESPACE_COLLISION, and
  SYNONYM_CLAIM_CONFLICT. Coverage observations (descriptions,
  ai_context presence, the redundant-unique-key warning the spec
  itself calls a warning) are notes, never findings.
- AGG calls are checked for form only, never for whether the
  target is a measure of the source. Metric Scoping rule 9 states
  the document does not declare which source columns are
  measures, so document validation checks only the form of each
  AGG call. Judging the target belongs to consumers that generate
  SQL against the source. A bare name in a model-scoped
  expression is a finding only when the document itself declares
  that name as a field or metric, which makes it a reference
  missing its qualifier. A bare word naming nothing declared is
  not demonstrably a reference and stays silent.
- The CLI gains an `audit-osi` subcommand beside `grade-ossie`. The
  legacy reader and its subcommand are untouched: documents in the
  earlier shape are a real population, and the audit reports that
  shape as a finding rather than silently misreading it.

## Considered and left out

- Dialect reference divergence. Field and metric expressions may
  carry per-dialect variants of one portable expression, and a
  variant referencing different columns than the portable form is
  the drift family's natural OSI analogue. It is left out of this
  build: none of the project's own examples carries a dialect
  variant, so the check would rest only on fixtures written for it,
  with no real corpus to prove it separates. It joins the record as
  the named next candidate, under the same evidence rule that
  governed the OKF drift promotion.
- Field expressions. Their identifiers name source columns, which
  the spec states the document does not declare, so nothing about
  them is checkable from the document alone.
- `nonportable_extensions` payloads. The spec forbids core semantics
  from depending on them and defines no reserved keys under `data`,
  so there is nothing portable to check beyond presence.
- The OSI ontology and mapping layer. A separate layer of the
  project (ontology/ in the OSI repository) with its own document
  kinds, flagged in the charge report as adjacent and unbuilt, not
  folded into this slice. Scoped in docs/DESIGN-OSI-ONTOLOGY.md,
  which records the checkable claim families and defers the build
  on the layer's maturity evidence.

## Proof obligations

- Planted-defect fixtures in the native format, one defect per
  fixture, plus a clean model, in the semantic crate's test suite.
- An interop run against a real OSI artifact the project itself
  ships: the TPC-DS semantic model example (612 lines) from the OSI
  repository at the pinned commit above, fetched byte-checked, with
  the flights and SAP business partner examples run alongside. The
  findings are reported as found. The fixtures, not the examples,
  carry the gate-can-fail proof.

## Interop results

The run happened against the verified clone at the pinned commit
(example byte sizes 16,913, 4,412, and 2,867, matching the
upstream tree). It caught two defects in this build before it
caught anything in the examples, and both are fixed and pinned by
tests.

The first build flagged fifteen metric scope findings on the
TPC-DS example's window-function metrics. The flagged names were
SQL window vocabulary (`ORDER BY`, `PARTITION BY`, `ROWS BETWEEN
UNBOUNDED PRECEDING AND CURRENT ROW`, `DESC`), not field
references. The reference scanner's keyword set now covers clause
and window vocabulary and date part names, and the
`osi-window.yaml` fixture pins the shape.

The first build also read the flights example as an empty model
and passed it, because that file carries its sequences at the
parent key's own indentation, which YAML allows and the crate's
YAML reader did not. A silent empty pass is the worst result an
auditor can return, so the reader now accepts indentless
sequences, pinned by a reader unit test. The flights example then
reads as 6 datasets and 45 fields and audits clean on its merits.

Final results. The SAP business partner example (3 datasets, 11
fields) audits clean. The flights example (6 datasets, 45 fields)
audits clean. The TPC-DS example (5 datasets, 32 fields, 9
metrics, 4 relationships) draws exactly 6 findings, all synonym
claim conflicts, and they are the audit working as designed on
real data. Three are terms two entities both claim (`price`,
`location`, `profit`). Three are foreign key fields claiming
their target dataset's name as a synonym (`customer`, `item`,
`store`), which leaves an agent resolving the term with two
declared referents. The run also notes what the spec itself calls
a warning, that every TPC-DS dataset restates its primary key as
a unique key.

## Checkpoint review repairs

The independent red-team re-audit of the first build returned
NOT SOUND with one P1 and five P2 findings, and all of them were
real. A metric whose only expression is a `dialects` entry was
silently never scope-checked, because the reader collected only
the top-level `sql` form the spec lets stand alone either way.
The reader now collects every expression form and the audit
checks all of them (`osi-dialect-scope.yaml`). Relationship
`ai_context` synonyms were never collected
(`osi-relationship-synonym.yaml`). Double-quoted identifiers were
split into two names and drew false findings. The tokenizer now
reads them as single identifiers (`osi-quoted.yaml`). The
declared `version` was never checked. A declaration other than
the current version is now legacy shape
(`osi-version-legacy.yaml`, and the array fixture's 0.1.1
declaration now draws its own finding). Metric Scoping rule 3
was missing: a dataset declaring a field named `source` shadows
source column references, and those references are now flagged
(`osi-source-field.yaml`). And a present key holding the wrong
shape (a scalar where a list belongs) silently read as an empty
declaration. The OSI reader now returns a parse error for
misshapen keys and for documents declaring no datasets, so the
exit 2 contract holds on the YAML path as it already did on the
JSON path. One P3 undercount (legacy constructs inside the array
shape) is fixed by descending into the array entries. The
repaired build reproduces the interop results above exactly.

A refresh of the interop run on 2026-11-30, against the upstream tree at 4366dda, widened the corpus and caught one more defect. The project has since added a compliance tree the pinned run predates: a portability ladder of nine rungs (M0 to M8, each adding one construct, from a bare SUM through FILTER forms and AGG composition to window frames and ratio-to-total), a query set over the classic Scott schema, and wide-table models, 23 documents in all beside the examples. The audit is clean on every ladder rung, on the wide-table models, and on the examples, and it reproduces the six TPC-DS synonym findings exactly. It flagged two scope findings on the Scott model, both false: `AVG(CAST(sal AS DOUBLE))` and its twin read the type name DOUBLE as a field reference. The reference scanner now computes a type mask over each expression in one linear pass: the tokens from a cast argument's top-level AS to its closing parenthesis are a type specification and are skipped, while the value expression before the AS is scanned as before. The mask costs the same for deeply nested casts as for flat ones, which a red-team probe established the hard way: a recursive first repair turned twenty thousand nested casts into a process kill, and the mask answers the same input in a fraction of a second. Two boundaries are recorded honestly: a cast whose parentheses never balance is scanned whole, as expressions were before, and trailing tokens after a type name in an otherwise invalid cast are treated as type text. Both are malformed SQL, and neither hides a reference in any valid cast form. The Scott model audits clean after the repair, a fixture with the project's own cast forms (DOUBLE, DECIMAL(10, 2), DOUBLE PRECISION) audits clean, and a fixture casting an undeclared field still draws exactly one finding. The same refresh re-checked the declined dialect divergence candidate against the new tree: the ladder's design rule authors every fixture in one portable dialect per expression, so no real document yet carries two dialect forms of one metric whose references could diverge, and the candidate stays declined on the same evidence rule.

A further refresh on 2026-12-01, against the upstream tree at a12b9e4, found no movement. The upstream tree had advanced 53 files past 4366dda, mostly in its validation tooling, and gained one document, a wide-table stores model authored as the ambiguous twin of the clean stores model. The audit reproduces every earlier result exactly at the new head: the portability ladder clean on all nine rungs, the Scott model clean, both wide-table stores models clean (the twin's ambiguity lives in a mapping layer this audit does not grade), the retail model clean, the examples clean, and the TPC-DS model at its six synonym findings. One example file, flights.yaml, is not a semantic model document and the reader refuses it as a parse error rather than passing it silently.

A correction on 2026-12-20, found while building the mapping audit recorded in docs/DESIGN-OSI-ONTOLOGY.md: the flights field count above was wrong for as long as it stood. The flights model's ROUTE dataset writes its description as a quoted scalar wrapped across two lines, and the crate's YAML reader dropped every key after a wrapped quoted scalar in a map, silently losing the dataset's six fields. The reader now folds multi-line quoted scalars, and the flights example reads as 6 datasets and 51 fields. Every verdict recorded above is unchanged, because no earlier check read the lost fields; the mapping audit's expression check is the first surface that could see the loss, and it caught it on its first run.

Two further review dispositions belong in this record. The spec
fidelity review asked for AGG targets in dataset scope to be
validated against declared metrics. That reading does not
survive Metric Scoping rule 9, quoted in The form above, which
assigns target judgment to SQL generating consumers because
source measures are not declared in the document, so the audit
keeps form-only AGG checking by design. The same review's
bare-name finding in model scope was accepted in restricted
form: a bare name is flagged only when the document declares it,
which is the boundary The form now states, and
`osi-model-undeclared.yaml` pins the silent side of it. The
standards review's findings were fixed in the same pass (a
binary-versus-library completions parity test, model-scope
metric items that name their model, the shared AGG epilogue in
the scope checker, an explicit format match in the renderer, and
metric description coverage in the notes). Two of its findings
were dismissed on evidence: the test helpers it called
byte-identical bind to different types and callees in each suite
and follow the pattern the repo's other suites already use, and
the Makefile fmt target it said lacked the fuzz format check
already carries it.

A second spec fidelity pass over the repaired tree found six
more items, all fixed or disclosed in the same pass. An empty
`datasets` array now fails to parse, as do standalone documents
missing the required `version` or `name`. The spec requires all
three. `custom_extensions` is now flagged at field, metric, and
relationship level as well as model and dataset level, and
removed root level `dialects` and `vendors` declarations are
flagged. The duplicate dataset and duplicate model-scoped
metric triggers of SHARED_NAMESPACE_COLLISION, which the code
already implemented, are now disclosed in the claims list above
and in docs/CLAIMS.md, and the Metric Scoping citation reads
rules 1 to 9. The standards review's remaining finding, a
semicolon pass over the three public documents in this slice,
is fixed in the same pass. Its structural observations (the two
scope halves of the scope checker, the per-command flag loops,
the repeated insert-or-collide blocks) stand as judgement calls
the record accepts, because the two halves apply genuinely
different rules and the flag loops follow the file's established
per-command convention.
