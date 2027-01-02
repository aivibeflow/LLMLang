# CF-008 native replay of pipe prefixes, retries and failure suffixes

- **Research item** CF-008 / PLAN stage 2
- **Registry study ID** `fragment-composition`
- **Criterion** `c2` · `CF-008-NATIVE-PREFIX-01`
- **Status** Completed for the preregistered native CF-008 prefix domain
- **Outcome** Supported within the staged foreign contract
- **Decision status** No decision requested
- **Baseline** LLMLang `e30753e6d1423cb9598368103632b0d37a4ac687`, prepared Toolchain source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
- **Evidence type** Executable native replay and finite reference comparison
- **Updated** 2026-12-19
- **Normative boundary** Research evidence for a bounded adapter

## Problem and hypotheses

The [CF-008 requirements](cases/CF-008-linux-pipe-transfer.md) describe an exact transfer between byte streams under assumed read and write guarantees. The [composition study](COMPOSITION-QUALIFICATION.md) checks the list relation `consumed = written ++ pending` in Lean and enumerates its small prefix boundaries in Python. This replay asks whether an ordinary LLMLang native wrapper preserves the same observations with those exact inputs.

A short write must advance by its reported count. EINTR preserves the pending bytes and retries the same request. EPIPE and the defensive zero-progress outcome return the unaccepted suffix to the caller. Returning full success after the first short write should fail the reference comparison. The [preregistered protocol](CF-008-NATIVE-PREFIX-01/protocol.json) records these expectations and their falsifiers.

## Completion criteria and evidence

The registry asks for the same composed inputs, reference and lowered trace comparison through short writes, failure and retry, isolated mismatches, and explicit foreign contracts.

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| inputs · Preserve the historical input domain and exact source contracts. | Any change in source identity, payload or prefix counts falsifies the replay. | The prior CF-008 generator recomputed 1,023 prefix boundaries, 454 read extensions, 1,538 positive writes and 702 nonempty pending states with no effect. | [Runner](CF-008-NATIVE-PREFIX-01/run.py) matches the historical source, requirements and proof model to Git blobs and the prior receipt. | Longer sequences and different foreign results require further comparison. |
| trace · Compare actual native output and foreign-call order with the reference. | Mismatched calls, accepted counts, bytes or returned suffix falsify the candidate. | All 5,186 ordinary native observations agree. Each nonempty pending input exercises EINTR, zero progress and EPIPE separately. | [Receipt](CF-008-NATIVE-PREFIX-01/evidence.json) and [raw rows](CF-008-NATIVE-PREFIX-01/raw-observations.jsonl.gz). The reference derives expected bytes by slicing payload prefixes. Native bytes come from the built wrapper, C sink and separate call ledger. | Exact byte-slice ABI, deployment syscall correspondence and unrestricted loop obligations remain open. |
| mutations · Test one separately lowered variant and archived-observation controls. | An accepted short-write mutant or changed equal-length byte sequence falsifies discrimination. | The native mutant disagrees in exactly 836 of 1,538 positive-write cases, precisely those with a short positive count. Two offline changes also fail. | [Witnesses](CF-008-NATIVE-PREFIX-01/evidence.json). The mutant has its own ordinary LLMLang implementation identity and C export in the same shared ELF. | Other source faults and native targets require additional controls. |

## Prior art and alternatives

The historical Lean proof is parametric in the declared foreign call boundaries. A host-only rewrite could replay those laws without exercising the LLMLang parser, authoring path or lowerer. The current experiment uses ordinary MCP authoring, publication and `build_package` with staged read and write calls linked through a C archive. It carries initialized bytes as owned scalar values. An adapter that uses borrowed byte slices would additionally need exact pointer, length, memory and lifetime correspondence.

The [Linux conformance observations](../../runtime-and-systems/RT-10/RT-10-PIPE-CONFORMANCE-SCOPE-2026-11-25.md) are separate evidence for actual syscalls. A short write allowed by the abstract model can be infeasible for a real blocking pipe write of the same small size. The archive supplies deterministic outcomes across the exact historical input domain.

## Formal model and assumptions

Let `C` be the consumed sequence, `W` the accepted output and `P` the initialized pending suffix. Each nonempty write must request exactly `P` in order. A positive result `k` appends `P[:k]` to `W`. EINTR, zero progress and EPIPE add no bytes. Reads are requested only with empty pending data. The staged source materializes its positive read events; EOF marks the end of that supplied stream even when the enumeration vector has unused candidate bytes.

The ordinary entry starts from empty state. The same entry accepts an initialized prefix state for the historical boundary replay. Return values carry a reason, accepted count, pending length and pending bytes. Each byte occupies eight bits and the separate length preserves every zero byte. The ABI carries signed 64-bit values. The suffix returns by value and does not borrow memory from the foreign provider.

```mermaid
flowchart LR
  R["Staged C read · data, EINTR or EOF"] --> H["LLMLang wrapper · owned pending bytes"]
  H --> W["Staged C write · record request and accepted prefix"]
  W -->|Positive count or EINTR| H
  W -->|EPIPE or zero| F["Exact count, reason and pending suffix"]
  W --> T["Native call ledger and output buffer"]
  F --> O["Compare with independent payload-prefix reference"]
  T --> O
```

The [CF-008 read, write and frame guarantees](cases/CF-008-linux-pipe-transfer.md#31-external-contracts-and-binding-boundary) remain the foreign premises. A read returns the next initialized bytes and does not append output. A write appends exactly the accepted prefix and does not consume input. Interruption and the specified failure returns have no transfer effect. The archive's three additional administrative imports stage inputs and expose the ledger. The runtime captures their declared identities.

The workspace verifier reports `ASSUMPTIONS_RECORDED` for the authored package and all five C imports remain assumed. The native build reports `unchecked` for its binary output. The fixture's exact public contract is the authored empty-rule contract. The executable correspondence check supplies the finite CF-008 observation. The assumed byte-sequence and foreign behavior relations are recorded separately from Toolchain verification. Infinite retries and unbounded blocking remain outside the staged tape.

## Experiments and method

- **Fixture:** [LLMLang body](CF-008-NATIVE-PREFIX-01/transfer.body.json), [C provider](CF-008-NATIVE-PREFIX-01/provider.c), [CF-008 requirements](cases/CF-008-linux-pipe-transfer.md) and [archived composition generator](COMPOSITION-QUALIFICATION-01/run.py).
- **Tool versions:** CPython 3.12.14, GCC 14.2.0, Rust 1.85.1 and the pinned LLMLang Toolchain on Linux x86-64. Its legacy verification path uses Boogie 3.5.5 and Z3 4.13.3. Exact tool and artifact hashes appear in the receipt.
- **Expected output:** Exit 0 with 5,186 matching ordinary observations, 836 expected native mutant disagreements over 1,538 cases and two refused altered records.

The runner verifies source compatibility for the archived server, authors both bodies through `apply_change_set`, and verifies and publishes the package. It calls `build_package` on that same snapshot and loads the returned C exports. The independent prefix reference uses Python slices of the original payload and the predeclared tape. The actual trace and sink come from the C archive while the result comes from the ordinary wrapper's native export.

Positive read extensions begin at empty pending boundaries. Each short-write case follows its first positive write with EPIPE so that the wrapper exposes the intermediate suffix. The 63 additional empty-start controls combine positive reads, read and write interruptions, and one-byte write progress on every archived binary payload. Two out-of-domain negative results exercise the adapter's separate unexpected-result exit.

Set `LLMLANG_SOURCE_CHECKOUT`, `LLMLANG_SERVER_RESEARCH`, `BOOGIE`, `Z3` and `DOTNET_ROOT` to the pinned source, cached server and existing verification tools. Put the matching Rust, C tools and .NET on `PATH`. Run from the research checkout.

```sh
study=research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/CF-008-NATIVE-PREFIX-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" \
    "$LLMLANG_SOURCE_CHECKOUT" "$LLMLANG_SERVER_RESEARCH" "$out" \
    --raw "$out/raw-$seed.jsonl" > "$out/raw-$seed.json"
done
gzip -dc "$study/raw-observations.jsonl.gz" > "$out/archived.jsonl"
cmp "$out/archived.jsonl" "$out/raw-37.jsonl"
cmp "$out/raw-37.jsonl" "$out/raw-91.jsonl"
python3 -B "$study/compare.py" "$out/raw-37.json" "$out/raw-91.json" > "$out/evidence.json"
jq -S 'del(.raw_run_variants) | .inputs |= with_entries(select(.key | test("/(transfer[.]body[.](txt|json)|run[.]py)$") | not))' "$out/evidence.json" > "$out/new-stable.json"
jq -S 'del(.raw_run_variants) | .inputs |= with_entries(select(.key | test("/(transfer[.]body[.](txt|json)|run[.]py)$") | not))' "$study/evidence.json" > "$out/archived-stable.json"
cmp "$out/new-stable.json" "$out/archived-stable.json"
```

## Results and evidence classification

| Observation | Count | Evidence classification and scope |
| --- | ---: | --- |
| Prefix-boundary probes | 1,023 | Exact native/reference comparison for archived starting prefixes |
| Positive read extensions | 454 | Native observations with the archived read-length inputs |
| Positive write transitions | 1,538 | Native observations of accepted counts and exact returned suffixes |
| Write EINTR, zero progress and EPIPE | 702 each | Native observations over every archived nonempty pending state |
| Complete empty-start transfers | 63 | Finite native observations of composed read, retry and write |
| Unexpected read and write results | 1 each | Native controls outside the staged CF-008 outcome set |
| Premature-success mutant | 836 disagreements over 1,538 cases | Native mutation discriminator over all archived positive writes |

The first short-write witness starts with two zero bytes pending. The write accepts one, then the next write reports EPIPE. The correct wrapper records both calls, produces a one-byte sink and returns one byte written and one byte pending. The mutant returns success with two bytes reported, a one-byte sink, empty pending state and no second call. A separate checker control reverses `00 01` into `01 00` at the same length and fails. Changing the terminal error also fails. [Exact witness records](CF-008-NATIVE-PREFIX-01/evidence.json)

### Negative results, rejected options and UNKNOWN

The early-success variant is a real lowered failing body. The unexpected-result controls keep out-of-domain errors distinct from EINTR, EPIPE and zero progress. The staged archive has no operating-system pipe and supplies no timing or scheduler observation. Feasibility of those synthetic schedules on Linux remains unmeasured.

## Limitations and threats to validity

The executable uses one Linux x86-64 native lowering route, byte values zero and one, and initialized payloads of at most five bytes. The same host generates and runs the artifact. The comparison establishes finite correspondence under the staged assumptions. General source-to-native preservation, real syscall boundaries, byte-slice ownership, concurrency, cancellation, process failures and wider foreign contracts remain open.

## Decision boundary and traceability

The byte-level comparison answers the lowered CF-008 trace criterion within the declared scope. The fixture can detect a mismatch in output bytes, return suffix, retry order or exact foreign identity. It does not close general adapter or verification questions. See the [stage-2 registry](../../research-management/registry/stage-2.json), [native verification architecture](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [proof-checking design](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Reproduction and quality-gate review

The [seed 37](CF-008-NATIVE-PREFIX-01/raw-37.json) and [seed 91](CF-008-NATIVE-PREFIX-01/raw-91.json) runs produce byte-identical raw observations. Source implementation, public contract, archive and observation identities agree. Publication IDs and native ELF digests vary across fresh builds, so both are retained with their same-run association. The native ELF sizes agree at 3,945,560 bytes.

Q1 pass for exact fixture and source provenance. Q2 pass for the inspectable native body and raw schedules. Q3 pass for separating the mathematical model, native observation and conditional assumptions. Q4 pass for retry, failure, premature success and altered-record controls. Q5 pass for the explicit limits on kernel and formal qualification. Hosted Mermaid rendering and independent reviewer sign-off remain pending.

The body templates now use `canonicalBody` JSON records. Decoding the
records reproduces the original template bytes and their recorded
digests. The archived receipts preserve the original file names and
runner identities. A fresh replay records the current packaging and
runner identities separately.
