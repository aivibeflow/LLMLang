# RT-00 independent review of cleanup, sequence and rollback observations

- **Registry study** `corpus-claim-evidence`, criteria c3 and c4.
- **Experiment** RT00-RECENT-OBSERVATIONS-01.
- **Baseline** `4f0908b796ada99484305135f31e53498825a714`.
- **Evidence** Exact retained source and process records, independent finite reasoning, fresh bounded SMT groundings and installed Lean member measurements.
- **Decision status** No implementation, authority or verification policy adopted.

## Question and scope

Which effects or checks support the material claims in three recent
reports? A disposal marker can begin before a process terminates without
completing. A rebound caller can reuse a proof of the newly selected
provider while acquiring a new obligation. A previously qualified
Lean theorem must still match the complete restored package and exact
independent-checker policy. The
[preregistered cohort](RECENT-OBSERVATIONS-01/scope.md)
fixes the three reports, the comparison subjects and falsifiers.
It supplements the [earlier scope review](RT-00-PUBLISHED-SCOPE-REVIEW.md)
of T03, certificate phases and managed fresh admission.

## Material claim register

| Claim and affected decision | Independent check and observed result | Evidence class, boundary and falsifier |
| --- | --- | --- |
| **CLEANUP-01.** Under the two selected hosted bindings, either the return reaches the caller, a single overflow unwinds, or a second panic aborts before the caller witness runs. Preserve the scoped cleanup observation under ADR-052 and ADR-063. [Source report](../../language-design/RT-03/RT-03-PARSED-CLEANUP-PANIC.md) | Decode the independent mode bits and the eight marker streams per seed. Across 16 observations, six calls return 17, eight exit 101 and two end in SIGABRT. The caller observes the pending return only after successful callee cleanup. In both original dual-overflow observations the last marker is the callee destructor's overflow marker. | Archived C-external assumption and native executable traces, paired with a separate control-flow calculation. New builds were not executed. An incorrect terminal prefix, extra completion marker or incorrect assumed-verification class falsifies the row. No global unwinding or destructor error policy follows. |
| **SEQUENCE-01.** Rebinding from A to B preserves the caller and required Contract while changing the provider-dependent obligation. Preserve exact scope binding under ADR-082. [Source report](../../formal-verification/RT-33/RT-33-SEQUENCE-PIN-REUSE.md) | A and B call records agree on the caller and required Contract and differ on the callee, obligation and verification context. The rebound and isolated fresh B records have identical call subjects. Fresh B executes one direct body query with bytes identical to the archived B query. All other five caller records execute zero solver checks. | Archived maintained Toolchain records. The label `A_cold` means the first A caller check and already reuses the provider body. A new Toolchain run or broader cache correctness theorem is outside this review. An old call identity or changed exact wire falsifies the scope. |
| **SEQUENCE-02.** The exact correct providers and the incorrect-byte candidate produce the predicted bounded obligations. Separate solver results from admission under ADR-082 and ADR-083. [Source report](../../formal-verification/RT-33/RT-33-SEQUENCE-PIN-REUSE.md) | Generate all 42 list inputs using capacities 1–4, each initial prefix and three selected byte values. Re-run the retained queries with fresh groundings, one formula per provider. A and B each return 42 UNSAT. The incorrect-byte query returns 20 SAT and 22 UNSAT. The archived ordinary request reports `UNKNOWN` with a countermodel and refuses publication. | Newly replayed solver outputs and separately derived list semantics. No proof certificate, arbitrary array equivalence or fresh verification gate experiment. A wrong listed mutation result or a mismatched transport digest falsifies the observation. |
| **ROLLBACK-01.** The archived mixed Lean object pair cannot qualify as a complete supported package. Preserve exact artifact selection under ADR-083. [Source report](../../formal-verification/RT-33/RT-33-SMT-AFFINE-ROLLBACK.md) | Match both installed four-member sets to their archived digest records. The three package records refer to the same two tracked source digests. The restored manifest matches both original retained object digests. The mixed pair selects the alternate `LinearCertificate.olean` and the retained `Qualification.olean`. It matches neither complete manifest, and the archived import exits 1 with an incompatible-header diagnostic. | Newly measured installed-member bytes and archived compiler/module receipts. The release archives and clean builds were not repeated here. A matching package or changed expected module binding would falsify the archived discrimination. |
| **ROLLBACK-02.** The archived independent result applies to one retained root and its exact axiom policy. Do not qualify a broader bootstrap through report labels. [Source report](../../formal-verification/RT-33/RT-33-SMT-AFFINE-ROLLBACK.md) | Join the prior and restored `Qualification.checked` export digest, exact 5,428,035-byte size, tool digests and strict policy. The prior checker result records 1,992 declarations with zero typechecker errors and one separate pretty-printer error. Removing `Quot.sound` from the allowed set rejects that root. The root that assumes `Qualification.checkerReport` is rejected under the ordinary strict policy. | Archived independent checker output and exact scope/axiom join. No new Nanoda, Lean export or source-derived bootstrap qualification. A different root, admitted axiom set or installed tool identity invalidates the claim. |

~~~mermaid
flowchart LR
    A["Exact reports and archived sources"] --> P["Native cleanup marker prefixes"]
    A --> Q["Sequence calls and captured queries"]
    A --> R["Rollback manifests and retained root"]
    P --> C["Reconstruct four paths per binding"]
    Q --> S["Check updated subjects and ground intact solver input"]
    R --> T["Compare installed hashes, modules and prior policy"]
~~~

The branches combine different evidence classes. The marker comparison
shows what the hosted artifact did before termination. The solver
probe checks the bounded rule for the archived query. The exact package
comparison binds observations without establishing a new proof.

## Reproduction and limits

The [checker](RECENT-OBSERVATIONS-01/check.py) reads pinned Git
objects, constructs cleanup and list outcomes independently, hashes
the archived solver input and selected installed Lean members, and
executes the finite grounding probes without using the original
runners. The [receipt](RECENT-OBSERVATIONS-01/evidence.json) records
each exact input, result and scope. Use CPython 3.12.14, the pinned
Z3 4.13.3 binary and the Lean 4.34.0 and 4.36.0 installations named
in the prior receipts.

~~~sh
study=research/research-management/RT-00/RECENT-OBSERVATIONS-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --z3 "$Z3" --lean-releases "$LEAN_RELEASES" > "/tmp/recent-observations-$seed.json" || exit 1
  cmp "$study/evidence.json" "/tmp/recent-observations-$seed.json" || exit 1
done
~~~

The corpus criteria remain open for the other reports, and the three
implementation criteria retain their original outstanding scopes.
Categorical tables convey the observed denominators. There is no
timing measurement. Hosted rendering and independent human review
were not run.
