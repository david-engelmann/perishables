# Parser depth bounds (2026-12-28)

Every hand written recursive descent parser in the workspace recursed once per level of nesting with no bound, so a crafted input could overflow the stack and abort the process outside the exit code contract. The shapes below were reproduced firsthand against the shipped binary on main 63b979db before the repair, or against the first repair head during its checkpoint reviews.

- A JSON document of 20,000 nested arrays fed to `audit-osi` aborted with a stack overflow (exit 134). The semantic crate's JSON reader is shared by every JSON reading surface, so the whole family carried the crash.
- A bundle concept whose frontmatter description carried a 20,000 level flow value aborted `audit` the same way, through the core frontmatter parser's inline flow recursion. This is the flagship surface itself.
- A Cube model with a 20,000 level nested array literal aborted `grade-cube` through the JavaScript subset reader's value recursion.
- A LookML file of 4,000 nested blocks (48 kilobytes) aborted `grade` through the LookML reader's block recursion.
- Block maps nested 3,000 levels in bundle frontmatter (about 4.5 megabytes) aborted `audit`, and block maps nested 5,000 levels in a YAML semantic document (about 12.5 megabytes) aborted `audit-osi`. Block sequences nested 8,000 levels aborted the same way.

The same defect class was repaired for YAML flow collections in the ontology slice, and two review records from that programme named the JSON reader as a remaining instance. This slice closes the class across every recursive descent parser in the workspace.

## The repair

All seven recursive descents now bound nesting at 256 levels, the bound the YAML flow repair and the mapping tree cap already use. Each parser's constant follows one naming shape, MAX followed by the surface and DEPTH.

- The JSON reader counts open containers and returns a parse error past the bound. Every JSON surface inherits the refusal, which the CLI reports at exit 2.
- The JavaScript subset reader and the LookML reader thread a depth counter through their recursion and return a reader error past the bound, also exit 2.
- The YAML block parser threads a depth counter through its map and list recursion and returns a parse error past the bound.
- The frontmatter parser degrades instead of erroring, because it is total by design. Every frontmatter value parses to something, and an unbalanced flow fragment already reads as an opaque string. Past the bound the innermost levels of a flow value read as an opaque string by the same rule, and a block subtree past the bound is skipped and reads as an empty map, so the concept's other fields still audit normally. No trust field the checks consume sits anywhere near the bound, because the specification places generated, verified, and sources at the concept's top map level or one list level down.

Downstream walks over parsed values were hunted during the checkpoint reviews. The consumers read fixed key paths or carry their own caps (the mapping tree builder at 256, the supersession walk at MAX_HOPS), and no consumer recurses over arbitrary value depth.

## The withdrawn boundary

The first repair head left the two block structure parsers unbounded, on the reasoning that block nesting depth costs quadratic input bytes and is therefore self limiting. The checkpoint red team falsified that reasoning by measurement. The quadratic byte growth is real, but both block parsers abort at depths the quadratic still prices in single digit megabytes, and the frontmatter block parser aborts at 3,000 levels, the exact depth the original verification had probed on the YAML parser alone. A few megabytes is an ordinary input, not an impractical one. The reasoning is withdrawn, both block parsers carry the bound like the rest, and the episode is recorded here as the standing lesson that a boundary claim must be probed on every surface it covers, at depths past the claimed safe point.

## Checkpoint review repairs

The three checkpoint reviews of the first repair head (three parsers bounded) returned NOT SOUND, NOT SPEC-CLEAN, and NOT CLEAN.

- The red team's P1 found the LookML reader still aborting on a 48 kilobyte input, a fourth parser the repair had missed. Its P2 falsified the block parser boundary above. Both are repaired in this head.
- The spec fidelity axis scored the same LookML fact as its one DIVERGENT, against the record's closing claim. Every other claim in the record was confirmed firsthand, including all three original reproducers on both binaries.
- The standards axis found the frontmatter flow test could not fail. It asserted the degraded value was a list and that later keys survived, both true of the unbounded parser as well. The test now walks the nested lists and asserts the bottom is a string within the bound, which the unbounded parser fails. Its P3 noted four names for one house concept across the bound constants. The constants now follow the single MAX surface DEPTH shape.
- The red team re-check of that head verified every repair, including the frontmatter skip semantics under direct attack at every shape the checks consume, and returned SPEC-CLEAN's counterpart verdict of NOT SOUND on one new instance. The LookML include glob matcher was not a descent parser and recursed over its pattern instead of over nested values, once per state along a match path, so a pattern of 100,000 `**/` repetitions (300 kilobytes) overflowed the stack through the same grade-looker surface. The matcher is now an iterative reachability walk over pattern and text index states with an explicit stack and a visited set, which does the work the recursive form's failure memo did. It returns at every probed size up to 2,000,000 repetitions, and its ordinary verdicts are unchanged.

The bound is a safety bound, not a format rule. Legitimate documents in every affected format nest a handful of levels, and the interop suites over the upstream OSI documents, the producer bundles, and the corpus all run unchanged.
