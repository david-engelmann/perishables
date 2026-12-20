//! The OSI ontology audit: internal checks over one ontology
//! document.
//!
//! The mapping audit (`osi_mapping.rs`) grades the references
//! between a mapping document, an ontology, and a semantic
//! model. This surface grades the ontology document on its
//! own declarations: the supertype chains it builds, the type
//! discipline the specification states for them, the
//! identifying relationships it names, the concepts its
//! relationship roles name, the namespace prefixes its IRIs
//! abbreviate through, the lists the specification says are
//! listed once, and the arity a OneToOne multiplicity
//! implies. Every name these checks resolve is declared in
//! the document itself or is one of the built-in concepts
//! every ontology implicitly includes, so every check is
//! decidable from the document alone.
//!
//! Expressions inside the ontology (requires and derived_by
//! entries) are not graded: as with the core document's field
//! expressions, the names they use are not declared in a form
//! this audit can resolve. Their list discipline (non-empty,
//! listed once) is graded, because that is a property of the
//! document, not of the expressions' contents.

use std::collections::{BTreeMap, BTreeSet};

use super::{Json, Note, opt_text_of, text_of};

/// The built-in concept names every ontology implicitly includes.
const BUILT_INS: [&str; 8] = [
    "Any", "Boolean", "Date", "DateTime", "Decimal", "Float", "Integer", "String",
];

/// The built-in value types. `Any` is the universal supertype
/// and is not a value type.
const BUILT_IN_VALUE_TYPES: [&str; 7] = [
    "Boolean", "Date", "DateTime", "Decimal", "Float", "Integer", "String",
];

/// One relationship declared under an ontology concept, with
/// every field the internal checks read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OntologyRelationship {
    /// Relationship name as declared.
    pub name: String,
    /// Declared multiplicity, when present.
    pub multiplicity: Option<String>,
    /// Concept names playing the additional roles, in order.
    /// The first role is always the containing concept.
    pub roles: Vec<String>,
    /// Derivation expressions from `derived_by`.
    pub derived_by: Vec<String>,
    /// Constraint expressions from `requires`.
    pub requires: Vec<String>,
    /// Verbalization patterns from `verbalizes`.
    pub verbalizes: Vec<String>,
    /// Global identifier from `iri`, when present.
    pub iri: Option<String>,
}

/// One concept declared in an ontology document, with every
/// field the internal checks read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OntologyConcept {
    /// Concept name as declared.
    pub name: String,
    /// `EntityType` or `ValueType` as declared.
    pub kind: String,
    /// Supertype names from `extends`.
    pub extends: Vec<String>,
    /// Identifying relationship names from `identify_by`.
    pub identify_by: Vec<String>,
    /// Derivation expressions from `derived_by`.
    pub derived_by: Vec<String>,
    /// Constraint expressions from `requires`.
    pub requires: Vec<String>,
    /// Global identifier from `iri`, when present.
    pub iri: Option<String>,
    /// Relationships grouped under this concept.
    pub relationships: Vec<OntologyRelationship>,
}

/// An OSI ontology document in full, as the internal checks
/// read it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OntologyDocument {
    /// Ontology name as declared.
    pub name: String,
    /// Namespace prefixes from `prefixes`, in declaration order.
    pub prefixes: Vec<(String, String)>,
    /// Constraint expressions from the ontology-level `requires`.
    pub requires: Vec<String>,
    /// Declared concepts.
    pub concepts: Vec<OntologyConcept>,
}

/// Read a value that must be a list when present. Returns
/// `Ok(None)` when the key is absent and an error when it is
/// present with the wrong shape, so a malformed list is never
/// read as an empty one.
fn shape_list<'a>(value: &'a Json, key: &str, where_: &str) -> Result<Option<&'a [Json]>, String> {
    match value.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::List(items)) => Ok(Some(items)),
        Some(_) => Err(format!("{where_} {key} must be a list")),
    }
}

/// Read a list of strings. An absent key reads as an empty
/// list; a present item that is not a string is a parse error.
fn string_list(value: &Json, key: &str, where_: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    if let Some(items) = shape_list(value, key, where_)? {
        for item in items {
            match item.as_str() {
                Some(text) => out.push(text.to_string()),
                None => return Err(format!("{where_} {key} entries must be strings")),
            }
        }
    }
    Ok(out)
}

fn relationship_from(value: &Json) -> Result<OntologyRelationship, String> {
    let mut roles = Vec::new();
    if let Some(items) = shape_list(value, "roles", "relationship")? {
        for item in items {
            roles.push(text_of(item, "concept"));
        }
    }
    Ok(OntologyRelationship {
        name: text_of(value, "name"),
        multiplicity: opt_text_of(value, "multiplicity"),
        roles,
        derived_by: string_list(value, "derived_by", "relationship")?,
        requires: string_list(value, "requires", "relationship")?,
        verbalizes: string_list(value, "verbalizes", "relationship")?,
        iri: opt_text_of(value, "iri"),
    })
}

fn concept_from(value: &Json) -> Result<OntologyConcept, String> {
    let mut relationships = Vec::new();
    if let Some(items) = shape_list(value, "relationships", "concept")? {
        for item in items {
            relationships.push(relationship_from(item)?);
        }
    }
    Ok(OntologyConcept {
        name: text_of(value, "name"),
        kind: text_of(value, "type"),
        extends: string_list(value, "extends", "concept")?,
        identify_by: string_list(value, "identify_by", "concept")?,
        derived_by: string_list(value, "derived_by", "concept")?,
        requires: string_list(value, "requires", "concept")?,
        iri: opt_text_of(value, "iri"),
        relationships,
    })
}

fn ontology_document_from(root: &Json) -> Result<OntologyDocument, String> {
    let Some(concept_values) = shape_list(root, "concepts", "ontology document")? else {
        return Err("not an OSI ontology document: no concepts list".to_string());
    };
    let mut prefixes = Vec::new();
    if let Some(map) = root.get("prefixes") {
        match map {
            Json::Map(entries) => {
                for (prefix, iri) in entries {
                    match iri.as_str() {
                        Some(text) => prefixes.push((prefix.clone(), text.to_string())),
                        None => {
                            return Err(format!(
                                "ontology document prefixes entry {prefix} must be a string"
                            ));
                        }
                    }
                }
            }
            Json::Null => {}
            _ => return Err("ontology document prefixes must be an object".to_string()),
        }
    }
    let mut concepts = Vec::new();
    for value in concept_values {
        concepts.push(concept_from(value)?);
    }
    Ok(OntologyDocument {
        name: text_of(root, "name"),
        prefixes,
        requires: string_list(root, "requires", "ontology document")?,
        concepts,
    })
}

/// Parse an ontology document from JSON text.
pub fn read_osi_ontology_document(text: &str) -> Result<OntologyDocument, String> {
    ontology_document_from(&super::json::parse(text)?)
}

/// Parse an ontology document from YAML text.
pub fn read_osi_ontology_document_yaml(text: &str) -> Result<OntologyDocument, String> {
    ontology_document_from(&super::yaml::parse(text)?)
}

/// Finding codes for the ontology audit. The set is closed:
/// new codes are a deliberate vocabulary change, documented
/// in docs/CLAIMS.md, never a patch-level addition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OntologyCode {
    /// An extends entry names neither a declared concept nor
    /// a built-in.
    DanglingExtends,
    /// A concept reaches itself through its extends chain.
    ExtendsCycle,
    /// An entity type extends a value type, or a value type
    /// extends an entity type.
    ExtendsTypeMismatch,
    /// A value type has no extends path to a built-in value
    /// type.
    ValueTypeWithoutBuiltinRoot,
    /// An identify_by entry names a relationship neither the
    /// concept nor its supertypes declare.
    DanglingIdentifyBy,
    /// A relationship role names neither a declared concept
    /// nor a built-in.
    DanglingRoleConcept,
    /// An IRI is a QName whose prefix the ontology does not
    /// declare.
    UndeclaredPrefix,
    /// A list the specification marks as listed once repeats
    /// an entry.
    RepeatedEntry,
    /// A OneToOne relationship is not binary.
    NonBinaryOneToOne,
}

impl OntologyCode {
    /// The stable machine-readable label for this code.
    pub fn label(self) -> &'static str {
        match self {
            OntologyCode::DanglingExtends => "DANGLING_EXTENDS",
            OntologyCode::ExtendsCycle => "EXTENDS_CYCLE",
            OntologyCode::ExtendsTypeMismatch => "EXTENDS_TYPE_MISMATCH",
            OntologyCode::ValueTypeWithoutBuiltinRoot => "VALUE_TYPE_WITHOUT_BUILTIN_ROOT",
            OntologyCode::DanglingIdentifyBy => "DANGLING_IDENTIFY_BY",
            OntologyCode::DanglingRoleConcept => "DANGLING_ROLE_CONCEPT",
            OntologyCode::UndeclaredPrefix => "UNDECLARED_PREFIX",
            OntologyCode::RepeatedEntry => "REPEATED_ENTRY",
            OntologyCode::NonBinaryOneToOne => "NON_BINARY_ONE_TO_ONE",
        }
    }
}

/// One finding from [`audit_osi_ontology`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OntologyFinding {
    /// Which rule produced the finding.
    pub code: OntologyCode,
    /// The concept or relationship the finding is about.
    pub item: String,
    /// Human-readable detail.
    pub detail: String,
}

fn is_built_in(name: &str) -> bool {
    BUILT_INS.contains(&name)
}

fn is_built_in_value_type(name: &str) -> bool {
    BUILT_IN_VALUE_TYPES.contains(&name)
}

/// The declared supertypes of a concept, following extends
/// edges through declared concepts only. Built-in names and
/// dangling names are not returned: they declare nothing.
fn supertype_chain<'a>(
    concept: &'a OntologyConcept,
    concepts: &BTreeMap<&'a str, &'a OntologyConcept>,
) -> Vec<&'a OntologyConcept> {
    let mut chain = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut queue: Vec<&str> = concept.extends.iter().map(String::as_str).collect();
    while let Some(name) = queue.pop() {
        if !seen.insert(name) {
            continue;
        }
        if let Some(declared) = concepts.get(name) {
            chain.push(*declared);
            queue.extend(declared.extends.iter().map(String::as_str));
        }
    }
    chain
}

/// Whether a concept reaches itself through its extends
/// chain, which makes it a member of an extends cycle.
fn reaches_itself(concept: &OntologyConcept, concepts: &BTreeMap<&str, &OntologyConcept>) -> bool {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut queue: Vec<&str> = concept.extends.iter().map(String::as_str).collect();
    while let Some(name) = queue.pop() {
        if name == concept.name {
            return true;
        }
        if !seen.insert(name) {
            continue;
        }
        if let Some(declared) = concepts.get(name) {
            queue.extend(declared.extends.iter().map(String::as_str));
        }
    }
    false
}

/// Whether a value type reaches a built-in value type
/// through its extends chain.
fn reaches_builtin_value_root(
    concept: &OntologyConcept,
    concepts: &BTreeMap<&str, &OntologyConcept>,
) -> bool {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut queue: Vec<&str> = concept.extends.iter().map(String::as_str).collect();
    while let Some(name) = queue.pop() {
        if is_built_in_value_type(name) {
            return true;
        }
        if !seen.insert(name) {
            continue;
        }
        if let Some(declared) = concepts.get(name) {
            queue.extend(declared.extends.iter().map(String::as_str));
        }
    }
    false
}

/// The prefix of an IRI written as a QName, when it is one.
/// A QName is a prefix token, a colon, and a local part with
/// no slash: a full IRI's remainder always carries the
/// slashes of its scheme-specific part, so it never reads as
/// a QName.
fn qname_prefix(iri: &str) -> Option<&str> {
    let (prefix, local) = iri.split_once(':')?;
    if local.contains('/') || local.is_empty() {
        return None;
    }
    let mut chars = prefix.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return None,
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) {
        return None;
    }
    Some(prefix)
}

fn check_repeats(
    entries: &[String],
    item: &str,
    list_name: &str,
    findings: &mut Vec<OntologyFinding>,
) {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut reported: BTreeSet<&str> = BTreeSet::new();
    for entry in entries {
        if !seen.insert(entry.as_str()) && reported.insert(entry.as_str()) {
            findings.push(OntologyFinding {
                code: OntologyCode::RepeatedEntry,
                item: item.to_string(),
                detail: format!(
                    "{list_name} lists {entry:?} more than once, and the specification marks the list as listed once"
                ),
            });
        }
    }
}

fn check_iri(
    iri: &str,
    item: &str,
    prefixes: &BTreeSet<&str>,
    findings: &mut Vec<OntologyFinding>,
) {
    if let Some(prefix) = qname_prefix(iri)
        && !prefixes.contains(prefix)
    {
        findings.push(OntologyFinding {
            code: OntologyCode::UndeclaredPrefix,
            item: item.to_string(),
            detail: format!(
                "iri {iri:?} abbreviates through the prefix {prefix:?}, which the ontology's prefixes do not declare"
            ),
        });
    }
}

/// Audit one ontology document's internal consistency.
/// Findings are sorted by code label, item, and detail, as
/// with the other audits in this crate.
pub fn audit_osi_ontology(document: &OntologyDocument) -> Vec<OntologyFinding> {
    let mut findings: Vec<OntologyFinding> = Vec::new();
    let concepts: BTreeMap<&str, &OntologyConcept> = document
        .concepts
        .iter()
        .map(|c| (c.name.as_str(), c))
        .collect();
    let prefixes: BTreeSet<&str> = document
        .prefixes
        .iter()
        .map(|(prefix, _)| prefix.as_str())
        .collect();
    let ontology_item = format!("ontology {}", document.name);

    check_repeats(
        &document.requires,
        &ontology_item,
        "requires",
        &mut findings,
    );

    for concept in &document.concepts {
        let item = format!("concept {}", concept.name);
        check_repeats(&concept.extends, &item, "extends", &mut findings);
        check_repeats(&concept.identify_by, &item, "identify_by", &mut findings);
        check_repeats(&concept.derived_by, &item, "derived_by", &mut findings);
        check_repeats(&concept.requires, &item, "requires", &mut findings);
        if let Some(iri) = &concept.iri {
            check_iri(iri, &item, &prefixes, &mut findings);
        }

        for target_name in &concept.extends {
            let target_kind: Option<&str> = if is_built_in(target_name) {
                Some(if is_built_in_value_type(target_name) {
                    "ValueType"
                } else {
                    "Any"
                })
            } else {
                concepts.get(target_name.as_str()).map(|c| c.kind.as_str())
            };
            match target_kind {
                None => findings.push(OntologyFinding {
                    code: OntologyCode::DanglingExtends,
                    item: item.clone(),
                    detail: format!(
                        "extends names {target_name:?}, which is neither a declared concept nor a built-in"
                    ),
                }),
                Some(kind) => {
                    let mismatch = (concept.kind == "EntityType" && kind == "ValueType")
                        || (concept.kind == "ValueType" && kind == "EntityType");
                    if mismatch {
                        findings.push(OntologyFinding {
                            code: OntologyCode::ExtendsTypeMismatch,
                            item: item.clone(),
                            detail: format!(
                                "{} {} extends {} {}, across the entity and value type divide",
                                concept.kind, concept.name, kind, target_name
                            ),
                        });
                    }
                }
            }
        }

        if reaches_itself(concept, &concepts) {
            findings.push(OntologyFinding {
                code: OntologyCode::ExtendsCycle,
                item: item.clone(),
                detail: format!(
                    "{} reaches itself through its extends chain, so its supertype chain never grounds out",
                    concept.name
                ),
            });
        }

        if concept.kind == "ValueType" && !reaches_builtin_value_root(concept, &concepts) {
            findings.push(OntologyFinding {
                code: OntologyCode::ValueTypeWithoutBuiltinRoot,
                item: item.clone(),
                detail: format!(
                    "value type {} has no extends path to a built-in value type, which the specification requires of every value type",
                    concept.name
                ),
            });
        }

        let mut chain_relationships: BTreeSet<&str> = BTreeSet::new();
        for rel in &concept.relationships {
            chain_relationships.insert(rel.name.as_str());
        }
        for ancestor in supertype_chain(concept, &concepts) {
            for rel in &ancestor.relationships {
                chain_relationships.insert(rel.name.as_str());
            }
        }
        for name in &concept.identify_by {
            if !chain_relationships.contains(name.as_str()) {
                findings.push(OntologyFinding {
                    code: OntologyCode::DanglingIdentifyBy,
                    item: item.clone(),
                    detail: format!(
                        "identify_by names relationship {name:?}, which neither {} nor its supertypes declare",
                        concept.name
                    ),
                });
            }
        }

        for rel in &concept.relationships {
            let rel_item = format!("relationship {}.{}", concept.name, rel.name);
            check_repeats(&rel.derived_by, &rel_item, "derived_by", &mut findings);
            check_repeats(&rel.requires, &rel_item, "requires", &mut findings);
            check_repeats(&rel.verbalizes, &rel_item, "verbalizes", &mut findings);
            if let Some(iri) = &rel.iri {
                check_iri(iri, &rel_item, &prefixes, &mut findings);
            }
            for role_concept in &rel.roles {
                if !concepts.contains_key(role_concept.as_str()) && !is_built_in(role_concept) {
                    findings.push(OntologyFinding {
                        code: OntologyCode::DanglingRoleConcept,
                        item: rel_item.clone(),
                        detail: format!(
                            "a role names concept {role_concept:?}, which is neither a declared concept nor a built-in"
                        ),
                    });
                }
            }
            if rel.multiplicity.as_deref() == Some("OneToOne") && rel.roles.len() != 1 {
                findings.push(OntologyFinding {
                    code: OntologyCode::NonBinaryOneToOne,
                    item: rel_item.clone(),
                    detail: format!(
                        "multiplicity OneToOne constrains a binary relationship, but {}.{} has {} additional role(s), making it {}-ary",
                        concept.name,
                        rel.name,
                        rel.roles.len(),
                        rel.roles.len() + 1
                    ),
                });
            }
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

/// Coverage notes for an ontology document: the counts the
/// audit read, and the entity types that declare no
/// identifying relationship.
pub fn ontology_notes(document: &OntologyDocument) -> Vec<Note> {
    let relationships: usize = document
        .concepts
        .iter()
        .map(|c| c.relationships.len())
        .sum();
    let entity_types = document
        .concepts
        .iter()
        .filter(|c| c.kind == "EntityType")
        .count();
    let value_types = document
        .concepts
        .iter()
        .filter(|c| c.kind == "ValueType")
        .count();
    let mut notes = vec![Note {
        item: format!("ontology {}", document.name),
        text: format!(
            "concepts={} entity_types={} value_types={} relationships={} prefixes={}",
            document.concepts.len(),
            entity_types,
            value_types,
            relationships,
            document.prefixes.len()
        ),
    }];
    let unidentified: Vec<&str> = document
        .concepts
        .iter()
        .filter(|c| c.kind == "EntityType" && c.identify_by.is_empty())
        .map(|c| c.name.as_str())
        .collect();
    if !unidentified.is_empty() {
        notes.push(Note {
            item: format!("ontology {}", document.name),
            text: format!(
                "entity types declaring no identify_by: {}",
                unidentified.join(", ")
            ),
        });
    }
    notes
}
