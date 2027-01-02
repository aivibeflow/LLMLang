# RT-33 — Clean bounded LRAT package builds and exact-seed rollback

- **Registry study** smt-38-40-bootstrap, additional evidence for c4.
- **Experiment** SMT-LRAT-CLEAN-SEED-01.
- **Baseline** 1a8ac7405b947119760204c0754011e14e1f59dd.
- **Evidence** Pinned bounded DIMACS/LRAT package, clean Lean builds, independent kernel recheck, archived dependency comparison and detached rollback control.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Seed and boundary

Can a clean rebuild recover the exact bounded DIMACS/LRAT package after selecting a different but valid proof under the same compiler and theorem name? Can the archived source import closure account for the modules read by the serialized package? The [preregistered protocol](SMT-LRAT-CLEAN-SEED-01/protocol.json) at 741891de reuses the exact five checked modules from the [bounded DIMACS study](RT-33-LLMLANG-LRAT-DIMACS.md). The earlier [affine rollback](RT-33-SMT-AFFINE-ROLLBACK.md) tested an incompatible Lean-release dependency. The present rollback uses one compatible compiler and tests exact subject identity when the alternate package itself is well formed and its different theorem checks.

The retained seed is the archived one-variable formula with the two unit clauses x and ¬x. The signed DIMACS input is paired with the archived ordered LRAT proof containing one empty addition. The alternate formula has the same declared width and clause count and replaces ¬x with x. It uses the same certificate bytes and is satisfiable. Enumerating both Boolean assignments gives no satisfying assignment for the retained formula and exactly one, x = true, for the alternate. The enumeration depends on the exact signed rows and does not invoke either theorem checker or the LRAT implementation. It justifies the tiny semantic seed proposition independently of the compiler under test.

The operational route runs the ordinary bounded Lean DIMACS decoder and LRAT checker on the original formula and certificate bytes. It evaluates to true for the retained subject and false for the alternate. A direct attempt to close that operational evaluation with kernel reflexivity fails with “not definitionally equal”. The [kernel follow-up](SMT-LRAT-CLEAN-SEED-01/kernel-addendum.json) at 218126bf separates the concrete Boolean formula proof from operational evaluation. It generates the exact signed proposition from the two recorded literals and exports the Boolean theorem named Seed.exact. The alternate uses the same theorem name for its valid satisfiability witness. The experiment distinguishes the independently rechecked Boolean theorem, the evaluated formula/certificate bytes and the restricted source adapter connecting their subjects.

~~~mermaid
flowchart LR
    A["Archived canonical signed rows and fixed certificate"] --> B["Independent two-assignment oracle"]
    A --> C["Clean exact package compilation and serialized replay"]
    B --> D["Boolean theorem for the selected subject"]
    D --> K["Lean export and independent Nanoda recheck"]
    C --> Q["Observe bounded reader and checker on exact bytes"]
    F["Source header graph and serialized import closure"] --> C
    G["Cached archive and loader dependency fingerprints"] --> C
    C --> R["Check retained, alternate and rollback applicability"]
    K --> R
~~~

The independent root is a proposition about one exact pair of signed unit rows. It supplies no trust premise asserting that the executable itself is sound. A compiler seed would need independent qualification for executable construction and for the complete chain that supplies its supporting tools.

## Clean build and rollback checks

| c4 prerequisite | Tested boundary |
| --- | --- |
| Two clean retained builds | Each started in a new empty directory, staged the original five Lean sources plus the generated Seed module, ran Lean with warnings as errors, and replayed all six serialized modules with LeanChecker. The two retained manifests match. |
| Alternate round | Changes only Seed among the six module records. Lean and Nanoda both check the alternate Boolean proposition, while the exact same LRAT certificate is refused on the alternate formula. |
| Stale-predicate control | Changing the two literals to the alternate subject while retaining the claim that the formula is unsatisfiable fails Lean compilation. |
| Exact rollback | A third clean retained build recovers the original compiled module identities, positive verifier observation and independent proof export. |
| Detached applicability | A fresh retained repeat and restored package match the retained subject identity. The compatible alternate and an explicitly relabelled alternate have the same root name and fail applicability to that retained subject. |

The [machine capture](SMT-LRAT-CLEAN-SEED-01/raw.json) preserves source and compiled package fingerprints, compiler and serialized replay output, Lean export digest, exact second-checker output and the stale and reflexivity diagnostics. The [independent receipt audit](SMT-LRAT-CLEAN-SEED-01/audit.py) reconstructs a retained package identity from the exact subject profile, module source and artifact hashes, required tool hashes, retained archive digest, fixed certificate and named proof export. Its [receipt](SMT-LRAT-CLEAN-SEED-01/audit.json) records both positive comparisons and both refused comparisons. LeanChecker replayed six modules in each of the four clean directories. Nanoda checked 63 declarations for the 86,520-byte retained export, 15 for the 12,376-byte alternate, and 63 for the restored export. Both theorem forms record zero exported axioms. All three Nanoda runs exited successfully with no typechecker errors, and each preserved the independent pretty-printer diagnostic “Unable to print axioms”. The restored export matched the first byte for byte. The isolated matcher exercises research evidence selection. A production upgrade, import-policy transition or rollout rollback was outside this study.

## Dependency evidence and trust limits

The [closure helper](SMT-LRAT-CLEAN-SEED-01/Closure.lean) reports Lean’s imported module names after opening the actual serialized root in both the first and restored retained build. A Python traversal reads the separate import headers and includes the implicit Init import. The two independently extracted module sets agree with the graph of six project modules and 1,167 release modules reached by 5,326 source import edges. The archive comparison streams the relevant official release source and compiled object members and independently hashes the installed files. For every selected module it requires the source and main .olean object and records installed archive companions where present. It also checks release libraries resolved for the four actual compiler, replay, export and second-checker executables. All 8,178 selected archive members matched, covering 1,018,209,408 uncompressed bytes. The archive digest matches the historical pin from the affine rollback receipt.

The receipt retains dynamic dependency observations from readelf and ldd with file fingerprints for loaded host libraries and the resolved release paths. The receipt records five release libraries, seven host libraries, and the four executable identities. Nanoda and leanexport match the prior independent-kernel study’s exact fingerprints. Both appear as exact members of the cached official release archive alongside lean and leanchecker. Source-build provenance for the four executables remains a separate trust dependency. The archive, imported library artifacts, Lean compiler and its ELF dependencies, proof exporter, Nanoda executable and its parser extensions, host execution, and the small source/identity audit remain trusted inputs in the applicable stages. The Lean-reconstructed source graph covers the selected package imports. It is not a source-build inventory of the compiler, Rust/C toolchain components or host OS.

## Reproduction and remaining work

Use CPython 3.12.14, Python zstandard 0.25.0, and the pinned Linux x86-64 Lean 4.36.0 distribution at 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9. LEAN_TOOL_CACHE must contain both the installed distribution and cached official archive, with the exact previously pinned leanexport and nanoda_bin under the distribution’s bin directory. The experiment reads existing artifacts only. Both Python hash seeds reproduced the capture and audit receipt byte for byte. The comparison covers categorical identities and outcomes. Run from the baseline checkout with the evidence directory available at study.

~~~sh
study=/path/to/SMT-LRAT-CLEAN-SEED-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LEAN_TOOL_CACHE" > "$out/raw-$seed.json"
    cmp "$study/raw.json" "$out/raw-$seed.json"
    PYTHONHASHSEED=$seed python3 -B "$study/audit.py" "$out/raw-$seed.json" > "$out/audit-$seed.json"
    cmp "$study/audit.json" "$out/audit-$seed.json"
done
~~~

[Criterion c4](../../research-management/registry/stage-2.json) remains open. A separately justified compiler/checker build seed, source-to-executable construction for the named tools and their transitive build dependencies, independent archive publication provenance and a maintained required-gate rollback remain to be demonstrated. The current independent justification attaches to the exact finite theorem and compatible package rollback.
