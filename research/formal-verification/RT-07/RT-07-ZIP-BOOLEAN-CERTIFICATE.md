# RT-07 — Source binding of an ordinary iterator-zip certificate

- **Registry study** `certificate-source-correspondence`, c2.
- **Experiment** ZIP-BOOLEAN-CERTIFICATE-01.
- **Baseline** `4f0908b796ada99484305135f31e53498825a714`.
- **Evidence** Ordinary Toolchain authoring, certificate and package replay, plus independent finite correspondence.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and scope

Does an ordinary `pairs_in_order(left, right)` certificate for the
maintained iterator-zip body bind each first-event action to the
exact encoded Boolean verification condition? The
[ordinary package-certificate fixture](../../../draft/build/server/tests/package_certificates_target.py)
already demonstrates reuse and refusal for retained certificates.
The [byte-sequence rebind study](../RT-33/RT-33-SEQUENCE-PIN-REUSE.md)
measures a separate solver-verdict route. This experiment joins an
ordinary newly authored source body, its actual generated assertions
and the proof's answer for every possible first-event valuation.
The [Alethe premise study](RT-07-ALETHE-CONSTRUCTION-PREMISES.md)
does the corresponding analysis for typed integer bounds in another
proof format.

The scope is one pull of the maintained zip callback. A first event
either yields an item or finishes. The expected callback pulls left
first. If left finishes, the callback stops. If left yields, the
callback pulls right and returns a pair in left/right order exactly if
right also yields. The [registered protocol](ZIP-BOOLEAN-CERTIFICATE-01/protocol.json)
fixes two ordinary controls. One reverses the receivers and the other
removes the successful pair.

~~~mermaid
flowchart LR
    A["Exact stored zip implementation and selected rule"] --> B["Ordinary sequence violation encoder"]
    B --> C["Z3 decision and built-in finite certificate check"]
    C --> D["Commit exact proof with package"]
    D --> E["Cold ordinary import and certificate recheck"]
    A --> F["Independently derive four first-event traces"]
    B --> G["Independently evaluate actual Boolean assertions"]
    F --> H["Compare source and query on every input"]
    G --> H
    C --> I["Independently check each attached witness byte"]
    G --> I
~~~

A separate source reader identifies the receiver order and the returned
pair from the three exact stored bodies. It derives the pull trace by
running those first-event decisions in a fixed two-input model. A
separate bounded SMT expression reader interprets the actual declarations
and assertion. This is a correspondence test for the observed source
shape. It does not execute the compiled iterator.

## Results

| Subject | Source and wire violations out of four | Ordinary body and refinement | Publication or replay |
| --- | ---: | --- | --- |
| Left-first reference | 0 | Both `VERIFIED`; body starts an actual Z3 check and gets a checked valuation certificate | Published with checked body certificate. A new catalog imported it, rechecked that certificate and avoided the selected fresh solver request. |
| Right-first control | 4 | Both `UNKNOWN`, with reported countermodel | `VerificationFailed`, no accepted body certificate. |
| Missing-pair control | 1 | Both `UNKNOWN`, with reported countermodel | `VerificationFailed`, no accepted body certificate. |

All twelve source and wire valuations agree. The wire declares
`left_yields` before `right_yields` and treats the first declaration as
the least significant valuation bit. Its single assertion checks for a
wrong first receiver, a disagreement in whether to pull right, or a
wrong pair when both sides yield. Each matching reference valuation
falsifies assertion zero. The attached
`llmlang-bool-enumeration/v1` payload has a 64-byte query identity
followed by four zero-valued assertion indices. The independent reader
checks the exact identity from the language version, language-component
registry digest, proof profile and actual assertion bytes. The saved
obligation and run bind the certificate to the exact implementing
function and body-conformance role. The public-refinement row remains
separate from that certificate.

| Admission control | Observed disposition and scope |
| --- | --- |
| Truncated payload, out-of-range index, or wrong identity prefix | The independent reader refuses each exact altered payload. |
| Remove the sole assertion | Refused even when the altered wire's identity is supplied. With no assertions, all four valuations are countermodels. |
| Retain witness bytes for either faulty source and recalculate the current key | Both independently refused on a witness that selects an assertion true in the new scope. The actual faulty source bodies separately fail the ordinary required commit. |

These six controls exercise the detached independent checker.
The ordinary Toolchain receives only the three normally authored
source subjects and replays the unchanged checked reference package.

## Adapter selection and trust boundary

| Layer | Exact scope and evidence strength |
| --- | --- |
| Production source extraction and encoder | The maintained sequence verifier selects `pairs_in_order` for the recorded implementation and rule. Stored body, exact generated assertion and independent finite evaluator are compared for the three subjects. |
| Solver and proof checker | Pinned Z3 supplies a fresh decision. The compiled Toolchain's separate finite check verifies the selected false assertion for every valuation and can recheck the same certificate under the imported role. Its proof format supports a bounded Boolean grammar. Mixed sorts and arbitrary iterator predicates remain outside this experiment. |
| Independence and trusted components | The independent trace, parser and enumeration recompute the exact finite outcome and witness interpretation. This adds a scoped oracle alongside the prepared server, its built-in checker, and the operating-system process and package-store observations. General decoder and compiler soundness remain open. |

## Reproduction and next boundary

Use CPython 3.12.14, the prepared Toolchain server built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, and the pinned Z3 4.13.3
on Linux x86-64. Use the ordinary prepared Toolchain environment,
including its existing Boogie and library configuration. The
[runner](ZIP-BOOLEAN-CERTIFICATE-01/check.py) reuses maintained
authoring operations and captures actual solver assertions. The
[canonical source templates](ZIP-BOOLEAN-CERTIFICATE-01/bodies.json)
and [receipt](ZIP-BOOLEAN-CERTIFICATE-01/evidence.json) preserve exact
source and wire, all finite decisions, checked payload and cold
replay. The categorical comparison uses a workflow and tables.
No timing chart is needed.

~~~sh
study=research/formal-verification/RT-07/ZIP-BOOLEAN-CERTIFICATE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER"     > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
~~~

Both seeds reproduced identical receipts. The
[Stage 2 correspondence criterion](../../research-management/registry/stage-2.json)
stays open for other admitted certificate formats, general parser
coverage and additional producer/source premises. One follow-up
could join the exact ordinary first-event certificate for the
single-iterator next operation to its independent event model and
compare the evidence boundaries of both built-in Boolean scopes.
Q1–Q4 are supported for the scoped input and controls. Q5 retains
the current proof-policy and coverage boundaries. Hosted Mermaid
rendering and separate human review remain pending.
