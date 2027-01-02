# RT-00 ARCHIVE-SEMANTICS-01 · Can the embedded provider explain the exported value?

**Study** [corpus-claim-evidence](../../registry/stage-0.json), Stage 0.
Prospective, unmeasured, no decision requested. No change to accepted
[ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md).
A native result cannot establish scalar or foreign contract verification.

* c3. Inventory the remaining claims across the pinned corpus, including reports without structural warnings.
* c4. For each claim, verify the source and record the evidence class, reproduction outcome, limits, falsifier and affected decisions.

## Exhaustive work partition, open semantic denominator

Use research tree 426c4486c9ee80b6ae3a73b73bf8c6ab5eb51958 at
6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9. Pin the
[inventory](../CLAIM-INVENTORY-01/inventory.jsonl) and
[toolchain ledger](../TOOLCHAIN-RESIDUAL-01/ledger.json) at
aa6074dbf2ea2333acca53531f2267a66abe8d3c. [partition.py](partition.py)
joins every inventory record to Git path, blob and byte count exactly
once. [queues.tsv](queues.tsv) freezes 326 nonempty area/format cells,
with counts, bytes and SHA-256 of compact sorted JSON triples. Recover
members with queues()[area, queue]. Star rows are marginal totals only.
The partition is input preparation. No outcome or warning filter applies.

|Review queue|Paths|Required decomposition|
|---|---:|---|
|Documents pending / partial / prior / new in original inventory|1922 / 152 / 35 / 2|Read whole documents, including previously assigned text, tables, captions, qualifications and negative results|
|Structured / plain tables|3318 / 66|Trace each schema, unit, scalar, aggregation, comparison and decision to its producer and subject|
|Programs / proofs|3275 / 649|Follow entry points, branch preconditions, reachable assertions, assumptions, negative cases and conclusion scope|
|Other containers / paired CSV|347 / 16|Expand members recursively with format-specific readers, check membership, order and expected behavior separately|
|Figures / other|147 / 448|Reconcile plotted data and labels, inspect remaining formats including logs and binaries, retain unsupported formats explicitly|
|Metadata only / templates|87 / 2|Keep protected data sealed, review templates only for substantive guidance|

All 10,466 paths remain addressable. Original routing labels do not
reflect current completion. Suffixes determine first reader only. Apply
every applicable decomposition to a mixed file. Visit each cell in path
order, record path/blob and section, member, key or assertion. For each
material proposition record subject and version, intervention, comparison,
quantifier/domain, observable, polarity, falsifier, decision, and source
coordinates. Coalesce repeated statements only if all these agree. Link
aliases across cells to the first occurrence. Split conjunctions with
separable failure modes. Record nonclaims with reasons, uncovered claims
and unavailable sources separately. Before retiring a cell require a
second review of every disposition and an independent reconstruction
or explicit gap per claim. A later revision needs a separate delta.

The [previous supplement](../RT-00-EMBEDDED.md) and [CSV study](../CSV-CLAIMS-01/REPORT.md)
leave nested propositions unresolved. Neither 2,769 groups nor the
number of paths, lines, rows or comparisons gives a denominator of
distinct claims. Keep both criteria open until the semantic review and
source checks cover all queues. This experiment retires no whole cell.

## First tranche and controls

Choose the RT-11 container cell because its [static import study](../../../toolchain-and-collaboration/RT-11/STATIC-IMPORT-CONTRACT-01/REPORT.md)
preserves the actual archive bytes, a distinct external call and a scalar
control. Group 81 covers reuse, recompilation and verification status.
Its falsifier does not test whether the installed member implements the
advertised arithmetic. Repeating its timing audit would miss this.

Of seven containers, take all three delivery streams first, raw and clean
named under Findings and cost. Leave the syntax and expression attempts
and the other two studies queued, with no inference about their outcomes.
The exact directory tree is c22ec3050c5e00f64bd2842ef5b6c216850d4bd9
at both pins. [Original driver](../../../toolchain-and-collaboration/RT-11/STATIC-IMPORT-CONTRACT-01/run.py)
lines 48–80 specify the replacements and argument 7. The
[original protocol](../../../toolchain-and-collaboration/RT-11/STATIC-IMPORT-CONTRACT-01/protocol.md)
specifies both C bodies. [Original audit](../../../toolchain-and-collaboration/RT-11/STATIC-IMPORT-CONTRACT-01/audit.py)
checks recorded results and hashes. Independent member calls extend this
evidence. No fresh daemon run, historical ELF execution or cache deployment
is inferred.

~~~mermaid
flowchart LR
  R[Three pinned receipts] --> B[Archive bytes per delivery]
  B --> L[Link C client and invoke transform]
  B --> I[Disassemble member and derive addition]
  I --> V[Check three signed inputs]
  L --> V
  R --> E[Recorded exports and build identities]
  V --> D[Assess separate propositions]
  E --> D
~~~

Each receipt has warm then fresh for prime, edit, repeat, replace and
unoptimized. Keep 30 subjects, 90 native values and 15 paired comparisons
as repeated observations of seven propositions. Each must hold in every
stream. Report per-stream outcomes and first counterexample with exact
coordinates for every failed proposition. Do not pool unlike failures.

|ID and hypothesis|Source and evidence class|Falsifier|Affected decision and limit|
|---|---|---|---|
|A. Installed transform adds 1 before replacement and 9 afterwards|archive_hex, linked calls at −13, 0, 7 and instruction decoding|Wrong increment at zero or inconsistent arithmetic|Provider selection for these objects, no overflow claim|
|B. Member at 7 agrees with recorded second export|second and direct native call|Any unequal value|Whether provider can explain the observation, no proof of historical binding|
|C. Scalar export remains 41|probe, archived control|Different output, error or failed exit|Keep separate scalar and foreign evidence, one input|
|D. Warm and fresh agree on provider behavior|Paired linked vectors|Any component differs|Bounded fresh comparison only|
|E. Warm edit and replacement collide under request, response and emitted source despite distinct second results|Exact JSON values and source text, archive comparison|Different key or equal result|Insufficiency of this candidate key, no actual cache hit|
|F. Warm replacement changes both installed archive and reported artifact identities from edit|Archive digest recomputation and files.artifact.sha256|Either identity retained|Track separate input and output identities, output bytes unavailable|
|G. Warm edit, repeat and unoptimized retain prior archive content|Adjacent archive digests, receipt comparison|Any retained step changes digest|Content continuity only, no inode or timing inference|

## Reproduction and stopping rule

From a clean Linux x86-64 checkout with both commits available, set D as
below. Development only uses a separate x+3 control built by the maintained
[make_archive](../../../../draft/build/server/tests/c_import_target.py)
and synthetic predicate tests. No registered inputs are decoded by these commands.

~~~sh
D=research/research-management/RT-00/ARCHIVE-SEMANTICS-01
python3 -B "$D/partition.py" | cmp - "$D/queues.tsv"
python3 -B "$D/run.py" dev
python3 -B "$D/check.py" dev
python3 -B "$D/dev.py"
~~~

Only after independent confirmation of the published protocol SHA on
the shared branch, record that SHA, host, Python, Git, GNU gzip, cc, linker,
ar and objdump versions. Use a fresh output directory and retain stdout,
stderr, elapsed time and exits even on failure.

~~~sh
timeout 120 python3 -B "$D/run.py" registered > native.jsonl
timeout 120 python3 -B "$D/check.py" registered native.jsonl > verdicts.jsonl
~~~

One pass each, local tools only. [Producer](run.py) links each original
archive separately. [Checker](check.py) reads immutable blob IDs through
GNU gzip, derives the transformation from a restricted x86-64 instruction
sequence and reconstructs the expected stream. Both trust the original
records, Python JSON, Git, host ABI and local toolchain. Check exact roster,
order, raw fields and predicted calls. Reject omitted, extra, reversed,
stale, wrong-subject, changed native or recorded values and flipped key
equality. [Development controls](dev.py) isolate semantic predicate changes.
Any accepted mutation, unsupported instruction, tool failure, timeout,
missing evidence or checker disagreement blocks credit. Preserve partial
results, disclose disagreements and publish any amended protocol before
repeating affected measurements. A false predicate with valid evidence
refutes only its bounded hypothesis. Report costs and limitations per claim
before updating evidence links. No statistical or population extrapolation.
