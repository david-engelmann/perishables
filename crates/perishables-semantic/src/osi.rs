//! The OSI audit: an Apache Ossie semantic model document in the
//! current core specification shape, checked against its own
//! declarations.
//!
//! The grading reader in `ossie.rs` maps datasets, fields, and
//! ai_context synonyms into the format-blind grading model and
//! deliberately extracts no references from metric expressions,
//! because an Ossie metric expression is a code string and parsing
//! references out of it is a design question of its own. This module
//! answers that question for the audit surface. The core spec
//! (open-semantic-interchange/OSI, core-spec/spec.md, version
//! 0.3.0.dev0) defines no trust fields, so the audit checks the
//! claims the document does make, each against the document's own
//! declarations:
//!
//! - keys claim to name declared fields of their dataset;
//! - relationships claim endpoints and columns that must be
//!   declared fields of those endpoints, in matching counts;
//! - metric expressions claim references the Metric Scoping rules
//!   allow or forbid, scope by scope;
//! - field and dataset-scoped metric names share one namespace per
//!   dataset and must not collide inside it;
//! - ai_context synonyms claim identity, and a synonym that names
//!   a different declared entity, or that two entities share, makes
//!   that claim false or ambiguous;
//! - the document shape claims conformance, and the removed
//!   `semantic_model` array shape or the removed
//!   `custom_extensions` name contradicts the current spec.
//!
//! Source columns are never declared in the document, so field
//! expressions and `source.column` references are unverifiable by
//! construction and surface only as notes.

use std::collections::{BTreeMap, BTreeSet};

use super::{Json, Note, opt_text_of, text_of};

/// One dataset in an OSI semantic model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsiDataset {
    /// Dataset name as declared.
    pub name: String,
    /// Physical source reference as declared.
    pub source: String,
    /// Whether the dataset carries a description.
    pub has_description: bool,
    /// Primary key field names, in declared order.
    pub primary_key: Vec<String>,
    /// Unique key definitions, each a list of field names.
    pub unique_keys: Vec<Vec<String>>,
    /// Declared fields.
    pub fields: Vec<OsiField>,
    /// Dataset-scoped metrics.
    pub metrics: Vec<OsiMetric>,
}

/// One field in an OSI dataset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsiField {
    /// Field name as declared.
    pub name: String,
    /// The portable SQL expression, when present.
    pub expression_sql: Option<String>,
    /// Whether the field carries a description.
    pub has_description: bool,
}

/// One metric in an OSI model, at dataset or model scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsiMetric {
    /// Metric name as declared.
    pub name: String,
    /// Every expression the metric declares: the portable `sql`
    /// form and each `dialects` variant. The spec lets either stand
    /// alone, so all of them are collected and all are
    /// scope-checked; checking only the portable form would
    /// silently skip a dialects-only metric.
    pub expressions: Vec<String>,
    /// Whether the metric carries a description.
    pub has_description: bool,
}

/// One relationship between two datasets in an OSI model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsiRelationship {
    /// Relationship name as declared.
    pub name: String,
    /// The dataset on the many side.
    pub from: String,
    /// The dataset on the one side.
    pub to: String,
    /// Field names in the from dataset.
    pub from_columns: Vec<String>,
    /// Field names in the to dataset.
    pub to_columns: Vec<String>,
}

/// An OSI semantic model in the current core specification shape,
/// with the scope structure the audit rules turn on preserved.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OsiModel {
    /// Declared specification version string.
    pub version: String,
    /// Model name as declared.
    pub name: String,
    /// Whether the model carries a description.
    pub has_description: bool,
    /// Declared datasets.
    pub datasets: Vec<OsiDataset>,
    /// Declared relationships.
    pub relationships: Vec<OsiRelationship>,
    /// Model-scoped metrics.
    pub metrics: Vec<OsiMetric>,
    /// Synonym claims as (bearer, term) pairs, in document order.
    /// Bearers read `model <name>`, `dataset <name>`,
    /// `field <dataset>.<name>`, `relationship <name>`,
    /// `metric <name>` for a model-scoped metric, and
    /// `metric <dataset>.<name>` for a dataset-scoped one.
    pub synonym_claims: Vec<(String, String)>,
    /// Legacy shape markers found while reading, each a short
    /// description of one removed construct the document still
    /// carries.
    pub legacy_markers: Vec<String>,
}

/// The closed set of OSI audit finding codes. Labels are stable and
/// retired codes are never reused, as with the other code sets in
/// this workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsiCode {
    /// The document carries a construct the current spec removed.
    LegacyDocumentShape,
    /// A primary or unique key names a field the dataset does not declare.
    DanglingKeyField,
    /// A key names the same field twice, case-insensitively.
    DuplicateKeyField,
    /// A relationship endpoint or column names something undeclared,
    /// or its two column lists differ in length.
    DanglingRelationshipEndpoint,
    /// A metric expression references something its scope forbids.
    MetricScopeViolation,
    /// Two names collide inside one shared namespace.
    SharedNamespaceCollision,
    /// A synonym names a different declared entity, or two entities
    /// claim the same synonym.
    SynonymClaimConflict,
}

impl OsiCode {
    /// Stable string label for this finding code.
    pub fn label(self) -> &'static str {
        match self {
            OsiCode::LegacyDocumentShape => "LEGACY_DOCUMENT_SHAPE",
            OsiCode::DanglingKeyField => "DANGLING_KEY_FIELD",
            OsiCode::DuplicateKeyField => "DUPLICATE_KEY_FIELD",
            OsiCode::DanglingRelationshipEndpoint => "DANGLING_RELATIONSHIP_ENDPOINT",
            OsiCode::MetricScopeViolation => "METRIC_SCOPE_VIOLATION",
            OsiCode::SharedNamespaceCollision => "SHARED_NAMESPACE_COLLISION",
            OsiCode::SynonymClaimConflict => "SYNONYM_CLAIM_CONFLICT",
        }
    }
}

/// One finding emitted while auditing an OSI model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsiFinding {
    /// Finding rule code.
    pub code: OsiCode,
    /// Item the finding concerns.
    pub item: String,
    /// Human-readable statement of the defect.
    pub detail: String,
}

/// Parse an OSI document in JSON form into the audit model.
pub fn read_osi_model(text: &str) -> Result<OsiModel, String> {
    let root = super::json::parse(text)?;
    model_from(&root)
}

/// Parse an OSI document in YAML form into the audit model.
pub fn read_osi_yaml(text: &str) -> Result<OsiModel, String> {
    let root = super::yaml::parse(text)?;
    model_from(&root)
}

/// Read a key that must hold a list when it is present. A present
/// key with the wrong shape is a parse error, never a silent
/// empty list: an auditor that cannot read a declaration must say
/// so rather than pass the document.
fn shape_list<'a>(value: &'a Json, key: &str, where_: &str) -> Result<Option<&'a [Json]>, String> {
    match value.get(key) {
        None => Ok(None),
        Some(v) => match v.as_list() {
            Some(list) => Ok(Some(list)),
            None => Err(format!("{where_}: {key} must be a list")),
        },
    }
}

/// Collect synonym claims from one bearer's ai_context value. The
/// string form of ai_context is prose and makes no per-term claim,
/// so only the object form's `synonyms` list is collected.
fn collect_synonyms(bearer: &str, value: &Json, claims: &mut Vec<(String, String)>) {
    if let Some(ctx) = value.get("ai_context")
        && let Some(synonyms) = ctx.get("synonyms")
    {
        for term in synonyms.as_str_list() {
            claims.push((bearer.to_string(), term));
        }
    }
}

fn metric_from(value: &Json) -> OsiMetric {
    let mut expressions = Vec::new();
    if let Some(expression) = value.get("expression") {
        if let Some(sql) = opt_text_of(expression, "sql") {
            expressions.push(sql);
        }
        if let Some(dialects) = expression.get("dialects").and_then(Json::as_list) {
            for dialect in dialects {
                if let Some(text) = opt_text_of(dialect, "expression") {
                    expressions.push(text);
                }
            }
        }
    }
    OsiMetric {
        name: text_of(value, "name"),
        expressions,
        has_description: opt_text_of(value, "description").is_some(),
    }
}

fn model_from(root: &Json) -> Result<OsiModel, String> {
    if !matches!(root, Json::Map(_)) {
        return Err("the document root is not a mapping".to_string());
    }
    if root.get("datasets").is_none() && root.get("semantic_model").is_none() {
        return Err(
            "not an OSI semantic model document: it declares neither datasets nor a semantic_model array"
                .to_string(),
        );
    }
    let mut model = OsiModel {
        version: text_of(root, "version"),
        name: text_of(root, "name"),
        has_description: opt_text_of(root, "description").is_some(),
        ..OsiModel::default()
    };
    if root.get("semantic_model").is_none() {
        // A standalone document must contain version, name, and a
        // non-empty datasets array (Semantic Model section); the
        // array shape carries its entries instead.
        if model.version.is_empty() {
            return Err("a standalone OSI document must declare a version".to_string());
        }
        if model.name.is_empty() {
            return Err("a standalone OSI document must declare a name".to_string());
        }
    }
    if root.get("dialects").is_some() {
        model.legacy_markers.push(
            "the document carries a root level dialects declaration, which the current spec removes"
                .to_string(),
        );
    }
    if root.get("vendors").is_some() {
        model.legacy_markers.push(
            "the document carries a root level vendors declaration, which the current spec removes"
                .to_string(),
        );
    }
    if !model.version.is_empty() && model.version != "0.3.0.dev0" {
        model.legacy_markers.push(format!(
            "the document declares version {}, which the current spec replaces with 0.3.0.dev0",
            model.version
        ));
    }
    if let Some(entries) = root.get("semantic_model").and_then(Json::as_list) {
        model.legacy_markers.push(
            "the document uses the semantic_model array shape, which the current spec removes"
                .to_string(),
        );
        for entry in entries {
            if entry.get("custom_extensions").is_some() {
                model.legacy_markers.push(format!(
                    "model {} carries custom_extensions, renamed nonportable_extensions in the current spec",
                    text_of(entry, "name")
                ));
            }
            if let Some(datasets) = entry.get("datasets").and_then(Json::as_list) {
                for dataset in datasets {
                    if dataset.get("custom_extensions").is_some() {
                        model.legacy_markers.push(format!(
                            "dataset {} carries custom_extensions, renamed nonportable_extensions in the current spec",
                            text_of(dataset, "name")
                        ));
                    }
                }
            }
        }
    }
    if root.get("custom_extensions").is_some() {
        model.legacy_markers.push(
            "the model carries custom_extensions, renamed nonportable_extensions in the current spec"
                .to_string(),
        );
    }
    let model_name = model.name.clone();
    collect_synonyms(
        &format!("model {model_name}"),
        root,
        &mut model.synonym_claims,
    );
    if let Some(datasets) = shape_list(root, "datasets", "the document root")? {
        if datasets.is_empty() {
            return Err(
                "a standalone OSI document must contain a non-empty datasets array".to_string(),
            );
        }
        for dataset in datasets {
            let dataset_name = text_of(dataset, "name");
            if dataset.get("custom_extensions").is_some() {
                model.legacy_markers.push(format!(
                    "dataset {dataset_name} carries custom_extensions, renamed nonportable_extensions in the current spec"
                ));
            }
            collect_synonyms(
                &format!("dataset {dataset_name}"),
                dataset,
                &mut model.synonym_claims,
            );
            let mut fields = Vec::new();
            if let Some(list) = shape_list(dataset, "fields", &format!("dataset {dataset_name}"))? {
                for field in list {
                    let field_name = text_of(field, "name");
                    if field.get("custom_extensions").is_some() {
                        model.legacy_markers.push(format!(
                            "field {dataset_name}.{field_name} carries custom_extensions, renamed nonportable_extensions in the current spec"
                        ));
                    }
                    collect_synonyms(
                        &format!("field {dataset_name}.{field_name}"),
                        field,
                        &mut model.synonym_claims,
                    );
                    fields.push(OsiField {
                        name: field_name,
                        expression_sql: field.get("expression").and_then(|e| opt_text_of(e, "sql")),
                        has_description: opt_text_of(field, "description").is_some(),
                    });
                }
            }
            let mut metrics = Vec::new();
            if let Some(list) = shape_list(dataset, "metrics", &format!("dataset {dataset_name}"))?
            {
                for metric in list {
                    let metric_name = text_of(metric, "name");
                    if metric.get("custom_extensions").is_some() {
                        model.legacy_markers.push(format!(
                            "metric {dataset_name}.{metric_name} carries custom_extensions, renamed nonportable_extensions in the current spec"
                        ));
                    }
                    collect_synonyms(
                        &format!("metric {dataset_name}.{metric_name}"),
                        metric,
                        &mut model.synonym_claims,
                    );
                    metrics.push(metric_from(metric));
                }
            }
            model.datasets.push(OsiDataset {
                name: dataset_name,
                source: text_of(dataset, "source"),
                has_description: opt_text_of(dataset, "description").is_some(),
                primary_key: dataset
                    .get("primary_key")
                    .map(Json::as_str_list)
                    .unwrap_or_default(),
                unique_keys: dataset
                    .get("unique_keys")
                    .and_then(Json::as_list)
                    .map(|keys| keys.iter().map(Json::as_str_list).collect())
                    .unwrap_or_default(),
                fields,
                metrics,
            });
        }
    }
    if let Some(relationships) = shape_list(root, "relationships", "the document root")? {
        for relationship in relationships {
            if relationship.get("custom_extensions").is_some() {
                model.legacy_markers.push(format!(
                    "relationship {} carries custom_extensions, renamed nonportable_extensions in the current spec",
                    text_of(relationship, "name")
                ));
            }
            collect_synonyms(
                &format!("relationship {}", text_of(relationship, "name")),
                relationship,
                &mut model.synonym_claims,
            );
            model.relationships.push(OsiRelationship {
                name: text_of(relationship, "name"),
                from: text_of(relationship, "from"),
                to: text_of(relationship, "to"),
                from_columns: relationship
                    .get("from_columns")
                    .map(Json::as_str_list)
                    .unwrap_or_default(),
                to_columns: relationship
                    .get("to_columns")
                    .map(Json::as_str_list)
                    .unwrap_or_default(),
            });
        }
    }
    if let Some(metrics) = shape_list(root, "metrics", "the document root")? {
        for metric in metrics {
            let metric_name = text_of(metric, "name");
            if metric.get("custom_extensions").is_some() {
                model.legacy_markers.push(format!(
                    "metric {metric_name} carries custom_extensions, renamed nonportable_extensions in the current spec"
                ));
            }
            collect_synonyms(
                &format!("metric {metric_name}"),
                metric,
                &mut model.synonym_claims,
            );
            model.metrics.push(metric_from(metric));
        }
    }
    Ok(model)
}

fn lower(name: &str) -> String {
    name.to_lowercase()
}

fn finding(code: OsiCode, item: String, detail: String) -> OsiFinding {
    OsiFinding { code, item, detail }
}

/// Audit one OSI model against its own declarations and return the
/// findings, sorted by code label, item, and detail.
pub fn audit_osi(model: &OsiModel) -> Vec<OsiFinding> {
    let mut out = Vec::new();
    for marker in &model.legacy_markers {
        out.push(finding(
            OsiCode::LegacyDocumentShape,
            format!("model {}", model.name),
            marker.clone(),
        ));
    }
    check_namespaces(model, &mut out);
    check_keys(model, &mut out);
    check_relationships(model, &mut out);
    check_metric_scopes(model, &mut out);
    check_synonym_claims(model, &mut out);
    out.sort_by(|a, b| {
        a.code
            .label()
            .cmp(b.code.label())
            .then_with(|| a.item.cmp(&b.item))
            .then_with(|| a.detail.cmp(&b.detail))
    });
    out
}

fn check_namespaces(model: &OsiModel, out: &mut Vec<OsiFinding>) {
    let mut datasets_seen: BTreeMap<String, String> = BTreeMap::new();
    for dataset in &model.datasets {
        if let Some(first) = datasets_seen.get(&lower(&dataset.name)) {
            out.push(finding(
                OsiCode::SharedNamespaceCollision,
                format!("model {}", model.name),
                format!(
                    "dataset name {} is declared more than once (first as {first})",
                    dataset.name
                ),
            ));
        } else {
            datasets_seen.insert(lower(&dataset.name), dataset.name.clone());
        }
        // Fields and dataset-scoped metrics share one namespace
        // per dataset (Metric Scoping rule 4).
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        for field in &dataset.fields {
            let key = lower(&field.name);
            if let Some(first) = seen.get(&key) {
                out.push(finding(
                    OsiCode::SharedNamespaceCollision,
                    format!("dataset {}", dataset.name),
                    format!(
                        "name {} is declared more than once in the shared field and metric namespace (first as {first})",
                        field.name
                    ),
                ));
            } else {
                seen.insert(key, format!("field {}", field.name));
            }
        }
        for metric in &dataset.metrics {
            let key = lower(&metric.name);
            if let Some(first) = seen.get(&key) {
                out.push(finding(
                    OsiCode::SharedNamespaceCollision,
                    format!("dataset {}", dataset.name),
                    format!(
                        "name {} is declared more than once in the shared field and metric namespace (first as {first})",
                        metric.name
                    ),
                ));
            } else {
                seen.insert(key, format!("metric {}", metric.name));
            }
        }
    }
    let mut metrics_seen: BTreeSet<String> = BTreeSet::new();
    for metric in &model.metrics {
        if !metrics_seen.insert(lower(&metric.name)) {
            out.push(finding(
                OsiCode::SharedNamespaceCollision,
                format!("model {}", model.name),
                format!(
                    "model-scoped metric name {} is declared more than once",
                    metric.name
                ),
            ));
        }
    }
}

fn check_keys(model: &OsiModel, out: &mut Vec<OsiFinding>) {
    for dataset in &model.datasets {
        let field_names: Vec<String> = dataset.fields.iter().map(|f| lower(&f.name)).collect();
        let mut keys: Vec<(String, &Vec<String>)> =
            vec![("primary_key".to_string(), &dataset.primary_key)];
        for (index, key) in dataset.unique_keys.iter().enumerate() {
            keys.push((format!("unique_keys[{index}]"), key));
        }
        for (label, key) in keys {
            let mut named: Vec<String> = Vec::new();
            for entry in key {
                if named.contains(&lower(entry)) {
                    out.push(finding(
                        OsiCode::DuplicateKeyField,
                        format!("dataset {}", dataset.name),
                        format!("{label} names field {entry} more than once"),
                    ));
                } else {
                    named.push(lower(entry));
                }
                if !field_names.contains(&lower(entry)) {
                    out.push(finding(
                        OsiCode::DanglingKeyField,
                        format!("dataset {}", dataset.name),
                        format!("{label} names field {entry}, which the dataset does not declare"),
                    ));
                }
            }
        }
    }
}

fn dataset_named<'m>(model: &'m OsiModel, name: &str) -> Option<&'m OsiDataset> {
    model
        .datasets
        .iter()
        .find(|d| lower(&d.name) == lower(name))
}

fn check_relationships(model: &OsiModel, out: &mut Vec<OsiFinding>) {
    for relationship in &model.relationships {
        let item = format!("relationship {}", relationship.name);
        let from = dataset_named(model, &relationship.from);
        let to = dataset_named(model, &relationship.to);
        if from.is_none() {
            out.push(finding(
                OsiCode::DanglingRelationshipEndpoint,
                item.clone(),
                format!(
                    "from dataset {}, which the model does not declare",
                    relationship.from
                ),
            ));
        }
        if to.is_none() {
            out.push(finding(
                OsiCode::DanglingRelationshipEndpoint,
                item.clone(),
                format!(
                    "to dataset {}, which the model does not declare",
                    relationship.to
                ),
            ));
        }
        if relationship.from_columns.len() != relationship.to_columns.len() {
            out.push(finding(
                OsiCode::DanglingRelationshipEndpoint,
                item.clone(),
                format!(
                    "from_columns names {} fields but to_columns names {}",
                    relationship.from_columns.len(),
                    relationship.to_columns.len()
                ),
            ));
        }
        if let Some(from_dataset) = from {
            let fields: Vec<String> = from_dataset.fields.iter().map(|f| lower(&f.name)).collect();
            for column in &relationship.from_columns {
                if !fields.contains(&lower(column)) {
                    out.push(finding(
                        OsiCode::DanglingRelationshipEndpoint,
                        item.clone(),
                        format!(
                            "from_columns names field {column}, which dataset {} does not declare",
                            relationship.from
                        ),
                    ));
                }
            }
        }
        if let Some(to_dataset) = to {
            let fields: Vec<String> = to_dataset.fields.iter().map(|f| lower(&f.name)).collect();
            for column in &relationship.to_columns {
                if !fields.contains(&lower(column)) {
                    out.push(finding(
                        OsiCode::DanglingRelationshipEndpoint,
                        item.clone(),
                        format!(
                            "to_columns names field {column}, which dataset {} does not declare",
                            relationship.to
                        ),
                    ));
                }
            }
        }
    }
}

/// One token of a metric expression, after string literals are
/// removed.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    /// An identifier, as written.
    Ident(String),
    /// A dot joining two identifiers.
    Dot,
    /// An opening parenthesis.
    LParen,
    /// A closing parenthesis.
    RParen,
    /// Any other single character that separates tokens.
    Other,
}

fn tokenize(expression: &str) -> Vec<Tok> {
    let chars: Vec<char> = expression.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            // Skip a string literal; '' is an escaped quote.
            i += 1;
            while i < chars.len() {
                if chars[i] == '\'' {
                    if i + 1 < chars.len() && chars[i + 1] == '\'' {
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else if c == '"' {
            // A double-quoted identifier is one identifier, with
            // "" as an escaped quote; it is not a string literal
            // and not two separate names.
            i += 1;
            let mut name = String::new();
            while i < chars.len() {
                if chars[i] == '"' {
                    if i + 1 < chars.len() && chars[i + 1] == '"' {
                        name.push('"');
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    name.push(chars[i]);
                    i += 1;
                }
            }
            out.push(Tok::Ident(name));
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            out.push(Tok::Ident(chars[start..i].iter().collect()));
        } else if c == '.' {
            out.push(Tok::Dot);
            i += 1;
        } else if c == '(' {
            out.push(Tok::LParen);
            i += 1;
        } else if c == ')' {
            out.push(Tok::RParen);
            i += 1;
        } else {
            if !c.is_whitespace() {
                out.push(Tok::Other);
            }
            i += 1;
        }
    }
    out
}

/// The references one metric expression makes, classified for the
/// scope checks.
#[derive(Debug, Default)]
struct Refs {
    /// Unqualified names, as written.
    plain: Vec<String>,
    /// Qualified names as (qualifier, name) pairs, as written.
    qualified: Vec<(String, String)>,
    /// AGG arguments as (qualifier, name) pairs, as written.
    agg: Vec<(String, String)>,
    /// Whether any AGG call is followed by a FILTER clause.
    agg_has_filter: bool,
    /// AGG calls whose argument is not a single qualified name.
    agg_malformed: usize,
}

/// SQL words that are never field references when they appear
/// bare: clause and window vocabulary (`ORDER BY`, `PARTITION BY`,
/// `ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW`), logical
/// operators, and date part names inside `EXTRACT`. A field
/// actually named with one of these words cannot be referenced
/// bare in portable SQL either, so treating the bare word as a
/// keyword loses nothing resolvable.
const KEYWORDS: &[&str] = &[
    "case",
    "when",
    "then",
    "else",
    "end",
    "and",
    "or",
    "not",
    "null",
    "true",
    "false",
    "in",
    "is",
    "as",
    "distinct",
    "order",
    "by",
    "partition",
    "over",
    "rows",
    "range",
    "groups",
    "between",
    "unbounded",
    "preceding",
    "following",
    "current",
    "row",
    "desc",
    "asc",
    "nulls",
    "first",
    "last",
    "ties",
    "exclude",
    "window",
    "within",
    "having",
    "limit",
    "offset",
    "union",
    "intersect",
    "except",
    "all",
    "select",
    "from",
    "where",
    "join",
    "left",
    "right",
    "inner",
    "outer",
    "full",
    "cross",
    "on",
    "using",
    "rollup",
    "grouping",
    "sets",
    "collate",
    "interval",
    "year",
    "quarter",
    "month",
    "week",
    "day",
    "hour",
    "minute",
    "second",
];

/// A mask over one expression's tokens marking the type
/// specification of every CAST: the tokens from the cast
/// argument's top-level AS up to its closing parenthesis. Type
/// names (DOUBLE, DECIMAL(10, 2), DOUBLE PRECISION) are not
/// field references, so the reference scanner skips masked
/// tokens. One linear pass, so deeply nested casts cost no
/// more than flat ones. A cast whose parentheses never balance
/// opens no completed specification and its argument is scanned
/// whole, exactly as expressions were scanned before casts were
/// understood.
fn cast_type_mask(toks: &[Tok]) -> Vec<bool> {
    let mut mask = vec![false; toks.len()];
    // One frame per open cast: the paren depth of its argument
    // and whether its top-level AS has been seen. Everything
    // inside a frame whose AS has been seen is type text,
    // including any nested parentheses.
    let mut frames: Vec<(usize, bool)> = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < toks.len() {
        let in_type = frames.last().is_some_and(|frame| frame.1);
        match &toks[i] {
            Tok::Ident(name)
                if !in_type
                    && matches!(lower(name).as_str(), "cast" | "try_cast" | "safe_cast")
                    && toks.get(i + 1) == Some(&Tok::LParen) =>
            {
                frames.push((depth + 1, false));
                depth += 1;
                i += 2;
            }
            Tok::LParen => {
                depth += 1;
                i += 1;
            }
            Tok::RParen => {
                if let Some(frame) = frames.last()
                    && frame.0 == depth
                {
                    frames.pop();
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            Tok::Ident(name)
                if !in_type
                    && frames
                        .last()
                        .is_some_and(|frame| frame.0 == depth && !frame.1)
                    && lower(name) == "as" =>
            {
                if let Some(frame) = frames.last_mut() {
                    frame.1 = true;
                }
                mask[i] = true;
                i += 1;
            }
            _ => {
                if in_type {
                    mask[i] = true;
                }
                i += 1;
            }
        }
    }
    mask
}

fn extract_refs(expression: &str) -> Refs {
    let toks = tokenize(expression);
    let type_mask = cast_type_mask(&toks);
    let mut refs = Refs::default();
    let mut i = 0;
    while i < toks.len() {
        if type_mask[i] {
            i += 1;
            continue;
        }
        let Tok::Ident(name) = &toks[i] else {
            i += 1;
            continue;
        };
        let name = name.clone();
        if lower(&name) == "agg" && toks.get(i + 1) == Some(&Tok::LParen) {
            // Capture the argument up to the matching close paren.
            let mut depth = 0usize;
            let mut j = i + 1;
            let mut arg: Vec<Tok> = Vec::new();
            while j < toks.len() {
                match &toks[j] {
                    Tok::LParen => {
                        depth += 1;
                        if depth > 1 {
                            arg.push(toks[j].clone());
                        }
                    }
                    Tok::RParen => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                        arg.push(toks[j].clone());
                    }
                    t => arg.push(t.clone()),
                }
                j += 1;
            }
            if let [Tok::Ident(head), Tok::Dot, Tok::Ident(tail)] = arg.as_slice() {
                refs.agg.push((head.clone(), tail.clone()));
            } else {
                refs.agg_malformed += 1;
            }
            // A FILTER clause directly after the call is visible as
            // the next identifier.
            if let Some(Tok::Ident(next)) = toks.get(j + 1)
                && lower(next) == "filter"
            {
                refs.agg_has_filter = true;
            }
            i = j + 1;
            continue;
        }
        if toks.get(i + 1) == Some(&Tok::Dot)
            && let Some(Tok::Ident(tail)) = toks.get(i + 2)
        {
            refs.qualified.push((name.clone(), tail.clone()));
            i += 3;
            continue;
        }
        if toks.get(i + 1) == Some(&Tok::LParen) {
            // A function name, not a reference. Its arguments are
            // scanned on later iterations.
            i += 1;
            continue;
        }
        if !KEYWORDS.contains(&lower(&name).as_str()) {
            refs.plain.push(name);
        }
        i += 1;
    }
    refs
}

/// Push one metric scope violation for `item`.
fn scope_violation(out: &mut Vec<OsiFinding>, item: &str, detail: String) {
    out.push(finding(
        OsiCode::MetricScopeViolation,
        item.to_string(),
        detail,
    ));
}

/// The AGG epilogue shared by both scopes: a malformed AGG
/// argument or a FILTER clause after AGG is one violation, with
/// the scope's own wording.
fn agg_epilogue(out: &mut Vec<OsiFinding>, refs: &Refs, item: &str, detail: &str) {
    if refs.agg_malformed > 0 || refs.agg_has_filter {
        scope_violation(out, item, detail.to_string());
    }
}

fn check_metric_scopes(model: &OsiModel, out: &mut Vec<OsiFinding>) {
    for dataset in &model.datasets {
        let field_names: Vec<String> = dataset.fields.iter().map(|f| lower(&f.name)).collect();
        let metric_names: Vec<String> = dataset.metrics.iter().map(|m| lower(&m.name)).collect();
        for metric in &dataset.metrics {
            let item = format!("metric {}.{}", dataset.name, metric.name);
            for expression in &metric.expressions {
                let refs = extract_refs(expression);
                for name in &refs.plain {
                    if field_names.contains(&lower(name)) {
                        continue;
                    }
                    let elsewhere = model.datasets.iter().find(|d| {
                        lower(&d.name) != lower(&dataset.name)
                            && d.fields.iter().any(|f| lower(&f.name) == lower(name))
                    });
                    let detail = if metric_names.contains(&lower(name)) {
                        format!(
                            "dataset-scoped metric references metric {name} of its own dataset, which the scoping rules do not allow"
                        )
                    } else if let Some(other) = elsewhere {
                        format!(
                            "dataset-scoped metric references field {name} of dataset {}, which belongs to another dataset",
                            other.name
                        )
                    } else {
                        format!(
                            "dataset-scoped metric references name {name}, which is not a declared field of dataset {}",
                            dataset.name
                        )
                    };
                    scope_violation(out, &item, detail);
                }
                for (head, tail) in &refs.qualified {
                    if lower(head) == "source" && field_names.contains(&"source".to_string()) {
                        scope_violation(
                            out,
                            &item,
                            format!(
                                "dataset {} declares a field named source, so the name source refers to that field and {head}.{tail} cannot name a source column (Metric Scoping rule 3)",
                                dataset.name
                            ),
                        );
                    } else if lower(head) != "source" {
                        scope_violation(
                            out,
                            &item,
                            format!(
                                "dataset-scoped metric uses qualified reference {head}.{tail}; only source.column references may be qualified in this scope"
                            ),
                        );
                    }
                }
                for (head, _) in &refs.agg {
                    if lower(head) == "source" && field_names.contains(&"source".to_string()) {
                        scope_violation(
                            out,
                            &item,
                            format!(
                                "dataset {} declares a field named source, so AGG({head}...) cannot name a source measure (Metric Scoping rule 3)",
                                dataset.name
                            ),
                        );
                    } else if lower(head) != "source" {
                        scope_violation(
                            out,
                            &item,
                            format!(
                                "dataset-scoped metric calls AGG({head}...); only AGG(source.measure) is allowed in this scope"
                            ),
                        );
                    }
                }
                agg_epilogue(
                    out,
                    &refs,
                    &item,
                    "dataset-scoped metric calls AGG with an argument that is not a single source measure, or with a FILTER clause",
                );
            }
        }
    }
    for metric in &model.metrics {
        let item = format!("metric {} (model {})", metric.name, model.name);
        for expression in &metric.expressions {
            let refs = extract_refs(expression);
            for name in &refs.plain {
                // A bare name in model scope is a finding only
                // when the document itself establishes it as a
                // reference: it names a declared field or metric.
                // A bare word naming nothing declared may be a
                // parameter or dialect syntax the document cannot
                // know, so it is not demonstrably a reference and
                // stays silent, the same treatment source columns
                // get.
                let field_owner = model
                    .datasets
                    .iter()
                    .find(|d| d.fields.iter().any(|f| lower(&f.name) == lower(name)));
                let metric_owner = model
                    .datasets
                    .iter()
                    .find(|d| d.metrics.iter().any(|m| lower(&m.name) == lower(name)));
                if let Some(owner) = field_owner {
                    scope_violation(
                        out,
                        &item,
                        format!(
                            "model-scoped metric references field {name} of dataset {} without its dataset qualifier; model scope requires dataset.field references",
                            owner.name
                        ),
                    );
                } else if let Some(owner) = metric_owner {
                    scope_violation(
                        out,
                        &item,
                        format!(
                            "model-scoped metric references dataset-scoped metric {}.{name} without AGG; a dataset-scoped metric may be referenced only through AGG",
                            owner.name
                        ),
                    );
                } else if model.metrics.iter().any(|m| lower(&m.name) == lower(name)) {
                    scope_violation(
                        out,
                        &item,
                        format!(
                            "model-scoped metric references metric {name} by bare name; metrics cannot be referenced from another metric expression"
                        ),
                    );
                }
            }
            for (head, tail) in &refs.qualified {
                if lower(head) == "source" {
                    scope_violation(
                        out,
                        &item,
                        format!(
                            "model-scoped metric references source column {head}.{tail}; model scope cannot reference source columns"
                        ),
                    );
                    continue;
                }
                match dataset_named(model, head) {
                    None => scope_violation(
                        out,
                        &item,
                        format!(
                            "model-scoped metric references dataset {head}, which the model does not declare"
                        ),
                    ),
                    Some(dataset) => {
                        if dataset
                            .metrics
                            .iter()
                            .any(|m| lower(&m.name) == lower(tail))
                        {
                            scope_violation(
                                out,
                                &item,
                                format!(
                                    "model-scoped metric references dataset-scoped metric {head}.{tail} outside AGG; a dataset-scoped metric may be referenced only through AGG"
                                ),
                            );
                        } else if !dataset.fields.iter().any(|f| lower(&f.name) == lower(tail)) {
                            scope_violation(
                                out,
                                &item,
                                format!(
                                    "model-scoped metric references field {head}.{tail}, which dataset {head} does not declare"
                                ),
                            );
                        }
                    }
                }
            }
            for (head, tail) in &refs.agg {
                match dataset_named(model, head) {
                    Some(dataset)
                        if dataset
                            .metrics
                            .iter()
                            .any(|m| lower(&m.name) == lower(tail)) =>
                    {
                        // AGG of a dataset-scoped metric is the one
                        // legal model-scope AGG form.
                    }
                    Some(dataset)
                        if dataset.fields.iter().any(|f| lower(&f.name) == lower(tail)) =>
                    {
                        scope_violation(
                            out,
                            &item,
                            format!(
                                "model-scoped metric calls AGG({head}.{tail}) on a field; AGG in model scope takes a dataset-scoped metric"
                            ),
                        );
                    }
                    _ => scope_violation(
                        out,
                        &item,
                        format!(
                            "model-scoped metric calls AGG({head}.{tail}), which is not a dataset-scoped metric of a declared dataset"
                        ),
                    ),
                }
            }
            agg_epilogue(
                out,
                &refs,
                &item,
                "model-scoped metric calls AGG with an argument that is not a single dataset.metric reference, or with a FILTER clause",
            );
        }
    }
}

fn check_synonym_claims(model: &OsiModel, out: &mut Vec<OsiFinding>) {
    // The model's declared names, lowercased, mapped to a display
    // of what the name belongs to.
    let mut declared: BTreeMap<String, String> = BTreeMap::new();
    for dataset in &model.datasets {
        declared.insert(lower(&dataset.name), format!("dataset {}", dataset.name));
        for field in &dataset.fields {
            declared
                .entry(lower(&field.name))
                .or_insert_with(|| format!("field {}.{}", dataset.name, field.name));
        }
        for metric in &dataset.metrics {
            declared
                .entry(lower(&metric.name))
                .or_insert_with(|| format!("metric {}.{}", dataset.name, metric.name));
        }
    }
    for metric in &model.metrics {
        declared
            .entry(lower(&metric.name))
            .or_insert_with(|| format!("metric {}", metric.name));
    }
    let bearer_name = |bearer: &str| -> String {
        bearer
            .rsplit([' ', '.'])
            .next()
            .unwrap_or(bearer)
            .to_string()
    };
    let mut claimed: BTreeMap<String, String> = BTreeMap::new();
    for (bearer, term) in &model.synonym_claims {
        let key = lower(term);
        if key == lower(&bearer_name(bearer)) {
            // A bearer claiming its own name as a synonym is
            // redundant, not a conflict.
            continue;
        }
        if let Some(owner) = declared.get(&key) {
            out.push(finding(
                OsiCode::SynonymClaimConflict,
                bearer.clone(),
                format!("synonym {term} names {owner}, a different declared entity"),
            ));
            continue;
        }
        if let Some(first) = claimed.get(&key) {
            if first != bearer {
                out.push(finding(
                    OsiCode::SynonymClaimConflict,
                    bearer.clone(),
                    format!(
                        "synonym {term} is also claimed by {first}; an agent resolving the term cannot tell them apart"
                    ),
                ));
            }
        } else {
            claimed.insert(key, bearer.clone());
        }
    }
}

/// Coverage and verifiability notes for one OSI model. Notes are
/// information, never gate findings.
pub fn osi_notes(model: &OsiModel) -> Vec<Note> {
    let mut notes = Vec::new();
    let dataset_count = model.datasets.len();
    let described = model.datasets.iter().filter(|d| d.has_description).count();
    notes.push(Note {
        item: format!("model {}", model.name),
        text: format!("{described} of {dataset_count} datasets carry a description"),
    });
    let field_count: usize = model.datasets.iter().map(|d| d.fields.len()).sum();
    let fields_described: usize = model
        .datasets
        .iter()
        .flat_map(|d| &d.fields)
        .filter(|f| f.has_description)
        .count();
    notes.push(Note {
        item: format!("model {}", model.name),
        text: format!("{fields_described} of {field_count} fields carry a description"),
    });
    let metric_count: usize = model
        .datasets
        .iter()
        .map(|d| d.metrics.len())
        .sum::<usize>()
        + model.metrics.len();
    let metrics_described: usize = model
        .datasets
        .iter()
        .flat_map(|d| &d.metrics)
        .chain(model.metrics.iter())
        .filter(|m| m.has_description)
        .count();
    notes.push(Note {
        item: format!("model {}", model.name),
        text: format!("{metrics_described} of {metric_count} metrics carry a description"),
    });
    let with_context = model.synonym_claims.len();
    notes.push(Note {
        item: format!("model {}", model.name),
        text: format!("{with_context} synonym claims across all bearers"),
    });
    for dataset in &model.datasets {
        // A unique key restating the primary key or an earlier
        // unique key declares one key twice. The spec calls this
        // redundant rather than invalid and reports it as a
        // warning, so it is a note here.
        let mut key_sets: Vec<Vec<String>> = vec![
            dataset
                .primary_key
                .iter()
                .map(|f| lower(f))
                .collect::<Vec<_>>(),
        ];
        key_sets.iter_mut().for_each(|set| set.sort());
        for key in &dataset.unique_keys {
            let mut normalized: Vec<String> = key.iter().map(|f| lower(f)).collect();
            normalized.sort();
            if key_sets.contains(&normalized) {
                notes.push(Note {
                    item: format!("dataset {}", dataset.name),
                    text: format!(
                        "unique key [{}] restates a key already declared on this dataset",
                        key.join(", ")
                    ),
                });
            } else {
                key_sets.push(normalized);
            }
        }
    }
    notes
}
