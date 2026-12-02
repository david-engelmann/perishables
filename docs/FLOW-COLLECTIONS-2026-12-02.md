# Multi-line flow collections, 2026-12-02

The red team that reviewed the wrapped-scalar repair recorded a
pre-existing false-pass class beside it: a flow collection
written across several lines parsed as an opaque string, so the
trust fields inside it were invisible to every check. A generated
block written as

    generated: { by: "process:etl",
      at: "2026-10-01T09:00:00Z" }

made a verification from before that date count as current,
because the auditor saw no generation time at all.

The reader now accumulates a flow collection until its brackets
balance before parsing it, in both positions a flow value can
open: as a mapping value and inside a list item. Bracket counting
respects quoted strings, lines join with one space (the YAML
fold applies inside flow collections), and a fragment that never
balances keeps the historical opaque-string reading and consumes
nothing extra, so malformed input behaves exactly as before.

Four unit tests pin the shapes: a wrapped flow map, a flow list
standing open across lines with its closing bracket on its own
line, a wrapped flow map inside a list item, and the unbalanced
fragment. The corpus gains t1-flow-generated, a must-fail fixture
whose lapsed verification hides behind the wrapped flow generated
block, and convicts with LAPSED_VERIFICATION. Corpus version
0.2.2 under the manifest rule that adding a fixture increments
the minor version.

## Checkpoint review repairs

The red team found the first build wanting in two places, and
both are repaired here. The depth scan was quadratic: it rescanned
everything joined so far for every line consumed, so one unclosed
bracket in a large frontmatter block could hang an audit of an
untrusted bundle. The scan is now incremental, carrying its state
across lines, one pass per line. And the list-item position only
joined the lines its gatherer had collected, which stops at the
dash indent, so a flow continuation at or below that indent still
parsed as an opaque string. The list-item arm now draws on the
remaining input as well, the same rule the mapping position
follows. Three further review findings are repaired in the same
pass: a quote now opens only where a scalar can start, so an
apostrophe inside a plain scalar (o'brien) no longer defeats the
depth count, with the comma splitter following the same rule so
the two scanners cannot disagree; the consumption commits only
when the joined text ends at the closing bracket that balanced
it, so a balance arriving with trailing junk after the closer
keeps the following keys instead of absorbing them; and three
unit tests pin the apostrophe, the dash-indent continuation, and
the trailing-junk shapes.
