# Local generation of closed sequence verification conditions

Baseline `7746a192a867bd8d5301a85051db4da496229673`.
Implementation `ef86e33ecc81c4e6a0e2e1c70a80803128855ce7`.

## What repeated

The workspace backend already retains a complete plan in memory. Warm
verification and commit did no new sequence generation. A cold plan
called the same pure generators for multiple obligation roles, and a
restart rebuilt the plan even with eligible local verification runs.
Those runs need the current obligation and context to establish a hit.

[Sequence generation](../src/server/sequence_proof/generation.rs) now
uses the existing ADR-069 local generation store for successful condition
strings from canonical byte programs, scalar framing and the enumerated
stdlib traversal cases. The generator can read only its explicit input.
The v1 key covers language and registry, exact implementation and code
row including target, resolved signature, provided contract hash and
row, rule, generator choice and applicable traversal name and source.
The whole input is conservative. Even presentation differences in the
code row may miss. The existing 32-entry memory cache and bounded local
disk slots apply, including integrity checks, server image identity,
four slot probes and a 512 KiB write bound. Replacement clears memory.

Provider-dependent generators and the separate filter and zip jobs remain outside
this path. Current publication reads, admission, selected bindings and
provider checks still run. Call and refinement envelopes, consumed
premises, target eligibility and checker identity are checked separately
for proof reuse. Changing a solver alone need not change generated text.
There is no new verdict, receipt format or package authority.

## Paired Linux MCP replay

From `draft/build/server` build each revision with
`CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=128 cargo build --locked --features unified-conformance --bin llmlang-server`.
Save separate absolute binary paths in base and candidate. Run the
candidate's driver on two available CPUs.

```sh
work=$(mktemp -d)
taskset -c 0 python3 -Bu tests/verification_condition_generation.py "$base" "$candidate" "$work" file &
pid=$!
taskset -c 2 python3 -Bu tests/verification_condition_generation.py "$base" "$candidate" "$work" sqlite
wait "$pid"
```

Each build and store ran 31 requests including maintained imports,
same-pin apply, stdlib and bootstrap_spg_framing cold and warm verify,
commit and restart, plus numeric authoring and a deliberate mutant.
The driver compares all request identities and outcomes, 17 operation
journal records, sampled exact sequence obligation/context pairs and
all 140 source/index file digests before destructive test cases.
Verification run dumps and indexes vary with time and checker.
Sorted JSON source map SHA-256 was
`c5e31599619fa03e9f42a5d3da1773c7405d898693bee7258a79f6228cc64c59`.
Example matched sequence obligation
`7ed519a13d22a9a665b475ea53916e4a69a596b8e5993b6a2d4307b5742e05ba`
used context
`0823ed1f77eaf7e5ccf5c0613e34e28b9b858f82e3116a7c3639aa635eee352a`.
Trace sampling is capped at 32 events per operation.

Per store the two plans requested 236 strings each. The old sites
generated unconditionally, so 472 baseline calls are inferred from
the identical plan paths. The new timing probes counted 51 generations
cold and zero on restart. Each pass had 185 memory hits. Restart also
restored 51 disk entries. This avoids 421 of 472 generations (89.2%).
All generation hits/misses went from 69/18 to 490/69, disk from 6/4 to
57/55. Other counters matched on both stores.

* Direct Z3 starts remained 80 (10 import, 3 stdlib, 52 framing,
  5 positive numeric and 10 mutant). Boogie batches remained one.
* Verdict hits/misses were 406/73. History consumed 156 local rows
  (52 each warm, commit and restart), zero package rows and zero
  certificate rechecks. Of 96 misses, 60 were absent and 36 unadmitted.
* Each run still performed 221 scans, 900 function validations, 791
  signature parses, 157 named parses, 218 owner graph builds and 12
  workspace obligation preparations.

Final pair, milliseconds. Inclusive stages overlap. The baseline had
no separate pure generation timer.

| Store | Framing cold preparation | Restart preparation | All workspace obligations | New lookup incl. generation, cold / restart | New generation alone, cold / restart |
| --- | --- | --- | --- | --- | --- |
| File | 515 → 419 | 554 → 410 | 1444 → 1193 | 81 / 20 | 52 / 0 |
| SQLite | 593 → 446 | 513 → 334 | 1497 → 1115 | 83 / 18 | 50 / 0 |

Total request wall / CPU seconds varied across two paired runs.

| Store | First baseline | First candidate | Final baseline | Final candidate |
| --- | --- | --- | --- | --- |
| File | 49.81 / 47.19 | 47.36 / 44.56 | 47.04 / 44.42 | 52.16 / 49.67 |
| SQLite | 44.27 / 41.77 | 44.01 / 41.65 | 51.48 / 48.71 | 43.33 / 40.94 |

Both pairs reduced framing preparation time. The final File commit
alone rose from 6.72 to 10.57 s without requesting any sequence
conditions. No reliable whole-workflow speedup follows. Owner graph
builds still cost 3.55–4.44 s per run versus 14–18 ms for signature
parsing in the final pair.

## Controls

* Damage all generation entries, remove the directory, then reopen
  again. The three restarts regenerate 51, 51 and zero strings with
  identical sampled evidence, 52 local rows and zero solver starts.
* Re-author the actual pinned header through MCP. A portable target
  requires a distinct implementation and fresh generation. Reject
  the wrong length guard and wrong provided contract. Restart restores
  the query. A changed executable image forces generation and checking.
* Adding a stdlib binding invalidates the old framing selection.
  File-buffer admission pins both OPEN_STDLIB and OPEN_INPUTS, so the
  new selection is correctly refused. A separate package combining
  the same header with a scalar public call accepts a compatible
  implementation replacement after explicit repin and verification.
  The stale selection fails and unchanged header generation stays at zero.
* Additional focused controls passed in verification_generation_target,
  verification_reuse_target, verification_record_checks_target,
  record_layout_size_target, unified_selected_repin_e2e and
  exact_layout_target.check_exact_layouts (Linux O0/O3). Layout and
  changed-premise checks remain on their existing independent routes.
