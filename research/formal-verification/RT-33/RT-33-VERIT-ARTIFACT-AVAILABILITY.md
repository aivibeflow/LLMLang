# RT-33 veriT archive provenance and proof-format smoke

[SMT-01 and SMT-04](../../../plan-smt.md#a-research-and-formalization) track the availability and evidence interfaces of external SMT tools. The [solver inventory](RT-33-SMT-PROOF-INVENTORY.md) could identify the veriT source route through Isabelle but hit an executor proxy refusal. This follow-up records distinct source and built-component routes for 2026.05, then tests one exact, older executable from a published verification artifact. The experiment asks whether that executable emits a proof the pinned Alethe checker can read on one named linear real arithmetic query. Alethe is a proof exchange format for SMT.

## Sources and executable

| Route | Provenance | Observed availability |
| --- | --- | --- |
| Upstream 2026.05 source | Isabelle's [component recipe](https://github.com/isabelle-prover/mirror-isabelle/blob/832915b8f33b2f0f7f9e42da16735068a75e99dc/src/Pure/Admin/component_verit.scala) pins the `www.verit-solver.org` source URL, unpacks its `src` directory and copies the source license and built executable into the component. | The proxy returned CONNECT 403. The source archive contents and digest remain unverified in this executor. |
| Isabelle 2026.05 component | Isabelle's [settings](https://github.com/isabelle-prover/mirror-isabelle/blob/832915b8f33b2f0f7f9e42da16735068a75e99dc/etc/settings) identify the component repository. Its [component list](https://github.com/isabelle-prover/mirror-isabelle/blob/832915b8f33b2f0f7f9e42da16735068a75e99dc/Admin/components/main) selects `verit-2026.05` and its [archive checksums](https://github.com/isabelle-prover/mirror-isabelle/blob/832915b8f33b2f0f7f9e42da16735068a75e99dc/Admin/components/components.shasum) assign SHA-1 `463b5129cf11793cffb8e4bb91fd495dce898276` to the generated component archive. | The proxy returned CONNECT 403. The archived platform files and component license remain unverified. |
| Historical distribution source 2021.06.2-rmx | [Nixpkgs](https://github.com/NixOS/nixpkgs/blob/b6018f87da91d19d0ab4cf979885689b469cdd41/pkgs/by-name/ve/verit/package.nix) pins a historical source URL and digest. [Gentoo](https://github.com/gentoo/gentoo/blob/8062e93446abf76ba3f568e61bbc5f77bf4be2b1/sci-mathematics/verit/Manifest) records the same filename at 683,775 bytes plus SHA-512 and BLAKE2B. | The historical source host returned CONNECT 403. The published digests identify the referenced distribution archive. |
| Historical Lean-SMT CAV'25 artifact | Its [README](https://github.com/cvc5/artifact-cav25-lean/blob/9be49c01738a3c8f7c7dc51c55e7ef6c9b8eec5d/README.md) names the published image. Its [Dockerfile](https://github.com/cvc5/artifact-cav25-lean/blob/9be49c01738a3c8f7c7dc51c55e7ef6c9b8eec5d/Dockerfile) fetches and builds `veriT9f48a98`. | The original LRI source URL returned CONNECT 403. Two digest-checked layers of the published image supplied the unpacked source tree and a runnable executable. |

These CONNECT failures occurred before the executor could reach the origin servers. The exact probe invocation and results are in the [network receipt](VERIT-ARTIFACT-AVAILABILITY-01/availability.json).

The image tag is `abdoo8080/lean-smt-artifact:v4`. The reproducer addresses its Docker manifest by SHA-256 `afd072657fb877e75a434ba66d345e11f79f978fd3e97571cd3912ed90863d2a`. It verifies the config and the two layer entries whose recorded build commands match the source extraction and compilation steps. These layers total 3,079,929 compressed bytes. The experiment uses neither the full image nor its entrypoint. It reads the exact executable member and the source layer's packaging license file. The 2,210,888-byte executable is a Linux x86-64 ELF with SHA-256 `b4d29e0298fce0c6d971d8d133f39d3fb9e8602985ef20edd3db5104e4a2ee8d`. Its version command prints `This is veriT, version dev`. The `9f48a98` label comes from the artifact's archive and directory names. The pinned build history provides provenance for the distributed binary. A compiler rebuild and source correspondence proof remain open. The source layer's `scripts/install/LICENSE` member contains BSD-style redistribution terms for its copyright holders. The receipt records that exact file, while the complete binary and dependency license review remains open.

```mermaid
flowchart LR
  Isabelle[Isabelle pinned metadata] --> Source[2026.05 upstream source URL]
  Isabelle --> Component[2026.05 built component with separate checksum]
  Source --> Refused[Executor proxy refuses connection]
  Component --> Refused
  Paper[Lean-SMT CAV 2025 artifact] --> Manifest[Digest-pinned Docker manifest]
  Manifest --> Layers[Two verified source and build layers]
  Layers --> Binary[Exact historic veriT binary]
  Query[Exact named affine query] --> Binary
  Binary --> Modes[Three legacy exports]
  Query --> Carcara[Carcara parser]
  Modes --> Carcara
  Carcara --> Rejected[Three parser refusals]
```

The upper path identifies two distinct 2026.05 archives. The lower path provides the executable observation from a separately published historical image.

## Replay results

The [named fixture](VERIT-ARTIFACT-AVAILABILITY-01/named-affine.smt2) asserts `upper`, meaning `amount ≤ 1`, and `lower`, meaning `amount ≥ 2`, for a real-valued amount. The independent arithmetic argument is that transitivity would imply `2 ≤ 1`. The SAT control uses `amount ≥ 0` and has witness `amount = 1/2`. A second control moves `:produce-proofs` after the logic declaration to test the producer's input-order constraint.

| Invocation | Producer observation | Independent checker observation |
| --- | --- | --- |
| Contradiction, mode 0 | Exit 0, `unsat`. A numeric trace begins `1:(input …)`. | Carcara 1.2.0 exits 1 with `invalid` and an unexpected token `1`. |
| Contradiction, mode 1 | Exit 0, `unsat`. A Lisp-style trace begins `(set .c3 …)` and refers to `upper` and `lower` in its final step. | Carcara exits 1 with `invalid` and an unexpected token `set`. |
| Contradiction, mode 2 | Exit 0, `unsat`. The proof bytes equal mode 1 for this query. | The same parser refusal as mode 1. |
| Satisfiable control, mode 2 | Exit 0, `sat`. The output file contains only `Formula is Satisfiable`. | The arithmetic witness independently satisfies both bounds. |
| Late proof option, mode 2 | Exit 255, diagnostic `set-logic already issued`, absent proof file. | The recorded producer input failure stops the evidence path. |

The checker result is a format-boundary observation. The proof rules in these traces remain unchecked. LLMLang would need a format-specific, independently validated parser and rule checker to admit such legacy output. An alternative experiment would use a verified modern producer archive and replay its output with the paired checker on exactly the same fixture. Access to either pinned 2026.05 archive and modern producer–checker compatibility remain open in this executor. This result supplies a reproducible historical comparison for SMT-01/04. Adoption, general theory coverage and strict admission remain open.

## Reproduction

The [pins](VERIT-ARTIFACT-AVAILABILITY-01/pins.json) identify the public source revisions, artifacts and checker. The [runner](VERIT-ARTIFACT-AVAILABILITY-01/check.py) records source byte identities, validates the selected Docker layers and executable, and replays the five cases without invoking container setup. The [machine receipt](VERIT-ARTIFACT-AVAILABILITY-01/evidence.json) includes each exact command, query hash, proof or diagnostic and both tool versions. The selected public GitHub and Docker hosts must be reachable. The observed host ran CPython 3.12.14 and provides the ELF interpreter, libc, libm and libgmp.so.10.

```sh
study=research/formal-verification/RT-33/VERIT-ARTIFACT-AVAILABILITY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$CARCARA" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

Both seeds produced byte-identical receipts. This is a finite compatibility table with no timing measurements. The diagram paths were compared to the evidence. Hosted Mermaid rendering was outside local validation.
