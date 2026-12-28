# Parser depth bounds (2026-12-28)

Three of the workspace's hand written parsers recursed once per level of value nesting with no bound, so a crafted input could overflow the stack and abort the process outside the exit code contract. Each shape below was reproduced firsthand against the shipped binary on main 63b979db before the repair.

- A JSON document of 20,000 nested arrays fed to `audit-osi` aborted with a stack overflow (exit 134). The semantic crate's JSON reader is shared by every JSON reading surface, so the whole family carried the crash.
- A bundle concept whose frontmatter description carried a 20,000 level flow value aborted `audit` the same way, through the core frontmatter parser's inline flow recursion. This is the flagship surface itself.
- A Cube model with a 20,000 level nested array literal aborted `grade-cube` through the JavaScript subset reader's value recursion.

The same defect class was repaired for YAML flow collections in the ontology slice, and two review records from that programme named the JSON reader as the remaining instance. This slice closes the class.

## The repair

All three parsers now bound value nesting at 256 levels, the bound the YAML flow repair and the mapping tree cap already use.

- The JSON reader counts open containers and returns a parse error past the bound. Every JSON surface inherits the refusal, which the CLI reports at exit 2.
- The JavaScript subset reader threads a depth counter through its value recursion and returns a reader error past the bound, also exit 2.
- The frontmatter inline parser degrades instead of erroring, because it is total by design. Every frontmatter value parses to something, and an unbalanced flow fragment already reads as an opaque string. Past the bound the innermost levels of a flow value read as an opaque string by the same rule, so the concept's other fields still audit normally. No trust field the checks consume sits anywhere near the bound, because the specification places generated, verified, and sources at the concept's top map level or one list level down.

## Boundaries

The block structure parsers (the core frontmatter block parser and the semantic YAML block parser) recurse over indentation rather than value text. Block nesting depth costs quadratic input bytes, because each level must be indented further than the last, so the shape is self limiting in a way the flow shapes are not. Three thousand levels of block YAML were verified to parse and refuse cleanly on shape grounds. The block parsers are therefore left as they stand, with the reasoning recorded here for the next reviewer to attack.

The bound is a safety bound, not a format rule. Legitimate documents in every affected format nest a handful of levels, and the interop suites over the upstream OSI documents, the producer bundles, and the corpus all run unchanged.
