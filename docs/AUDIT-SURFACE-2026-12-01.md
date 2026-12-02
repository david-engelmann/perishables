# Whole-surface audit, 2026-12-01 (against the shipped 0.2.0 surface)

Method, the same as the 2026-11-28 audit: mechanical extraction of every
finding code, subcommand, and flag from the code, diffed against the
README taxonomy, the documentation book, and the CLAIMS fixture mapping.
Runnable snippets were executed against the fixtures and the upstream
OSI examples. Diagram text was scanned for code names.

## Verified accurate

- The code census from source: 12 core codes in perishables-core, 6
  grading codes in perishables-semantic, and 7 OSI audit codes, 25 in
  total. docs/CLAIMS.md names all 25 with correct fixture mappings,
  including the OSI table added by the OSI slice.
- Every CLI subcommand and flag named in the book exists, and the
  completions parity tests pin the same set on the Rust and Python
  sides. The book's command table carries the audit-osi row and the
  attest flag bullets with the stdout discipline stated correctly.
- The architecture diagrams name only real codes (LAPSED_VERIFICATION,
  LAPSED_VERIFIED_QUERY, NAME_COLLISION) and claim no taxonomy count.
- Worked examples reproduce: the audit-osi summary lines for the clean
  fixture and the upstream TPC-DS model match the interop record, and
  the attestation worked example in docs/ATTESTATION.md is byte-exact
  against the shipped binary at the 0.2.0 version string.

## Defects found and fixed in this slice

1. The README taxonomy heading read "Complete Finding Taxonomy (18
   Deterministic Codes)" and its tables omitted the entire OSI audit
   family. The heading now reads 25 and a third table lists the 7 OSI
   codes with trigger conditions drawn from docs/CLAIMS.md.
2. The book's finding code summary likewise stopped at 18. It now
   carries an OSI audit subsection with the 7 codes in the same style.
3. The README quickstart showed no audit-osi invocation and no
   attestation flags, although both are headline 0.2.0 surfaces. The
   CLI examples now include audit-osi, --attest, and --attest-dsse.
4. The README specifications list omitted docs/DESIGN-OSI.md, the
   design record of a shipped surface. It is listed now.
5. The Python SDK had no audit_osi function, so the audit-osi surface
   was CLI-only while every other surface has an SDK entry. The SDK
   now exposes audit_osi returning an OsiReport with OsiCounts,
   following the same invocation and parsing pattern as the grade
   wrappers, with a test against the clean and dangling-key fixtures
   and the exports pin extended.

## Checkpoint review repairs

Two independent review axes read the slice before landing. The spec
axis found the SHARED_NAMESPACE_COLLISION trigger wording incomplete
in the README, the book, and docs/CLAIMS.md (same-kind duplicates
within a dataset also emit the code) and the README's
METRIC_SCOPE_VIOLATION wording unqualified on FILTER (the code flags
it only directly after an AGG call). Both are corrected in all three
documents, and the book's synonym wording now names datasets,
fields, and metrics as the code's target map does. The standards
axis found the book's report-types summary silent on OsiReport and
the new SDK test asserting no concrete counts value; the summary
names OsiReport now, the test pins all four counts of the clean
fixture, and the AGENTS.md dataclass list names OsiReport as well.

## Notes

- The OSI counts shape (datasets, fields, metrics, relationships)
  differs from the grading counts shape, so the SDK parses it into its
  own OsiCounts type rather than reusing SemanticCounts.
- No code in the Rust workspace changed. The gate for this slice is the
  full standing gate plus the Python SDK suite.
