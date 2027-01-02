# POB-028 managed mutation and frame

**Status** · Bounded observation of ordinary Toolchain authoring, verification and publication.

**Baseline** · POB-028 revision 1 at `4e70cf996ef4598521c62f59b98af55f22967a6c`.

## Question

Can the ordinary managed record route establish both the selected change and the preservation of the other cell, and detect when the two roles overlap?

[POB-028 revision 1](../cases/POB-028.json) asks whether incrementing an exclusively held cell preserves a distinct cell. A frame is the part of state required to stay unchanged. The abstract case admits nine rows from two cell values in `0..2`, excludes nine rows labelled aliasing and supplies a mutation that also writes the other cell. Earlier [scalar reassociation](../cases/POB-010.json) covers an arithmetic result. This case requires relating two fields across an update and rejecting a source change that preserves the target result.

## Formal model and assumptions

The fixture uses a Toolchain-managed record with two distinct top-level `Cell` members. `region_admit` maps a named static domain role to each member. The function then lends the handle exclusively to `region_update` with `&mut region`. Its guards give `target_value` and `other_value` the range `0..2` and `step` the singleton range `1..1`. The policy allows both values in `0..3` at the commit boundary and independently requires `target_after = target_before + 1` and `other_after = other_before`. This makes the extra-write variant a failure of the frame transition alone.

## Method and prior work

The [preregistered protocol](protocol.json) records the finite oracle and rejection conditions. The [replay](replay.py) uses the same package name, record, interface, domain and guards in three separate temporary Toolchain catalogs. It changes only the added write or the other role mapping. The [maintained region fixture](../../../../draft/build/server/tests/region_static_proof_target.py) provides the entry points. Its transfer intentionally writes both fields and checks a combined balance rule. This experiment instead preserves the target action and isolates one extra write against a separate frame rule. The [region translator](../../../../draft/src/server/native_region.rs) interprets this specific supported update form. The scope of exclusivity is the managed handle and two distinct declared member paths.

## Hypotheses and alternatives

The probe predicts that the managed role gate refuses overlap and the state contract accepts only the reference edit. The corpus also proposes a copy-on-write alternative with the same visible result. Execution of that representation would distinguish the policy's acceptance of the observable behavior from any dependence on the editing strategy. This fixture exercises one managed handle throughout.

```mermaid
flowchart LR
    A[Ordinary MCP authoring] --> B{Static role mapping disjoint}
    B -->|same member twice| C[Authoring rejects overlap]
    B -->|distinct members| D[Exclusive managed handle]
    D --> E[Checked arithmetic and domain transitions]
    E -->|target increment only| F[Verified package publication]
    E -->|extra write to other cell| G[Frame witness and commit refusal]
```

The diagram shows the exact decision sequence exercised by the fixture. The arithmetic checks accept the extra assignment itself. The domain transition detects the effect on the other cell.

## Results

| Variant | Observed ordinary Toolchain result | Finite scope and witness |
| --- | --- | --- |
| Reference | `VERIFIED`; package published with 11 distinct state-check obligations and 22 run entries across verification and commit | Nine admitted pairs; one arithmetic check, four admission invariants and six publication checks |
| Other-cell write | `REJECTED`; commit returned `VerificationFailed`; only the other-cell transition failed | The verifier returned `(0,0) → (1,1)`, where the independent result is `(1,0)`. The abstract oracle also distinguishes all nine admitted pairs. |
| Both roles mapped to target | `ValidationFailed` during the authored change set, with `duplicate managed role or overlapping region members` | One static rejection accounts for the alias-pattern boundary; the nine abstract alias rows have no required result. |

[The exact receipts](results.json) retain request bodies, state contract rules, SPG identities, solver results and package run/obligation records. The reference, mutation and overlap share the exact declared structure and contract identities. The accepted snapshot is `aa8f5a4a62e1948c5d9f7c4a327dc0985b2b4293d6e223fb7d0c9b7952006e55`. The [independent receipt check](check.py) confirms the changed predicate, the named arithmetic writes, the role mapping and all 11 workspace run IDs in the published package. It separately inverts the scalar relation to enumerate 18 abstract rows. The solver obligations are symbolic over the nine admitted pairs. Only the mutant witness is a concrete Toolchain result.

## Reproduction and limits

Protocol inputs use repository revision `4e70cf996ef4598521c62f59b98af55f22967a6c`. The prepared Toolchain executable is from revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. The measured environment used Python 3.12.14 and Z3 4.13.3, executable SHA-256 `c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c` and libz3 SHA-256 `7accc397d4ac387468b09489bdaff9d82bfac4ca6a7e339b8fbb2167edf9c1c0`. Use the checkout's MCP client and point the environment at those prepared executables. Run these commands from the repository root.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-028-MANAGED-FRAME
python3 -B "$study/replay.py" "$LLMLANG_SERVER_RESEARCH" /tmp/pob028-results.json
python3 -B "$study/check.py" /tmp/pob028-results.json
python3 -B "$study/check.py" "$study/results.json"
```

Run IDs and timestamps are generated per invocation. The checker compares their internal correspondence. The experiment uses the Toolchain's state translation, Z3 result and publication gate as its trusted computing base. The finite checker separately validates the observed case distinctions. It preserves solver verdicts and the reported witness without retaining the solver input stream or a proof certificate. The ordinary binary build and execution, independent proof checking, copy-on-write candidate and alternative backends remain unmeasured. A general exclusive borrow proof or a concurrency claim would require separate evidence.

## Decision boundary and draft impact

This adds one managed proof route to Stage 1 `contract-corpus-routing/c3`. The multi-backend criterion remains open. The source and ordinary publication result can guide the next executable test of this family without changing the [verification architecture](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) or [solver/checker design](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

The table captures proof decisions and finite denominators directly. A chart would add no information for this experiment. Local checks cover provenance and the finite scope, source/test correspondence and the two preregistered falsifiers. The diagram was checked as text; graphical rendering and external review have not been performed.
