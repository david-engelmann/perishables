//! The OSI ontology audit gate. Each fixture is an ontology
//! document with one planted state, and the tests assert the
//! exact finding set, so the gate fails when a must-fail
//! fixture passes or a finding names the wrong rule.

use perishables_semantic::{
    OntologyFinding, audit_osi_ontology, ontology_notes, read_osi_ontology_document_yaml,
};

fn read_fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}.yaml", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

fn audit_fixture(name: &str) -> Vec<OntologyFinding> {
    let document = read_osi_ontology_document_yaml(&read_fixture(name))
        .unwrap_or_else(|e| panic!("parse {name}: {e}"));
    audit_osi_ontology(&document)
}

fn codes(findings: &[OntologyFinding]) -> Vec<(String, String)> {
    findings
        .iter()
        .map(|f| (f.code.label().to_string(), f.item.clone()))
        .collect()
}

fn expect(name: &str, expected: &[(&str, &str)]) {
    let findings = audit_fixture(name);
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(code, item)| (code.to_string(), item.to_string()))
        .collect();
    assert_eq!(
        codes(&findings),
        expected,
        "fixture {name} produced the wrong finding set: {findings:?}"
    );
}

#[test]
fn clean_ontology_audits_clean() {
    let findings = audit_fixture("osi-ontology-clean");
    assert!(
        findings.is_empty(),
        "clean ontology drew findings: {findings:?}"
    );
}

#[test]
fn dangling_extends_is_flagged() {
    expect(
        "osi-ontology-dangling-extends",
        &[("DANGLING_EXTENDS", "concept Person")],
    );
}

#[test]
fn extends_cycle_flags_both_members() {
    expect(
        "osi-ontology-extends-cycle",
        &[
            ("EXTENDS_CYCLE", "concept Alpha"),
            ("EXTENDS_CYCLE", "concept Beta"),
        ],
    );
}

#[test]
fn entity_extending_a_value_type_is_flagged() {
    expect(
        "osi-ontology-type-mismatch",
        &[("EXTENDS_TYPE_MISMATCH", "concept Boss")],
    );
}

#[test]
fn value_type_extending_an_entity_is_flagged_and_unrooted() {
    expect(
        "osi-ontology-type-mismatch-value",
        &[
            ("EXTENDS_TYPE_MISMATCH", "concept Code"),
            ("VALUE_TYPE_WITHOUT_BUILTIN_ROOT", "concept Code"),
        ],
    );
}

#[test]
fn unrooted_value_types_are_flagged() {
    expect(
        "osi-ontology-value-no-root",
        &[
            ("VALUE_TYPE_WITHOUT_BUILTIN_ROOT", "concept Chain"),
            ("VALUE_TYPE_WITHOUT_BUILTIN_ROOT", "concept Orphan"),
        ],
    );
}

#[test]
fn dangling_identify_by_is_flagged() {
    expect(
        "osi-ontology-dangling-identify",
        &[("DANGLING_IDENTIFY_BY", "concept Person")],
    );
}

#[test]
fn dangling_role_concept_is_flagged() {
    expect(
        "osi-ontology-dangling-role",
        &[("DANGLING_ROLE_CONCEPT", "relationship Person.knows")],
    );
}

#[test]
fn undeclared_prefix_is_flagged_and_full_iris_are_not_qnames() {
    expect(
        "osi-ontology-undeclared-prefix",
        &[("UNDECLARED_PREFIX", "concept Person")],
    );
}

#[test]
fn repeated_entries_are_flagged_once_per_value() {
    expect(
        "osi-ontology-repeated-entry",
        &[
            ("REPEATED_ENTRY", "concept Person"),
            ("REPEATED_ENTRY", "relationship Person.nr"),
        ],
    );
}

#[test]
fn non_binary_one_to_one_is_flagged() {
    expect(
        "osi-ontology-one-to-one",
        &[
            ("NON_BINARY_ONE_TO_ONE", "relationship Person.solo"),
            ("NON_BINARY_ONE_TO_ONE", "relationship Person.trio"),
        ],
    );
}

#[test]
fn opaque_full_iris_are_not_qnames() {
    let findings = audit_fixture("osi-ontology-opaque-iris");
    assert!(
        findings.is_empty(),
        "URN, mailto, and tel IRIs drew findings: {findings:?}"
    );
}

#[test]
fn value_type_extending_any_crosses_the_divide() {
    expect(
        "osi-ontology-value-extends-any",
        &[
            ("EXTENDS_TYPE_MISMATCH", "concept Amount"),
            ("VALUE_TYPE_WITHOUT_BUILTIN_ROOT", "concept Amount"),
        ],
    );
}

#[test]
fn empty_expression_entries_are_flagged() {
    expect(
        "osi-ontology-empty-entry",
        &[
            ("EMPTY_ENTRY", "concept Order"),
            ("EMPTY_ENTRY", "relationship Order.placed_by"),
        ],
    );
}

#[test]
fn braceless_role_pairs_name_their_concept() {
    let findings = audit_fixture("osi-ontology-braceless-roles");
    assert!(
        findings.is_empty(),
        "the specification's brace-less role form drew findings: {findings:?}"
    );
}

#[test]
fn a_semantic_model_is_not_an_ontology_document() {
    let text = read_fixture("osi-mapping-model");
    assert!(read_osi_ontology_document_yaml(&text).is_err());
}

#[test]
fn notes_report_counts_and_unidentified_entities() {
    let document = read_osi_ontology_document_yaml(&read_fixture("osi-ontology-clean"))
        .unwrap_or_else(|e| panic!("parse clean: {e}"));
    let notes = ontology_notes(&document);
    assert_eq!(notes.len(), 1, "only the counts note: {notes:?}");
    assert!(notes[0].text.contains("concepts=5"));
    assert!(notes[0].text.contains("relationships=3"));
    assert!(notes[0].text.contains("prefixes=1"));
}
