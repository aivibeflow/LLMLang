# Paired contract calibration for T56–T69

RT-01, `sealed-assignment-calibration`, c2 and c3, 2026-12-25. Partial executable
evidence only. Both criteria remain open. No admission or language decision.

## Question and freeze

Can one changed obligation per case be distinguished on the seven frozen
projects while isolating author and audit starters? The [protocol](PAIRED-SEALED-01/protocol.md)
and [private input commitments](PAIRED-SEALED-01/freeze.json) were pushed at
`d46219c6052f52249110c20161b4addf433ce13e` on
`work-1098-sealed-calibration-dec25` and checked by remote ref before observation.
The baseline is `45563ba0408379ec63b2430055c9bbe4d0b5189b`. Preserve that
protocol commit in integration. Publication on the shared study branch has
not been checked. The comparison rejects a missing or indistinguishable
control or a starter that fails its file or role checks.

The public development set consists of the [unchanged briefs and project
checks](RT-01-CONTRACT-ONLY-PUBLIC-ORACLES.md). The restricted set contains
ten different amendments per pair. Each changed requirement, distinguishing
probe, expected observation and two role packets were frozen together before
running the checks. The same frozen project bytes deliberately recur across
roles and splits. The changed assignment is the unit of separation. Individual
argument values can overlap public grids. No new project or independent sample
is inferred from a different packet, invocation or seed.

## Findings

The [public receipt](PAIRED-SEALED-01/public.json) binds 73 exports for 69
tasks, including all five T30 prefixes, and the byte-identical regenerated
public semantic receipt. For T01–T55 this checks brief disclosure only.
For T56–T69 the ordinary prepare command supplied the frozen project and
separate role brief. The [sealed aggregate](PAIRED-SEALED-01/aggregate.json)
contains salted commitments and counts only.

| Pair | Observation compared | Changed reference matches | Omission distinguished | Isolated packets |
|---|---|---:|---:|---:|
| T56–T57 | Direct offer or checkout with label | 10/10 | 10/10 | 20 |
| T58–T59 | Transfer status, balances and journal | 10/10 | 10/10 | 20 |
| T60–T61 | Required output structure with preserved execution | 10/10 | 10/10 | 20 |
| T62–T63 | Resolution status and receipt index | 10/10 | 10/10 | 20 |
| T64–T65 | Commit reply and returned server | 10/10 | 10/10 | 20 |
| T66–T67 | Sequential publication reply and durable log | 10/10 | 10/10 | 20 |
| T68–T69 | Interpreted process bytes and exit status | 10/10 | 10/10 | 20 |

The organizer compared hand-derived expected values with executable policy
changes, the same reference without the amendment, and the original fixture.
Reference controls account for known parent defects where relevant. All 70
frozen observations also differed from the amended references. This deliberate
selection provides no clean-body balance. Each project had five intended
clean and five faulty audit clause sets. These are construction counts.
Clause priority has a recurring textual cue. Independent semantic adjudication
of complete contracts, alternative legal implementations and every supplied
clause is outstanding. No author or audit response was generated or scored.

The [opening check](PAIRED-SEALED-01/audit.py) independently recomputed counts
and exact record bindings from the restricted observations. It checked unique
rule text, role parity, unchanged projects and separation from public briefs.
It cannot establish semantic independence by digest. An additional organizer
check compared the two lowering encodings using the frozen machine for every
signed eight-bit start on ten probes. All 2,560 comparisons preserved the
complete observation. The original encoding was legal under the parent
shape constraints but violated the new restriction in each case. An initial
supplemental pricing check missed the ordinary zero label in its lookup
and stopped. After adding that branch the supplemental checks passed on the
same records. No frozen case, runner or expected observation changed.

## Custody and limits

The runner, openings and raw records are mode 0600 in a mode 0700 organizer
directory outside the checkout. Each role directory was created fresh and
contained only its brief and a read-only project. No participant process ran.
These file checks establish neither OS sandbox isolation nor durable custody.
The public audit cannot recover or independently verify private outcomes.
There were two identical runs and zero participant attempts, retries or scores.
Time and monetary costs were not measured.

The [contract-only route](../../../agent-test-tasks/CONTRACT-ONLY.md) assigns
six Python models and one source snapshot. The calculator uses the pinned
source interpreter. No native verification, proof, live storage or concurrent
driver was tested. These targeted witnesses do not cover all interactions
in the [suggested matrix](../../../agent-test-tasks/VARIANTS.md), especially
paired history conditions, direct calculator helpers and overlapping calls.
They qualify no confirmation set. Before admission commission independent
review of the full rules, remove predictable clause cues, balance conforming
and defective bodies, exercise the missing interactions and secure durable
custody. Reserve fresh confirmation cases.

The [roster](RT-01-PUBLIC-CALIBRATION-ROSTER.md) and [T15 checkpoint](RT-01-T15-SEALED-PROMOTION.md)
remain distinct evidence. No prior T01–T15 openings were revalidated.
T16–T30 still need private lifecycle and upgrade changes with working parent
chains. T31–T40 need concurrency and distributed histories. T41–T55 need
fresh formal and implementation controls through their assigned routes.
Start with T16 single and split returns through the maintained refund path.
For this block 140 role variants were prepared across 70 shared changes,
70 received one differential check each, and zero were admitted.

## Reproduction

Use CPython 3.12.14 with baseline Git objects present. Repeat with seed 91.
The public checker rejects extra, missing, linked and substituted files.
The aggregate audit challenges omission, duplication, stale revision,
changed counts and wrong task identity.

```sh
study=research/language-design/RT-01/PAIRED-SEALED-01
out=$(mktemp)
PYTHONHASHSEED=37 python3 -B "$study/check.py" > "$out"
cmp "$study/public.json" "$out"
python3 -B "$study/audit.py"
python3 -B -m unittest discover -s agent-test-tasks -q
```

Only a custodian with the original restricted directory can also run
`python3 -B "$study/audit.py" "$ORGANIZER_ROOT"`. Keep the private runner,
observations and openings outside any participant mount.
