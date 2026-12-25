# RT-00 runtime and systems evidence review

**Stage 0 corpus-claim-evidence c3 and c4 remain open.** The pinned
runtime direction has no outstanding document intervals. Ordinary
admission still permits a second child while the first holds a grant.
The allocator data support a local throughput ranking but violate a
tempting interpretation of the memory columns. The design theorem export
retains an oracle and the later C refinement attempts remain incomplete.
These findings constrain decisions without changing an ADR.

## Denominator and reproduction

The [protocol](RUNTIME-RESIDUAL-01/protocol.md) was published at
`c799865dbcfc07cdfe6a25ae8728bc1bdec9c588` before collecting results.
The [inventory](CLAIM-INVENTORY-01/inventory.jsonl) blob
`a53afb2e2e0629bc80295b0a49909bf758990ca4` and
[prior remainder](TOOLCHAIN-RESIDUAL-01/ledger.json) at
`ae726de8ed5cb63e5949df1518b53cf51abb6982` determine eligibility.
The original runtime tree is `beb8040651bdafb8ad5eb2f39870a3289b595998`
at `6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9`.

| Family | Groups | Outstanding lines | Earlier records in partials | Supporting paths |
| --- | ---: | ---: | ---: | ---: |
| RT-10 | 46 | 2,694 | 0 | 101 |
| RT-25 | 15 | 647 | 48 | 57 |
| RT-26 | 38 | 2,596 | 20 | 195 |
| RT-37 | 23 | 1,333 | 0 | 130 |
| RT-38 | 103 | 7,901 | 0 | 659 |
| Guides, pthread and prototypes | 5 | 260 | 0 | 12 |
| Total | 230 | 15,431 | 68 | 1,154 |

The [review](RUNTIME-RESIDUAL-01/review.psv) groups related claims by
document, with evidence class, bounded conclusion, disconfirming case or
unsafe inference, and affected decision. The [ledger](RUNTIME-RESIDUAL-01/ledger.json)
expands each numbered group with its source, outcome, prior records and
exact intervals. Span hashes join inclusive source lines with LF and no
added terminator. Full byte hashes and Git identities are separate.
[Decision details](RUNTIME-RESIDUAL-01/decisions.psv) distinguish 36
narrower assertions in 26 groups where transferring a result could change
the decision. These are nested assessments, not additional coverage.

The 205 pending and 25 partial documents contribute 294 intervals. Preserve
48 RT-25 and 20 values-cleanup records in partials. Context zero retains
the already covered RT-38 PC99 SMP handoff report (15 records, 133 lines).
Together with 1,154 supporting paths (1,113 blobs) this accounts for all
1,385 paths. The [context map](RUNTIME-RESIDUAL-01/contexts.txt) associates
189 packages by provenance. Shared inputs do not multiply observations.
Groups 2–9, 45, 57, 79, 101, 144 and 227–229 have no assigned local
package. Keep their attributions at source strength. The 1,577 direct
inline matches preserve source lines, target identities and fragments.
They do not validate anchors or establish execution.

[Source checks](RUNTIME-RESIDUAL-01/check.py) resolve 641 in-direction
and 121 other repository references from selected path-labelled plain
JSON SHA-256 fields, all matching across 265 distinct target/hash pairs.
Producer context matters. In 72, raw-37 and raw-91 point back through
PRIOR to the admission-credit checker. In 109 the timer receipt names
the closure runner as run.py and its own as timer-run.py. Substitution of
adjacent files would create three spurious mismatches. Keep 117 fields in
`outside_join`, including vendor, tool, generated and workbench references.
This scan makes no completeness claim for compressed records, unlabelled
digests or all possible file extensions.

## Decision checks

[Controls](RUNTIME-RESIDUAL-01/controls.py) distinguish 29 groups with
additional checks from source-only review. Counts below describe retained
observations or finite calculations. No new compiler, solver, proof,
model, native, emulator or board execution was performed.

### Cancellation, memory ordering and progress

* In 10, direct cleanup publishes a terminal result before close in 12
  of 18 schedules, protected cleanup in zero of 18. This tests the
  sampled cancellation paths only. For 11, none of six sequential orders
  permits two zero reads. The two archived batches of 900,000 trials
  each contain 15 and 32 such outcomes under relaxed ordering, 7 and 26
  under release/acquire and none under sequential consistency. The
  finite absence alone cannot prove the memory specification.
* For 29 and 31 the continuation input hash binds the readv receipt.
  Reconstructing buffers, unread suffix, count and error gives 64 progress,
  36 zero-request, four would-block and four EOF cases. Resuming after
  three bytes at the tracked cursor preserves abcdefg. Retrying the whole
  vector leaves defg and three untouched positions despite an empty pipe.
  A native premise violation would invalidate transfer of the abstract
  prefix result.
* Group 40 reconciles 14,580 resumed comparisons including 13,319
  restorations. For 42 the 405 trees at 13 budgets give 5,265 comparisons.
  Zero source-step disagreements coexist with 1,280 opcode discrepancies.
  Changing the metering unit changes the observed contract.

### Allocation, quota reachability and cost attribution

Group 61 supplements the earlier churn audit. Recomputing millions of
operations per second as operations times 1,000 divided by elapsed
nanoseconds, then taking seven process medians per configuration across
56 cells, puts gperftools first in 14 of 14 workload comparisons.
This does not generalize to other allocators or hosts. **In 85 of 392 rows
live_rss_kib exceeds peak_rss_kib**, by up to 252 KiB. The observers in
`RT-25/TCMALLOC-CHURN-01/churn.c` lines 69, 176 and 206 use smaps_rollup
Rss and status VmHWM. The rows disprove treating the columns as a common
measurement with a strict upper bound. The cause remains unverified.

In 64–65, both seeds admit B for three bytes before and after acknowledgment
while A holds credit in an open scope. Closing prevents polling. The
reference provider holding three of five denies B until two bytes settle.
[Historical checks](RUNTIME-RESIDUAL-01/history.py) compare 11 source pins,
51 scoped coordinates and the Linux read bindings per tree at
`153976c60f209f761da543f3a8b7e3e3760287f9`,
`b617cd30bd2c407cb17679585d8855d7b9f540eb`, the corpus and main snapshot
`dee9cf9e6024dabe69e74587fa616e13ca99aa63`.
The inspected read_exact route goes through stdlib IO read to syscall
read. Ordinary lowering excludes the mediated adapters and submission
checks closure or dispatch abort. An enforced per-child grant on that
route would change the conclusion. This is bounded source applicability.

For 66, chronology runs from protocol 4b177439 through fixture feec7401
and retry e62d542a to publication 283e461d. Both input manifests match.
The first failure text lost a trailing blank line. The first O0 late
unwrap failed at line 158 before O3. OffloadUnavailable is the original
attribution. The revised ten traces over five modes and two optimization
levels give 38 logical bytes in 14 deliveries versus 80 bytes in 20 UDP
dequeues. Six cases leave only B charged three. Four charge A two before
acknowledgment and finish at five. None demonstrates held-through-ack
then delivery. Poll brackets for A and B cover 18 and 30 polls
(1,088,112 and 467,420 ns), delegate brackets ten each (1,155,751 and
412,836 ns). They cannot authenticate callback identity or bound CPU.
Similarly 99 gives 1,104 consumed versus 1,504 copied and 2,208 alias-summed
bytes over 256 phases on 32 connections. In 100, 18 wakes cover 60 periods.

### Device and kernel boundaries

* Group 106 preserves neighboring pending masks 2 and 1 with directed
  clears versus zero and zero with OR-back. In 120 the three profiles,
  seven scenarios and two modes give 42 host rows. Premature reuse is
  refused in 18 of 21 relevant rows, with start-error exceptions.
  In 114 the required 80,000 and 160,000 ticks meet observed zeros
  and final pre-start refusal. Preserve the earlier incomplete F407
  observation. In 115 three matching SDK archive hashes extend earlier
  ESP32 object evidence to linking only. None establishes physical DMA.
* In 125 eight CPUID profiles determine feature masks. In 134 the PAT
  transform checks 66 basis and boundary values per kernel and no accesses
  on the absent branch. In 131 only 14 of 448 linked sites per image carry
  observations including controls. Keep 126's coarse and detailed combined
  startup endpoints distinct. In 133 passive logs give 12 combined accepts
  at two instruction rates and three quanta, two keep accepts at quantum
  four and two failures at sixteen with zero-tick SIPI before reset/wait.
  A final vector alone would hide those failures.
* In 143 both stock configurations have 50 device and zero usable
  descriptors. The child Yield observation belongs to a separate profile.
  In 147 independently counting linear extensions admits 2 of 5,040 CPU
  orders and 12 of 362,880 device orders. Removing remote acknowledgment
  adds 4 and 12 respectively, dropping visibility adds 0 and 44, early
  wake adds 10 and 84. Hardware compliance remains open. In 184 the
  4,320 boundary and 1,024 priority cases retain their unchecked build
  qualification. In 230 the 17-state candidate is bounded by four mutant
  failures.

### Proof chain and trust

Group 219 records four attempts with 6, 8, 11 and 12 of 16 passes.
The last exits 124 at CKernel. Retain the PDF failure in 206 and ExecSpec
retry in 208 separately. The raw Refine export has 26 immediate entries
but eight distinct names, proof detail zero, skip_proof false, one
transitive Code_Generator.holds_by_evaluation oracle and initialization
assumptions KernelInit_AI.akernel_init_invs and KernelInit_R.init_refinement.
The zero-oracle guard rejected it.

In 222 CKernel subsequently passed but CBaseRefine ran out of memory
with 174 finished and ArchSchedule_AI unfinished. In 224 the 120-theory
parent finished. The child completed ArchSchedule_AI but finished only
153 of 218, with one started and 64 unstarted. No heap verdict row was
available. OOM and kill counts rose from three to four. Sampled Poly,
Java and cgroup highs were 14,332,194,816, 2,559,033,344 and
17,178,157,056 bytes. Pooling the builds would invent progress through
CRefine and its witness. In 225 the 710 paths comprise 168 direct,
385 imported, 71 regenerated and 86 ML files. The 13 axiomatizations,
65 oops, one oracle registration and two Skip_Proof calls are source
markers. Only dependency evidence can connect them to a theorem.

## Validation and residual

Run at repository root with full historical Git objects available.

```sh
audit=research/research-management/RT-00/RUNTIME-RESIDUAL-01
python3 -B "$audit/check.py"
python3 -B "$audit/validate.py" --original
```

[Validation](RUNTIME-RESIDUAL-01/validate.py) rejects 31 mutations including
lost exclusions, duplicated or missing intervals, changed claims, context
transfers, lost unresolved evidence and invented admissions or verdicts.
Omitting --original skips historical comparisons. Neither mode establishes
every nested proposition through independent execution.

Preserve all formal, language, management and toolchain findings, including
104 unresolved producer references, six RT-35 records without separate
support, 24 capacity violations and four unintended VERIFIED caller targets.
The remaining 401 documents (373 pending, 28 partial) span 32,960 lines
with 1,600 supporting candidates. Semantic representation contributes
152 documents, 13,336 lines and 361 candidates. Compiler and translation
contributes 138, 9,300 and 807. The remaining seven areas contribute
111, 10,324 and 432. See ledger.outside for the exact split.
