//! The OSI mapping audit gate. Each fixture is a mapping document
//! audited against the shared trio ontology and semantic model,
//! with one planted state, and the tests assert the exact finding
//! set, so the gate fails when a must-fail fixture passes or a
//! finding names the wrong rule.

use perishables_semantic::{
    MappingFinding, audit_osi_mapping, mapping_notes, read_osi_mapping_yaml,
    read_osi_ontology_yaml, read_osi_yaml,
};

fn read_fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}.yaml", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

fn audit_fixture(name: &str) -> Vec<MappingFinding> {
    let ontology = read_osi_ontology_yaml(&read_fixture("osi-mapping-ontology"))
        .unwrap_or_else(|e| panic!("parse ontology: {e}"));
    let model = read_osi_yaml(&read_fixture("osi-mapping-model"))
        .unwrap_or_else(|e| panic!("parse model: {e}"));
    let mapping =
        read_osi_mapping_yaml(&read_fixture(name)).unwrap_or_else(|e| panic!("parse {name}: {e}"));
    audit_osi_mapping(&mapping, &ontology, &model)
}

fn codes(findings: &[MappingFinding]) -> Vec<(String, String)> {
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
fn clean_trio_audits_clean() {
    let findings = audit_fixture("osi-mapping-clean");
    assert!(
        findings.is_empty(),
        "clean trio drew findings: {findings:?}"
    );
}

#[test]
fn document_reference_mismatch_is_flagged() {
    expect(
        "osi-mapping-ref-mismatch",
        &[("DOCUMENT_REFERENCE_MISMATCH", "mapping trio_mapping")],
    );
}

#[test]
fn dangling_concept_mapping_is_flagged() {
    expect(
        "osi-mapping-dangling-concept",
        &[("DANGLING_CONCEPT_MAPPING", "concept mapping Ghost")],
    );
}

#[test]
fn dangling_referent_relationship_is_flagged() {
    expect(
        "osi-mapping-dangling-referent",
        &[("DANGLING_REFERENT_RELATIONSHIP", "concept mapping Person")],
    );
}

#[test]
fn referent_prefix_outside_the_supertype_chain_is_flagged() {
    expect(
        "osi-mapping-dangling-referent-prefix",
        &[("DANGLING_REFERENT_RELATIONSHIP", "concept mapping Employee")],
    );
}

#[test]
fn dangling_link_relationship_is_flagged() {
    expect(
        "osi-mapping-dangling-link",
        &[("DANGLING_LINK_RELATIONSHIP", "concept mapping Person")],
    );
}

#[test]
fn link_level_mismatch_is_flagged() {
    expect(
        "osi-mapping-link-level",
        &[("LINK_LEVEL_MISMATCH", "concept mapping Department")],
    );
}

#[test]
fn dangling_mapping_field_is_flagged() {
    expect(
        "osi-mapping-dangling-field",
        &[("DANGLING_MAPPING_FIELD", "concept mapping Person")],
    );
}

#[test]
fn undeclared_dataset_in_an_expression_is_flagged() {
    let ontology = read_osi_ontology_yaml(&read_fixture("osi-mapping-ontology"))
        .unwrap_or_else(|e| panic!("parse ontology: {e}"));
    let model = read_osi_yaml(&read_fixture("osi-mapping-model"))
        .unwrap_or_else(|e| panic!("parse model: {e}"));
    let text = read_fixture("osi-mapping-clean").replace("PERSONS.SSN", "GHOST.SSN");
    let mapping = read_osi_mapping_yaml(&text).unwrap_or_else(|e| panic!("parse variant: {e}"));
    let findings = audit_osi_mapping(&mapping, &ontology, &model);
    assert!(
        findings
            .iter()
            .all(|f| f.code.label() == "DANGLING_MAPPING_FIELD"),
        "expected only DANGLING_MAPPING_FIELD findings: {findings:?}"
    );
    assert_eq!(
        findings.len(),
        3,
        "all three SSN expressions reference GHOST"
    );
}

#[test]
fn dotted_referent_names_resolve_against_the_identified_concept() {
    let ontology = read_osi_ontology_yaml(&read_fixture("osi-mapping-ontology"))
        .unwrap_or_else(|e| panic!("parse ontology: {e}"));
    let model = read_osi_yaml(&read_fixture("osi-mapping-model"))
        .unwrap_or_else(|e| panic!("parse model: {e}"));
    let text = read_fixture("osi-mapping-clean").replace(
        "- relationship: code\n                  expression: PERSONS.DEPT_CODE",
        "- relationship: Department.code\n                  expression: PERSONS.DEPT_CODE",
    );
    let mapping = read_osi_mapping_yaml(&text).unwrap_or_else(|e| panic!("parse variant: {e}"));
    let findings = audit_osi_mapping(&mapping, &ontology, &model);
    assert!(
        findings.is_empty(),
        "dotted Department.code should resolve: {findings:?}"
    );
}

#[test]
fn a_semantic_model_is_not_an_ontology_document() {
    let text = read_fixture("osi-mapping-model");
    assert!(read_osi_ontology_yaml(&text).is_err());
}

#[test]
fn a_semantic_model_is_not_a_mapping_document() {
    let text = read_fixture("osi-mapping-model");
    assert!(read_osi_mapping_yaml(&text).is_err());
}

#[test]
fn notes_report_unmapped_concepts() {
    let ontology = read_osi_ontology_yaml(&read_fixture("osi-mapping-ontology"))
        .unwrap_or_else(|e| panic!("parse ontology: {e}"));
    let model = read_osi_yaml(&read_fixture("osi-mapping-model"))
        .unwrap_or_else(|e| panic!("parse model: {e}"));
    let mapping = read_osi_mapping_yaml(&read_fixture("osi-mapping-clean"))
        .unwrap_or_else(|e| panic!("parse mapping: {e}"));
    let notes = mapping_notes(&mapping, &ontology, &model);
    assert_eq!(notes.len(), 1, "only the unmapped-concepts note: {notes:?}");
    assert!(notes[0].text.contains("SocialSecurityNr"));
}
