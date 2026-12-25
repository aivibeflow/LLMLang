# RT-00 compiler and remaining corpus evidence review

**No unassigned report intervals remain in the pinned inventory. Both
corpus-claim-evidence c3 and c4 remain open.** In the compiler fixtures,
equal returned values can conceal missing reads, identical final slots
can conceal earlier corruption, and identical flags can accompany a
different zero sign. These observations constrain the comparisons below.
They do not change an ADR or constitute a global final review.

## Scope and evidence

The [protocol](COMPILER-RESIDUAL-01/protocol.md) was published at
`3a8ba09ae88917c82a6cb811feeb6f0175d9518b` before measurement.
The [inventory](CLAIM-INVENTORY-01/inventory.jsonl) and
[previous ledger](SEMANTIC-RESIDUAL-01/ledger.json) at
`d7d9cf95d7237864b4e089c951bd37a9b63991d4` fix eligibility across all
remaining areas, regardless of structural warnings. The source commit
is `6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9`, research tree
`426c4486c9ee80b6ae3a73b73bf8c6ab5eb51958`, compiler tree
`d45fed4c346bfcc729220f1472232774f4a49de1`.

| Remaining area | Groups | Outstanding lines | Supporting paths |
| --- | ---: | ---: | ---: |
| Compiler and translation | 138 | 9,300 | 807 |
| Packages and ecosystem | 61 | 5,006 | 133 |
| Prototypes | 18 | 1,611 | 258 |
| Root | 3 | 777 | 0 |
| Preparation | 9 | 837 | 0 |
| Quality audit | 1 | 46 | 9 |
| References | 6 | 1,448 | 9 |
| Security | 13 | 599 | 23 |
| Total | 249 | 19,624 | 1,239 |

The [review](COMPILER-RESIDUAL-01/review.psv) gives one related claim
group per report with evidence class, bounded conclusion, disconfirming
case or unsafe inference, and affected decision. The
[ledger](COMPILER-RESIDUAL-01/ledger.json) expands these records with
outcomes, exact Git blobs, byte SHA-256 and 292 inclusive intervals hashed
as LF-joined lines without added terminator. The 238 pending and eleven
partial documents retain 55 prior records. Preserve separately the
35 earlier FFI and RT-30 reports with 189 records and their original
scaffolding exclusions. IDs 250–284 address these historical rows only.

[Decision details](COMPILER-RESIDUAL-01/decisions.psv) split 27 narrower
claims by scope or falsifier. The [supplement](COMPILER-RESIDUAL-01/supplement.psv)
assesses 15 claims directly in quality records and reference files, including
MCP message rules, approval boundaries and action-cache behavior.
The [context map](COMPILER-RESIDUAL-01/contexts.txt) associates 204
packages with their original studies, including shared prototypes.
There are 1,216 distinct blobs at 1,239 support paths. The 1,866 resolved
inline references preserve source lines and target identities without
validating fragments. A context is a route to evidence, not an execution.
Thirty-seven groups have no assigned fixture package and remain bounded
by the source text and its references.

## Provenance and unresolved inputs

The [builder](COMPILER-RESIDUAL-01/check.py) inspects selected
path-labelled SHA-256 fields in plain JSON. Among 1,031 fields, 455
match local targets and 22 match other repository targets directly.
Another 144 have a unique matching path suffix and byte digest in the
public inventory. Preserve those as content matches only. In 27 of them
the adjacent file has different bytes. For example, the AArch64 slot
receipt's prior pins match SHARED-SLOT-ATOMIC-01. The RV64GC receipt
names both the original and AArch64 inputs. The LLVM versions receipt
uses the earlier dynamic-rounding study. The ledger keeps all 27
alternative paths and contrary adjacent digests.

There are 410 labels outside this join. The [controls](COMPILER-RESIDUAL-01/controls.py)
bind three Cranelift labels to the upstream underscore-spelled Python files
and recover three generated rollback source hashes by substitution from
the checked contract and templates. **404 fields remain unverified by
these checks** across 250 floating environment header entries, 128 FFI
header entries, three Win32 header entries, twelve zlib release inputs,
six generated assembly vector entries, four generated JIT IR entries
and one direct capsule. Counts describe fields, including repeated inputs.
No blanket producer, publication, download or toolchain attestation follows.

## Independent calculations and decision limits

The ledger distinguishes 32 report groups with targeted controls from
source-only review. These checks use Git, Python, bounded arithmetic,
recorded event lists and byte comparisons. No fresh compilation, native,
model, solver, emulator or proof execution occurred. Where only aggregate
receipts survive, a sum or cross-check tests internal consistency only.

### Translation, backend selection and execution

* **8, parallel copy.** Enumerating 27 mappings, 27 starting triples and
  five loop lengths reproduces 3,645 cases. The archived temporary
  schedules preserve every step. Direct in-place assignment diverges in
  1,050 traces but only 888 final states. Checking just the last state
  misses 162. These results concern three slots, without arbitrary aliasing.
  In 2 the invalid noalias control also hides an observed pair change
  behind matching status and final memory. That execution cannot justify
  a prediction for other invalid inputs.
* **13, 68 and 90, timing.** The two original matched-mode receipts total
  60 launches and 275,760 checked calls. Their six medians were rebuilt
  separately from the later requalification pair. In the latter, ten
  process samples per mode yield native median times of 7.57 and 7.44 ms
  for shared LLVM debug and release, 7.99 for GNU C++, 7.37 for Rust,
  48.86 for ORC and 17.61 for Cranelift. The same order gives 833.04,
  644.36, 806.75, 642.43, 695.65 and 763.51 ms for emulated warm batches
  with two samples each. See nativeProcess and guestWarm for exact
  nanosecond extrema. Guest setup is excluded. The separate fresh-process
  CSVs contain 240 batch/profile cells. Do not combine these populations
  or infer physical guest latency.
* **15 and 65, resources.** Eight eleven-event histories distinguish
  duplicate from independent handles. After A seeks to two, B reports
  two or zero and reads byte 99 or 97 respectively. The positioned read
  returns 97 on both. Final host offsets are (4,4) versus (2,2). For
  cancellation, all four profiles contain the same 80 inputs and rows.
  Suppressing outer cleanup changes twelve of forty journals per profile,
  six retained sets and six cleanup scalars, with no primary result change.
  Link refusal and missing-import refusal are separate from these rows.
* **42, 61, 96 and 122, guards.** The checked pass bridge admits 1,442
  chains versus 340 with exact identity. Omitting midpoint, guard or
  scope admits 576, 598 or 592 invalid chains respectively. Four integer
  profiles each reconcile 64 programs times 3,085 vectors. For three
  dispatch routes, each eligible first choice occurs equally often in six
  priority permutations. Counting those multiplicities over eleven values
  per operand and three states per route recovers 19,602 decisions. Ignoring
  guards yields 8,170 invalid selections but only 7,512 changed results.
  The separate 4,200-case typed gate admits 54. Capability overlap alone
  admits 18 falsely.
* **80–82, floating point.** The three recorded compiler versions each
  show two optimized constrained literal value differences in 80 rows
  without flag differences. Parameterized operations show zero value
  mismatches. Downward forced inlining yields positive zero versus negative
  zero for retained calls across all six profiles. The result is limited
  to the recorded cancellation expression and builds.
* **103–104, read identity.** Reconstructing two required reads and the
  intervening writes from all 27 input triples per export gives scalar
  and journal differences of 0 and 0 for preserving, 6 and 27 for node
  reuse, 0 and 21 for value reuse. Both seeds and both studies agree.
  In the slice study the instruction bytes reproduce each recorded digest
  across 542 bytes per build. The export slices agree within each build
  pair while full artifact hashes differ. Both decompressed optimized
  IR modules match their own distinct hashes. The builds are labelled
  unchecked. These checks cannot transfer the earlier hosted CI run to
  the later slice proof.

### Migration, packages and authority

In 130 only two of 48 dispositions lead to cutover and rollback. In 131
the three outcome counts total 1,089. Four profiles each record 500
adapter, 391 mirror and 391 source divergences for the injected controls.
Group 132 records a same-time header change accepted as current by Make
but refused by the receipt. The fourteen revisions in 133 split into five
affected, eight blocked and one trivia edit. In 134 all three bindings
match the native and trace digests recorded for their own release.
The unavailable upstream inputs prevent a fresh assertion about those
release bytes.

In 175 integrity accepts 128 cases but exact use accepts two. In 178 the
126 requests split into 29 selections, 96 unavailable and one ambiguous.
Group 199 binds the rights and reachability ledgers. One delivery among
256 is authorized. The remaining 224 fail publication, sixteen fail archive
identity and fifteen lack permission. In 207, 35 graph violations remain
distinct from 333 local conflicts and 280 proposed migrations.

For 240, the cached policy permits four stale effects across 45 schedules.
Even a fresh check permits three. The fixture records zero for database
writer serialization. For 242 the four 540-case rows yield cached excesses
of zero, zero, 36 and 72 under unchanged, prospective signer, retroactive
checker and prior implementation policies. In 244, 69 of 704 recovery
paths are eligible. In 247, ten of 840 handoffs survive. These are
different authorities and denominators.

### Historical and reference boundaries

For 230 the register at `ff1295c1769bfe8546c4b63590c9f607349215ee`
binds twelve report and reference pairs. The controls record hashes of
the claim and boundary lines for all 24 entries. The separate census
contains 309 root documents with 308 warned. In the ten-report sample,
65 warnings become 62 after metadata changes. Of 33 remaining judgments,
seventeen identify gaps and sixteen concern layout. These checks supply
no independent human approval. Eight introduction blobs match publication
records whose original execution snapshots remain unverified. Likewise
151 and 153 document fake-process tests, while 154–155 record subsequent
binding and module work. Keep the dates and scopes distinct.

All thirteen reference copies match the manifest's Git blob identifiers.
This establishes local consistency only. MCP schema type checks cannot
enforce outstanding request uniqueness. REAPI permits storing results
despite a skipped cache lookup. Neither upstream rule adopts local policy.

## Registered criteria and residual

Run at the repository root with historical Git objects available.

```sh
audit=research/research-management/RT-00/COMPILER-RESIDUAL-01
python3 -B "$audit/check.py"
python3 -B "$audit/validate.py"
```

The [validator](COMPILER-RESIDUAL-01/validate.py) rejects 26 ledger
mutations and eight altered fixtures. The [population check](COMPILER-RESIDUAL-01/population.py)
reads the eight preceding partition ledgers from the isolated parent,
plus this ledger. It verifies document identities, exact span digests and
nonoverlap against all 2,074 residual reports and 163,132 lines. It finds
2,769 primary groups across these nine partitions and matches all 8,266
support candidates by path and blob. The original 35 prior reports,
two separately assigned new reports, sixteen metadata-only Markdown
paths, two templates and 71 other metadata-only paths retain their original
treatment. No unassigned report, interval or support path remains under
this definition.

**c3 — open.** The registered test requires inventory of the remaining
claims, including reports without warnings. The grouping now covers all
eligible reports independent of warnings. It does not certify independent
assertions inside every generated table, executable assertion, compressed
receipt or mixed narrative. A further claim-level check must distinguish
those from repetitions of reviewed propositions. The number of additional
material claims is unknown. The empty outside map is a partition result.

**c4 — open.** The test requires source verification and evidence class,
reproduction outcome, limits, falsifier and affected decisions for each
claim. Those fields are supplied for the reviewed groups. Further work
must check any distinct embedded claims and qualify unresolved evidence
at its original subject. A missing receipt cannot confer successful replay.
Preserve the formal mutation correction (5,054 distinguishable and 2,738
equal), 104 unresolved producer references, six unsupported RT-35 records,
24 capacity violations, four unintended VERIFIED caller targets, runtime
RSS and quota caveats, eight unverified Dafny output digests and the
archived fifth retrieval cutoff. This review changes no earlier verdict.
