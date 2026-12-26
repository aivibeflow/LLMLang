# RT-33 — Stock Boolean decoder and witness conformance

**Study:** `smt-07-12-proof-checker/c3`. **Experiment:** BOOL-DECODER-CONFORMANCE-01.
**Disposition:** bounded implementation evidence; c3 open. No production changes.

## Scope and method

The [native typed LRAT trace](RT-33-LLMLANG-LRAT-NATIVE-TRACE.md), [text bounds](RT-33-LRAT-RESOURCE-BOUNDARIES.md), and [guard lemmas](RT-33-LRAT-DIMACS-GUARD-LEMMAS.md) address a different decoder. This control asks whether the stock propositional sequence checker, `llmlang-bool-enumeration/v1`, distinguishes valid Boolean input from malformed/unsupported syntax and an invalid or incomplete witness list. The [protocol](BOOL-DECODER-CONFORMANCE-01/protocol.json) was published and read back at `8bd713d328fdadfa37f25de95b8386ee1c0d2cae` before compiling. The harness and audit were frozen through `0c012e44ef4b3231110b3ef57340207d81551b54`.

Input is the exact [stock source](https://github.com/aivibeflow/LLMLang/blob/90f937cdae2adfe0459ae59a4dedc8f428e28e8d/draft/src/server/boolean_certificates.rs), Git blob `1f17975b5a2d09bf42b8d1260907dfb97c5cc466`. The harness verifies that identity, extracts the unchanged `Term` and `Query` implementations and two named constants, and compiles them with stock Rust 1.85.1 (LLVM 19.1.7) at O0 and O3. A small argument/observation driver provides the fixture inputs. This invokes the actual parser and checker functions, not an alternative parser, but does not link the daemon/sequence lowering, certificate storage, or external checker API.

The core formula is `x ∧ ¬x`. In declaration order, for false and true respectively, the independently expected false assertions are indices 0 and 1. With `x ∧ x`, true is a satisfying control, so there can be no witness list covering both valuations. The eight-variable boundary uses one always-false assertion so the expected witness is independently 256 index-zero bytes. The wire-length control only appends ASCII spaces to the admitted text. No general-purpose solver, solver enhancement, or hostile input is involved.

~~~mermaid
flowchart LR
    A["Fixed small Boolean wire"] --> P["Stock parse"]
    P -->|Outside parsed profile| N["No decoded query"]
    P -->|Decoded| C["Check finite witness list"]
    C --> D["Exact scope outcome"]
    O["Frozen independent Boolean observations"] --> D
~~~

## Observed results

| Input family | O0 and O3 |
| --- | --- |
| Correct two-valuation reference | Decoded; matching two-byte proof accepted |
| Nonexistent assertion index 2; existing but wrong index | Both decoded; both supplied proofs refused |
| Missing final valuation witness; one trailing proof byte | Both decoded; both supplied proofs refused |
| Wrong closing delimiter; missing outer close; undeclared symbol | All refused at decode, no check |
| Satisfiable control `x ∧ x` | Decoded; proof refused; no certificate issued |
| 8 declarations vs 9; 8,192 vs 8,193 ASCII bytes | Exact-bound cases decoded and validated; above-bound cases had no decoded query |

Both profiles match all 13 frozen expectations (26 total). [Raw observations](BOOL-DECODER-CONFORMANCE-01/raw.json) retain exact input text, witnesses, optimization profile, process output and tool/source identities. The [independent audit](BOOL-DECODER-CONFORMANCE-01/audit.py) requires the exact roster without omissions or duplicates, independently frozen answers and the actual resource-control lengths. The [derived evidence](BOOL-DECODER-CONFORMANCE-01/evidence.json) records the matched counts.

This proof format has no textual end token: an omitted ending is the missing final fixed-length valuation witness. The malformed/missing delimiter tests instead apply to input query text. A parser `None` at a resource boundary demonstrates refusal of that specific input, **not** a typed resource diagnostic, wall time or memory envelope. The shell timeouts are safeguards, not observed limits. No accepted claim about record or general SMT decoding follows.

## Reproduce

Run from a checkout where the pinned source commit is available, with Linux x86-64, CPython 3.12.16 and stock rustc 1.85.1:

```sh
study=research/formal-verification/RT-33/BOOL-DECODER-CONFORMANCE-01
out=$(mktemp -d)
git show "90f937cdae2adfe0459ae59a4dedc8f428e28e8d:draft/src/server/boolean_certificates.rs" > "$out/stock.rs"
python3 -B "$study/run.py" --source "$out/stock.rs" --rustc "$RT33_RUSTC" > "$out/raw.json"
python3 -B "$study/audit.py" "$study/protocol.json" "$out/raw.json" | cmp "$study/evidence.json" -
```

The source/harness replay provides implementation conformance on this bounded roster. It cannot substitute for a machine-checked decoder semantics, proof that stock Rust realizes it, or end-to-end verified binding to the exact production query and certificate route. Criterion c3 remains open. No rendered review or resource benchmark was performed.
