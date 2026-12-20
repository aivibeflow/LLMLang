# POB-028 O1 — ordinary detached-record result and frame

- **Registry:** `contract-corpus-routing/c3`. Overall status remains **open**.
- **Baseline:** `f19868791f96dbc7644676b61c80bc19450e851b`, an exact #1098 integration revision.
- **Observation:** Two genuine ordinary role runs per candidate, exact emitted direct Z3 streams, and distinct publication decisions.
- **Scope:** Return-by-value projection of the original nonalias frame rule. Not in-place mutation, actual copy-on-write memory allocation, or heap ownership.

## Question and design

The [existing managed POB-028 experiment](../POB-028-MANAGED-FRAME/README.md) increments an exclusively held cell in place, checks the other cell, and separately rejects a shared field-role assignment. It names, but does not implement, an observably equivalent alternative that produces a new result. This experiment constructs that detached result directly. Two incoming U8 **values** represent the old cells and the returned U16/U8 record represents the new cells. There is no managed handle or aliasing input on this route. Target widening keeps 255 + 1 representable; this is not wraparound arithmetic.

The [protocol](protocol.json), [subjects and single clause](subjects.json), and [independent finite relation](oracle.py) were published at [cc01cb94](https://github.com/aivibeflow/LLMLang/commit/cc01cb940ebf220538954b4f6cac1d3508e1716e). The [runner](run.py) and [assertion audit](audit.py) were frozen at [248c8b60](https://github.com/aivibeflow/LLMLang/commit/248c8b602c058d6fd9648501fe6b33675b6f83c8) before the first ordinary request. Reference and local-binding variants return `(target + 1, other)`. The frame-only control retains the exact target expression and writes zero instead of returning the old other value. The independent relation covers all nine nonalias benchmark pairs and all 65,536 U8 pairs. The mutation is wrong on 6/9 and 65,280/65,536 respectively, never on the target. These counts are independent finite comparisons of value expressions, not native execution counts.

The ordinary runner uses new local catalogs, the same provided and public clause for all three subjects, and exact selected function, record, interface, and rule readback. A transparent wrapper forwards actual direct state-solver input rather than providing its own proof. The held signatures and subject digests remain distinct from the scope of refused roles. No artifact was published to an external package registry.

## Results per seed

| Frozen source | Body and public roles | Preview direct Z3 checks | Additional checks on required commit | Required commit |
| --- | --- | ---: | ---: | --- |
| Reference, direct literal | Both VERIFIED | 2 (one distinct query, UNSAT) | 0 | Local snapshot published |
| Frame-zero mutation | Both REJECTED | 2 (one distinct query, SAT) | 2 | VerificationFailed |
| Equivalent local-binding source | Both UNSUPPORTED | 0 | 0 | VerificationFailed |

The actual query parser validated both U8 input bounds, the U16 widening and addition bounds, and both result field equalities. Independently replaying the captured solver query without its transport framing and with its fixed 5,000 ms timeout retained returned UNSAT for the reference and SAT for the seeded control. The two supported proof roles had the *same* assertion bytes within each candidate despite different obligation IDs; they do not represent independent evidence. The role-bound ordinary countermodel gives target 0 and other 1; the required pair is (1,1), the emitted subject's pair (1,0), confirming that just the frame fails. The local-binding constructor returned two explicit unsupported role diagnostics with no solver input; that is a recognition limitation, not a known incorrect program, timeout, or checked obligation. No backend outcome was inferred for it.

The stored inputs and ordinary receipts are in the [seed 37 observation](observations-37.json) and [seed 91 observation](observations-91.json). They retain exact live query bytes and response evidence; only the fresh local package path is replaced with a placeholder. The [binding audit](binding-audit.py) also joins both distinct reference obligations to four actual VERIFIED rows in each [committed package receipt](publication-37.json) ([seed 91](publication-91.json)); none carries a proof certificate. Run IDs and timestamps need not be the same. Both seeds independently produce exactly the same [normalized route summary](summary.json) and [publication summary](publication-summary.json). Neither seed is a separate benchmark family or a claim of source-machine correspondence.

## Reproduce

Built stock server once from the exact baseline using Rust/Cargo 1.85.1 and offline `--locked`, with [exact input and solver identities](build-inputs.txt), and [observed build log](build-observed.log). Z3 is 4.13.3. No compiler, verifier, or research registry changes. Build time was 2m22s on this host and is not a speed comparison.

~~~sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB028-DETACHED-FRAME-01
scratch=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" "$PWD" "$LLMLANG_SERVER" \
    "$scratch/seed$seed" "$scratch/raw-$seed.json"
done
python3 -B "$study/collect.py" "$scratch"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/audit.py" \
    "$scratch/observations-$seed.json" "$Z3" | cmp "$study/summary.json" -
  PYTHONHASHSEED="$seed" python3 -B "$study/binding-audit.py" \
    "$scratch/observations-$seed.json" "$scratch/publication-$seed.json" \
    | cmp "$study/publication-summary.json" -
done
~~~

Use the baseline's exact server/test helpers and scripts in this evidence revision. The observed result complements the in-place reference under its own distinct assumptions. It addresses neither the [three exact residual generated roles](../C3-RESIDUAL-REVIEW.md) nor general verifier, runtime, or language correctness. No Astra review was run.
