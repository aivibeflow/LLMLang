# RT-33 — Native artifact replay of the affine certificate checker

- **Registry study** `smt-38-40-bootstrap`, c2.
- **Experiment** SMT-AFFINE-NATIVE-01.
- **Baseline** `d398b421bec056fb77623fd530581dceac4bc60f`.
- **Evidence** Kernel reduction and bounded execution of two compiled artifacts.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and prior evidence

The [independent kernel replay](RT-33-SMT-KERNEL-EXPORT-RECHECK.md)
rechecked two theorem roots covering the direct affine contradiction.
It left compiled checker correspondence open. This experiment tests
whether compiling the identical typed Lean checker preserves its decisions
on all cases that reached that function in the
[original affine certificate study](RT-33-LINEAR-CERTIFICATE-BINDING.md).
It links the proof-level subject, the C emitted by Lean and the resulting
Linux x86-64 executables.

A certificate supplies one nonnegative integer weight for each ordered
inequality. The checker first compares the certificate's subject with
the expected query, including polarity and context. It then requires
the weighted coefficient sums for both variables to vanish and the
weighted upper bound to be strictly negative. The checker theorem proves
that those conditions rule out a common rational valuation with any
positive denominator. The [preregistered fixture](SMT-AFFINE-NATIVE-01/protocol.json)
covers the original fifteen typed cases. Twelve other historical cases
stop at the wire decoder, and a separate case supplies no certificate.
Neither group enters the compiled typed function here.

~~~mermaid
flowchart LR
    A["Archived typed inputs and unchanged Lean checker"] --> B["Kernel-reduce every case"]
    A --> C["Emit native C from the same checker"]
    C --> D["Link separate O0 and O2 Linux ELFs"]
    D --> E["Execute every case"]
    F["Independent integer sums and exact subject equality"] --> G["Reconcile every outcome"]
    B --> G
    E --> G
~~~

The positive group covers the direct certificate, the weighted
certificate and a regenerated certificate for a reordered query.
The negative group includes stale scope, changed order without
regeneration, changed or unsupported polarity, incomplete weight
lists, a negative weight and a satisfiable fractional-model fixture.
The independent oracle computes ordered subject equality and each
integer column sum separately from the Lean checker. In the missing
weight cases it records the sum of available pairs for diagnosis and
requires exact row/weight length before interpreting those sums.

## Results and evidence boundaries

| c2 check | Falsifier | Observed result and evidence | Outstanding scope |
| --- | --- | --- | --- |
| Connect the typed source to its prior checked module. | Changed source, changed direct qualification subject or a different serialized checker identity. | The source SHA-256, exact direct subject, and rebuilt `LinearCertificate.olean` SHA-256 agree with the independently replayed prior package. [Prior source and proof replay](SMT-KERNEL-EXPORT-RECHECK-01/evidence.json) · [Native receipt](SMT-AFFINE-NATIVE-01/evidence.json) | The existing second-kernel replay concerns the prior affine theorem roots. |
| Prove the case decisions at the typed level. | Any disagreement with independent column sums or acceptance of a false decision theorem. | Lean reduces all 15 outputs using `decide` in the kernel. The deliberately changed first expected decision prevents elaboration of the fixture theorem. The finite equality reports `propext`, and the checker soundness report lists only the three pinned standard Lean axioms. [Generated Lean source](SMT-AFFINE-NATIVE-01/captured/Exercise.lean) | The fixture equality has the exact typed roster. General JSON-to-type correspondence remains open. |
| Check each linked artifact against the typed results. | Missing native checker symbol or library fingerprint, or any case disagreement. | The generated C calls the original checker symbol. The ELF reader finds the checker symbol in both executables, and the configured loader resolves the recorded Lean shared runtime. O0 and O2 each admit 3 and refuse 12, agreeing with both independent routes. [Generated C](SMT-AFFINE-NATIVE-01/captured/) · [Observed binary digests and decisions](SMT-AFFINE-NATIVE-01/evidence.json) | Per-artifact validation for these inputs. Compiler preservation for all inputs, mapped-runtime attestation, a production checker and the bootstrap remain open. |

The two binaries occupy 111,928 bytes at O0 and 115,440 bytes at O2.
Their ELF digests differ, while both compiled observations contain
the same ordered decisions. The Lean runtime is checked under the
same library search configuration as execution. The test records
compiler driver, loader and resolved-library digests. The executable
claim still depends on the compiler, linking tools, runtime and OS
environment.

## Reproduction

Use CPython 3.12.14, Lean 4.36.0 at `611c117`, Debian GCC 14.2.0
and GNU readelf 2.44 on Linux x86-64. The
[runner](SMT-AFFINE-NATIVE-01/check.py) verifies the original
archive pins against the named baseline and records the generated
Lean, C, serialized module, binary and runtime identities. The
[captured sources](SMT-AFFINE-NATIVE-01/captured/) retain the compiler
inputs. The C files use reproducible gzip encoding to preserve the exact
generated whitespace. Both seeded runs reproduced exact build and decision receipts.

~~~sh
study=research/formal-verification/RT-33/SMT-AFFINE-NATIVE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LEAN_PREFIX"     --archive "$out/source-$seed" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
  diff -r "$study/captured" "$out/source-$seed" || exit 1
done
~~~

The study records categorical outcomes. The comparison table and
workflow convey them without a performance chart. The independent
oracle and finite kernel theorem support the scoped decisions.
Hosted Mermaid rendering and independent human review remain pending.
The [bootstrap criterion](../../research-management/registry/stage-2.json)
stays open. A next qualification step must join a maintained checker,
its resource-bounded decoder and independently validated compiler
output on the same exact proof/query evidence.
