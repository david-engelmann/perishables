//! The Snowflake semantic view reader. It reads the YAML form
//! a semantic view exports through
//! SYSTEM$READ_YAML_FROM_SEMANTIC_VIEW, or the same shape
//! written by hand, into the grading model.
//!
//! The mapping. Tables are the models. Facts are measures,
//! dimensions and time dimensions are dimensions, and table
//! level metrics are metrics whose expressions are code and
//! carry no extracted references in this slice. Synonyms at
//! table and element level are alias claims, as in Ossie.
//! Relationships are declared joins, graded for dangling
//! tables. Verified queries are verification events, the
//! currency surface this ecosystem exists for in the design
//! record's ordering. verified_by is a free text name and
//! verified_at an epoch second, and the reader records them
//! as stated, with no identity meaning attached.
//!
//! The definition carries no last change instant, so
//! changed_at stays unset here. The caller supplies it from
//! object metadata, and the currency check grades only then.
//!
//! Two surfaces the design record names are not read here,
//! stated as the boundary. Sample values and enum flags on
//! dimensions, and custom instructions with their question
//! categorization, are grounding and policy surfaces a later
//! slice can grade. This reader does not consume them.

use super::{
    Definition, Dimension, GroundTruth, Json, Measure, Metric, Relationship, Verification,
    opt_text_of, push_synonym_aliases, text_of,
};

/// Parse semantic view YAML text into the grading model.
pub fn read_snowflake_definition(text: &str) -> Result<Definition, String> {
    let root = super::yaml::parse(text)?;
    let mut def = Definition::default();
    let mut table_has_columns: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    let mut pending_metrics: Vec<(String, String, Option<String>, Option<String>)> = Vec::new();
    if let Some(tables) = root.get("tables").and_then(Json::as_list) {
        for table in tables {
            let table_name = text_of(table, "name");
            def.model_names.push(table_name.clone());
            collect_synonyms(table, &format!("table {table_name}"), &mut def);
            if let Some(facts) = table.get("facts").and_then(Json::as_list) {
                for fact in facts {
                    let name = text_of(fact, "name");
                    table_has_columns.insert(table_name.clone());
                    def.qualified_fields.push(format!("{table_name}.{name}"));
                    record_simple_expr_col(fact, &table_name, &mut def);
                    collect_synonyms(fact, &format!("fact {table_name}.{name}"), &mut def);
                    def.measures.push(Measure {
                        name,
                        label: None,
                        description: opt_text_of(fact, "description"),
                        model: table_name.clone(),
                    });
                }
            }
            for key in ["dimensions", "time_dimensions"] {
                if let Some(dims) = table.get(key).and_then(Json::as_list) {
                    for dim in dims {
                        let name = text_of(dim, "name");
                        table_has_columns.insert(table_name.clone());
                        def.qualified_fields.push(format!("{table_name}.{name}"));
                        record_simple_expr_col(dim, &table_name, &mut def);
                        collect_synonyms(dim, &format!("dimension {table_name}.{name}"), &mut def);
                        def.dimensions.push(Dimension {
                            name,
                            label: None,
                            description: opt_text_of(dim, "description"),
                            model: table_name.clone(),
                            refs: Vec::new(),
                            file: None,
                            line: None,
                        });
                    }
                }
            }
            if let Some(metrics) = table.get("metrics").and_then(Json::as_list) {
                for metric in metrics {
                    let name = text_of(metric, "name");
                    collect_synonyms(metric, &format!("metric {table_name}.{name}"), &mut def);
                    pending_metrics.push((
                        table_name.clone(),
                        name,
                        opt_text_of(metric, "description"),
                        opt_text_of(metric, "expr"),
                    ));
                }
            }
        }
    }
    for (table_name, name, description, expr) in pending_metrics {
        let mut measure_refs = Vec::new();
        if let Some(expr_text) = &expr {
            collect_qualified_table_refs(expr_text, &table_has_columns, &mut measure_refs);
        }
        def.metrics.push(Metric {
            name,
            label: None,
            description,
            kind: "snowflake".to_string(),
            measure_refs,
            metric_refs: Vec::new(),
            model: Some(table_name),
            file: None,
            line: None,
        });
    }
    if let Some(rels) = root.get("relationships").and_then(Json::as_list) {
        for rel in rels {
            let rel_name = text_of(rel, "name");
            let left_table = text_of(rel, "left_table");
            let right_table = text_of(rel, "right_table");
            if let Some(cols) = rel.get("relationship_columns").and_then(Json::as_list) {
                let mut refs = Vec::new();
                for pair in cols {
                    let lc = text_of(pair, "left_column");
                    let rc = text_of(pair, "right_column");
                    if !lc.is_empty() && table_has_columns.contains(&left_table) {
                        refs.push(format!("{left_table}.{lc}"));
                    }
                    if !rc.is_empty() && table_has_columns.contains(&right_table) {
                        refs.push(format!("{right_table}.{rc}"));
                    }
                }
                if !refs.is_empty() {
                    refs.sort();
                    refs.dedup();
                    def.metrics.push(Metric {
                        name: rel_name.clone(),
                        label: Some(format!("relationship:{rel_name}")),
                        description: Some("Relationship join column references.".to_string()),
                        kind: "view_selection".to_string(),
                        measure_refs: refs,
                        metric_refs: Vec::new(),
                        model: None,
                        file: None,
                        line: None,
                    });
                }
            }
            def.relationships.push(Relationship {
                name: rel_name,
                left_table,
                right_table,
                file: None,
                line: None,
            });
        }
    }
    if let Some(queries) = root.get("verified_queries").and_then(Json::as_list) {
        for query in queries {
            let name = text_of(query, "name");
            def.verifications.push(Verification {
                item: name.clone(),
                by: opt_text_of(query, "verified_by"),
                at: epoch_of(query.get("verified_at")),
            });
            // A verified query is also a stored ground truth
            // pair, one of the two platforms the design record
            // names as storing ground truth in the definition.
            // The question text falls back to the query name
            // where the view carries no separate question.
            def.ground_truth.push(GroundTruth {
                item: name.clone(),
                question: opt_text_of(query, "question").unwrap_or(name),
                expected_sql: text_of(query, "sql"),
            });
        }
    }
    Ok(def)
}

fn is_ident(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn record_simple_expr_col(item: &Json, table_name: &str, def: &mut Definition) {
    if let Some(expr) = opt_text_of(item, "expr") {
        let trimmed = expr.trim();
        let col = trimmed
            .strip_prefix(&format!("{table_name}."))
            .unwrap_or(trimmed);
        if is_ident(col) {
            def.qualified_fields.push(format!("{table_name}.{col}"));
        }
    }
}

fn collect_qualified_table_refs(
    expr: &str,
    tables: &std::collections::BTreeSet<String>,
    out: &mut Vec<String>,
) {
    for raw_tok in expr.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.') {
        let tok = raw_tok.trim_matches('.');
        if let Some((tbl, col)) = tok.split_once('.')
            && tables.contains(tbl)
            && is_ident(col)
        {
            out.push(format!("{tbl}.{col}"));
        }
    }
    out.sort();
    out.dedup();
}

fn collect_synonyms(item: &Json, owner: &str, def: &mut Definition) {
    if let Some(synonyms) = item.get("synonyms") {
        push_synonym_aliases(synonyms, owner, &mut def.aliases);
    }
}

fn epoch_of(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Number(text)) => text.parse().ok(),
        Some(Json::Str(text)) => {
            let trimmed = text.trim();
            trimmed
                .parse::<i64>()
                .ok()
                .or_else(|| perishables_core::AuditClock::parse(trimmed).map(|c| c.epoch_seconds))
        }
        _ => None,
    }
}
