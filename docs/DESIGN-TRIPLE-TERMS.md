# Triple terms as the interchange form for claim-level provenance

This note discharges census charge rank 6 (knowledge-formats census, 2026-11-29, item 13). The charge: record a design note on triple terms in RDF 1.2 as the interchange form for this auditor's claim-level provenance, so the shape is ready when RDF 1.2 reaches Recommendation. No build follows from this note yet. RDF 1.2 Concepts is a Candidate Recommendation Draft at the time of writing, and the mapping below is recorded against that text, read at the primary source (W3C TR rdf12-concepts) on 2026-11-30.

## The unit being interchanged

Perishables' provenance is claim-shaped. The atomic unit is one trust claim about one concept (a status value, a stale_after bound, a superseded_by pointer, a recorded computation result) together with the events that bear on it: the generation event that produced the concept and each verification event, every event carrying an actor and a time. The audit's work is a comparison over those events at a pinned clock: a verification counts when its time is at or after the generation time, and the tier is derived from the actors of the counting events. Any interchange form has to carry claims and events without flattening the events into the claim, because the comparison is the product.

## What RDF 1.2 offers

A triple term is an RDF triple used as a term inside another triple, in object position. It denotes a proposition, and quoting a proposition does not assert it. A reifying triple connects a resource, the reifier, to a triple term through the predicate rdf:reifies, and the reifier is where further statements attach: the specification names a statement, a belief, or an occurrence as the things a reifier may denote. That last word is the fit. A verification event is an occurrence of a claim, one dated act by one actor, and the same claim verified twice is one proposition with two occurrences.

## The mapping

- Each trust claim becomes one asserted triple about the concept: the concept IRI as subject, a field IRI as predicate (status, staleAfter, supersededBy, recordedResult), the value as object.
- The triple term quoting that triple is the claim's identity in the interchange graph. It is stable across events, which is what lets two audits of the same bundle at different clocks talk about the same claim.
- Each generation or verification event becomes one reifier of the claim's triple term. The reifier carries the event's actor as an IRI (the OKF actor string's scheme becomes the IRI scheme, so a human: actor and a team: actor stay distinguishable, which the tier rules turn on) and the event's time as a typed literal. Malformed events, the ones missing an actor or a time, interchange as reifiers missing the corresponding statement, so the receiving auditor classifies them exactly as this one does.
- Supersession interchanges as what it is, one claim among claims: a deprecated concept's supersededBy triple, quoted and reified like any other, so a receiving system can walk chains with its own rules rather than inheriting this auditor's verdicts.

## What does not travel

Three things stay home, by design. The tier never interchanges: it is derived from the events at a pinned clock, and asserting it as data would let a stale derivation pose as a fact. Currency does not travel either: it is a relation among the generation time, the event times, and the as-of, and only two of those three live in the graph. And the finding codes stay report vocabulary: they name this auditor's judgments about a bundle, not facts about the world, and an interchange partner running different rules should reach its own.

## Readiness rule

Nothing is built while RDF 1.2 is a Candidate Recommendation Draft. When it reaches Recommendation, an exporter from the audit report's claim and event model to this mapping is a mechanical build with no open design questions, and an importer is the same mapping read backwards. Until then the OKF frontmatter remains the source of truth and this note is the shape an exporter will follow.
