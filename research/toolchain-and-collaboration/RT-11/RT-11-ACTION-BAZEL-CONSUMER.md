# Authorized reuse through an ordinary Bazel cache client

**Study** `build-action-authority/c2` · **Experiment** `ACTION-BAZEL-CONSUMER-01` · **Baseline** `d2f666da4f4bb7cb84c3a8be6277c52367cf7df6` · **Status** Partial · **Decision** No ordinary Toolchain action admission mechanism selected.

## Question and scope

[PLAN §3.3](../../../PLAN.md#33-semantic-build-and-cache-graph) asks which build inputs and authorities let a caller reuse a remote action result. The [earlier authorized transport study](RT-11-AUTHORIZED-ACTION-TRANSPORT.md) placed real Toolchain output in a maintained cache by making direct HTTP requests. Its registry-order and tool identities were proposed keys. This follow-up exercises a maintained normal client using the cache for actual actions and compares every result with independently compiled clean output. The artifact is a freestanding C object and its output receipt. The service is disposable on loopback, the producers and consumers are distinct Bazel invocations and all native builds occur on the same host. [Preregistration](ACTION-BAZEL-CONSUMER-01/scope.md)

| Criterion | Observation and check | Remaining obligation |
| --- | --- | --- |
| `c2` · Classify actions by determinism. Compare action encodings and dependency discovery against a clean rebuild and test remote reuse after changing an input, registry order, tool identity or authority. | Ordinary Bazel constructs four real actions. For each, an authorized producer fills a missing key and a separately started authorized reader obtains the complete result. The two delivered files exactly match the clean pair. A direct cache lookup by the removed account refuses while the surviving reader retrieves the same prior action. [Raw replay](ACTION-BAZEL-CONSUMER-01/replay.json) · [independent comparator](ACTION-BAZEL-CONSUMER-01/summarize.py) | Admit a remote result through an ordinary LLMLang route after checking a complete executable dependency closure and the authorized builder subject. The local Bazel experiment does not instantiate that boundary. |

## Existing evidence and experiment

The [registry study](RT-11-REGISTRY-ACTION-BOUNDARIES.md) verifies that an ordinary Toolchain import refuses an unrecognized reordered manifest digest. The production registry is a fixed ordered component list and its current source computes the digest over length-prefixed names. The experiment reuses that digest encoding for an explicit research registry input and adds a small independent ordered-coordinate interpretation. Permuting the first two entries changes the modeled action's arithmetic, so the comparison measures actual native output under the changed declared context. The changed registry case does not ask the ordinary LLMLang reader to accept the permutation. [Current registry source](../../../draft/src/library/language_version.rs#L108)

The [normal native action](RT-11-CONSUMED-CONTRACT-NATIVE-ACTION.md) observed artifacts with path-bearing member differences. The [static archive](RT-11-STATIC-ARCHIVE-ACTION-IDENTITY.md) and [split debug](RT-11-SPLIT-DEBUG-ACTION-IDENTITY.md) studies established exact tool and output roles. The [backup experiment](RT-11-ACTION-RESULT-BACKUP-RECOVERY.md) and [debug companion replay](../../research-management/RT-00/RT-00-SPLIT-DEBUG-CONSUMER-CLAIM.md) cover missing content and a tested consumer of a split delivery. The current two output roles are exact object and worker receipt. Both are obtained from normal Bazel cache use and checked individually.

~~~mermaid
flowchart LR
  I["Action source, selected header,<br/>ordered context and exact tool"] --> B["Maintained Bazel client"]
  I --> G["Independent clean<br/>compiler and native probe"]
  B --> P["Authorized producer<br/>cache miss and local compile"]
  P --> H["Maintained HTTP<br/>Action Cache and CAS"]
  H --> R["Independent authorized reader<br/>cache hit"]
  H --> S["Removed account<br/>refused cache access"]
  G --> O["Compare object and receipt<br/>and run retrieved object"]
  R --> O
~~~

Each writer and reader has a fresh output base. The ordinary HTTP client uses Bazel's documented credential helper with scoped loopback fixture credentials. The same service inventory survives a restart after the writer account is removed. Its direct lookup then returns HTTP 401, while the retained reader receives 200 and restores a normal cache hit. Bazel displays the unauthorized cache warning and falls back to a local compile for the revoked account. That client exits successfully and returns the clean local pair with an execution log showing `local` and no cache hit. No authorization secret or session is stored with the research result. The service does not attest an independent builder. Its two fixture accounts use its regular shared-role authentication.

## Actions, exact bytes and dependency boundaries

| Single change from baseline | First HTTP lookup / publish / independent lookup | Exact object size | Native outputs for −53, −1, 0, 1, 61 |
| --- | --- | ---: | --- |
| Baseline | 404 / 200 / 200 | 992 B | 14, 66, 67, 68, 128 |
| Header bias 12 → 21 | 404 / 200 / 200 | 992 B | 23, 75, 76, 77, 137 |
| Swap the first two modeled registry coordinates | 404 / 200 / 200 | 992 B | 13, 65, 66, 67, 127 |
| GCC → Clang | 404 / 200 / 200 | 616 B | 14, 66, 67, 68, 128 |

All four local writers and four ordinary cache readers agree with the clean pair in the tested context. The table reports behavior from an independently linked native probe of retrieved objects. The unchanged outputs under the tool substitution describe this finite roster only. [Recomputed digests, counts and outputs](ACTION-BAZEL-CONSUMER-01/summary.json)

The actual Action Cache key is the SHA-256 of the Action protobuf Bazel uploads to the content-addressed store. The experiment decodes that real Action using the [pinned official REAPI descriptor closure](../../research-management/RT-00/RT-00-REAPI-IMPORT-CLOSURE.md) and checks the matching HTTP GET/PUT keys. Bazel also publishes the decoded Command, whose digest stays stable across the four cases. Input-root digests change for every case. Direct CAS reads of those input-root Directory digests return 404. A maintained cache delivery therefore has the output objects and actual action identity without supplying a remotely executable directory. Comparing Bazel's own declared inputs and the independently named input encoding observes exactly one changed listed file per mutation. Dropping that one file from the candidate comparison would alias the old and new declared inputs. No narrower key was sent to the cache.

The build tool runs a documented Bazel `genrule` and its worker checks the selected compiler image before calling it. The compiler's ordinary dependency output and separately traced reads agree on `action.c` and `choice.h`. The Bazel inputs also include the worker, ordered registry, exact selected tool description and genrule setup script. The declared action still invokes the host interpreter and compiler. Traced GCC executions expose 14 distinct host paths per case and the Clang execution exposes 20, including compiler-related executables and dynamic libraries. The worker receipt records the exact declared inputs and object, and the experiment retains digests for observed host files. The trace is a bounded observation of successful `openat` and `execve`, without a complete worker-image dependency proof or isolation claim.

These bounded object/receipt pairs are byte-reproducible against the clean run at the selected profile. Changing registry order or the header changes native behavior. Changing only compiler preserves the finite value observations. The earlier Rust native action and [incremental archive experiment](RT-11-ORDINARY-RUSTC-INCREMENTAL.md) distinguish native behavior from whole archive byte identity. An underdeclared host dependency or missing trusted builder authority leaves an action ineligible for the broader exact remote-execution claim even when its output bytes matched in this test.

## Reproduction

Use Bazel 9.3.0 with its matching installed files and populated normal repository cache, GCC 14.2.0, Debian Clang 19.1.7 and the REAPI archives pinned by r3. The raw record preserves the executable identities. The loopback service uses its exact released 2.6.4 executable confirmed by SHA-256. The fixture does not contact a shared artifact cache. A JVM using the normal environment trust store can read Bazel's public module-registry inputs. The experimental result relies on independent clean files, actual local compiler selection, service HTTP outcomes, Bazel execution logs and separately linked probes of retrieved object bytes.

```sh
study=research/toolchain-and-collaboration/RT-11/ACTION-BAZEL-CONSUMER-01
python3 -B "$study/check.py" --bazel "$BAZEL" --install-base "$BAZEL_INSTALL_BASE" \
  --repository-cache "$BAZEL_REPOSITORY_CACHE" --archives "$REAPI_ARCHIVES" \
  --gcc "$GCC" --clang "$CLANG" > /tmp/rt11-bazel-action.json
python3 -B "$study/summarize.py" /tmp/rt11-bazel-action.json
```

The runner also requires Python Protobuf for the previously pinned descriptor compiler route and supports supplying the exact cache binary locally via `--cache-binary`. The independent check rederives each observed output identity and distinguishes cache misses, true hits and refused authority. No latency estimate or throughput result is reported. GitHub Mermaid rendering was outside the experiment. [Maintained HTTP cache](https://github.com/buchgr/bazel-remote/blob/7586516bfab045373eeece55048e441976fc8a27/README.md#http11-rest-api)
