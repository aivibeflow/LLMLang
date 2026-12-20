# RT-00 — External citation changes on the research branch

The [earlier citation audit](RT-00-CORPUS-CITATION-REACHABILITY.md) indexed 1,205 distinct HTTP(S) request URLs from the exact main baseline. This follow-up applies the same Markdown parser to branch revision `3b05328c8a0157028a78e123fb681674af010fce` and checks the newly added request URLs. It also verifies source identities for four cited URLs that were replaced. This advances the external-reference portion of [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus).

## Method and observations

The parser records rendered HTTP(S) Markdown link and image occurrences, retaining the original fragment and containing blob with each one. URLs that differ only by fragment share one request. The comparison retains the newly added request set and the removed baseline URLs. It uses the earlier public HEAD probe, keeping redirects disabled and applying the same host and query exclusions. The recorded timestamps bound the one-time reachability observation. An HTTP response answers availability on the audited route. The four replacements also receive a GitHub Contents API lookup at the exact cited commit, and the returned bytes are checked against the blob identity.

```mermaid
flowchart LR
    B["Original and current pinned Markdown trees"] --> D["Compare rendered citation catalogs"]
    D --> H["Observe HEAD status for new request URLs"]
    D --> R["Map four removed URLs to exact replacements"]
    R --> C["Check each replacement's Git blob identity"]
    H --> E["Record route-specific availability and affected blocks"]
    C --> E
```

The latest catalog contains 1,392 documents, 1,232 distinct request URLs and 2,503 occurrences. Thirty-one new request URLs account for 32 occurrences. Thirty return HTTP 200. One Zig documentation URL fails at the proxy tunnel and remains unverified by this host. Its two related Zig source links pinned at the release commit both return HTTP 200 and supply checked source bytes. The four disappeared baseline URLs have replacements in the same report paths.

| Replaced citation | Source check |
| --- | --- |
| Lean's bit-vector tactic source | The corrected path at the original Lean commit resolves to the cited `BVDecide.lean` blob. |
| seL4's 17.0.0 verification manifest | The current link pins the exact verification-manifest commit and resolves to the XML blob. |
| Zig's directory and POSIX source files | Both links point at the pinned 0.15.2 commit and resolve to the documented source files. |

The vLLM `v0.10.2` tag also resolves to the exact commit cited by the cache-structure replay. This identifies the tagged source in this observation. A future tag lookup can be checked against the recorded commit. The diagram separates availability of the new targets from the exact-blob checks for these four replacements. The scope leaves external fragment rendering, older unreachable sources, and the substantive correctness of third-party statements open. Other previously indexed URLs did not receive new network requests in this check.

## Reproduction

Use CPython 3.12.14, markdown-it-py 4.0.0, linkify-it-py 2.0.3, curl 8.14.1 and GitHub CLI. The [new catalog](CITATION-CONTINUATION-01/catalog.json) and the [HEAD receipt](CITATION-CONTINUATION-01/heads.ndjson) retain the exact targets and the acquisition outcomes. The [delta and source receipt](CITATION-CONTINUATION-01/evidence.json) preserves the affected locations and source blobs. The [runner](CITATION-CONTINUATION-01/check.py) reproduces the offline comparison, checks the captured observations and can request the four source blobs again. Hash seeds 37 and 91 match using the same archived HEAD observations. The diagram was checked against the data flow. Hosted rendering was not exercised.

```sh
fixture=research/research-management/RT-00/CITATION-CONTINUATION-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" "$out" \
  --observations "$fixture/heads.ndjson" --verify-sources > "$out/evidence.json"
cmp "$fixture/catalog.json" "$out/catalog.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
```

For a new reachability observation, run the [original HEAD probe](CORPUS-CITATION-REACHABILITY-01/probe.py) with the generated catalog and a new output path. The new timestamps and network results have their own provenance.
