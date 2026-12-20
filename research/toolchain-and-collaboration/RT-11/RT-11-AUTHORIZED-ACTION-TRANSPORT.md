# RT-11 — Authorized transport of an exact native build result

**Study** `build-action-authority`, criterion `c2`. **LLMLang baseline** `3794e115ab7bd27d3b887c9633e86ebd3e6139c8`. **Disposition** Executable external cache transport and candidate encoding evidence. Production LLMLang remote action admission remains open.

[PLAN §3.3](../../../PLAN.md#33-semantic-build-and-cache-graph) asks which inputs and authority permit sharing a remote build result. Earlier studies compare registry-sensitive proof keys and native compilation after a consumed contract edit. The normal Toolchain package build has no authenticated remote action result integration in the current source. This follow-up captures two actual artifact inventories from that build route and tests their bounded comparison through a maintained HTTP cache. [Scope](AUTHORIZED-ACTION-TRANSPORT-01/scope.md) · [Registry and action boundaries](RT-11-REGISTRY-ACTION-BOUNDARIES.md) · [Ordinary C shared-library comparison](RT-11-CONSUMED-CONTRACT-SHARED-LIBRARY.md)

## Determinism and input evidence

The normal Rust server rebuilds the valid direct-call fixture at the original required interval [40, 41] and the edited interval [41, 42]. The provider implementation and observable result 41 stay fixed. The consumer implementation, required Contract and generated Rust bytes change. The cold, primed and repeated edited routes generate the same full ELF and C header, matching the [archived cohort](CONSUMED-CONTRACT-SHARED-LIBRARY-01/evidence.json) from `2c4fecc94ca989f2fc2994f4e8e3df7f38f589f0`. A new observer captures the exact 26,282-byte translation unit from the compiler invocation before forwarding the original arguments. The closed two-deliverable comparison supports byte determinism for this fixture at the measured profile.

Native observations provide the exact generated source, command arguments, selected dependency and call-edge roles, producer and local compiler digests. The [ELF](AUTHORIZED-ACTION-TRANSPORT-01/evidence.json) independently exposes `libgcc_s.so.1`, `libc.so.6` and `ld-linux-x86-64.so.2` as direct dynamic dependencies. Those imports and the packaged calls do not establish complete worker dependency discovery. In particular the actual sysroot, linker and transitive host runtime/library inputs are not inventoried as a remotely executable directory. The earlier Rust archive experiment gives a contrasting physical boundary, because its native code sections agree while whole archives carry varying source paths. A byte, semantic and non-cacheable classification therefore needs a specific artifact and profile. [Rust archive comparison](RT-11-CONSUMED-CONTRACT-NATIVE-ACTION.md)

## Candidate action encoding

The experiment reconstructs the full [pinned REAPI descriptor](../../research-management/RT-00/RT-00-REAPI-IMPORT-CLOSURE.md) using the existing import closure and native Protobuf compiler. Dynamic Protobuf messages encode a real `Action` referencing a `Command` and input-root `Directory`. The directory binds the observed generated Rust and a separate scope record containing the candidate typed inputs. That scope names the exact call edge, dependency version, tool digests and ordered language registry. The command describes the proposed package action and the two delivered roles. It includes the observed native arguments and a placeholder for a package wrapper. This does not define a remotely runnable Toolchain. The named JSON comparison encodes the corresponding fields transparently and supplies a separate candidate discriminator.

| Changed field in candidate request | Observed encoded identity |
| --- | --- |
| Consumed dependency version, required Contract and source | Both candidate keys and the REAPI input root change. |
| Ordered language registry coordinates | Both keys and the input root change. |
| Candidate producer tool, using a separately pinned installed server binary | Both keys and the input root change. |
| Credentials or configured cache namespace | The Protobuf action key stays fixed. Access and Action Cache lookup are separate decisions. |

The observed cold build fixes the exact result for the admitted scope. The registry and alternative tool rows compare declared action identities and cache misses. They do not execute an alternative registry or tool and do not claim a changed compiler's output. The ordered field semantics are LLMLang candidate metadata, not authorities carried by the REAPI fields. The action/result relationship spans two independent stores. The action lookup associates a key with metadata. The content store addresses each exact result blob separately.

~~~mermaid
flowchart LR
    C["Cold Toolchain build and exact ELF/header oracle"] --> Q["Compare reported result bytes"]
    W["Independent baseline-primed build of the same edited action"] --> A["Authenticated writer stores legitimate ActionResult and blobs"]
    K["Declared source, dependencies, command, tool and registry"] --> P["Typed key and REAPI Action encoding"]
    P --> A
    A --> R["Authenticated reader retrieves result and blobs"]
    R --> Q
    P -. "distinct valid key or namespace" .-> M["Cache miss"]
    R -. "missing or removed credential" .-> N["Service refuses lookup"]
~~~

## Maintained cache observations

The exact released `bazel-remote 2.6.4` serves ordinary HTTP Action Cache and content-addressed storage on a disposable loopback endpoint. Two authorized accounts are configured in its documented password file. One account supplies the independently built primed-route artifacts and the other retrieves them. The labels describe fixture participants, with shared permissions under this service configuration. The runner compares both full returned blobs to the actual clean build, checks size and digest, and verifies the decoded output-role manifest. The record is initially absent. The same authorized request returns the output manifest and both blobs after upload.

Each of the three distinct action keys returns a miss under the populated namespace. With instance-aware Action Cache keys enabled, the same key under a different configured instance also misses. A missing credential receives HTTP 401. After the initial transport pilot, the final run restarts the service with the writer omitted from its password file. The former writer receives HTTP 401 for the same record while the retained reader gets the same correct result and both blobs. This is normal account configuration and persistent cache behavior. It does not establish per-instance authorization or content-store isolation. The server adds a worker field describing the upload connection's loopback socket. The runner checks that added metadata separately from the returned output manifest. No trusted builder attestation is asserted by that field. [Maintained cache API](https://github.com/buchgr/bazel-remote/blob/7586516bfab045373eeece55048e441976fc8a27/README.md#http11-rest-api) · [Pinned worker metadata source](https://github.com/buchgr/bazel-remote/blob/7586516bfab045373eeece55048e441976fc8a27/server/http.go#L500)

The result compares two request encodings and exercises authenticated HTTP transport with the REAPI candidate key, a byte-identical native output fixture and an account-removal control. The served HTTP path consumes a REAPI-compatible result record and named digest key. A gRPC REAPI `Execute` call, complete executable dependency closure, trusted builder provenance and an ordinary LLMLang cache hit were not exercised. Criterion `c2` remains open. A complete follow-up needs a maintained Toolchain route that independently validates the exact worker action closure and result authority, then compares a fresh native build with normal authorized reuse while exercising changed tool and registry semantics. No gate or production API changes were made.

## Reproduce

Use Linux x86-64, CPython 3.12.14, Python protobuf 6.33.4, protoc 33.4, Rust 1.85.1, Boogie 3.5.5 and the pinned Z3. Acquire the locked descriptor inputs through the [REAPI import recipe](../../research-management/RT-00/REAPI-IMPORT-CLOSURE-01/acquire.sh). Use the [ordinary C-native replay](RT-11-CONSUMED-CONTRACT-SHARED-LIBRARY.md#reproduce) for the verifier and compiler environment. The cache executable is fetched at its pinned release, checked byte for byte by its recorded digest and run from a Linux memory file to limit disk use. Supply a local copy of the same image with `--cache-binary` if already available. The runner uses standard `readelf`, `openssl`, and `curl`. Two Python hash seeds reproduce the [ledger](AUTHORIZED-ACTION-TRANSPORT-01/evidence.json) byte for byte. The Mermaid flow was compared with the requests. GitHub rendering was unverified. [Runner](AUTHORIZED-ACTION-TRANSPORT-01/run.py) · [Compiler observer](AUTHORIZED-ACTION-TRANSPORT-01/trace_rustc.py) · [Cache release](https://github.com/buchgr/bazel-remote/releases/tag/v2.6.4)

~~~sh
study=research/toolchain-and-collaboration/RT-11/AUTHORIZED-ACTION-TRANSPORT-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" "$REAPI_ARCHIVES" "$LLMLANG_SERVER" \
  "$BOOGIE" "$Z3" "$RUSTC" "$SECOND_LLMLANG_SERVER" > /tmp/rt11-action-transport.json
cmp "$study/evidence.json" /tmp/rt11-action-transport.json
~~~
