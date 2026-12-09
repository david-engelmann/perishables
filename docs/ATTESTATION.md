# Attested Computation execution and attestation design

Open Knowledge Format v0.3 section 10 defines `Attested Computation` concepts that pair a declared computation and parameter contract with a claimed result. `perishables` implements deterministic local re-execution in `crates/perishables/src/execute.rs`.

## Verdict vocabulary and gate behavior

Every concept with `type: Attested Computation` receives one verdict.

| Verdict | Gate effect | Meaning |
|---|---|---|
| `RECOMPUTED_MATCH` | Pass | Computation ran cleanly under the deterministic profile and matched the claimed result |
| `MISMATCH` | `ATTESTED_RESULT_MISMATCH` | Computation ran cleanly and produced a value different from the claimed result |
| `NOT_ATTESTABLE` | `UNATTESTED_CLAIM` when claimed | Missing runtime, missing code block or linked `.py` file, invalid parameter identifier or typed literal, or missing claimed result |
| `NOT_EXECUTABLE_IN_PROFILE` | `UNATTESTED_CLAIM` when claimed | Declared runtime (such as `bigquery` or `snowflake`) lies outside the local deterministic allowlist |
| `NON_DETERMINISTIC_PROFILE` | `UNATTESTED_CLAIM` when claimed | AST pre-screen detected a restricted module import, builtin call, or dunder attribute |
| `EXECUTION_FAILED` | `UNATTESTED_CLAIM` when claimed | Interpreter exited non-zero, failed to assign `result`, exceeded output capture bounds, or timed out |
| `SKIPPED` | `UNATTESTED_CLAIM` when claimed | Caller explicitly passed `--no-exec` to disable subprocess execution |

`RECOMPUTED_MATCH` is the sole verdict that confirms an attested claim. Whenever a bundle states a claimed result whose computation cannot be verified under the profile, `UNATTESTED_CLAIM` trips the gate so broken or unverifiable claims never pass silently.

## Deterministic Python profile

1. **Parameter validation and binding** checks every declared parameter name against ASCII Python identifier rules, rejecting reserved keywords, `result`, and blocked builtins. Parameter values bind ahead of the computation code as validated `int`, `float`, `bool`, or control-escaped Python string literals, and the SHA-256 digest of that bound source is recorded as `artifact_hash` before execution.
2. **AST determinism pre-screen** parses the bound source with Python `ast.parse` prior to bytecode compilation. Comments and string literals are ignored by construction. A strict module allowlist permits only deterministic standard-library modules (`math`, `decimal`, `fractions`, `statistics`, `itertools`, `functools`, `collections`, `operator`, `re`, `json`, `string`, `bisect`, `heapq`), relative imports are rejected, references to unsafe builtins (`open`, `eval`, `exec`, `compile`, `__import__`, `input`, `breakpoint`, `getattr`, `globals`, `locals`, `vars`, `dir`, `delattr`, `setattr`, `type`) and restricted `__builtins__` runtime bindings are enforced, and any dunder attribute access exits immediately as `NON_DETERMINISTIC_PROFILE` / `NOT_ATTESTABLE` before user code runs. Because this pre-screen enforces determinism rather than OS-level sandboxing, pass `--no-exec` when auditing untrusted bundles.
3. **Isolated subprocess execution** invokes Python with `-I -B` inside an exclusive `0700` scratch directory that is deleted immediately upon completion, draining stdout and stderr concurrently with a 1 MiB cap under a wall-clock timeout (`5000` ms default) and best-effort `RLIMIT_AS` or `RLIMIT_DATA` bounds.

## Travelling verdicts and in-toto mapping

`ComputationReport` records every field required to serialize a verifiable [in-toto Statement v1](https://in-toto.io/Statement/v1) predicate without re-running the computation.

- **Subject** pairs the concept id with the `sha256` `artifact_hash` of the bound parameters plus computation text, so any edit to parameters or code invalidates stale statements without executing code.
- **Predicate** carries the verdict name, optional reason, claimed and recomputed tokens, `python` profile identifier, `perishables` version, pinned `as_of` timestamp, and configured `timeout_ms` bound, deliberately omitting machine-dependent `elapsed_ms` so statements remain byte-comparable across runs.

## Wire format (as built)

`audit` emits the format under two flags. `--attest` prints one bare Statement per computation report after the report, one JSON object per line. `--attest-dsse` prints each Statement wrapped in a DSSE envelope instead and takes precedence over `--attest`. Neither flag changes the exit code, which stays the audit verdict's. Both flags require the text format on stdout, because statements printed after a structured report would corrupt it. With `--format json`, `sarif`, or `github`, the report must go to an `--output` path so the statements print to stdout alone, and the command refuses the combination otherwise with a usage error. The Python SDK exposes the same emission as `perishables.attest(...)`, which runs the audit in exactly that separated form and returns the parsed documents.

The predicate type is `https://david-engelmann.github.io/perishables/attestation/v1`, versioned under the project's own documentation domain. A Statement for the corpus mismatch fixture, exactly as emitted:

```json
{"_type": "https://in-toto.io/Statement/v1", "subject": [{"name": "computations/row-count", "digest": {"sha256": "dbf72968bb556fdb234b25cebb11bacf1c8a77f5c8bf50b6ca49054936dcf601"}}], "predicateType": "https://david-engelmann.github.io/perishables/attestation/v1", "predicate": {"verdict": "MISMATCH", "claimed": "42", "recomputed": "3", "profile": "python", "auditor": {"name": "perishables", "version": "0.3.0"}, "asOf": "2026-11-20", "timeoutMs": 5000}}
```

The envelope discipline is shared with the fleet's verifier export, point for point:

1. A separate opt-in flag beside the bare statement flag. The bare output stays byte-identical and the exit code stays the verdict's.
2. The envelope is exactly three fields in this order: `payloadType`, `payload`, `signatures`.
3. `payloadType` is exactly `application/vnd.in-toto+json`.
4. `payload` is RFC 4648 standard base64 with padding, of the exact bytes the bare statement flag prints for the same run. Nothing is re-rendered and no newline is added.
5. `signatures` is the empty array. Signing is the caller's step with the caller's tooling. The envelope ships unsigned and deterministic, byte-identical for the same verdict. PAE encoding and signature production belong to the signer.
6. The predicates differ between the two tools, as the design record already states. Neither export waits on the other.

Point 5 resolves a divergence from the 2026-11-23 design note, which recommended against offering an envelope with an empty signature list. The shared discipline wins: the envelope is a transport for the exact statement bytes, and authenticity is the signer's separate step, which is how DSSE pipelines work.

Statements are emitted only for reports that carry an artifact hash. The Statement spec requires every subject element to carry a digest, so a computation that never bound (no runtime, no code to bind) has no subject to attach a verdict to. Its verdict still appears in the audit report itself. A computation that bound but did not run, such as a `SKIPPED` verdict under `--no-exec`, does carry a hash and its statement honestly reports that verdict.

## Carrying statements in a bundle

OKF v0.3 sanctions producer extensions under `x-` keys. A bundle author or a CI step can carry a verdict by placing the envelope (or the bare Statement) under `x-perishables-attestation` in the computation concept's frontmatter:

```yaml
x-perishables-attestation:
  payloadType: application/vnd.in-toto+json
  payload: eyJfdHlwZSI6ICJodHRwczovL2luLXRvdG8uaW8vU3RhdGVtZW50L3YxIiwg...
  signatures: []
```

The auditor itself never writes into a bundle. It emits, and carrying is the author's step. Any edit to the computation's parameters or code changes the bound artifact hash, so a carried statement whose digest no longer matches the concept's bound source is stale on its face.
