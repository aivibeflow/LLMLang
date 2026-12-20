# PC99 CBaseRefine parent-heap split result

The split built a verified intermediate heap and passed the prior
OOM point. **CBaseRefine still ran out of memory on the 16 GiB
worker before it produced a verdict.** CRefine and the four-object
inspection remained unrun. The split is experimental and
`x64-m0-upstream-refinement/c3` remains open.
[Protocol](PROTOCOL.md) · [Terminal receipt](terminal-receipt.json)

| Stage | Observed result |
| --- | --- |
| `RT38_PC99_Cut` | Passed in 34 minutes 51 seconds with one Isabelle thread. All 120 planned qualified theories completed. The 194,798,047-byte heap and its SQLite database with return code zero matched their checksums. The child preflight found only CBaseRefine pending, establishing reuse of the actual intermediate parent heap. |
| `CBaseRefine` | Completed 153 of its 218 planned theories, with no cut theories reprocessed. It finished `AInvs.ArchSchedule_AI`, where the prior unsplit run stopped. The new cgroup OOM event occurred with `Refine.InvariantsPre_H` started and unfinished. Its partial database contains no verdict row, and no CBaseRefine heap was written. |
| `CRefine` and four-object witness | Unrun because CBaseRefine lacked a successful verdict. |

[Cut heap and preflight receipt](cut-receipt.json) · [Per-theory terminal ledger](terminal-receipt.json)

The OOM and OOM-kill counters increased from 3 to 4 at 5,830.10
seconds of cumulative elapsed time. The supervisor exited 1 after
terminating the active Isabelle group. The sampled main Poly/ML RSS
fell to zero in the sample that first captured the OOM increment,
while Java and the smaller Poly/ML helper still had resident pages.
The receipt identifies the cgroup event and the supervisor
termination. The kernel victim log was unavailable. Disk remained
available. [Memory samples](memory-samples.csv)

| Sampled maximum | Intermediate cut | CBaseRefine |
| --- | ---: | ---: |
| Cgroup current | 17,178,157,056 B | 17,161,859,072 B |
| Cgroup anon | 14,754,029,568 B | 14,880,440,320 B |
| Cgroup file | 9,218,334,720 B | 3,659,530,240 B |
| Largest Poly/ML process RSS | 14,264,512,512 B | 14,332,194,816 B |
| Largest JVM process RSS | 2,512,015,360 B | 2,559,033,344 B |

Each maximum comes from its own sample. The cgroup lifetime peak
was already 17,179,926,528 bytes at launch from earlier work. The
trial sampled every ten seconds and at stage transitions. The
measurements establish a reusable boundary and a later OOM point.
The memory needed to finish CBaseRefine remains unknown.
[Resource receipts](terminal-receipt.json)

The frozen graph matched qualified theory identities, source bytes,
import edges and active options. The exact upstream inputs, strict
settings, original unsplit failure and original witness refusal
remain preserved. Checked theorem equivalence and the C-level
oracle, skip and initialization status remain unavailable. The
original design theorem readback retains its code-evaluation
oracle observation.
[Graph audit](graph.tsv) · [Original prefix recheck](post-run-prefix-check.json) ·
[Prior unsplit result](../continuation-01/RESULT.md) ·
[Prior strict witness refusal](../design-witness-oracle-guard/design-witness.log)
