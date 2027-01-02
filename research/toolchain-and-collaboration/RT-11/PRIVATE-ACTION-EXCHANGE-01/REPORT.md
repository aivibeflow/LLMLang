# Private build exchange saved ten compiler launches without reducing total RPC time

**RT-11 · PRIVATE-ACTION-EXCHANGE-01 · build-action-authority/c2 · 2026-12-26**

The opt-in [RUSTC adapter](../../../../draft/build/server/native_action_exchange.py)
served ten ELF files from other authorized MCP processes on one trusted
Linux x86-64 host. All 26 successful exchange/cold pairs agreed on the
complete ELF, generated header and both export probes. The four remaining
pairs refused missing or malformed archives before lookup. The [registered
test](protocol.md) is met for this profile.

## What could be shared

The [pipeline diagram](protocol.md#scope-and-hypothesis) shows the
boundary. The server selected and validated current inputs before lookup.
A private loopback broker held complete ELF results. Each consumer
generated its own header. The cold arm used a new daemon and invoked
the compiler driver directly. Each series used four exchange daemons
and 15 cold daemons. The server timing label rustc includes the adapter.
Launch counts below use the separate [physical observer](compiler.py).

| Intervention in each series | Exchange result | Cold control |
| --- | --- | --- |
| Prime with A before B | Compile and admit A | Compile A |
| Exact, unused slot changed, restore, recover | Four hits on A | Compile A four times |
| Selected slot changes to D | Miss, reader publication denied | Compile D |
| Reverse A and B search order | Miss, reader publication denied | Compile B |
| Seed reversed order, then read | Second publisher admits B, reader hits | Compile B twice |
| Withdraw reader, then original publisher separately | Denied read, then revoked entry, both compile locally | Compile A twice |
| Reverse registry coordinates | Local compile with no broker traffic | Compile A |
| Change compiler driver at same path | Miss, reader publication denied | Compile with changed driver |
| Remove both slots, then install invalid first archive | Two refusals, no backend start | Same two refusals |

The first probe returned 41. The second returned 8 for A, 16 for B and
32 for D. Changing the unused slot preserved the selected staged bytes.
Reversing lookup order with identical slot contents selected B. The
matching ELF digest prefixes were `566bfc6d0`, `d0add0673` and
`51bd25c25` for A, B and D respectively. Earlier A files remained
in the reader directory during refusals. Neither refusal delivered or
probed those files. Restoration reauthorized the original entry.

The registry intervention changed the adapter's registry input and
independently attempted an import with a reversed registry digest in
both arms. All four such imports failed validation. The repository's
append-only registry and the package edition stayed fixed. The changed
driver added `-C codegen-units=1` to the same rustc release. Although
its ELF matched A, its different executable identity caused a miss.

Lowering, C preparation, staging and optimized linking were repeatable
by observed content for the corresponding inputs. Resolution depended
on slot order and presence. Publication and retrieval depended on
current authority even at the same action key. Timing, daemon paths
and authority identities were state dependent. No deterministic
classification is inferred for other profiles or ambient tool changes.

## Encodings and independent controls

The [audit](audit.py) used the actual cold compiler source, arguments,
staged archive bytes, executable inventory, registry and environment
to reconstruct keys. It checked imported snapshots, direct C oracle
results, broker events, producer and reader identities, live byte
comparisons, file digests and probes. The following counts were the
same in each series. An alias joins distinct exact input identities.
A split separates equivalent ones. The denominator is 78 dependent
pairwise contrasts among 13 successful requests per series.

| Encoding | Aliases | Splits |
| --- | ---: | ---: |
| Sorted compact action JSON, reference | 0 | 0 |
| Length-framed fields | 0 | 0 |
| Request alone | 54 | 0 |
| Slot map without search order or tool and registry context | 37 | 6 |
| Ordered full slot inventory with registry and compiler | 0 | 6 |
| Action without compiler digest | 7 | 0 |

The whole-slot encoding split unchanged selected inputs when unused
content changed. Neither an equal request nor equal output establishes
permission. All 14 mutations per series were rejected, covering a
spurious launch, wrong broker event, changed slot or order, denial,
revocation, registry, tool, absent and malformed cases, stale probe
and product, dropped row and duplicate. The independent checker shares
the raw captures and prior [static search checks](../STATIC-SEARCH-ORDER-01/audit.py).
It is not an external review or separate kernel process trace.

## Costs of all 30 pairs

[First](first.json.gz) · [Replay](replay.json.gz) · [Per-pair nanoseconds and encoding counts](audit.jsonl) ·
[Totals script](totals.py) · [Command receipts](commands.jsonl)

Each row includes 15 requests and two refusals. Preparation is outside
the RPC interval. The final column is the subset of the five phases
that hit in the exchange arm and their five cold counterparts.

| Series | Arm | Backend starts | Preparation ms | RPC ms | Hit-phase RPC ms |
| --- | --- | ---: | ---: | ---: | ---: |
| First | Exchange | 8 | 7519.843 | 20322.489 | 5050.920 |
| First | Cold | 13 | 7058.769 | 12984.172 | 5558.237 |
| Replay | Exchange | 8 | 5667.134 | 13157.731 | 1845.855 |
| Replay | Cold | 13 | 5987.176 | 12539.824 | 5728.256 |

The hit phases took less aggregate RPC time in both series. Including
misses, refusals and fallback work reversed that comparison. The study
did not isolate the cost of the adapter from host scheduling or order.
Setup took 3.150 and 3.443 s within internal totals of 69.002 and
49.602 s. Outer preflight, first, replay and audit took 2.232,
70.062, 50.316 and 0.948 s respectively, totaling 123.559 s before
rounding. All exited zero. There were no retries, exclusions, new
server builds or paid services. Development and reporting were outside
the timers. Fixed exchange-first order on one graph supplies no
independent-task uncertainty estimate or general speedup claim.

## Publication, reproduction and limitations

The coordinator confirmed [PR #1102](https://github.com/aivibeflow/LLMLang/pull/1102)
publication before collection. [Preflight](preflight.log) recorded
the matching shared branch and clean detached checkout at
`364147f056b4647410a60bf097869a5d7e94989f`, tree
`4542aecd5247f54d4080e09328bc3f6b230d2bcb`. The [schedule](schedule.json),
[runner](run.py), [harness](harness.py), [prior inputs](../STATIC-SEARCH-ORDER-01/inputs.json)
and [previous server receipt](../FIXED-TOOLCHAIN-REUSE-01/commands.jsonl)
identify the exact dependencies. No amendment or held-out selection.
The same retained server was used throughout. The before and after
inventories matched for named tools and 45 selected system files.

For new collection follow the pinned protocol. To inspect the archived
evidence from the result checkout, the checker command produces the two
JSON records in [audit.jsonl](audit.jsonl). The second command prints
the cost totals, individual pair intervals and observed ELF hashes.

~~~sh
d=research/toolchain-and-collaboration/RT-11/PRIVATE-ACTION-EXCHANGE-01
PIN=364147f056b4647410a60bf097869a5d7e94989f
timeout 180 python3 -B "$d/audit.py" "$PIN" "$d/first.json.gz" "$d/replay.json.gz"
python3 -B "$d/totals.py"
~~~

The test transferred executable bytes between distinct processes on a
single trusted host. It used disposable peer keys and recorded public
identifiers only. It provides no cross-host security evidence, transport
confidentiality, hostile-user isolation, exhaustive dependency coverage
or proof of immutable reads. Keep multi-host deployment, full toolchain
closure and transactional publication across multiple outputs outside
this result. A next test would vary one linker dependency independently
on a second controlled image and compare discovery before admission.

```research-verdict
{
  "study": "build-action-authority",
  "criterion": "c2",
  "protocol": {"commit": "364147f056b4647410a60bf097869a5d7e94989f", "path": "research/toolchain-and-collaboration/RT-11/PRIVATE-ACTION-EXCHANGE-01/protocol.md"},
  "observations": [
    "research/toolchain-and-collaboration/RT-11/PRIVATE-ACTION-EXCHANGE-01/first.json.gz",
    "research/toolchain-and-collaboration/RT-11/PRIVATE-ACTION-EXCHANGE-01/replay.json.gz"
  ],
  "independent_check": "research/toolchain-and-collaboration/RT-11/PRIVATE-ACTION-EXCHANGE-01/audit.py",
  "controls": "Both series rejected fourteen receipt mutations, denied unauthorized reads and writes, bypassed a reversed registry and refused missing or malformed dependencies.",
  "paired_analysis": "Twenty-six delivered pairs agreed on both files and probes. Four refusal pairs agreed. Both series used one graph and fixed order.",
  "cost": "Sixteen exchange and twenty-six cold backend launches. Preflight, collection and audit totaled 123.559 seconds. Aggregate exchange RPC time was higher in both series.",
  "outcome": "Ten authorized cross-process hits avoided compilation. Framed and JSON keys agreed on all 78 contrasts per series. Weaker encodings aliased distinct inputs or split equivalent ones.",
  "limitations": "Trusted Linux x86-64 loopback processes and one optimized cdylib profile. No cross-host security, full dependency closure or general speedup claim."
}
```
