# REQUIRED-BOOL-01 · Requiring an exact checked run at workspace preview

**Study** [smt-07-12-proof-checker](../../../research-management/registry/stage-2.json),
c4 open. Related to smt-32-37-integration c3. Prospective partial test
from `0054e727cbc3d91e5d6bc997bdc49a47e3174466`. No registered observations.
No change to ADR-082 or ADR-083.

## Question

Can an ordinary caller require one exact, rechecked sequence certificate
before the server records a preview, even when the default verification
path can regenerate evidence? The [daemon diagnostic](../DAEMON-BOOL-01/REPORT.md)
never asked the workspace verifier to enforce an evidence choice.
The [wire study](../BOOL-WIRE-REFINEMENT-01/REPORT.md) and
[existing package test](../../../../draft/build/server/tests/package_certificates_target.py)
provide independent inputs and a fallback control. The new
[request filter](../../../../draft/src/server/boolean_requirement.rs)
acts after verification and before record or store. It never grants a proof.

```mermaid
flowchart TD
    A[Exact workspace revision] --> B[Ordinary verification]
    B --> C[Rechecked matching run and otherwise successful report?]
    C -->|Yes| D[Record ordinary preview]
    C -->|No, replay required| E[Return error without storing preview]
    B -->|No pin| F[Existing recording policy]
```

The required run is one caller-selected obligation. Ordinary cache effects
can occur before rejection. This is neither a general strict solver mode
nor a persistent commit policy. It exercises the shipped package and the
ordinary verification entry point, without changing the implementation
or claiming asynchronous cancellation.

## Exact inputs and decision

Freeze [collector](collect.py), [oracle](audit.py), [pin extraction](../../../../draft/build/server/tests/required_boolean_replay_target.py),
[historical wires](../BOOL-WIRE-REFINEMENT-01/service.json) and
[package trees](../../../../draft/packages) by the published commit.
The stdlib verification_runs.json SHA-256 is
`862caea533054c455d08a02918ab014dc1fad17a9bff5515221dc2765fceff81`.
The verification_obligations.json SHA-256 is
`d41618e62353a9f45a6e15832cbfef760b8629308df7645d536081c50e9eb2b7`.

Import builtin, syscalls, darwin_io and stdlib in order and open stdlib
once in the JSON store. For each case seed a separate fresh daemon with
those same catalog bytes. First and zip must return a checked package
run without a solver call on that row. Replace the first pin's run,
implementation, obligation and query fields individually with the zip
values. Each must return RequiredEvidenceMissing. A future requested
revision must return StaleRevision. Corrupt the final first witness
to 255 in a disposable workspace copy. Require refusal with the original
pin and successful fallback with an actual solver check without the pin.
These last two controls have identical input catalog bytes. Check exact
state-file equality on each refusal and a changed file on each success.

The independent oracle reconstructs both keys from historical wires and
manifest fields, verifies full zero vectors against the original two
contradictions and checks package obligation links, requests, responses,
revision, binary and state hashes. It must reject omission, duplication,
subject, revision, verdict and state alterations. Any wrong outcome,
mismatched identity, false admission, refused positive control, silent
fallback or changed catalog on refusal falsifies agreement. Preserve all
failures and unavailable attempts. Missing evidence precludes a positive
finding. Report costs by case and setup, without population inference.

## Publication and budget

First publish this protocol separately and confirm its exact full SHA
independently. On Linux x86-64 with CPython 3.12.16, Rust/Cargo 1.85.1,
Boogie 3.5.5, .NET 8.0.22 and Z3 4.13.3, use the [server setup](../../../../draft/build/server/README.md).
Use a clean checkout, pinned dependencies and isolated external target.
Set SHA, BOOGIE, Z3 and an outside output directory named by out. Record
the build command, log, tree, versions, binary digest and all exits. The
ordinary development command is separate from the series.

```sh
test "$(git rev-parse HEAD)" = "$SHA" || exit 1
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server || exit 1
server="$CARGO_TARGET_DIR/debug/llmlang-server"
binary=$(sha256sum "$server" | cut -d' ' -f1)
study=research/formal-verification/RT-33/REQUIRED-BOOL-01
timeout 2700 python3 -B "$study/collect.py" "$SHA" "$server" "$out/capture"
echo "$?" > "$out/collector.exit"
timeout 180 python3 -B "$study/audit.py" "$SHA" "$binary" "$out/capture" > "$out/audit.txt"
echo "$?" > "$out/audit.exit"
```

One setup with five calls, nine verification attempts, no retries, 240
seconds per exchange. The aggregate collector limit is 2700 seconds and
the audit limit is 180 seconds. The collector records elapsed time per
setup call and per case including daemon lifetime. Persist compressed
seed, all attempts and raw replies. These observations cannot establish
general VCG soundness, model admission, applicability after a genuine
source edit or whole-artifact correspondence. Keep both criteria open.
