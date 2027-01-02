# Alethe proof and countermodels across ordinary constructor changes

RT33-SMT12-STATE-POLARITY-01 asks whether the ordinary verifier distinguishes a checked construction from two construction counterexamples when the original certificate still exists under its own query key. The same two `U64` fields occur in three fresh package catalogs. One change negates a stored relational invariant, and another changes a literal field to a parameter. The [protocol and canonical bodies](SMT-STATE-POLARITY-01/protocol.json) use baseline `abe59a4337b5f74b201cf258f281e918725f1fc1`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the reported pre-run revision `6cf220bc`. The cached server comes from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The reproduction checks that the server, library and dependency lock inputs did not change across these source pins.

## Problem and evidence boundary

A state type can have a valid state even when a particular constructor violates its invariant. LLMLang checks the type's compatibility and the constructor's exit obligation separately. The latter asks whether the query defined by the typed parameter range and the **negation** of the exit rule is satisfiable. An unsatisfiable query can yield a checked certificate. A satisfiable query yields input arguments and the resulting state as a countermodel.

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) motivate checking exact source, solver query and certificate together. An earlier [cold-cache study](RT-33-SMT-EXTERNAL-CERTIFICATE-CACHE.md) compares signed and unsigned declarations and intentionally puts candidate bytes at lookup destinations. The [affine premise study](../RT-07/RT-07-ALETHE-CONSTRUCTION-PREMISES.md) checks a supplied proof against detached polarity controls. Here the ordinary verifier generates the original checked proof. Both changed catalogs retain only its original cache key. The detached checker supplies a second observation about the proof's premises without changing ordinary lookup.

```mermaid
flowchart TD
  A["Stored constructor, typed fields and exit rule"] --> B["Check whether at least one state satisfies the rule"]
  A --> C["Substitute constructor fields into the rule"]
  C --> D["Assert typed arguments and negated result rule"]
  D --> E["Base: unsatisfiable"]
  D --> F["Negated rule or changed field: satisfiable"]
  E --> G["Carcara checks cvc5 proof for publication"]
  F --> H["Z3 returns typed arguments and publication fails"]
  G --> I["Recheck original proof against each exact query"]
  D --> I
  I --> J["Only the original query contains the proof's goal premise"]
```

The compatibility branch accepts all three arms. The construction branch distinguishes the base's checked proof from both changed-source witnesses.

## Method and falsifiers

The [runner](SMT-STATE-POLARITY-01/check.py) authors the same package, version and signature through the normal Toolchain. It reads the stored SPG and checks the canonical body, resolved structure, typed field paths, contract and selected rule. The independent projection reconstructs both bounded integer arguments and the exact SMT-LIB assertion. It recomputes the full query key including the language version, registry digest, certificate format and wire. The forwarded Z3 input and recorded Carcara request provide separate observations of the assertion bytes. The direct independent replay of the query uses Z3 as a second execution of the same solver, with plain integer evaluation as the separate semantic check.

The base's constructor writes `balance = amount` and `floor = 0`. Every legal `amount` is nonnegative, so the rule `balance >= floor` holds for the full declared range. The negated rule still has legal states, such as `(balance, floor) = (0, 1)`, but this constructor cannot produce one. With the base rule and `floor = threshold`, the parameters are independently bounded and `amount < threshold` gives a counterexample.

The runs would fail the scoped criteria if the observed source, rule or wire disagreed with that projection, if a variant passed publication or reused the original proof, or if the returned model did not evaluate to a violation. Both negative catalogs start with the genuine original bytes and have no bytes at their own anticipated lookup key. Direct Carcara calls use the same original proof against each exact query.

## Results

The table reports the targeted construction only. Each row uses one fresh catalog with one exact source scope. Every compatibility check returned `VERIFIED` and supplied a legal state for its own rule. The countermodel pairs are `(amount, threshold)` and `(balance, floor)`, respectively.

| Arm | Exact assertion under both `U64` ranges | Compatibility state | Construction outcome and model | Ordinary publication | Original proof checked directly |
| --- | --- | --- | --- | --- | --- |
| Base | `(not (>= arg_0 0))` | `(0, 0)` | `VERIFIED`, query unsatisfiable | Published with one retained checked construction | `valid`, exit 0 |
| Negated rule | `(not (not (>= arg_0 0)))` | `(0, 1)` | `REJECTED`, arguments `(0, 0)`, state `(0, 0)` | `VerificationFailed` | `invalid`, exit 1 |
| Changed field | `(not (>= arg_0 arg_1))` | `(0, 0)` | `REJECTED`, arguments `(0, 1)`, state `(0, 1)` | `VerificationFailed` | `invalid`, exit 1 |

The ordinary base preview generated one checked certificate. Ordinary publication rechecked it and retained the same payload under the recorded structure-contract obligation. There were two ordinary `valid` checker calls across preview and publication. There were zero ordinary checker calls across both changed previews and commits. Both changed catalogs left the original entry byte-identical. Detached Carcara refused both changed wires at proof assumption `a4`. Neither current problem contains the original `(not (>= arg_0 0))` premise. The changed-field arm preserved the structure, contract and rule while changing the implementation and query. Negating the rule changed its contract, structure and resolved implementation as well as the query.

The [machine-readable evidence](SMT-STATE-POLARITY-01/evidence.json) includes the three complete wires, keys, captured solver assertions without process options, exact source scopes, ordinary result rows, persisted base obligation and checker diagnostics. The [produced Alethe](SMT-STATE-POLARITY-01/base.alethe) is 261 bytes with SHA-256 `863fad118b01894b9d971e95c3f04e723f692af54f5f26d54d9558a5657ee767`. There is no timing sample. The table is the visualization for the three categorical outcomes.

## Limitations and next test

For these examples, the complete proof and reported models have distinguishable provenance even though all three state types are compatible. The remaining [registry criterion `smt-07-12-proof-checker/c4`](../../research-management/registry/stage-2.json) is open. Ordinary lookup did not present a wrong-key candidate to the checker. The direct mismatched checks establish the checker's behavior on those wires. They do not establish a deployed strict policy, broader proof/model admission, a verified Carcara implementation, or a theorem about the complete SPG-to-SMT translation. This study changes no production gate.

The next integration test needs a supported ordinary strict evidence policy. Under that policy use the same exact base and changed-source fixtures, supply retained wrong-scope or unsupported evidence through the supported interface, and check the failure state and absence of publication for each one. The existing [cold-cache study](RT-33-SMT-EXTERNAL-CERTIFICATE-CACHE.md) records that the current ordinary request does not admit this policy field.

## Reproduction

Run from the repository with the four executables pinned by SHA-256 in the protocol. The measured tools were Python 3.12.14, Z3 4.13.3, cvc5 1.4.2 (`282d5e0`), and Carcara 1.2.0. The harness uses the compiled server without rebuilding. Its process wrapper forwards the real checker output and result and retains its separate executable identity. The trusted base comprises the pinned server's unobserved source interpretation, the test judgments about the canonical fixture, the runner, the pinned external solver/exporter/checker, and the process and cache observations.

```sh
study=research/formal-verification/RT-33/SMT-STATE-POLARITY-01
python3 -B "$study/check.py" /path/llmlang-server /path/z3 /path/cvc5 /path/carcara \
  --proof-out /tmp/state-polarity.alethe > /tmp/state-polarity.json
cmp "$study/base.alethe" /tmp/state-polarity.alethe
```

Two fresh final runs matched in proof bytes and evidence after excluding the three run metadata fields `checkedAt`, `runId` and `toolchainDigest` under the published run. The certificate, source obligation, complete query, typed models and verdicts were compared without exclusions. The run identifier includes execution-specific data. Both executions recorded the same underlying checker executable pin. Mermaid rendering was not separately exercised.
