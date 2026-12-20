//! The OSI ontology mapping audit: cross-document checks over a
//! mapping trio.
//!
//! The core audit (`osi.rs`) grades one semantic model against its
//! own declarations. The ontology layer adds two more document
//! kinds: an ontology, declaring concepts and the relationships
//! grouped under them, and a mapping document, referencing one
//! ontology and one semantic model and declaring how the model's
//! fields populate the ontology's concepts and relationships. The
//! defects that matter live between the three documents: a mapping
//! can name a concept the ontology never declared, lean on a
//! relationship that does not identify the concept it is asked to
//! identify, hang a link mapping on a relationship grouped under a
//! different concept or at a tree level that mismatches the
//! relationship's arity, point a document reference at a name the
//! referenced document does not carry, or write an expression over
//! datasets and fields the model never declared. Those references
//! are all declared names, unlike the core document's source
//! columns, so every one of them is checkable.
//!
//! The ontology document's own internal consistency (extends
//! chains, identify_by discipline, prefix use) is a separate
//! surface and is not graded here. The deprecated embedded
//! `ontology_mappings` form is not read: mapping documents are the
//! supported form, with parser and converter support upstream.

use std::collections::{BTreeMap, BTreeSet};

use super::osi::OsiModel;
use super::{Json, Note, opt_text_of, text_of};

/// The built-in concept names every ontology implicitly includes.
const BUILT_INS: [&str; 8] = [
    "Any", "Boolean", "Date", "DateTime", "Decimal", "Float", "Integer", "String",
];

/// One relationship declared under an ontology concept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OntoRelationship {
    /// Relationship name as declared.
    pub name: String,
    /// Concept names playing the additional roles, in order. The
    /// first role is always the containing concept, so a
    /// relationship's arity is one plus this list's length.
    pub roles: Vec<String>,
    /// Declared multiplicity, when present.
    pub multiplicity: Option<String>,
}

/// One concept declared in an ontology.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OntoConcept {
    /// Concept name as declared.
    pub name: String,
    /// `EntityType` or `ValueType` as declared.
    pub kind: String,
    /// Supertype names from `extends`.
    pub extends: Vec<String>,
    /// Identifying relationship names from `identify_by`.
    pub identify_by: Vec<String>,
    /// Relationships grouped under this concept.
    pub relationships: Vec<OntoRelationship>,
}

/// An OSI ontology document, reduced to the declarations the
/// mapping audit resolves against.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OntologyModel {
    /// Ontology name as declared.
    pub name: String,
    /// Declared concepts.
    pub concepts: Vec<OntoConcept>,
}

/// One referent mapping: a step that finds objects of a concept
/// through one of its identifying relationships.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferentMapping {
    /// Identifying relationship name, bare or `Concept.name`.
    pub relationship: String,
    /// SQL expression computing the identifying values, when present.
    pub expression: Option<String>,
    /// Nested referent mappings identifying the objects the
    /// relationship points to, when present.
    pub referent_mappings: Vec<ReferentMapping>,
}

/// One object mapping: how objects of a concept are computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectMapping {
    /// Concept the mapping produces, when named.
    pub concept: Option<String>,
    /// SQL expression computing the objects' values, when present.
    pub expression: Option<String>,
    /// Referent mappings identifying the objects, when present.
    pub referent_mappings: Vec<ReferentMapping>,
}

/// One link mapping node: a tree level populating the links of
/// one relationship grouped under the mapped concept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkMapping {
    /// Mapping producing the objects in the tuple's last position.
    pub object_mapping: ObjectMapping,
    /// Relationship whose links this node populates, when named.
    pub relationship: Option<String>,
    /// Child nodes, one tree level deeper.
    pub children: Vec<LinkMapping>,
}

/// One concept mapping: how one concept and its grouped
/// relationships are populated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConceptMapping {
    /// Concept this mapping covers.
    pub concept: String,
    /// Object mappings populating the concept.
    pub object_mappings: Vec<ObjectMapping>,
    /// Link mappings populating the grouped relationships.
    pub link_mappings: Vec<LinkMapping>,
}

/// An OSI mapping document, referencing one ontology and one
/// semantic model.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MappingModel {
    /// Mapping name as declared.
    pub name: String,
    /// The `name` the mapping gives its ontology document.
    pub ontology_ref: String,
    /// Where the mapping says its ontology document resolves from.
    pub ontology_iri: Option<String>,
    /// The `name` the mapping gives its semantic model document.
    pub semantic_model_ref: String,
    /// Where the mapping says its semantic model resolves from.
    pub semantic_model_iri: Option<String>,
    /// Declared concept mappings.
    pub concept_mappings: Vec<ConceptMapping>,
}

/// The closed set of OSI mapping audit finding codes. Labels are
/// stable and retired codes are never reused, as with the other
/// code sets in this workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingCode {
    /// A document reference name differs from the referenced
    /// document's own name.
    DocumentReferenceMismatch,
    /// A concept mapping, or an object mapping's named concept,
    /// names a concept the ontology does not declare.
    DanglingConceptMapping,
    /// A referent mapping names a relationship that does not
    /// identify the concept it is asked to identify, or carries
    /// neither an expression nor referent mappings.
    DanglingReferentRelationship,
    /// A link mapping names a relationship not grouped under the
    /// concept its mapping covers.
    DanglingLinkRelationship,
    /// A link mapping names a relationship whose arity differs
    /// from the mapping's tree level.
    LinkLevelMismatch,
    /// A mapping expression references a dataset the model does
    /// not declare, or a field the dataset does not declare.
    DanglingMappingField,
}

impl MappingCode {
    /// Stable string label for this finding code.
    pub fn label(self) -> &'static str {
        match self {
            MappingCode::DocumentReferenceMismatch => "DOCUMENT_REFERENCE_MISMATCH",
            MappingCode::DanglingConceptMapping => "DANGLING_CONCEPT_MAPPING",
            MappingCode::DanglingReferentRelationship => "DANGLING_REFERENT_RELATIONSHIP",
            MappingCode::DanglingLinkRelationship => "DANGLING_LINK_RELATIONSHIP",
            MappingCode::LinkLevelMismatch => "LINK_LEVEL_MISMATCH",
            MappingCode::DanglingMappingField => "DANGLING_MAPPING_FIELD",
        }
    }
}

/// One finding emitted while auditing a mapping trio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingFinding {
    /// Finding rule code.
    pub code: MappingCode,
    /// Item the finding concerns.
    pub item: String,
    /// Human-readable statement of the defect.
    pub detail: String,
}

/// Read a key that must hold a list when it is present. A present
/// key with the wrong shape is a parse error, never a silent
/// empty list.
fn shape_list<'a>(value: &'a Json, key: &str, where_: &str) -> Result<Option<&'a [Json]>, String> {
    match value.get(key) {
        None => Ok(None),
        Some(v) => match v.as_list() {
            Some(list) => Ok(Some(list)),
            None => Err(format!("{where_}: {key} must be a list")),
        },
    }
}

/// Parse an OSI ontology document in JSON form.
pub fn read_osi_ontology(text: &str) -> Result<OntologyModel, String> {
    let root = super::json::parse(text)?;
    ontology_from(&root)
}

/// Parse an OSI ontology document in YAML form.
pub fn read_osi_ontology_yaml(text: &str) -> Result<OntologyModel, String> {
    let root = super::yaml::parse(text)?;
    ontology_from(&root)
}

/// Parse an OSI mapping document in JSON form.
pub fn read_osi_mapping(text: &str) -> Result<MappingModel, String> {
    let root = super::json::parse(text)?;
    mapping_from(&root)
}

/// Parse an OSI mapping document in YAML form.
pub fn read_osi_mapping_yaml(text: &str) -> Result<MappingModel, String> {
    let root = super::yaml::parse(text)?;
    mapping_from(&root)
}

fn ontology_from(root: &Json) -> Result<OntologyModel, String> {
    let Some(concept_values) = shape_list(root, "concepts", "ontology document")? else {
        return Err("not an OSI ontology document: no concepts list".to_string());
    };
    let mut concepts = Vec::new();
    for value in concept_values {
        let where_ = "ontology concept";
        let mut relationships = Vec::new();
        if let Some(rels) = shape_list(value, "relationships", where_)? {
            for rel in rels {
                let mut roles = Vec::new();
                if let Some(role_values) = shape_list(rel, "roles", "ontology relationship")? {
                    for role in role_values {
                        roles.push(text_of(role, "concept"));
                    }
                }
                relationships.push(OntoRelationship {
                    name: text_of(rel, "name"),
                    roles,
                    multiplicity: opt_text_of(rel, "multiplicity"),
                });
            }
        }
        concepts.push(OntoConcept {
            name: text_of(value, "name"),
            kind: text_of(value, "type"),
            extends: value
                .get("extends")
                .map(|v| v.as_str_list())
                .unwrap_or_default(),
            identify_by: value
                .get("identify_by")
                .map(|v| v.as_str_list())
                .unwrap_or_default(),
            relationships,
        });
    }
    Ok(OntologyModel {
        name: text_of(root, "name"),
        concepts,
    })
}

fn referent_from(value: &Json) -> Result<ReferentMapping, String> {
    let mut referent_mappings = Vec::new();
    if let Some(items) = shape_list(value, "referent_mappings", "referent mapping")? {
        for item in items {
            referent_mappings.push(referent_from(item)?);
        }
    }
    Ok(ReferentMapping {
        relationship: text_of(value, "relationship"),
        expression: opt_text_of(value, "expression"),
        referent_mappings,
    })
}

fn object_from(value: &Json) -> Result<ObjectMapping, String> {
    let mut referent_mappings = Vec::new();
    if let Some(items) = shape_list(value, "referent_mappings", "object mapping")? {
        for item in items {
            referent_mappings.push(referent_from(item)?);
        }
    }
    Ok(ObjectMapping {
        concept: opt_text_of(value, "concept"),
        expression: opt_text_of(value, "expression"),
        referent_mappings,
    })
}

fn link_from(value: &Json) -> Result<LinkMapping, String> {
    let object_mapping = match value.get("object_mapping") {
        Some(inner) => object_from(inner)?,
        None => ObjectMapping {
            concept: None,
            expression: None,
            referent_mappings: Vec::new(),
        },
    };
    let mut children = Vec::new();
    if let Some(items) = shape_list(value, "children", "link mapping")? {
        for item in items {
            children.push(link_from(item)?);
        }
    }
    Ok(LinkMapping {
        object_mapping,
        relationship: opt_text_of(value, "relationship"),
        children,
    })
}

fn mapping_from(root: &Json) -> Result<MappingModel, String> {
    let (Some(ontology_ref), Some(semantic_model_ref), Some(mapping_values)) = (
        root.get("ontology_ref"),
        root.get("semantic_model_ref"),
        shape_list(root, "concept_mappings", "mapping document")?,
    ) else {
        return Err(
            "not an OSI mapping document: needs ontology_ref, semantic_model_ref, and concept_mappings"
                .to_string(),
        );
    };
    let mut concept_mappings = Vec::new();
    for value in mapping_values {
        let mut object_mappings = Vec::new();
        if let Some(items) = shape_list(value, "object_mappings", "concept mapping")? {
            for item in items {
                object_mappings.push(object_from(item)?);
            }
        }
        let mut link_mappings = Vec::new();
        if let Some(items) = shape_list(value, "link_mappings", "concept mapping")? {
            for item in items {
                link_mappings.push(link_from(item)?);
            }
        }
        concept_mappings.push(ConceptMapping {
            concept: text_of(value, "concept"),
            object_mappings,
            link_mappings,
        });
    }
    Ok(MappingModel {
        name: text_of(root, "name"),
        ontology_ref: text_of(ontology_ref, "name"),
        ontology_iri: opt_text_of(ontology_ref, "iri"),
        semantic_model_ref: text_of(semantic_model_ref, "name"),
        semantic_model_iri: opt_text_of(semantic_model_ref, "iri"),
        concept_mappings,
    })
}

/// Whether a name is one of the built-in concepts.
fn is_built_in(name: &str) -> bool {
    BUILT_INS.contains(&name)
}

/// Extract the `DATASET.FIELD` references from a mapping
/// expression. String literals are stripped first, and only an
/// identifier pair joined by a dot counts: bare identifiers are
/// SQL keywords, functions, and ontology-side names the audit
/// does not resolve.
fn expression_refs(expression: &str) -> Vec<(String, String)> {
    let mut stripped = String::with_capacity(expression.len());
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in expression.chars() {
        match quote {
            Some(q) => {
                if q == '\'' && escaped {
                    escaped = false;
                } else if q == '\'' && ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '\'' | '"' => quote = Some(ch),
                _ => stripped.push(ch),
            },
        }
    }
    let chars: Vec<char> = stripped.chars().collect();
    let mut refs = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !(chars[i].is_ascii_alphabetic() || chars[i] == '_') {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
            i += 1;
        }
        let first: String = chars[start..i].iter().collect();
        if i < chars.len() && chars[i] == '.' {
            let mut j = i + 1;
            if j < chars.len() && (chars[j].is_ascii_alphabetic() || chars[j] == '_') {
                let field_start = j;
                while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                let field: String = chars[field_start..j].iter().collect();
                refs.push((first, field));
                i = j;
                continue;
            }
        }
    }
    refs
}

/// Audit one mapping trio: the mapping document against the
/// ontology and the semantic model it references. Findings are
/// sorted by code label, item, and detail, as with the other
/// audits in this crate.
pub fn audit_osi_mapping(
    mapping: &MappingModel,
    ontology: &OntologyModel,
    model: &OsiModel,
) -> Vec<MappingFinding> {
    let mut findings: Vec<MappingFinding> = Vec::new();
    let concepts: BTreeMap<&str, &OntoConcept> = ontology
        .concepts
        .iter()
        .map(|c| (c.name.as_str(), c))
        .collect();
    let datasets: BTreeMap<&str, &super::osi::OsiDataset> = model
        .datasets
        .iter()
        .map(|d| (d.name.as_str(), d))
        .collect();
    let item = format!("mapping {}", mapping.name);

    if mapping.ontology_ref != ontology.name {
        findings.push(MappingFinding {
            code: MappingCode::DocumentReferenceMismatch,
            item: item.clone(),
            detail: format!(
                "ontology_ref names {:?} but the ontology document's own name is {:?}",
                mapping.ontology_ref, ontology.name
            ),
        });
    }
    if mapping.semantic_model_ref != model.name {
        findings.push(MappingFinding {
            code: MappingCode::DocumentReferenceMismatch,
            item: item.clone(),
            detail: format!(
                "semantic_model_ref names {:?} but the semantic model's own name is {:?}",
                mapping.semantic_model_ref, model.name
            ),
        });
    }

    for concept_mapping in &mapping.concept_mappings {
        let cm_item = format!("concept mapping {}", concept_mapping.concept);
        let Some(target) = concepts.get(concept_mapping.concept.as_str()) else {
            findings.push(MappingFinding {
                code: MappingCode::DanglingConceptMapping,
                item: cm_item.clone(),
                detail: format!(
                    "the ontology declares no concept named {}",
                    concept_mapping.concept
                ),
            });
            continue;
        };
        for object_mapping in &concept_mapping.object_mappings {
            check_object_mapping(
                object_mapping,
                target,
                &concepts,
                &datasets,
                &cm_item,
                &mut findings,
            );
        }
        for link_mapping in &concept_mapping.link_mappings {
            check_link_mapping(
                link_mapping,
                target,
                1,
                &concepts,
                &datasets,
                &cm_item,
                &mut findings,
            );
        }
    }

    findings.sort_by(|a, b| {
        a.code
            .label()
            .cmp(b.code.label())
            .then(a.item.cmp(&b.item))
            .then(a.detail.cmp(&b.detail))
    });
    findings
}

/// Check one expression's dataset and field references.
fn check_expression(
    expression: &str,
    datasets: &BTreeMap<&str, &super::osi::OsiDataset>,
    item: &str,
    findings: &mut Vec<MappingFinding>,
) {
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for (dataset, field) in expression_refs(expression) {
        if !seen.insert((dataset.clone(), field.clone())) {
            continue;
        }
        match datasets.get(dataset.as_str()) {
            None => findings.push(MappingFinding {
                code: MappingCode::DanglingMappingField,
                item: item.to_string(),
                detail: format!(
                    "expression {expression:?} references dataset {dataset}, which the semantic model does not declare"
                ),
            }),
            Some(ds) => {
                if !ds.fields.iter().any(|f| f.name == field) {
                    findings.push(MappingFinding {
                        code: MappingCode::DanglingMappingField,
                        item: item.to_string(),
                        detail: format!(
                            "expression {expression:?} references {dataset}.{field}, but dataset {dataset} declares no field named {field}"
                        ),
                    });
                }
            }
        }
    }
}

/// Whether `name` is `target` itself or one of its supertype
/// ancestors through `extends`.
fn in_supertype_chain(
    target: &OntoConcept,
    name: &str,
    concepts: &BTreeMap<&str, &OntoConcept>,
) -> bool {
    let mut queue: Vec<&OntoConcept> = vec![target];
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut head = 0;
    while head < queue.len() {
        let current = queue[head];
        head += 1;
        if !seen.insert(current.name.as_str()) {
            continue;
        }
        if current.name == name {
            return true;
        }
        for parent_name in &current.extends {
            if let Some(parent) = concepts.get(parent_name.as_str()) {
                queue.push(parent);
            }
        }
    }
    false
}

/// The concept in `target`'s supertype chain (the target first,
/// then its `extends` ancestors in declared order) that declares
/// a relationship named `rel_name`, if any. Identifying
/// relationships are commonly declared on a supertype and named
/// through it: the SAP example identifies a Customer through
/// BusinessPartner.nr, with nr declared on BusinessPartner and
/// listed in Customer's own identify_by.
fn declaring_concept<'a>(
    target: &'a OntoConcept,
    rel_name: &str,
    concepts: &BTreeMap<&str, &'a OntoConcept>,
) -> Option<&'a OntoConcept> {
    let mut queue: Vec<&OntoConcept> = vec![target];
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut head = 0;
    while head < queue.len() {
        let current = queue[head];
        head += 1;
        if !seen.insert(current.name.as_str()) {
            continue;
        }
        if current.relationships.iter().any(|r| r.name == rel_name) {
            return Some(current);
        }
        for parent_name in &current.extends {
            if let Some(parent) = concepts.get(parent_name.as_str()) {
                queue.push(parent);
            }
        }
    }
    None
}

/// Check one referent mapping step against the concept it is
/// asked to identify, then walk its nested steps. `target` is the
/// concept whose identifying relationships the step may name.
fn check_referent_mapping(
    referent: &ReferentMapping,
    target: &OntoConcept,
    concepts: &BTreeMap<&str, &OntoConcept>,
    datasets: &BTreeMap<&str, &super::osi::OsiDataset>,
    item: &str,
    findings: &mut Vec<MappingFinding>,
) {
    if referent.expression.is_none() && referent.referent_mappings.is_empty() {
        findings.push(MappingFinding {
            code: MappingCode::DanglingReferentRelationship,
            item: item.to_string(),
            detail: format!(
                "referent mapping for relationship {:?} carries neither an expression nor referent mappings",
                referent.relationship
            ),
        });
        return;
    }
    if let Some(expression) = &referent.expression {
        check_expression(expression, datasets, item, findings);
    }
    let (prefix, rel_name) = match referent.relationship.split_once('.') {
        Some((p, r)) => (Some(p), r),
        None => (None, referent.relationship.as_str()),
    };
    if !target.identify_by.iter().any(|n| n == rel_name) {
        findings.push(MappingFinding {
            code: MappingCode::DanglingReferentRelationship,
            item: item.to_string(),
            detail: format!(
                "referent mapping names relationship {:?}, which is not one of {}'s identifying relationships ({})",
                rel_name,
                target.name,
                target.identify_by.join(", ")
            ),
        });
        return;
    }
    if let Some(p) = prefix {
        let declares = concepts
            .get(p)
            .is_some_and(|c| c.relationships.iter().any(|r| r.name == rel_name));
        if !in_supertype_chain(target, p, concepts) || !declares {
            findings.push(MappingFinding {
                code: MappingCode::DanglingReferentRelationship,
                item: item.to_string(),
                detail: format!(
                    "referent mapping names {p}.{rel_name}, but {p} is not {} or one of its supertypes declaring that relationship",
                    target.name
                ),
            });
            return;
        }
    }
    if referent.referent_mappings.is_empty() {
        return;
    }
    let Some(declaring) = declaring_concept(target, rel_name, concepts) else {
        findings.push(MappingFinding {
            code: MappingCode::DanglingReferentRelationship,
            item: item.to_string(),
            detail: format!(
                "referent mapping nests under relationship {:?}, which {} lists in identify_by but neither it nor its supertypes declare, so the concept it identifies cannot be determined",
                rel_name, target.name
            ),
        });
        return;
    };
    let relationship = declaring
        .relationships
        .iter()
        .find(|r| r.name == rel_name)
        .expect("declaring_concept only returns a declaring concept");
    let Some(next_name) = relationship.roles.last() else {
        findings.push(MappingFinding {
            code: MappingCode::DanglingReferentRelationship,
            item: item.to_string(),
            detail: format!(
                "referent mapping nests under the unary relationship {}.{}, which identifies no further concept",
                target.name, rel_name
            ),
        });
        return;
    };
    match concepts.get(next_name.as_str()) {
        Some(next) => {
            for nested in &referent.referent_mappings {
                check_referent_mapping(nested, next, concepts, datasets, item, findings);
            }
        }
        None => {
            for nested in &referent.referent_mappings {
                findings.push(MappingFinding {
                    code: MappingCode::DanglingReferentRelationship,
                    item: item.to_string(),
                    detail: format!(
                        "referent mapping names relationship {:?}, but the concept it would identify ({}) is not declared in the ontology, so it cannot be checked",
                        nested.relationship, next_name
                    ),
                });
            }
        }
    }
}

/// Check the expressions inside a referent tree without
/// resolving its relationships, for a tree whose identifying
/// concept cannot be resolved.
fn check_referent_expressions(
    referent: &ReferentMapping,
    datasets: &BTreeMap<&str, &super::osi::OsiDataset>,
    item: &str,
    findings: &mut Vec<MappingFinding>,
) {
    if let Some(expression) = &referent.expression {
        check_expression(expression, datasets, item, findings);
    }
    for nested in &referent.referent_mappings {
        check_referent_expressions(nested, datasets, item, findings);
    }
}

/// Check one object mapping: its named concept, its expression,
/// and its referent steps. The steps identify the object
/// mapping's own named concept when it declares one, and the
/// enclosing concept (`target`) otherwise: a link node producing
/// City objects identifies them through City's identifying
/// relationships, not through the mapped concept's.
fn check_object_mapping(
    object_mapping: &ObjectMapping,
    target: &OntoConcept,
    concepts: &BTreeMap<&str, &OntoConcept>,
    datasets: &BTreeMap<&str, &super::osi::OsiDataset>,
    item: &str,
    findings: &mut Vec<MappingFinding>,
) {
    let mut effective = target;
    let mut resolvable = true;
    if let Some(concept) = &object_mapping.concept {
        match concepts.get(concept.as_str()) {
            Some(declared) => effective = declared,
            None => {
                resolvable = false;
                if !is_built_in(concept) {
                    findings.push(MappingFinding {
                        code: MappingCode::DanglingConceptMapping,
                        item: item.to_string(),
                        detail: format!(
                            "object mapping names concept {concept}, which the ontology does not declare"
                        ),
                    });
                }
            }
        }
    }
    if let Some(expression) = &object_mapping.expression {
        check_expression(expression, datasets, item, findings);
    }
    for referent in &object_mapping.referent_mappings {
        if resolvable {
            check_referent_mapping(referent, effective, concepts, datasets, item, findings);
        } else {
            check_referent_expressions(referent, datasets, item, findings);
        }
    }
}

/// Check one link mapping node at tree level `level` (the root
/// nodes of a concept mapping are level 1) and its children.
fn check_link_mapping(
    link_mapping: &LinkMapping,
    target: &OntoConcept,
    level: usize,
    concepts: &BTreeMap<&str, &OntoConcept>,
    datasets: &BTreeMap<&str, &super::osi::OsiDataset>,
    item: &str,
    findings: &mut Vec<MappingFinding>,
) {
    check_object_mapping(
        &link_mapping.object_mapping,
        target,
        concepts,
        datasets,
        item,
        findings,
    );
    if let Some(named) = &link_mapping.relationship {
        let (prefix, rel_name) = match named.split_once('.') {
            Some((p, r)) => (Some(p), r),
            None => (None, named.as_str()),
        };
        let resolved = match prefix {
            Some(p) if p != target.name => None,
            _ => target.relationships.iter().find(|r| r.name == rel_name),
        };
        match resolved {
            None => findings.push(MappingFinding {
                code: MappingCode::DanglingLinkRelationship,
                item: item.to_string(),
                detail: format!(
                    "link mapping names relationship {named:?}, which is not grouped under {}",
                    target.name
                ),
            }),
            Some(relationship) => {
                let arity = 1 + relationship.roles.len();
                if arity != level {
                    findings.push(MappingFinding {
                        code: MappingCode::LinkLevelMismatch,
                        item: item.to_string(),
                        detail: format!(
                            "link mapping at level {level} names relationship {}.{}, whose arity is {arity}",
                            target.name, rel_name
                        ),
                    });
                }
            }
        }
    }
    for child in &link_mapping.children {
        check_link_mapping(child, target, level + 1, concepts, datasets, item, findings);
    }
}

/// The total number of mapping expressions a trio carries, for
/// report counts.
pub fn mapping_expression_count(mapping: &MappingModel) -> usize {
    fn count_object(object_mapping: &ObjectMapping) -> usize {
        let mut n = usize::from(object_mapping.expression.is_some());
        for referent in &object_mapping.referent_mappings {
            n += count_referent(referent);
        }
        n
    }
    fn count_referent(referent: &ReferentMapping) -> usize {
        let mut n = usize::from(referent.expression.is_some());
        for nested in &referent.referent_mappings {
            n += count_referent(nested);
        }
        n
    }
    fn count_link(link_mapping: &LinkMapping) -> usize {
        let mut n = count_object(&link_mapping.object_mapping);
        for child in &link_mapping.children {
            n += count_link(child);
        }
        n
    }
    let mut total = 0;
    for concept_mapping in &mapping.concept_mappings {
        for object_mapping in &concept_mapping.object_mappings {
            total += count_object(object_mapping);
        }
        for link_mapping in &concept_mapping.link_mappings {
            total += count_link(link_mapping);
        }
    }
    total
}

/// Coverage notes for a mapping trio: concepts no concept mapping
/// covers, and datasets no mapping expression references.
pub fn mapping_notes(
    mapping: &MappingModel,
    ontology: &OntologyModel,
    model: &OsiModel,
) -> Vec<Note> {
    let mut notes = Vec::new();
    let mapped: BTreeSet<&str> = mapping
        .concept_mappings
        .iter()
        .map(|c| c.concept.as_str())
        .collect();
    let unmapped: Vec<&str> = ontology
        .concepts
        .iter()
        .map(|c| c.name.as_str())
        .filter(|name| !mapped.contains(name))
        .collect();
    if !unmapped.is_empty() {
        notes.push(Note {
            item: format!("ontology {}", ontology.name),
            text: format!(
                "{} of {} concepts have no concept mapping: {}",
                unmapped.len(),
                ontology.concepts.len(),
                unmapped.join(", ")
            ),
        });
    }
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    fn collect_object(object_mapping: &ObjectMapping, referenced: &mut BTreeSet<String>) {
        if let Some(expression) = &object_mapping.expression {
            for (dataset, _) in expression_refs(expression) {
                referenced.insert(dataset);
            }
        }
        for referent in &object_mapping.referent_mappings {
            collect_referent(referent, referenced);
        }
    }
    fn collect_referent(referent: &ReferentMapping, referenced: &mut BTreeSet<String>) {
        if let Some(expression) = &referent.expression {
            for (dataset, _) in expression_refs(expression) {
                referenced.insert(dataset);
            }
        }
        for nested in &referent.referent_mappings {
            collect_referent(nested, referenced);
        }
    }
    fn collect_link(link_mapping: &LinkMapping, referenced: &mut BTreeSet<String>) {
        collect_object(&link_mapping.object_mapping, referenced);
        for child in &link_mapping.children {
            collect_link(child, referenced);
        }
    }
    for concept_mapping in &mapping.concept_mappings {
        for object_mapping in &concept_mapping.object_mappings {
            collect_object(object_mapping, &mut referenced);
        }
        for link_mapping in &concept_mapping.link_mappings {
            collect_link(link_mapping, &mut referenced);
        }
    }
    let unreferenced: Vec<&str> = model
        .datasets
        .iter()
        .map(|d| d.name.as_str())
        .filter(|name| !referenced.contains(*name))
        .collect();
    if !unreferenced.is_empty() {
        notes.push(Note {
            item: format!("model {}", model.name),
            text: format!(
                "datasets no mapping expression references: {}",
                unreferenced.join(", ")
            ),
        });
    }
    notes
}
