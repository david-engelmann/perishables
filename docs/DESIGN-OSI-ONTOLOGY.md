# Design note: the OSI ontology and mapping layer

Status: built. The mapping trio audit landed first and the
ontology document's internal checks second, both recorded below.
This note began as the scoping pass over the layer, deferred on
the maturity evidence below. The OSI audit record
(docs/DESIGN-OSI.md) had flagged this layer as adjacent and
unbuilt. Sources are the
project's own ontology specification (ontology/ontology.md in the
OSI repository, version 0.3.0.dev0, read in full at upstream head
a12b9e4) and its two worked example trios, flights and
sap_business_partner.

## What the layer is

Two document kinds beside the core semantic model:

- An ontology document declares concepts, each an entity type or a
  value type, with `extends` supertypes, `identify_by` relationship
  names, relationships grouped under their first-role concept (each
  with roles, an optional multiplicity, and required `verbalizes`
  patterns), `requires` and `derived_by` expressions, optional IRIs
  abbreviated through a `prefixes` map, and open `annotations`.
- A mapping document references exactly one ontology and one
  semantic model, each by a name that must equal the referenced
  document's own `name`, plus an optional IRI locating it. Its
  concept mappings populate concepts and relationships through
  object mappings and link mappings whose SQL expressions reference
  fields of the semantic model in DATASET.FIELD form. Mappings were
  originally embedded in the ontology document. That form is
  deprecated and still accepted.

## What is checkable, and against what

The ontology document is self-contained in the same way the core
document is, and several of its claim families are checkable against
its own declarations in this auditor's native shape:

- Dangling `extends` targets and extends cycles, with the built-in
  concepts (Any, Boolean, Date, DateTime, Decimal, Float, Integer,
  String) as the declared exception, plus the spec's type
  discipline: a value type must reach a built-in value type through
  its extends chain, and an entity type may extend only entity
  types.
- Dangling `identify_by` names, which must name relationships, and
  role entries naming undeclared concepts.
- Undeclared QName prefixes. The spec states the rule outright: a
  QName whose prefix is not declared in `prefixes` is invalid.
- Repetitions the spec forbids under its listed-once rule, across
  `extends`, `identify_by`, `verbalizes`, `requires`, and
  `derived_by`, and a `OneToOne` multiplicity on a relationship
  that is not binary.

The mapping trio is the stronger candidate, and it is the drift
family's shape: references between documents that can dangle. A
mapping's concept mappings can name concepts the ontology does not
declare, its referent mappings can name relationships that are not
identifying relationships of their concept, its link mappings can
name relationships not grouped under the mapped concept or sit at
a tree level that mismatches the relationship's arity, its
expressions can reference datasets and fields the semantic model
does not declare (mapping expressions name logical fields, which
are declared, unlike the core document's source columns), and its
two document references can carry names that do not match the
referenced documents' own names. The flights trio was checked by
hand at the name level and is consistent on every one of these:
the mapping's references name the two documents exactly, and its
concept mappings name declared concepts.

Expressions inside the ontology itself (requires, derived_by) are
the weak part, as with the core document: their full reference
discipline (dot-join navigation, role variables) is an expression
language of its own, and only the coarsest checks would be sound
without building that language's checker.

## Why the build is deferred

- The layer's specification is at 0.3.0.dev0, unreleased, and its
  own version history records three breaking changes inside this
  dev cycle (mapping documents split out, embedded mappings
  deprecated, empty strings and repeated entries newly rejected).
- The project itself states that parser and converter support for
  standalone mapping documents is not yet available and will be
  added separately, and advises the deprecated embedded form when
  a tool requires mappings today.
- There is no compliance tree for this layer, unlike the core
  specification's portability ladder. The worked evidence is two
  example trios.

The core audit was built at the same dev version, but against the
project's centerpiece: a compliance ladder, vendor adoption, and a
stable claim shape. This layer has none of the three yet.

## Firing condition

Take up the build when any one of these holds: the ontology
specification reaches a released version, the project ships its
promised parser or converter support for mapping documents, or a
charge arrives from the owner. The first slice, when it fires,
should be the mapping trio's cross-document checks, proven against
the flights and sap_business_partner trios with planted dangling
references, with the ontology document's internal checks as the
second slice.

## Build (2026-12-20)

The second firing condition has fired. Upstream commit 89ec03f
(2026-12-17) records that standalone mapping documents are now
parsed and serialized by the project's Python SDK
(OssieMappingDocument), cross-checked by validation/validate.py,
and supported by migrated converters, and the project dropped the
stale note this scoping deferred on. A third example trio
(people) has also appeared. The first slice is built as scoped
here, against the upstream tree at f2510fd.

The build is a new module, `osi_mapping.rs` in
perishables-semantic, with readers for ontology and mapping
documents in JSON or YAML, an `audit_osi_mapping` entry point
taking the three parsed documents, and a CLI subcommand
`audit-osi-mapping` that resolves the mapping's two document
references through their iris against the mapping file's
directory. The code set is closed at six:
DOCUMENT_REFERENCE_MISMATCH, DANGLING_CONCEPT_MAPPING,
DANGLING_REFERENT_RELATIONSHIP, DANGLING_LINK_RELATIONSHIP,
LINK_LEVEL_MISMATCH, and DANGLING_MAPPING_FIELD, exactly the
cross-document families this note scoped. The Python SDK carries
the surface as `audit_osi_mapping`. The ontology document's
internal checks were then the second slice, built the same
day and recorded below.

Two defects outside the new module surfaced while proving the
build against the real trios, and both are fixed in the same
slice. First, the semantic crate's YAML reader dropped every key
after a wrapped quoted scalar in a map, which silently cost the
flights model its ROUTE dataset's six fields (the core audit had
recorded 45 fields for that model for weeks, and the true count is
51). The reader now folds a multi-line quoted scalar the way
YAML does, in both the map and list positions, pinned by unit
tests. Second, the first referent rule required a dotted
referent name to prefix the concept being identified. The SAP
trio identifies a Customer through BusinessPartner.nr, a
relationship declared on the supertype and listed in the
subtype's own identify_by. The rule now resolves identifying
relationships through the supertype chain, for both the bare and
dotted forms, and a dotted prefix must name the target or one of
its supertypes declaring the relationship.

With both repairs in, all three upstream example trios audit
clean: flights (44 concepts, 11 concept mappings, 60
expressions), people (7 concepts, 3 concept mappings, 13
expressions), and sap_business_partner (11 concepts, 2 concept
mappings, 15 expressions). Each code is pinned by a planted
defect fixture in crates/perishables-semantic/tests/osi_mapping.rs,
including a referent prefix outside the supertype chain.

## Checkpoint review repairs

The three checkpoint reviews of the built slice found four
defects, all repaired in the slice before landing. The YAML
fold rescanned the accumulated scalar after every line, which
made a long wrapped description quadratic to read, so the fold
now scans incrementally in one pass. The fold also consumed
continuation lines for a quoted scalar that never closes,
contradicting its own stated first-line reading, so it now
consumes nothing in that case, and a block indented under any
scalar value is a parse error rather than silent loss. The
same reader now folds wrapped plain scalars in a map, closing
a silent-loss shape the red team demonstrated on the base
reader while probing this slice. The mapping readers now
bound tree nesting at 256 levels, so adversarial nesting is a
parse error instead of a stack overflow. The expression
scanner now drops SQL comments before extracting references
and reads double-quoted spans as the identifiers they delimit.
And a concept mapping naming a built-in concept is no longer
convicted, since every ontology implicitly declares the
built-ins. Its expressions are still field-checked, as with a
built-in object mapping.

## Build, second slice (2026-12-20)

The ontology document's internal checks are built as a third
surface, `audit-osi-ontology`, in a new module
`osi_ontology.rs` beside the mapping module. It reads the
ontology document in full (prefixes, IRIs, and the expression
lists the mapping model does not carry) and grades ten
checks from a closed code set: DANGLING_EXTENDS,
EXTENDS_CYCLE, EXTENDS_TYPE_MISMATCH,
VALUE_TYPE_WITHOUT_BUILTIN_ROOT, DANGLING_IDENTIFY_BY,
DANGLING_ROLE_CONCEPT, UNDECLARED_PREFIX, REPEATED_ENTRY,
EMPTY_ENTRY, and NON_BINARY_ONE_TO_ONE. The type discipline
follows the specification's own sentences. Entity types
extend only entity types, every value type must reach a
built-in value type directly or indirectly, and identify_by
resolves through the supertype chain, the same inheritance
semantics the mapping slice established from the SAP trio.
Any counts as an entity type for the divide, as the
specification calls it the most general entity type. A
QName is a prefix token, a colon, and a local part made of
name characters, so a full IRI whose part after the scheme
carries any other character (a further colon, a slash, an
at sign, a plus) never reads as one: URNs, mailto
addresses, and telephone URIs are IRIs, not QNames. A bare
scheme and name token is indistinguishable from a QName by
form and reads as one. The CLI, the four completion
scripts, and the Python SDK (`audit_osi_ontology` returning
an `OntologyReport`) carry the surface, and each code is
pinned by a planted-defect fixture.

The interop run over the three upstream example ontologies
found the slice's one real defect, and it was in the shared
YAML reader again. The flights ontology writes two role
lists in flow style, `roles: [ { concept: DateTime } ]`, and
the reader's flow list branch read every item as a string,
so the role's concept arrived empty and drew a false
DANGLING_ROLE_CONCEPT. Flow collections inside a flow list
now parse as collections, with commas inside nested
collections and quoted scalars no longer splitting items,
and scalar items keep their previous string reading. With
that repair, all three upstream ontologies audit clean:
flights (44 concepts, 58 relationships), people (7 concepts,
10 relationships), and sap_business_partner (11 concepts, 10
relationships).

Boundaries of this slice, stated plainly. The contents of
requires and derived_by expressions are not graded, only
their list discipline (non-empty, listed once), because the
names expressions use are not declared in a resolvable form. A concept whose
declared type is neither EntityType nor ValueType takes no
part in the type discipline checks, since it cannot be
classified. Two concepts declared under one name are not
graded: the name map the other audits resolve against
already assumes unique names, and a duplicate-name check
belongs with that assumption's own review.

Checkpoint review repairs for this slice. The spec fidelity
review found the QName paragraph above overstating its rule,
and both the spec and standards reviews found the module
doc claiming a non-empty discipline the checks did not then
grade. Both texts now state only what the code does, and
the non-empty half is graded under EMPTY_ENTRY below. The
standards review also closed the shape_list duplication the
mapping slice had recorded for this slice to revisit: the
helper now lives once in the crate root and all three OSI
readers share it, and the ontology copy's drift (its error
wording and its null leniency) is gone with the copy. The
zsh and fish completion descriptions now carry the
possessive the help text carries.

The red team then found three defects the other reviews did
not, all repaired. The QName heuristic convicted legitimate
full IRIs whose scheme-specific part carries no slash (a
URN, a mailto address, a telephone URI): the local part is
now restricted to name characters, which excludes all three
while keeping the QName conviction intact. The audit walked
the extends graph once per concept per question, which is
quadratic on chain shaped ontologies: reachability is now
computed once over the condensed component graph, and a
5,000 concept chain audits in well under a second. The
flow repair in the YAML reader recursed once per nesting
level with no bound, so a crafted value of nested brackets
aborted the process: flow nesting past 256 levels is now a
parse error. The same review's lesser findings are repaired
too: the specification's own brace-less role form
(`roles: [ concept: LineNr ]`) now parses as the one pair
mapping YAML says it is, a value type extending Any draws
EXTENDS_TYPE_MISMATCH beside its missing root, an empty
slot in a flow list (a trailing or doubled comma) no
longer manufactures an empty entry, and empty entries in
the expression lists are graded as EMPTY_ENTRY, which
completes the non-empty half of the list discipline the
specification states. Name bearing lists are not covered
by EMPTY_ENTRY, because an empty extends or identify_by
entry already draws its dangling finding.
