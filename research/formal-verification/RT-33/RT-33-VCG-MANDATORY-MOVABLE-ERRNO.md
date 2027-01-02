# RT-33 mandatory I/O movable-fiber errno leaf

- **Registry study** `vcg-10-migration`, c4.
- **Experiment** VCG-MANDATORY-MOVABLE-ERRNO-01.
- **Baseline** `5ea41b84eb935eda46ec55804948314c5e7487cc`.
- **Evidence** Maintained source, ordinary authoring and import, captured proof diagnostics, and bounded linked Linux observations.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Question and scope

The required server I/O workflow selects `exercise_io`, which calls
the maintained libc and shared errno scenarios. The
[independent-libc replay](RT-33-VCG-INDEPENDENT-IO-DISCOVERY.md)
already distinguishes successful native operation from proof and
dependency obligations for a different exact leaf. The
[preregistered scope](VCG-MANDATORY-MOVABLE-ERRNO-01/scope.md)
targets the `author_checked_movable_errno` and
`check_checked_movable_errno` leaf of `check_shared_errno`.
It compares the same authoring, import and requested build under
managed verifier discovery and a native utility allowlist.

The runtime check follows the thread-local error indicator
(`errno`) through a movable fiber that switches workers and later
yields. The original C observer checks that one destination worker
starts, sees a separate task slot, and returns with its thread-local
slot and sentinel intact. It runs only in the disposable process.
The Toolchain's compiled proof and publication boundaries are
checked independently of these runtime invariants.

| Check | Falsifier | Observed result and boundary |
| --- | --- | --- |
| Ordinary authoring and exact publication subject | Different body or implementation, unexpectedly accepted diagnostic control, or an inexact reimport | Both profiles author the same stored entry and main functions, refuse the existing nonmovable pointer and ordinary C variants, and commit and reimport the same snapshot in their own catalogs. The leaf preview is `PARTIALLY_VERIFIED` with `ASSUMED` primitive boundaries in both profiles. Reimport is `unchecked`. |
| Tool discovery and native build boundary | An unsupported proof silently permits the build, or the restricted refusal is misclassified as a runtime result | The restricted libc C-shared build refuses before the leaf executable is built. The outer result is `VerificationFailed` and the nested scalar status is `ERROR` with a missing-Boogie diagnostic and three named scalar checks. This is a tool-availability boundary on the transitive prerequisite. |
| Maintained linked execution and independent predicate check | Wrong linked runtime provider, unfulfilled original observer, wrong value or process exit | Managed discovery reaches the original native observer at O0 and O3 in both runs. All four exits are zero. The leaf artifacts have 817,960 bytes at O0 and 506,672 bytes at O3, retain the same linked runtime provider identity within each run and report `unchecked`. |

~~~mermaid
flowchart LR
    W["Required historical shared errno leaf"] --> P["Same stored entry and main"]
    P --> S["Ordinary verify, commit and exact reimport"]
    S --> C["Build prerequisite libc C shared artifact"]
    C -->|Managed discovery| N["Link leaf and existing destination observer"]
    C -->|Restricted discovery| R["Missing Boogie leaves build unverified"]
    N --> T["Check fiber, worker and caller errno slots"]
~~~

The managed path executes the existing source and observer, while
the restricted path stops at a prerequisite. The maintained first
thread starts with errno 87. Its fiber begins at zero, keeps 61
across the worker switch and keeps 93 after a yield, before returning
19. After the fiber ends, the caller again sees its original 87.
The independent reading of the C observer requires the destination
worker's thread slot to remain at 101, requires a task pointer
distinct from that thread slot and observes a single destination
completion. A passing process exit checks this conjunction. The
experiment does not collect address values, infer a universal
scheduling property or prove a system-wide TLS policy.
[Maintained LLMLang fixture](../../../draft/build/server/tests/shared_errno_target.py)
· [Destination observer](../../../draft/build/server/tests/fixtures/movable_errno_destination.c)

## Evidence boundary and remaining work

Proof preview, ordinary commit, reimport, native linking and
process exit remain distinct observations. The durable raw
receipts include exact subject and snapshot identities, the
transitive failed query hash and scalar check subjects, and
the two optimized/native outputs per managed discovery run.
The stable projection removes only variable publication
identifiers and generated binary digests. Those digests stay
available in the original per-run files.

An initial O0 attempt on the writable overlay hit a rustc
temporary directory allocation error after the separate libc
build. The private temporary memory filesystem resolved the
capacity issue for the paired replays. This failure says
nothing about runtime correctness or verifier admission.
[Overlay resource observation](VCG-MANDATORY-MOVABLE-ERRNO-01/overlay-failure.json)

The result advances c4 for one exact mandatory leaf. The sibling
shared-errno scenarios, remaining I/O workload families and other
legacy jobs retain their separate evidence requirements. The
current guarded build depends on the managed verifier for its
transitive scalar prerequisite. No ordinary clean migration,
replacement route or policy relaxation follows. Criterion c5
remains open and no existing workflow or gate changes.
[Required workload matrix](RT-33-VCG-MANAGED-CI-COVERAGE.md)

## Reproduction

Use CPython 3.12.14 on x86-64 Linux with the recorded research
server, Rust 1.85.1, Boogie 3.5.5, .NET and Z3 4.13.3.
Point `TMPDIR` to a private, executable scratch directory large
enough for the two ordinary native builds. The
[runner](VCG-MANDATORY-MOVABLE-ERRNO-01/check.py) pins
the source and tool identities, follows the maintained functions,
and records actual ordinary dispositions. The
[comparison](VCG-MANDATORY-MOVABLE-ERRNO-01/compare.py) checks
categorical replay and retains the original raw evidence.
[First receipt](VCG-MANDATORY-MOVABLE-ERRNO-01/raw-37.json)
· [Second receipt](VCG-MANDATORY-MOVABLE-ERRNO-01/raw-91.json)
· [Stable receipt](VCG-MANDATORY-MOVABLE-ERRNO-01/evidence.json)

~~~sh
study=research/formal-verification/RT-33/VCG-MANDATORY-MOVABLE-ERRNO-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --checkout "$PWD" \
    --server "$LLMLANG_SERVER_RESEARCH" --rustc "$RUSTC" --z3 "$Z3" \
    --boogie "$BOOGIE" --dotnet "$DOTNET_ROOT/dotnet" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" > "$out/stable.json"
cmp "$study/evidence.json" "$out/stable.json"
~~~

The table and diagram express the categorical outcomes. No timing
comparison was performed. Hosted diagram rendering and independent
human review remain open.
