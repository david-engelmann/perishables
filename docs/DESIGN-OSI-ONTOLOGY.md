# Design note: the OSI ontology and mapping layer

Status: scoped, build deferred on the maturity evidence below. The
OSI audit record (docs/DESIGN-OSI.md) flagged this layer as adjacent
and unbuilt. This note is the scoping pass over it. Sources are the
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
