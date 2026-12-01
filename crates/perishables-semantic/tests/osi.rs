//! The OSI audit gate. Each fixture is a small OSI semantic model
//! in the current core specification shape with one planted state,
//! and the tests assert the exact finding set, so the gate fails
//! when a must-fail fixture passes or a finding names the wrong
//! rule.

use perishables_semantic::{OsiFinding, audit_osi, osi_notes, read_osi_yaml};

fn load(name: &str) -> Vec<OsiFinding> {
    let path = format!("{}/tests/fixtures/{name}.yaml", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let model = read_osi_yaml(&text).unwrap_or_else(|e| panic!("parse {name}: {e}"));
    audit_osi(&model)
}

fn codes(findings: &[OsiFinding]) -> Vec<(String, String)> {
    findings
        .iter()
        .map(|f| (f.code.label().to_string(), f.item.clone()))
        .collect()
}

fn expect(name: &str, expected: &[(&str, &str)]) -> Vec<OsiFinding> {
    let findings = load(name);
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(code, item)| (code.to_string(), item.to_string()))
        .collect();
    assert_eq!(
        codes(&findings),
        expected,
        "fixture {name} produced the wrong finding set: {findings:?}"
    );
    findings
}

#[test]
fn clean_model_audits_clean() {
    let findings = load("osi-clean");
    assert!(
        findings.is_empty(),
        "a clean OSI model must audit clean, got {findings:?}"
    );
}

#[test]
fn dialects_only_metric_expressions_are_checked() {
    // The spec lets a dialects entry stand alone with no top
    // level sql; the audit must scope-check it, never skip it.
    expect(
        "osi-dialect-scope",
        &[(
            "METRIC_SCOPE_VIOLATION",
            "metric loose_total (model dialect_scope)",
        )],
    );
}

#[test]
fn superseded_version_declaration_is_legacy_shape() {
    expect(
        "osi-version-legacy",
        &[("LEGACY_DOCUMENT_SHAPE", "model version_legacy")],
    );
}

#[test]
fn field_named_source_blocks_source_column_references() {
    expect(
        "osi-source-field",
        &[("METRIC_SCOPE_VIOLATION", "metric orders.total")],
    );
}

#[test]
fn bare_names_declaring_nothing_in_model_scope_stay_silent() {
    // d_date is declared nowhere in this document, so the
    // expression's bare word is not demonstrably a reference;
    // only a bare name the document itself declares is a
    // misqualified reference in model scope.
    let findings = load("osi-model-undeclared");
    assert!(
        findings.is_empty(),
        "an undeclared bare name must stay silent, got {findings:?}"
    );
}

#[test]
fn quoted_identifiers_resolve_as_single_names() {
    let findings = load("osi-quoted");
    assert!(
        findings.is_empty(),
        "quoted identifiers must resolve cleanly, got {findings:?}"
    );
}

#[test]
fn relationship_synonym_claims_are_checked() {
    expect(
        "osi-relationship-synonym",
        &[("SYNONYM_CLAIM_CONFLICT", "relationship orders_to_customer")],
    );
}

#[test]
fn misshapen_documents_are_parse_errors_not_empty_passes() {
    let scalar_fields =
        "version: 0.3.0.dev0\nname: broken\ndatasets:\n  - name: orders\n    fields: [unclosed\n";
    assert!(
        read_osi_yaml(scalar_fields).is_err(),
        "a fields key holding a scalar must be a parse error"
    );
    let no_datasets = "version: 0.3.0.dev0\nname: not_a_model\n";
    assert!(
        read_osi_yaml(no_datasets).is_err(),
        "a document declaring no datasets must be a parse error"
    );
    let empty_datasets = "version: 0.3.0.dev0\nname: empty\ndatasets: []\n";
    assert!(
        read_osi_yaml(empty_datasets).is_err(),
        "an empty datasets array must be a parse error"
    );
    let no_version = "name: no_version\ndatasets:\n  - name: orders\n";
    assert!(
        read_osi_yaml(no_version).is_err(),
        "a standalone document without a version must be a parse error"
    );
    let no_name = "version: 0.3.0.dev0\ndatasets:\n  - name: orders\n";
    assert!(
        read_osi_yaml(no_name).is_err(),
        "a standalone document without a name must be a parse error"
    );
}

#[test]
fn legacy_constructs_below_dataset_level_are_flagged() {
    expect(
        "osi-legacy-below-dataset",
        &[
            ("LEGACY_DOCUMENT_SHAPE", "model legacy_below_dataset"),
            ("LEGACY_DOCUMENT_SHAPE", "model legacy_below_dataset"),
            ("LEGACY_DOCUMENT_SHAPE", "model legacy_below_dataset"),
            ("LEGACY_DOCUMENT_SHAPE", "model legacy_below_dataset"),
        ],
    );
}

#[test]
fn removed_root_level_declarations_are_flagged() {
    expect(
        "osi-legacy-root-declarations",
        &[
            ("LEGACY_DOCUMENT_SHAPE", "model legacy_root_declarations"),
            ("LEGACY_DOCUMENT_SHAPE", "model legacy_root_declarations"),
        ],
    );
}

#[test]
fn duplicate_dataset_names_collide() {
    expect(
        "osi-duplicate-dataset",
        &[("SHARED_NAMESPACE_COLLISION", "model duplicate_dataset")],
    );
}

#[test]
fn window_function_metrics_audit_clean() {
    // Window clause vocabulary (PARTITION BY, ORDER BY, ROWS
    // BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) is SQL
    // structure, not field references. The project's own TPC-DS
    // example carries metrics in this shape.
    let findings = load("osi-window");
    assert!(
        findings.is_empty(),
        "window-function metrics must audit clean, got {findings:?}"
    );
}

#[test]
fn clean_model_notes_report_coverage() {
    let path = format!(
        "{}/tests/fixtures/osi-clean.yaml",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("read clean fixture");
    let model = read_osi_yaml(&text).expect("parse clean fixture");
    let notes = osi_notes(&model);
    assert!(
        notes.iter().any(|n| n.text.contains("2 of 2 datasets")),
        "coverage note missing: {notes:?}"
    );
    assert!(
        notes.iter().any(|n| n.text.contains("2 synonym claims")),
        "synonym note missing: {notes:?}"
    );
}

#[test]
fn legacy_extensions_are_flagged_at_both_levels() {
    expect(
        "osi-legacy-extensions",
        &[
            ("LEGACY_DOCUMENT_SHAPE", "model legacy_extensions"),
            ("LEGACY_DOCUMENT_SHAPE", "model legacy_extensions"),
        ],
    );
}

#[test]
fn legacy_array_shape_is_flagged() {
    expect(
        "osi-legacy-array",
        &[
            ("LEGACY_DOCUMENT_SHAPE", "model "),
            ("LEGACY_DOCUMENT_SHAPE", "model "),
        ],
    );
}

#[test]
fn a_key_naming_an_undeclared_field_is_exactly_one_finding() {
    expect(
        "osi-dangling-key",
        &[("DANGLING_KEY_FIELD", "dataset orders")],
    );
}

#[test]
fn a_key_naming_one_field_twice_is_exactly_one_finding() {
    expect(
        "osi-duplicate-key",
        &[("DUPLICATE_KEY_FIELD", "dataset customers")],
    );
}

#[test]
fn a_relationship_column_naming_an_undeclared_field_is_exactly_one_finding() {
    expect(
        "osi-dangling-relationship",
        &[(
            "DANGLING_RELATIONSHIP_ENDPOINT",
            "relationship orders_to_customers",
        )],
    );
}

#[test]
fn cast_type_names_are_not_references() {
    let findings = load("osi-cast");
    assert!(
        findings.is_empty(),
        "type names inside CAST name no field, got {findings:?}"
    );
}

#[test]
fn deeply_nested_casts_neither_crash_nor_flag() {
    let mut expr = String::from("sal");
    for _ in 0..2000 {
        expr = format!("CAST({expr} AS DOUBLE)");
    }
    let text = format!(
        "version: 0.3.0.dev0\nname: nested_casts\ndatasets:\n  - name: emp\n    source: samples.hr.emp\n    fields:\n      - name: sal\n        datatype: Decimal\n    metrics:\n      - name: m\n        expression:\n          sql: {expr}\n"
    );
    let model = read_osi_yaml(&text).expect("the nested cast model parses");
    let findings = audit_osi(&model);
    assert!(
        findings.is_empty(),
        "nested casts of a declared field must audit clean, got {findings:?}"
    );
}

#[test]
fn a_cast_of_an_undeclared_field_is_exactly_one_finding() {
    expect(
        "osi-cast-undeclared",
        &[("METRIC_SCOPE_VIOLATION", "metric emp.avg_bonus")],
    );
}

#[test]
fn a_dataset_metric_reaching_into_another_dataset_is_exactly_one_finding() {
    expect(
        "osi-metric-scope-dataset",
        &[("METRIC_SCOPE_VIOLATION", "metric orders.email_reach")],
    );
}

#[test]
fn a_model_metric_with_an_unqualified_reference_is_exactly_one_finding() {
    expect(
        "osi-metric-scope-model",
        &[(
            "METRIC_SCOPE_VIOLATION",
            "metric loose_total (model metric_scope_model)",
        )],
    );
}

#[test]
fn agg_of_a_field_is_exactly_one_finding() {
    expect(
        "osi-agg-field",
        &[(
            "METRIC_SCOPE_VIOLATION",
            "metric bad_agg (model agg_of_field)",
        )],
    );
}

#[test]
fn a_field_and_metric_sharing_a_name_is_exactly_one_finding() {
    expect(
        "osi-namespace-collision",
        &[("SHARED_NAMESPACE_COLLISION", "dataset orders")],
    );
}

#[test]
fn a_synonym_naming_another_field_is_exactly_one_finding() {
    expect(
        "osi-synonym-names-another",
        &[("SYNONYM_CLAIM_CONFLICT", "field orders.amount")],
    );
}

#[test]
fn a_synonym_two_fields_share_is_exactly_one_finding() {
    expect(
        "osi-synonym-shared",
        &[("SYNONYM_CLAIM_CONFLICT", "field returns.refund")],
    );
}
