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

use super::{Json, Note, opt_text_of, shape_list, text_of};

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
    /// An expression list carries an empty entry, which the
    /// specification forbids alongside repetition.
    EmptyEntry,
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
            OntologyCode::EmptyEntry => "EMPTY_ENTRY",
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

/// Reachability facts over the declared extends graph,
/// computed once for the whole audit. The graph's nodes are
/// the declared concept names, which is how the audit's name
/// map resolves duplicates, so facts are per name. Strongly
/// connected components are condensed to a DAG first, so
/// cycle membership, built-in root reachability, and
/// supertype reachability are each a single pass instead of
/// one walk per concept: a chain shaped ontology costs near
/// linear time rather than quadratic.
struct ExtendsFacts {
    /// Node index per concept name.
    index: BTreeMap<String, usize>,
    /// Whether the node sits on an extends cycle.
    on_cycle: Vec<bool>,
    /// Whether some extends path from the node reaches a
    /// built-in value type.
    reaches_value_root: Vec<bool>,
    /// The component each node belongs to.
    comp_of: Vec<usize>,
    /// Per component, the bitset of components reachable
    /// through extends, the component itself included.
    comp_reach: Vec<Vec<u64>>,
    /// Per relationship name, the bitset of components whose
    /// concepts declare a relationship of that name.
    rel_declaring: BTreeMap<String, Vec<u64>>,
}

impl ExtendsFacts {
    fn new(concepts: &BTreeMap<&str, &OntologyConcept>) -> ExtendsFacts {
        let names: Vec<&str> = concepts.keys().copied().collect();
        let index: BTreeMap<String, usize> = names
            .iter()
            .enumerate()
            .map(|(i, name)| (name.to_string(), i))
            .collect();
        let n = names.len();
        let mut edges: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut reverse: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut extends_value_root: Vec<bool> = vec![false; n];
        for (i, name) in names.iter().enumerate() {
            for target in &concepts[name].extends {
                if is_built_in_value_type(target) {
                    extends_value_root[i] = true;
                }
                if let Some(&j) = index.get(target.as_str()) {
                    edges[i].push(j);
                    reverse[j].push(i);
                }
            }
        }
        // Kosaraju's first pass: finishing order over the
        // graph, iteratively, so deep chains cannot overflow
        // the call stack.
        let mut visited = vec![false; n];
        let mut finish: Vec<usize> = Vec::with_capacity(n);
        for start in 0..n {
            if visited[start] {
                continue;
            }
            visited[start] = true;
            let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
            while let Some(&(node, child)) = stack.last() {
                if child < edges[node].len() {
                    let next = edges[node][child];
                    stack.last_mut().expect("the stack top exists").1 += 1;
                    if !visited[next] {
                        visited[next] = true;
                        stack.push((next, 0));
                    }
                } else {
                    finish.push(node);
                    stack.pop();
                }
            }
        }
        // Kosaraju's second pass: components over the
        // reversed graph, in reverse finishing order.
        let mut comp_of = vec![usize::MAX; n];
        let mut comp_count = 0usize;
        for &start in finish.iter().rev() {
            if comp_of[start] != usize::MAX {
                continue;
            }
            comp_of[start] = comp_count;
            let mut stack = vec![start];
            while let Some(node) = stack.pop() {
                for &prev in &reverse[node] {
                    if comp_of[prev] == usize::MAX {
                        comp_of[prev] = comp_count;
                        stack.push(prev);
                    }
                }
            }
            comp_count += 1;
        }
        let mut comp_size = vec![0usize; comp_count];
        for &c in &comp_of {
            comp_size[c] += 1;
        }
        let mut on_cycle = vec![false; n];
        for (i, node_edges) in edges.iter().enumerate() {
            on_cycle[i] = comp_size[comp_of[i]] > 1 || node_edges.contains(&i);
        }
        // The component DAG and a postorder over it, so every
        // successor component is final before its predecessors
        // read it.
        let mut comp_edge_sets: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); comp_count];
        for i in 0..n {
            for &j in &edges[i] {
                if comp_of[j] != comp_of[i] {
                    comp_edge_sets[comp_of[i]].insert(comp_of[j]);
                }
            }
        }
        let comp_edges: Vec<Vec<usize>> = comp_edge_sets
            .iter()
            .map(|set| set.iter().copied().collect())
            .collect();
        let mut comp_seen = vec![false; comp_count];
        let mut comp_postorder: Vec<usize> = Vec::with_capacity(comp_count);
        for start in 0..comp_count {
            if comp_seen[start] {
                continue;
            }
            comp_seen[start] = true;
            let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
            while let Some(&(node, child)) = stack.last() {
                if child < comp_edges[node].len() {
                    let next = comp_edges[node][child];
                    stack.last_mut().expect("the stack top exists").1 += 1;
                    if !comp_seen[next] {
                        comp_seen[next] = true;
                        stack.push((next, 0));
                    }
                } else {
                    comp_postorder.push(node);
                    stack.pop();
                }
            }
        }
        // Reachability bitsets and root reachability over the
        // component DAG, in postorder.
        let words = comp_count.div_ceil(64);
        let mut comp_reach: Vec<Vec<u64>> = vec![vec![0u64; words]; comp_count];
        let mut comp_root = vec![false; comp_count];
        for i in 0..n {
            if extends_value_root[i] {
                comp_root[comp_of[i]] = true;
            }
        }
        for &c in &comp_postorder {
            comp_reach[c][c / 64] |= 1u64 << (c % 64);
            for &s in &comp_edges[c] {
                for w in 0..words {
                    let bits = comp_reach[s][w];
                    comp_reach[c][w] |= bits;
                }
                if comp_root[s] {
                    comp_root[c] = true;
                }
            }
        }
        let reaches_value_root: Vec<bool> = (0..n).map(|i| comp_root[comp_of[i]]).collect();
        let mut rel_declaring: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        for (i, name) in names.iter().enumerate() {
            for rel in &concepts[name].relationships {
                let bits = rel_declaring
                    .entry(rel.name.clone())
                    .or_insert_with(|| vec![0u64; words]);
                bits[comp_of[i] / 64] |= 1u64 << (comp_of[i] % 64);
            }
        }
        ExtendsFacts {
            index,
            on_cycle,
            reaches_value_root,
            comp_of,
            comp_reach,
            rel_declaring,
        }
    }

    /// Whether the named concept sits on an extends cycle.
    fn on_cycle(&self, name: &str) -> bool {
        self.index
            .get(name)
            .map(|&i| self.on_cycle[i])
            .unwrap_or(false)
    }

    /// Whether some extends path from the named concept
    /// reaches a built-in value type.
    fn reaches_value_root(&self, name: &str) -> bool {
        self.index
            .get(name)
            .map(|&i| self.reaches_value_root[i])
            .unwrap_or(false)
    }

    /// Whether the named concept or one of its supertypes
    /// declares a relationship of the given name.
    fn chain_declares(&self, concept_name: &str, rel_name: &str) -> bool {
        let Some(&i) = self.index.get(concept_name) else {
            return false;
        };
        let Some(declaring) = self.rel_declaring.get(rel_name) else {
            return false;
        };
        self.comp_reach[self.comp_of[i]]
            .iter()
            .zip(declaring.iter())
            .any(|(reach, declared)| reach & declared != 0)
    }
}

/// The prefix of an IRI written as a QName, when it is one.
/// A QName is a prefix token, a colon, and a local part made
/// of name characters (letters, digits, underscore, hyphen,
/// dot). A full IRI whose part after the scheme carries any
/// other character (a further colon, a slash, an at sign, a
/// plus) is an opaque or hierarchical IRI, not a QName, so
/// URNs, mailto addresses, and telephone URIs never read as
/// QNames. A bare `scheme:name` token is indistinguishable
/// from a QName by form and reads as one.
fn qname_prefix(iri: &str) -> Option<&str> {
    let (prefix, local) = iri.split_once(':')?;
    if local.is_empty()
        || !local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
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

/// One finding per expression list that carries an empty
/// entry. The specification requires entries to be non-empty
/// as well as listed once. Name bearing lists are not
/// covered here: an empty extends or identify_by entry
/// already draws its dangling finding.
fn check_empty_entries(
    entries: &[String],
    item: &str,
    list_name: &str,
    findings: &mut Vec<OntologyFinding>,
) {
    if entries.iter().any(|entry| entry.is_empty()) {
        findings.push(OntologyFinding {
            code: OntologyCode::EmptyEntry,
            item: item.to_string(),
            detail: format!(
                "{list_name} lists an empty entry, and the specification requires every entry to be non-empty"
            ),
        });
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

    let facts = ExtendsFacts::new(&concepts);
    check_repeats(
        &document.requires,
        &ontology_item,
        "requires",
        &mut findings,
    );
    check_empty_entries(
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
        check_empty_entries(&concept.derived_by, &item, "derived_by", &mut findings);
        check_empty_entries(&concept.requires, &item, "requires", &mut findings);
        if let Some(iri) = &concept.iri {
            check_iri(iri, &item, &prefixes, &mut findings);
        }

        for target_name in &concept.extends {
            let target_kind: Option<&str> = if is_built_in(target_name) {
                Some(if is_built_in_value_type(target_name) {
                    "ValueType"
                } else {
                    // The specification calls Any the most
                    // general entity type, so it stands on
                    // the entity side of the divide.
                    "EntityType"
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

        if facts.on_cycle(&concept.name) {
            findings.push(OntologyFinding {
                code: OntologyCode::ExtendsCycle,
                item: item.clone(),
                detail: format!(
                    "{} reaches itself through its extends chain, so its supertype chain never grounds out",
                    concept.name
                ),
            });
        }

        if concept.kind == "ValueType" && !facts.reaches_value_root(&concept.name) {
            findings.push(OntologyFinding {
                code: OntologyCode::ValueTypeWithoutBuiltinRoot,
                item: item.clone(),
                detail: format!(
                    "value type {} has no extends path to a built-in value type, which the specification requires of every value type",
                    concept.name
                ),
            });
        }

        for name in &concept.identify_by {
            if !facts.chain_declares(&concept.name, name) {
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
            check_empty_entries(&rel.derived_by, &rel_item, "derived_by", &mut findings);
            check_empty_entries(&rel.requires, &rel_item, "requires", &mut findings);
            check_empty_entries(&rel.verbalizes, &rel_item, "verbalizes", &mut findings);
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
