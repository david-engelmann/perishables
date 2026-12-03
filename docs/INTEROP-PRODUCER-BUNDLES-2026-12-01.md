# Interop record: the producer's own sample bundles, 2026-12-01

The OKF producer's repository (the open-knowledge-format org's
open-knowledge-format repo at 527e81a) now carries four sample
bundles under bundles/: acme_retail, crypto_bitcoin, ga4, and
stackoverflow. The
shipped 0.2.0 auditor ran over all four at a pinned as-of of
2026-12-01 with --no-exec, because the bundles are third-party
material and one of them carries computations.

## First run

- acme_retail: PASS, 0 findings.
- stackoverflow: PASS, 0 findings.
- crypto_bitcoin: FAIL, 4 findings, all UNRESOLVED_CITATION.
- ga4: FAIL, 8 findings, all UNRESOLVED_CITATION.

## Triage: the findings were false

Every cited id is in fact declared in its concept's sources. The
concepts that drew findings share one trait the clean concepts do
not: their description is a YAML plain scalar wrapped across two
lines, with the continuation indented under the key. The
frontmatter parser ended the map at the continuation line and
silently dropped every key after the description, sources
included. Concepts with single-line descriptions parsed correctly,
which is why the failure pattern tracked the wrapping exactly.

The same early end would have dropped generated, verified,
status, stale_after, or superseded_by keys standing after a
wrapped description, so the defect cut in both directions: false
findings where sources were lost, and potential false passes
where trust fields were lost.

## Repair

The parser now folds plain scalars the way YAML specifies: lines
deeper than the key continue the scalar and join with one space,
or with a line feed where blank lines separate the parts. Quoted
and flow values keep the previous behavior. One adjacent
limitation stood at the time of this repair and is recorded here
as it was then: flow collections written across several lines
still parse as opaque strings, because the reader's flow handling
is single-line by design. That limitation is closed by the
follow-on slice recorded in docs/FLOW-COLLECTIONS-2026-12-02.md. Two unit tests pin the fold and the survival of
sources and verified keys behind a wrapped description, and the
corpus gains a must-pass fixture, clean-wrapped-description, in
the producer's shape (wrapped description, indentless sources
list, both source key orders, body citations with footnote
definitions). Corpus version 0.2.1 under its own rule that adding
a fixture increments the minor version.

## Second run

All four producer bundles audit clean at the same pinned clock,
and the corpus gate passes its 20 fixtures. The producer's
samples carry no trust defects the auditor can name. The defect
was ours.
