# RT-33 — Required F16 square-root leaf with native-only discovery

- **Registry study** vcg-10-migration, c5.
- **Experiment** VCG-REQUIRED-F16-SQRT-01.
- **Baseline** 8b162e7541b5c85ab3c05909d80cb536e8c660c5.
- **Evidence** Exact maintained numeric leaf, stripped process environment and executable trace, production verification/publication, and independently checked native outputs.
- **Decision status** Partial evidence under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and exact required scope

Can the maintained F16 square-root leaf preserve its required proof dispositions without .NET, JVM, Boogie or Why3, while the published native artifact agrees with an independent exact oracle? The [preregistration](VCG-REQUIRED-F16-SQRT-01/protocol.json) is fixed at e01ea41f. The [required workflow](../../../.github/workflows/llmlang-server.yml) selects the numeric MCP group, which calls the maintained check_f16_sqrt through exercise_numeric. The [migration review](RT-33-VCG-MIGRATION-EVIDENCE-REVIEW.md) left wide square-root and other numeric cases open. Here the ordinary test function is executed unmodified from the pinned checkout. The comparison covers this exact leaf of that group.

The runner uses the prepared server from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1. It checks the source and locked build inputs against the baseline. Each seed opens a new catalog inside a process with an empty inherited environment, a small native command discovery allowlist, and the pinned Rust compiler and Z3. The actual leaf runs under strace. The executable basename inventory is cc, collect2, ld, llmlang-server, python3, rustc, sqrt-observer, tee and z3. The environment supplies no managed-tool variables and those four tools are absent from its command discovery and observed execution attempts. This is a local discovery and process observation, separate from managed binaries that may exist elsewhere on the host.

~~~mermaid
flowchart LR
    C["Required numeric suite selects check_f16_sqrt"] --> N["Unchanged local Toolchain fixture, native-only PATH"]
    N --> V["Ordinary floating proof roles and Z3 requests"]
    V --> G["Required commit publishes reference and refuses faults"]
    G --> B["Build published reference at O0 and O3"]
    B --> O["Compare complete output words against squared-midpoint oracle"]
~~~

## Observed outcomes

| Exact case | Ordinary disposition | Independent check |
| --- | --- | --- |
| Retired builtin spelling | Source validation refused | Maintained authoring rejection precedes proof selection. |
| Maintained source square root | Body conformance and public refinement verified, commit published | Same published implementation builds under O0 and O3, and all 65,536 result words match the independent oracle at both levels. |
| Change rounding comparison from greater to greater-or-equal | Required commit refused, body postcondition fails at 0x2bff | Correct word 0x33ff, mutant result 0x3400. |
| Erase negative zero | Required commit refused, body postcondition fails at 0x8000 | Correct word 0x8000, mutant result 0x0000. |
| Checked unsigned subtraction at zero | Required commit refused, word definedness fails at 0x0000 | The actual input selects subtraction of one from zero in U16, so no defined returned result. |

The [seed 37 capture](VCG-REQUIRED-F16-SQRT-01/raw-37.json.gz) and [seed 91 capture](VCG-REQUIRED-F16-SQRT-01/raw-91.json.gz) preserve exact source changes, proof roles and context identities, required disposition, normalized exact solver assertions and artifact identities. The [audit](VCG-REQUIRED-F16-SQRT-01/audit.py) freshly repeats the 91 distinct captured query segments at one pinned timeout. It obtained 11 SAT and 80 UNSAT. The reference preview contributed 29 requests (2 SAT and 27 UNSAT), the immediate reference commit issued no new request, and the negative commit contributed 63 requests (9 SAT and 54 UNSAT). The grade of a managed gate depends on the ordinary checked roles and witness disposition. Solver counts include feasibility checks and do not individually decide publication. The proof roles carry ordinary trusted Z3 results without portable checked certificates.

For the separate native oracle, every nonnegative finite binary16 value is an exact integer multiple of 2⁻²⁴. The auditor orders the candidate squares in that integer scale, locates the two adjacent output candidates, and compares the exact input to the square of their arithmetic midpoint. It uses integer arithmetic throughout and applies the even rule at equality. There were zero such exact midpoint equalities in this finite domain. The model explicitly preserves signed zero and positive infinity, and emits canonical NaN for negative nonzeros and NaN inputs as required by the selected source. Both independent seeded replays confirmed 131,072 Rust-ABI results per run. The [audit receipts](VCG-REQUIRED-F16-SQRT-01/) and compressed result streams retain the full output words. The compiler labels the two artifacts unchecked. The agreement is an exhaustive finite runtime observation, separate from a proof connecting the solver to the compiler.

## Reproduction and remaining gate

Use Linux x86-64, Python 3.12.14, prepared pinned LLMLang server, Rust 1.85.1, Z3 4.13.3 and the pinned strace executable. Set LLMLANG_SERVER, Z3 and RUSTC to absolute executable paths. The [runner](VCG-REQUIRED-F16-SQRT-01/check.py) resolves the native allowlist from the available host tools before launching the clean child.

~~~sh
study=/path/to/VCG-REQUIRED-F16-SQRT-01
out=$(mktemp -d)
for seed in 37 91; do
    mkdir "$out/$seed"
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$Z3" "$RUSTC" /usr/bin/strace "$out/$seed" > "$out/raw-$seed.json"
    python3 -B "$study/audit.py" "$out/raw-$seed.json" "$Z3" "$out/$seed" > "$out/audit-$seed.json"
    python3 -B "$study/compare.py" "$out/raw-$seed.json" "$out/audit-$seed.json" "$study/raw-$seed.json.gz" "$study/audit-$seed.json"
done
~~~

The exact stored subjects, normalized assertions, proof-role results, managed-discovery observations and native streams agree across seeds. Full snapshot and native archive identities differ and are retained. The stable comparison omits those two categories of fresh identities and the consequently different raw-receipt digest.

[Criterion c5](../../research-management/registry/stage-2.json) remains open. The successful restricted leaf leaves the rest of the required numeric group, the current scalar managed dependency, fresh full build and installation, and the full current hosted required workflow unqualified. The existing required workflows and publication rules are preserved.
