# Graphiti's bi-temporal invalidation as the reference semantics for supersession

This record discharges the perishables half of census charge G2 (knowledge-formats census, 2026-11-29, Section G). The charge: take Graphiti's bi-temporal invalidation as the reference semantics for supersession, run one shared episode set through Graphiti and through our own supersession rules, and record the verdict differences with the rule each repo follows where the models disagree. Anchorwatch carries the other half. No code is built here.

## The two models in one paragraph each

Graphiti (getzep/graphiti, read at head 343a7bb) derives facts from episodes. Every fact is an edge carrying `valid_at` (when it became true), `invalid_at` (when it stopped being true), `expired_at` (when Graphiti marked it, the transaction-time axis), and the list of episodes that produced it. Facts are never deleted. When a new edge arrives, a language model first judges which existing edges it contradicts, and then deterministic bookkeeping in `resolve_edge_contradictions` and `_apply_temporal_invalidation` (`graphiti_core/utils/maintenance/edge_operations.py`) sets the windows: a candidate whose window already ended before the new fact begins is left alone, a candidate that began earlier is invalidated at the new fact's `valid_at`, an edge that arrives already carrying an end date is marked expired on arrival, and a later-starting candidate invalidates an earlier-arriving edge instead, so arrival order does not change the resulting windows.

OKF supersession is an assertion between documents. A concept with status deprecated names its replacement in `superseded_by`, and perishables checks the assertion: the target must resolve, the chain must terminate without cycles, and the pointer is itself a finding when it appears on a concept that is not deprecated. Alongside it, `stale_after` marks the moment a claim needs re-checking, and the verification tiers recompute who vouched for a concept and whether that vouching is current at the audit's pinned clock. Nothing in the model says when a fact stopped being true.

## The shared episode set

Three employer facts about one person, told by episodes between June 2025 and March 2026, plus two follow-ups. Alice worked at Delta, with the engagement stated to end on 2026-01-05 and no successor naming it. Alice worked at Acme from 2026-01-10. Alice worked at Beta from 2026-03-01, superseding Acme. A later episode repeats the Beta fact, and another states the Beta contract runs to 2026-06-30. The set was encoded twice: as the episode sequence above for the Graphiti trace, and as an OKF bundle of three concepts (Delta never marked deprecated and carrying `stale_after` 2026-01-05, Acme deprecated with `superseded_by` pointing at Beta, Beta stable with `stale_after` 2026-06-30), each human-verified shortly after its generation.

## What each engine returned

The perishables side was executed. At the pinned clock 2026-04-01 the audit of the bundle reports exactly one finding, STALE_BUT_STABLE on the Delta concept, whose review boundary passed while it still presents as stable. The supersession chain Acme to Beta walks clean, and all three concepts recompute to the human-reviewed tier. Exit code 1, on the Delta finding alone.

The Graphiti side was traced from source, not executed, because its contradiction judgment is a language-model call and its store is a graph database. Tracing the deterministic bookkeeping over the episode set: the Delta edge arrives carrying its end date and is marked expired on arrival, its window closing 2026-01-05. The Acme edge (valid from 2026-01-10) does not disturb it, because the Delta window ended before Acme began. The Beta edge (valid from 2026-03-01) invalidates Acme at 2026-03-01. The repeated Beta episode merges into the same edge and appends itself to its episode list. The contract-end episode sets the Beta window to close on 2026-06-30. Shuffling the arrival order changes none of these windows, by the guards in `_apply_temporal_invalidation`.

## Where the verdicts differ

1. **What an end date means.** This is the core divergence. Graphiti's `invalid_at` is a truth boundary: after 2026-01-05 the Delta fact is false, and after 2026-06-30 the Beta fact is false, and the graph answers accordingly. OKF's `stale_after` is a review boundary: after those same dates the claims are unchecked, and the format is explicit that stale does not mean false. On this episode set the two engines therefore give different answers about Delta and Beta after their end dates, and both are right about the question each actually asks. The rule this repo follows: `stale_after` is never read as a truth window, and no bridge may map it to `invalid_at`.

2. **Supersession as data versus supersession as computation.** The OKF pointer is authored data, so it can be wrong in ways an auditor can catch mechanically: dangling targets, cycles, a pointer on a concept that was never deprecated. Those defect classes are perishables' reason to exist on this surface. Graphiti has no pointer, so none of those defects can be expressed, and no integrity audit is needed or possible. The converse also holds: OKF cannot express "true only between these two dates" without a status change, and Graphiti cannot express "deprecated, use that document instead" as a navigable instruction to a reader.

3. **How a contradiction is decided.** Perishables' verdicts are recomputed by rules, and two runs over the same bundle at the same clock agree byte for byte. Graphiti's bookkeeping is equally deterministic, but it runs only after a language model decides which edges contradict, and two Graphiti runs can disagree at that step. The reference semantics are therefore a reference for the window arithmetic, not for the judgment that feeds it.

4. **Two time axes versus one.** Graphiti is genuinely bi-temporal: `invalid_at` is when the fact stopped being true and `expired_at` is when the system learned so, and both survive. OKF records neither. The audit's pinned clock supplies the review-time axis from outside the bundle, but a bundle cannot say when a supersession was recorded, only that it is asserted. Where the models disagree here the gap is ours, and it is recorded as a format observation, not a defect this repo can repair.

5. **Provenance is not verification.** Every Graphiti edge lists its episodes by construction, which is stronger provenance than most OKF bundles carry. Nothing in Graphiti grades who vouched for a fact or whether the vouching is still current, and nothing in OKF grades when a fact was true. The axes are orthogonal and the models compose rather than compete.

## Where the verdicts agree

On the central case both engines retire the Acme fact at the same instant, 2026-03-01, and both keep it readable for history. On the non-overlapping Delta window both leave the timeline consistent. The disagreement is concentrated in what an end date means and in what can go wrong, not in the ordinary supersession path.

## Rule adopted

Perishables keeps its semantics unchanged. Supersession stays an asserted, auditable pointer between documents, `stale_after` stays a review boundary, and Graphiti's window arithmetic stands as the reference for any future OKF extension that wants to express validity windows as data. If such an extension is ever designed, it should carry both axes the way Graphiti does, a valid-time window and a recorded-at time, rather than overloading the review boundary.
