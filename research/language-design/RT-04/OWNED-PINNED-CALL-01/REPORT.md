# RT-04 · Calling an exact provider inside an owned handoff

**RT04-OWNED-PINNED-CALL-01** extends [type-provider-composition/c2](../../../research-management/registry/stage-5.json). **Open.** Moving the owner to a mutable local before calling the provider exposes a specific gap in tracking contracted state. Returning the original nominal type still triggers it.

## Question and prior evidence

Can the same exclusive operation verified through an explicit borrowed receiver also be verified inside a consuming free function? The [contract matrix](../OWNED-HANDOFF-CONTRACT-MATRIX-01/findings.md) separated receiver effects from a subsequent transfer. The [managed comparison](../MANAGED-COMPATIBILITY-BOUNDARY-01/REPORT.md) found that static closed transactions and typed runtime providers require different modes. Here the provider is called **inside** each handoff. The move-only direct structures are distinct from the earlier copyable managed backing records. No new managed experiment, syntax or design decision follows. The relevant accepted decisions are [ADR-026](../../../../draft/adr/026-structure-contracts-and-invariant-verification.md), [ADR-052](../../../../draft/adr/052-ownership-and-memory-model.md) and [ADR-054](../../../../draft/adr/054-structure-operations-and-object-behavior.md).

## Protocol and controls

Base `1233bb1dc2c38873df7735e62ec8f39e9300a982` has the same draft tree as main `153976c60f209f761da543f3a8b7e3e3760287f9`. The [protocol and bodies](protocol.json) at `17bfdbfdb8130b08952ed6ead1720f850ddb2b26` and [runner](run.py) at `ceee1a49d8e4e4f3e864b4ca3234a1d9a09e6710` were pushed and checked on the isolated study branch before measurement. Preserve those commits on integration.

The [matrix setup](../OWNED-HANDOFF-CONTRACT-MATRIX-01/check.py) declares distinct Open and Sealed types with copying forbidden. Both store I64 phase and credit. Extended adds a leading I64 sentinel. With contracts attached, Open requires phase in 0..1 and Sealed requires phase 1. Both require credit in 0..9 at operation exit. The control omits both contracts, retaining ownership and nominal distinctions. Every fork starts at v2 after rebinding advance. Each ordinary call pins either the old or current implementation and the exact plain function contract. The first sets phase to 1. The second first assigns credit to itself. Thus identical outputs cannot identify the callee. Its identity and inferred field accesses distinguish the paths.

Verified publication of either contracted owned wrapper would falsify the predicted refusal for that cell. A valid borrow must verify and the identical borrow followed by setting credit to 10 must fail. The consuming forms move Open to entry, call the pin with exclusive access and return entry or construct Sealed from its fields. A returned Open remains Open even with phase 1.

## Results per repeat

Both [seed 37](37.json.gz) and [seed 91](91.json.gz) contain four two-version setups and 32 forks each. All eight setup commits succeeded. All 32 change sets were accepted for verification. Each table row covers two layouts times two pins. No retries or missing cases occurred.

| Wrapper | Both invariants | Neither invariant |
| --- | --- | --- |
| Exclusive self | 4 verified and published | 4 published |
| Exclusive self then credit 10 | 4 rejected, credit 10 and phase 1 in each witness | 4 published |
| Open to Open | 4 unsupported | 4 published and executed |
| Open to Sealed | 4 unsupported | 4 published and executed |

For both contracted borrowed wrappers, the observation and pinned call checks verify. At call exit the first reads no fields and writes phase. The second reads credit and writes credit then phase. The invalid wrapper adds a final credit write and fails its own exit check. The verifier's extended witness may choose sentinel 0 because that field is unrestricted. The constructor used by native clients initializes it to 31.

All eight contracted owner commits return `VerificationFailed` with `required obligations are unsupported`. Inspect zero-based trials 4 and 5 in either receipt, under `calls[2].result.structuredContent.failures`. The parsed signatures resolve owner and result to exact structure hashes. Each failure set includes “the verifier has no model for the required structure state checks” for Open and additionally Sealed when projected. A separate Open row names the caller, callee and required contract with “the verifier cannot track contracted state across this call”. The [planner](../../../../draft/src/server/lib.rs#L1895) emits this when the required pin lacks a modeled call, distinct from the [structure fallback](../../../../draft/src/server/verification_report.rs#L39). Neither owned wrapper has its own inferred mutation or construction row. Other verified functions in the workspace cannot supply that evidence.

All 16 contract-free forks report `NO_OBLIGATIONS`. All eight owner builds report `unchecked`. The eight Linux x86-64 native clients observed phase 1, credit 7 and, where present, sentinel 31. Across 24 rustc invocations the eight moved-input probes failed with E0382. The rebound Open operation compiled against all four returned Open values and rejected all four Sealed values with E0308. These are Rust client observations on emitted exports. No refused body ran, and the two contract-free borrowed controls were only published.

## Independent check and limits

The [offline oracle](audit.py) uses no runner imports. It checks the ordered operations digest, snapshot chain, exported identities, exact signatures, provider-specific reads and writes derived from the assignments, counterexamples, failure subjects, build arguments, probe sources and diagnostics. It rejects omission, duplication, stale revision, wrong parent and a changed verdict. It shares server and compiler evidence and does not certify solver soundness. Repeats test reproducibility, with no population inference. Only the attached state checks expose these field effects. General effect inference, cleanup and verified ownership transfer remain unestablished.

Keep c2 open until the ordinary path tracks the exact local move, exclusive call and return together with the invariant, effects and cleanup. Rerun both pins and layouts with contract-bearing native results, a false destination invariant, moved input and a crossed nominal consumer. Require rejection of the bad states and uses alongside verified valid transfers. Removing contracts or substituting the managed closed transaction would lose the property under test.

## Reproduction

Use the prepared toolchain with BOOGIE and Z3 set to executable paths. Receipts record Python 3.12.14, Rust/Cargo 1.85.1, Boogie 3.5.5.0, Z3 4.13.3 and .NET SDK 8.0.428. The oracle pins the recorded server digest and runner revision. A different binary requires a separate provenance check. Run from the report checkout with a disposable sibling worktree.

```sh
d=research/language-design/RT-04/OWNED-PINNED-CALL-01
python3 -B "$d/audit.py"
out=$(mktemp -d)
git worktree add --detach "$out/source" ceee1a49d8e4e4f3e864b4ca3234a1d9a09e6710
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$out/source/$d/run.py" \
    "$PWD/draft/build/server/target/debug/llmlang-server" "$out/$seed.json.gz"
done
python3 -B "$d/audit.py" "$out"
git worktree remove "$out/source"
```
