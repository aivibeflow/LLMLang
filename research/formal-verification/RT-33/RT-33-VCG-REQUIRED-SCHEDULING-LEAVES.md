# Mandatory scheduling leaves without managed verifier discovery

- **Registry study ID** `vcg-10-migration`, criterion c5.
- **Experiment** `VCG-REQUIRED-SCHEDULING-LEAVES-01`.
- **Baseline** `010724e976153ef454fc5ba687a252983eac7222`.
- **Preregistration** `e8c3f7c9`. [Frozen protocol](VCG-REQUIRED-SCHEDULING-LEAVES-01/protocol.json)
- **Evidence** Exact maintained Toolchain scenarios, native execution and matched managed-discovery controls.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). The broader migration criterion stays open.

## Question and prior evidence

[VCG-10 c5](../../research-management/registry/stage-2.json) requires
a clean required build, installation, verification and ordinary
publication without managed verifier tools. The earlier
[migration review](RT-33-VCG-MIGRATION-EVIDENCE-REVIEW.md) mapped
the required workload graph and left all nine exact scheduling
scenario calls unqualified. A related native concurrency
pilot has a different required job selector. The
[required F16 leaf](RT-33-VCG-REQUIRED-F16-SQRT.md) supplies
exact evidence for the numeric group.

This experiment takes three independent calls from the unchanged
`exercise_scheduling` selector. Each uses its entire maintained
scenario body and keeps its normal verification, import, build
and runtime assertions. This offers a scoped comparison for
semaphore cancellation and placement, serialized executor
ordering, and pinned fibers. The complete scheduling group and
fresh server installation are separate prerequisites for c5.

## Scope and methods

The [runner](VCG-REQUIRED-SCHEDULING-LEAVES-01/check.py) checks
that the three exact functions occur in the mandatory selector
and that the prepared server matches the selected source
revision. Each invocation creates its own disposable catalogue.
The restricted arm has an allowlisted path plus the pinned
Rust compiler and Z3. It does not configure .NET, Boogie, Java
or Why3. The control adds the pinned .NET and Boogie binaries
to discovery. Both execute the same untouched fixture call.
Exec tracing checks whether any managed process was actually
requested. The runner records ordinary apply, verify, commit
and build results, then associates native exits with the build
that supplied each executable. It preserves source-operation
digests and artifact verification metadata. It does not record
temporary daemon authentication or publish live endpoints.

```mermaid
flowchart LR
    J["Required scheduling selector"] --> F["Three exact maintained callsites"]
    F --> R["Restricted native discovery"]
    F --> M["Managed tools available"]
    R --> T["Normal author, verify, publish and build"]
    M --> T
    T --> X["O0 and O3 runtime assertions"]
    T --> G["Retain refusals and primitive assumptions"]
    X --> A["Compare the paired outcomes"]
    G --> A
```

The independent audit derives semaphore transfer expectations
from one released permit. Cancelling before release leaves the
permit for the competitor. Cancellation after a release and
before consumption leaves the same permit recoverable.
When a waiting task completes normally, it consumes the permit
once. Closing wakes the waiter with the distinct closed
result. The limit fixture transitions from the maximum U32
count to one below and back without accepting a second
increase. The executable's overall exit checks all these
branches. The audit records the expected result pairs
separately from the observed aggregate exit.

For the serialized executor, the source fixture enters and
leaves an exclusive slot over six events. The sleeper owns
the last pair for natural wake and the peer owns it after
cancellation. Both variants leave the slot free and return a
peer result of 29. The sleeper result is 17 on wake and absent
on cancellation. Both optimization levels execute the retained
application which checks those outcomes. This is a bounded
runtime observation under the maintained scenario.

The pinned-fiber scenario has separate actual generated
program executions and two Rust runtime ABI test executables.
Primitive boundaries in the ordinary report are retained as
assumptions. The audit checks the names and nonempty use
counts for all 15 authored fiber primitive boundaries. The
Rust fixture is a runtime control and does not turn these
premises into discharged source theorems.

## Results

The counts in the table are for one traced invocation in either
arm. The number of publications includes the dependencies
published by that scenario. Refusal counts refer to the
actual authored controls, not failed runtime attempts.

| Exact leaf | Publications | Preview | Distinct assumed primitives | Successful generated runs | Ordinary refusals |
| --- | ---: | --- | ---: | ---: | --- |
| Local semaphore | 4 | `ASSUMPTIONS_RECORDED` | 16 | 2, O0 and O3 | One build refusal for movement of a local semaphore across threads |
| Serialized executor | 2 | `ASSUMPTIONS_RECORDED` | 13 | 2, O0 and O3 | No submitted negative authoring/build control in this leaf |
| Pinned fiber | 3 | `PARTIALLY_VERIFIED` | 35 | 2, O0 and O3 | 32 ordinary authoring refusals for the fixture's invalid source and effect combinations |

All submitted successful application builds report
`unchecked` in artifact verification metadata. The successful
applications still satisfy their ordinary publication checks.
The 15 pinned-fiber primitive roles are contained in the 35
distinct assumptions shown in the table. The two complete
leaves preserve observed proof category,
artifact admission, native outcome and the exact authored
function-operation ledger. Neither arm attempted to execute
Boogie, .NET, Java or Why3 in the traced runs.

The pinned-fiber application completed in both optimization
profiles. Its separate auxiliary Rust runtime fixture ran
successfully at O0. The O3 Rust compile hit the maintained
30-second subprocess limit under the initial trace. The
[filtered trace recovery](VCG-REQUIRED-SCHEDULING-LEAVES-01/recovery.json)
retained the failure boundary without changing compiler inputs
or the required limit. An untraced additional observation
also reached the Rust compile limit after the same three
successful executions. This establishes that tracing was not
necessary for the failure on this host. The full scheduling claim depends on the auxiliary result as
well as the generated application.

| Original criterion | Evidence now available | Remaining work |
| --- | --- | --- |
| c5, required server scheduling workload | Two complete independently selected ordinary scenario routes under restricted native discovery. Third scenario preserves application behavior and ordinary refusal evidence while the auxiliary O3 compile remains a separate measurement. | Run the entire required scheduling group on a clean candidate installation, including the remaining six calls and the unmodified pinned-fiber timeout on the qualified runner. Whole locked builds, other required jobs and retained legacy acceptance remain outside this result. |

## Reproduction and evidence limits

Use CPython 3.12.14, Linux x86-64 and the exact archived server.
Supply Z3 4.13.3, Rust 1.85.1, strace 6.13, Boogie 3.5.5
and .NET 8.0.419 for the availability control. The test checks
native executable identities, the Git-pinned scenario and
server source, and the matched workflow selector. The
[additional transitive pins](VCG-REQUIRED-SCHEDULING-LEAVES-01/transitive-pins.json)
bind imported helper code and package trees. The
[raw receipts and summary](VCG-REQUIRED-SCHEDULING-LEAVES-01/summary.json)
retain detected tool attempts, ordered RPC results and native
process outcomes. The stable comparison uses categorical
results and command roles. Exact artifact identities across
separate rebuilds and optimized instruction proofs remain
outside this study.

```sh
study=research/formal-verification/RT-33/VCG-REQUIRED-SCHEDULING-LEAVES-01
out=$(mktemp -d)
for seed in 37 91; do
  for case in local_semaphore serialized_executor pinned_fiber; do
    for arm in restricted managed; do
      PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --case "$case" --arm "$arm" \
        "$PWD" "$LLMLANG_SERVER" "$Z3" "$RUSTC" "$STRACE" "$BOOGIE" "$DOTNET" \
        > "$out/$case-$arm-$seed.json" || exit 1
    done
  done
done
PYTHONHASHSEED=37 python3 -B "$study/check.py" --filtered-trace --case pinned_fiber --arm restricted \
  "$PWD" "$LLMLANG_SERVER" "$Z3" "$RUSTC" "$STRACE" "$BOOGIE" "$DOTNET" \
  > "$out/pinned_fiber-filtered-restricted-37.json"
path_allowlist=$(mktemp -d)
python=$(command -v python3)
for name in sh bash git cc gcc as ld ar ranlib nm objcopy strip readelf tee; do
  ln -s "$(command -v "$name")" "$path_allowlist/$name"
done
env -i PATH="$path_allowlist" LC_ALL=C Z3="$Z3" RUSTC="$RUSTC" \
  LD_LIBRARY_PATH="$Z3_LIBRARY_DIR" PYTHONHASHSEED=37 "$python" -B "$study/check.py" \
  --child --case pinned_fiber --arm restricted --raw "$out/pinned_fiber-untraced-restricted-37.json" \
  "$PWD" "$LLMLANG_SERVER" "$Z3" "$RUSTC" "$STRACE" "$BOOGIE" "$DOTNET"
python3 -B "$study/audit.py" "$out" --checkout "$PWD"
```

The audit also uses the explicitly untraced recovery receipt.
That diagnostic uses the same restricted environment with the
child launcher directly and cannot certify actual invocation
discovery. The observations concern categorical outcomes, so
the table and evidence-flow diagram supply the comparison
without a timing chart. Diagram links and source selectors
were checked locally. Human review and hosted rendering
remain unmeasured. No production source or workflow was changed.
