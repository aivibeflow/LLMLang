# RT-07 — Mutable cursor claims and the scope of a co-packaged Boolean certificate

- **Registry study** certificate-source-correspondence, c2.
- **Experiment** MUTABLE-CURSOR-CERTIFICATE-BOUNDARY-01.
- **Baseline** 8b162e7541b5c85ab3c05909d80cb536e8c660c5.
- **Evidence** Ordinary exact source and package runs, cold proof recheck, direct solver replay, independently checked integer rules and native results.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and source

Can one ordinary package carry a checked Boolean certificate for the first event of next while its mutable cursor keeps a separate integer interval claim? The [preregistered experiment](MUTABLE-CURSOR-CERTIFICATE-BOUNDARY-01/protocol.json) at d79616f0 extends the [maintained profile inventory](RT-07-CERTIFICATE-ADMISSION-PROFILES.md). It uses the [existing mutable cursor source](../../../draft/build/server/stdlib_io_packages.py) and [ordinary target fixture](../../../draft/build/server/tests/native_build_e2e.py). The latter demonstrates the normal typed cursor and simultaneous disjoint exclusive yields. The new test joins the live queries, saved roles, distinct cold dispositions and independently checked interval conditions.

The safe generic iterator holds a mutable suffix inside an option. Each call takes ownership of the current slot. If the suffix is nonempty, a split produces the current item and the remaining tail. The body restores the tail and yields the item. If the slot or suffix is empty, the consumed slot stays empty and the call yields None. The cursor obligation uses length, the current index and an arbitrary earlier index. It checks the next start, the restored tail and the exclusion of overlap with an earlier yielded item. In the same package, the independent next function promises the first event of an iterator. Its native Boolean query only branches on whether an item was yielded.

~~~mermaid
flowchart LR
    S["Ordinary package with two stored interfaces"] --> N["next: Boolean first-event query"]
    S --> C["iter_mut: integer suffix and interval query"]
    N --> P["Package Boolean certificate for exact next body"]
    C --> V["Trusted native Z3 verdict for cursor"]
    P --> I["Cold package recheck, no selected solver call"]
    V --> J["Cold fresh cursor solver check"]
    S --> A["Ordinary native consumer: two disjoint yields"]
~~~

## Typed proof and publication observations

| Source variant | Cursor | Co-packaged next | Required commit |
| --- | --- | --- | --- |
| Exact maintained body | Verified body and public refinement, no checked cursor certificate | Verified and checked Boolean certificate for next body | Published |
| Drop restored tail | UNKNOWN with countermodel | Next still verifies with same checked payload | Refused |
| Drop yielded item | UNKNOWN with countermodel | Next still verifies with same checked payload | Refused |
| Grouped tail Some({ tail }) | UNSUPPORTED, no cursor query or selected row | Next still verifies with same checked payload | Refused |

The [raw receipts](MUTABLE-CURSOR-CERTIFICATE-BOUNDARY-01/) bind exact canonical source, signature, contracts, selected obligations and query content. The portable 66-byte payload has a 64-byte query digest and two zero-valued assertion indices. The digest covers the format, language edition and registry digest, and exact Boolean wire. The independent reader reconstructs both valuations and confirms that its designated assertion is false in each. In the freshly imported reference package, the ordinary gate selected the exact next body obligation with certificate recheck and avoided that solver check. It issued a fresh solver check for the cursor body. Floating the valid next evidence to the cursor would cross both the query grammar and the stored role. The compiled Boolean reader only accepts the bounded propositional subset. The actual cursor query includes integer declarations, comparisons and arithmetic.

## Interval checks and native result

The [independent audit](MUTABLE-CURSOR-CERTIFICATE-BOUNDARY-01/audit.py) evaluates three actual cursor counterexample arms on 133 typed heads per emitted query. These cover lengths 1–6, each valid current index, and earlier indices from −1 through the length so the overlap premise can be both true and false. It also replays each exact recognized wire in a fresh Z3 process.

| Cursor formula | Finite violations | Independent witness and exact solver result |
| --- | ---: | --- |
| Reference | 0 / 133 | UNSAT |
| Lost tail | 100 / 133 | Length 2, cursor 0; the unvisited element is discarded, SAT |
| Lost item | 133 / 133 | Length 1, cursor 0; the selected item is discarded, SAT |
| Grouped tail | No selected wire | Ordinary unsupported disposition retained |

Detached removal of the active upper bound admits a cursor at length. Detached removal of the strict earlier-index relation admits overlap at earlier = cursor = 0. Removing either nonnegative conjunct separately leaves the exact retained refutation UNSAT. These are local changes to a mathematical wire, separate from ordinary publication. The [Lean module](MUTABLE-CURSOR-CERTIFICATE-BOUNDARY-01/Intervals.lean) checks the current bound, previous and tail disjointness, and the three small witnesses. It proves integer interval facts, with source extraction and machine borrow correctness outside that kernel model.

A separately published consumer keeps two yielded mutable references live, writes 5 through the second and 3 through the first, then checks two consecutive exhausted pulls. Its fresh ordinary O0 and O3 executables both return 35. They are classified as unchecked build artifacts. The result supplies a concrete observation of the two disjoint exclusive views and the exhaustion checks. It does not extend proof authority from next to the cursor or the consumer.

## Reproduction and remaining scope

Use CPython 3.12.14, the server built from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1, Z3 4.13.3, rustc 1.85.1 and Lean 4.36.0. The runner verifies exact maintained source and executable fingerprints. Save the paths in LLMLANG_SERVER, Z3, RUSTC and LEAN and run from the baseline checkout.

~~~sh
study=/path/to/MUTABLE-CURSOR-CERTIFICATE-BOUNDARY-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$Z3" "$RUSTC" > "$out/raw-$seed.json"
    PYTHONHASHSEED=$seed python3 -B "$study/audit.py" "$out/raw-$seed.json" "$Z3" "$LEAN" > "$out/audit-$seed.json"
    python3 -B "$study/compare.py" "$out/raw-$seed.json" "$out/audit-$seed.json" "$study/raw-$seed.json" "$study/audit-$seed.json"
done
~~~

The seeded receipts agree on stored subjects, proof roles, exact wires, verdicts, payload and native values. Whole executable fingerprints differ and are retained. The selected research comparison excludes those fingerprints and the resulting capture digest. [Criterion c2](../../research-management/registry/stage-2.json) remains open for the remaining profile encoders and proof premises. The mutable cursor gives concrete evidence of this production boundary, with integer checker authority and source-to-binary agreement still separate questions.
