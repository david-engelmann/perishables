# COGX origin headers, graded against the verification tiers

This record discharges the perishables half of census charge G1 (knowledge-formats census, 2026-11-29, Section G). The charge: grade one real COGX archive's origin headers against the current-verification tiers, and record what an unverified provenance header is worth. Leafpile carries the other half of G1, the COGX source for its importer family. No COGX reader is built here.

## The artifact graded

COGX is Cognee's exchange format, a versioned JSONL archive of typed records. Since COGX 0.2, records can carry a provenance header based on the Open Memory Protocol: an origin naming the first system a record came from, a contributor list, typed evidence, a validity window with an invalidation pointer, and a confidence block recording whether a later check confirmed, corrected, or contradicted the record, and whether a human, an agent, or an automatic rule did so.

The archive graded here was produced by Cognee's own exporter, not written by hand. It is the output of `_write_cogx` in `cognee/modules/migration/export.py` at topoteretes/cognee head f63e43e, run over the graph and export facts defined in Cognee's own header unit tests (`cognee/tests/unit/migration/test_cogx_header.py`), a provenance-rich fixture that includes records imported from Mem0. The run wrote 11 typed records (3 entities, 2 documents, 6 facts) plus 3 raw nodes, under a COGX 0.2 manifest whose coverage section states what the exporter could populate for each header field. Two limits of the artifact are recorded with the results: the test graph stamps no `created_at` on its nodes, so no record carries a generation time, and a production export from a live Cognee store would need a cognify run this grading did not perform.

## The grading rule

The current-verification tiers ask one question of any trust claim: is there a verification event, by an identified actor, at or after the moment the thing verified was generated? Only a `human:` actor gives the human-reviewed tier. A team or process actor gives machine-confirmed at best. An event missing its actor or its time is malformed and earns nothing. A claim with no verification event behind it earns no tier, however it is labelled.

## Census of the archive's headers

- Origin: present on all 11 records. Nine name Cognee itself, two name Mem0 (`mem-7`, `mem-42`), so the origin survived the import and re-export exactly as the format promises.
- Checksum: present on all 11 records, and all 11 verify against Cognee's own `verify_checksum`. The content hash is likewise stamped per record.
- Contributors: 4 entries across 3 records, 2 human and 2 agent, in initiator and system roles. No entry carries a timestamp, and the approver role, which the vocabulary defines, appears zero times.
- Accountable: named on 3 records.
- Evidence: present on 5 records, with observed, inferred, and derived roles.
- Confidence: present on 2 of 6 facts. One is `unverified` with a score of 0.8 and no verifier and no time. One is `contradicted` with `verified_by` set to `automatic` and no time.
- Verification times: zero. No confidence block in the archive carries `verified_at`, and no record carries `created_at`, so the currency comparison at the heart of the tiers cannot even be attempted on this archive.

## Findings

1. **No record in the archive presents a complete verification event.** The confidence block is the only place a verification outcome lives, and its `verified_by` field names a class (human, agent, automatic), never an identified actor. Under the tier rules an event without an identified actor is malformed, so even a `confirmed` outcome with a time would earn no tier. In this archive the question does not arise, because no confidence block carries a time either.

2. **The origin header is a provenance claim, and it is worth exactly what provenance claims are worth.** It asserts where a record first came from, and nothing in the format checks the assertion. Its value is real but directional: it tells an auditor where verification should be aimed, it stays stable across copies so lineage and drift questions can be asked at all, and the record checksum proves the archive was not altered after the writer stamped it (a stamp anyone can recompute and re-apply, so it is an integrity check, not a signature). What it cannot do is lift a record's trust tier. An unverified provenance header is worth a source citation, graded the way this auditor grades OKF sources: present, resolvable, and checkable for drift, and silent about truth.

3. **The format's own defaults agree with that grading.** The confidence outcome defaults to `unverified`, and a bare numeric score is coerced into a confidence block whose outcome stays `unverified`, so a number cannot masquerade as a verification. The manifest's coverage section states what the exporter could populate for each field, so an absent field reads as not populated rather than as not true. The `accountable` field names one human an auditor can ask, which makes the claim falsifiable in a way an anonymous assertion is not.

4. **The one gap that blocks a sound bridge is identity binding.** The header has places for identity (contributors, accountable) and a place for the verification act (the confidence block), but nothing binds a named actor to that act at a stated time. A COGX to OKF bridge could map a confidence block onto a verification event only if an approver contributor, or the accountable human, were bound to the block's `verified_at`. That binding does not exist in COGX 0.2, so no mapping is sound today, and any future COGX grading surface in the semantic crate should report origin headers as unverified provenance (information, never a gate finding) until it does.

## Method note

The exporter ran in a scratch virtual environment with Cognee's package initialisers bypassed, because importing the migration modules through the package root pulls Cognee's full application stack. The bypass touched only import plumbing for unrelated subsystems (the migration loader, the graph snapshot builder, the database context). Every record byte in the graded archive was produced by Cognee's own `_write_cogx` and `COGXArchiveWriter`, and the census above was computed with Cognee's own `read_archive` and `verify_checksum`.
