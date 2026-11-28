# Surface audit, 2026-11-28

Whole-surface audit of the public surfaces against the code, charged at the Antigravity handover. Scope: README.md, the documentation book (book/src), the docs/ guides, and the docs/media SVG diagrams. Method: mechanical extraction of every finding code, CLI flag, subcommand, and runnable snippet from the surfaces, diffed against the code's own enums, help text, and check implementations, with the worked examples in the diagrams recomputed by hand.

## Verified accurate, no change

- The README taxonomy lists all 18 finding codes, 12 from perishables-core and 6 from perishables-semantic, none missing and none invented. The book (book/src/cli-and-python.md) lists the same 18 with correct trigger text throughout.
- Every CLI flag named in README.md, the book, docs/FAQ.md, and docs/COMPARISON.md exists in the binary's help; every subcommand named is real. The runnable snippets were executed against the repository fixtures and exit as documented (corpus gate exit 0, audit of a clean fixture exit 0).
- Sixteen of the eighteen README trigger lines state the implemented rule exactly, including the 64-hop supersession cap and the benchmark rule (empty question or empty expected SQL).
- The diagram worked examples are arithmetically correct: the lapsed verification timeline, the stale_after example at the pinned clock, and the source drift row, which uses the real recorded and on-disk digests from the corpus t9 fixture. docs/ATTESTATION.md's verdict table matches the execution code.
- Register scrub: no internal seat, lane, or coordination phrasing appears in README.md, the book, docs/, DECISIONS.md, or CHANGELOG.md.

## Findings and dispositions

1. README, MALFORMED_VERIFICATION trigger understated the rule. It omitted the missing-at case; the implementation and the book both treat a verification event missing by or at, or carrying an unparseable at, as malformed. Fixed in README.md to match.
2. README, UNATTESTED_CLAIM trigger understated the rule. It named only an unsupported runtime and --no-exec; the implementation also fires when the computation is missing, non-deterministic under the profile, or failed at execution. Fixed in README.md to match the book and the execution code.
3. docs/CLAIMS.md mapped the 12 core codes to their planted-defect fixtures but its cross-ecosystem section mapped only ecosystems to test suites, so the README claim of a 1-to-1 code-to-fixture mapping was unbacked for the 6 semantic codes. Fixed by adding the semantic finding codes table, each code mapped to the fixtures that plant it, derived from the semantic test suites.
4. The architecture diagrams (audit-timeline-and-graph and how-it-works, dark and light) compressed two ground-truth conditions into one row whose result line named only LAPSED_VERIFIED_QUERY, leaving the empty-SQL condition attributed to the wrong code. Fixed by retitling the row Ground truth and naming both codes on its result line. Text-only edits, geometry unchanged.

No code changed in this audit. The workspace gate (formatting, clippy, all test suites, corpus gate) passes on the audited tree.
