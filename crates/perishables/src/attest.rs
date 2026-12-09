//! The attestation wire format: re-execution verdicts as
//! [in-toto](https://in-toto.io/Statement/v1) Statements, optionally
//! carried in a DSSE envelope.
//!
//! One statement is emitted per computation report that carries an
//! artifact hash. The Statement spec requires every subject element
//! to carry a digest, so a report whose computation never bound
//! (no runtime, no code) has no subject to bind and gets no
//! statement. Its verdict still appears in the audit report itself.
//!
//! The statement is deterministic: the predicate carries the pinned
//! `as_of` clock and the configured timeout bound and deliberately
//! omits elapsed time, so the same verdict renders byte-identical
//! bytes on any machine. The DSSE envelope wraps the exact statement
//! bytes (standard base64 with padding) under payload type
//! `application/vnd.in-toto+json` with an empty signature list.
//! Signing is the caller's separate step with the caller's tooling,
//! as DSSE pipelines expect.

use std::fmt::Write as _;

use crate::execute::ComputationReport;
use crate::render::json_str;

/// The in-toto Statement type identifier, fixed by the spec.
pub const STATEMENT_TYPE: &str = "https://in-toto.io/Statement/v1";

/// The predicate type URI for perishables verdicts, versioned under
/// the project's own documentation domain.
pub const PREDICATE_TYPE: &str = "https://david-engelmann.github.io/perishables/attestation/v1";

/// The DSSE payload type for an in-toto Statement.
pub const PAYLOAD_TYPE: &str = "application/vnd.in-toto+json";

/// Render the in-toto Statement for one computation report as a
/// single line of JSON, or `None` when the report carries no
/// artifact hash to bind as the subject digest. `timeout_ms` is
/// the configured wall-clock bound of the caller's execution
/// profile, carried for every bound computation whether or not
/// the run completed, since a timeout can itself be the failure
/// a verdict records.
pub fn statement_json(report: &ComputationReport, as_of: &str, timeout_ms: u64) -> Option<String> {
    let hash = report.artifact_hash.as_ref()?;
    let mut predicate = String::new();
    let _ = write!(
        predicate,
        "\"verdict\": {}",
        json_str(report.verdict.name())
    );
    if let Some(reason) = report.verdict.reason() {
        let _ = write!(predicate, ", \"reason\": {}", json_str(reason));
    }
    if let Some(claimed) = &report.claimed {
        let _ = write!(predicate, ", \"claimed\": {}", json_str(claimed));
    }
    if let Some(recomputed) = &report.recomputed {
        let _ = write!(predicate, ", \"recomputed\": {}", json_str(recomputed));
    }
    predicate.push_str(", \"profile\": \"python\"");
    let _ = write!(
        predicate,
        ", \"auditor\": {{\"name\": \"perishables\", \"version\": {}}}",
        json_str(env!("CARGO_PKG_VERSION"))
    );
    let _ = write!(predicate, ", \"asOf\": {}", json_str(as_of));
    let _ = write!(predicate, ", \"timeoutMs\": {timeout_ms}");
    Some(format!(
        "{{\"_type\": {}, \"subject\": [{{\"name\": {}, \"digest\": {{\"sha256\": {}}}}}], \"predicateType\": {}, \"predicate\": {{{}}}}}",
        json_str(STATEMENT_TYPE),
        json_str(&report.concept_id),
        json_str(hash),
        json_str(PREDICATE_TYPE),
        predicate
    ))
}

/// Wrap statement bytes in a DSSE envelope: exactly the three fields
/// `payloadType`, `payload`, `signatures`, in that order, with the
/// signature list empty and the payload the standard base64 (with
/// padding) of the exact statement bytes.
pub fn envelope_json(statement: &str) -> String {
    format!(
        "{{\"payloadType\": {}, \"payload\": {}, \"signatures\": []}}",
        json_str(PAYLOAD_TYPE),
        json_str(&base64_encode(statement.as_bytes()))
    )
}

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encode bytes as RFC 4648 standard base64 with padding.
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64_ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(BASE64_ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            BASE64_ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            BASE64_ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::execute::Verdict;

    fn report(verdict: Verdict, hash: Option<&str>) -> ComputationReport {
        ComputationReport {
            concept_id: "revenue".to_string(),
            verdict,
            claimed: Some("3".to_string()),
            recomputed: Some("3".to_string()),
            artifact_hash: hash.map(str::to_string),
            elapsed_ms: Some(7),
            timeout_ms: Some(5000),
        }
    }

    #[test]
    fn base64_matches_the_rfc_4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        // The DSSE protocol's own worked example.
        assert_eq!(base64_encode(b"hello world"), "aGVsbG8gd29ybGQ=");
    }

    #[test]
    fn statement_binds_the_concept_to_its_artifact_hash() {
        let statement = statement_json(
            &report(Verdict::RecomputedMatch, Some("ab12")),
            "2026-11-20",
            5000,
        )
        .expect("a hashed report yields a statement");
        assert_eq!(
            statement,
            format!(
                "{{\"_type\": \"https://in-toto.io/Statement/v1\", \"subject\": [{{\"name\": \"revenue\", \"digest\": {{\"sha256\": \"ab12\"}}}}], \"predicateType\": \"https://david-engelmann.github.io/perishables/attestation/v1\", \"predicate\": {{\"verdict\": \"RECOMPUTED_MATCH\", \"claimed\": \"3\", \"recomputed\": \"3\", \"profile\": \"python\", \"auditor\": {{\"name\": \"perishables\", \"version\": \"{}\"}}, \"asOf\": \"2026-11-20\", \"timeoutMs\": 5000}}}}",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn statement_without_a_hash_is_not_emitted() {
        assert!(
            statement_json(&report(Verdict::RecomputedMatch, None), "2026-11-20", 5000).is_none(),
            "a subject without a digest would violate the Statement spec"
        );
    }

    #[test]
    fn statement_carries_the_reason_for_non_match_verdicts() {
        let mut failed = report(
            Verdict::ExecutionFailed("interpreter exited".to_string()),
            Some("cd34"),
        );
        failed.recomputed = None;
        failed.timeout_ms = None;
        let statement = statement_json(&failed, "2026-11-20", 5000).expect("statement");
        assert!(statement.contains("\"verdict\": \"EXECUTION_FAILED\""));
        assert!(statement.contains("\"reason\": \"interpreter exited\""));
        assert!(!statement.contains("recomputed"));
        assert!(
            statement.contains("\"timeoutMs\": 5000"),
            "the configured bound is carried even when the run did not complete"
        );
    }

    #[test]
    fn envelope_wraps_the_exact_statement_bytes() {
        let envelope = envelope_json("hello world");
        assert_eq!(
            envelope,
            "{\"payloadType\": \"application/vnd.in-toto+json\", \"payload\": \"aGVsbG8gd29ybGQ=\", \"signatures\": []}"
        );
    }
}
