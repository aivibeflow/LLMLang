# RT-33 exact scalar generation and proof reuse

VCG-07 asks whether reuse preserves the same applicability and result as clean regeneration. The [earlier proof-cache experiment](RT-33-NATIVE-VCG-REUSE.md) compares nine changed requests using a fixed typed obligation. This follow-up runs the actual [Lean path emitter](RT-33-NATIVE-VCG-SYMBOLIC-PATHS.md) against exact bodies and contracts stored by the [paired Toolchain experiment](RT-33-NATIVE-VCG-PAIRED.md). It compares a two-stage in-memory cache with a separate clean emission, query rendering and Lean check for every request.

## Scope and policy

The initial fragment contains checked I64 addition by a constant and a guarded return. The question is whether overflow can occur when the input satisfies the stored contract's inclusive range. The first key uses source and stored identities, the generator schema, module bytes and the generator's Lean build. The proof key binds the generated artifact and generation key, current target, typed domain and polarity, exact emitted wire, query pipeline, checker executable and candidate evidence policy. Separate content digests verify the bytes of both cached payloads. A trust-aware production cache would need provenance and concurrency rules beyond this local map.

```mermaid
flowchart LR
  Subject["Exact stored source and contract"] --> Generate["Versioned path artifact"]
  Generate --> Request["Typed and rendered current obligation"]
  Request --> Proof["Exact proof key and checked payload"]
  Subject --> Clean["Independently rerun emission, query rendering and Lean"]
  Proof --> Compare["Compare full artifact and proof result to clean replay"]
  Clean --> Compare
```

A cache keyed only by the formula would get more hits but would conflate a predicate with its assumptions. The experiment uses two actual archived workspaces that both store a body returning the input plus one. Their provided upper bounds differ by one. The narrow request ends at maximum I64 minus one. The widened request includes maximum I64. The emitter produces the exact same artifact and the overflow predicate is equal, while the fresh Lean replay changes from a universally checked refutation to a checked overflow witness at maximum I64.

## Results

| Sequence | Generation cache | Proof cache and clean result |
| --- | --- | --- |
| First narrow request, exact repeat, later restore | Miss, hit, hit | Refutation checked, then two exact hits |
| Wider stored contract, later exact restore | Miss, hit | Witness at maximum I64, then exact hit |
| Stored addition-by-two body | Miss | Witness at maximum I64 minus one |
| Different stored guarded body | Miss | Refutation checked under its own subject and contract |
| Different renderer, checker and policy | Three hits on unchanged generation inputs | Three proof misses. The regenerated Lean checks retain the mathematical refutation. |
| Changed cached bytes | Generated artifact refused | Proof payload refused |

All ten incremental requests agree with clean emission, exact typed/wire construction and Lean proof replay. There are six generation hits and three proof hits. The controlled renderer changes whitespace in the actual request. The checker changes from Lean 4.36.0 to 4.34.0, and the policy label change is a synthetic applicability control. The stored body, contract and scope changes are from real Toolchain captures. The [prior consumed-call premise study](RT-33-I64-CALL-PREMISE-REUSE.md) separately demonstrates the consequences of an actual changed required contract in the current production route. Together these comparisons complete the initial VCG-07 reuse profile. They do not define a production cache or its performance, concurrent retrieval, transitive invalidation or equivalence-based reuse.

## Reproduction

The [runner](VCG-REGENERATION-CACHE-01/check.py) uses CPython 3.12.14 and three independently executable stages, including the Lean 4.36.0 emitter and Lean 4.36.0 and 4.34.0 proof workers. It reads the exact preceding evidence and source artifacts at LLMLang revision `f6dabf6839f72244d7ce09399fa4e6919a17e073`. The [receipt](VCG-REGENERATION-CACHE-01/evidence.json) retains the source bindings, versions, tool and artifact hashes, actual emitted paths, query wire, generated proof and clean and cached outcomes. The diagram was reviewed against the three replay stages. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/VCG-REGENERATION-CACHE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN_436" "$LEAN_434" > "$out/cache-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/cache-$seed.json" || exit 1
done
```
