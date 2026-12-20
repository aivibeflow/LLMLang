# Paths and fragments behind copied reference link failures

**Scope.** PLAN §0.1 and [#284](https://github.com/aivibeflow/LLMLang/issues/284). This check takes the 82 recorded errors from the pinned [offline link scan](RT-00-B-18-NAVIGATION-DELTA-2026-11-25.md) and resolves them against the manifest from research/all `877db318a2c63f51116b63714001b3e96640a4a9`.

## Method and result

The [reference manifest](../../references/SNAPSHOT-MANIFEST.json) binds upstream commits, tree identities and copied source files. Load the three relevant upstream trees at the exact commits. Compare all 11 copied files in those manifest groups to their upstream blobs. Interpret OCI and Alive2 link paths relative to each original source. For MCP, resolve root-absolute site routes through the upstream `docs/` tree to an exact path, a `.mdx` page or an `index.mdx` in the route directory. Inspect the source document's explicit IDs and normalized headings when a fragment is present.

```mermaid
flowchart LR
    E["Archived error and source position"] --> M["Map source to manifest-pinned upstream path"]
    M --> T["Resolve file in upstream Git tree"]
    T --> H["Check requested heading or explicit ID"]
    T --> C["Check whether target is copied locally"]
    H --> R["Record exact path, blob and fragment disposition"]
    C --> R
```

| Snapshot | Error occurrences | Distinct upstream files | Checked requested fragments | Fragment unverified |
| --- | ---: | ---: | ---: | ---: |
| MCP | 44 | 17 | 21 | 1 |
| OCI | 32 | 7 | 18 | 0 |
| Alive2 | 6 | 6 | 0 | 0 |
| Total | 82 | 30 | 39 | 1 |

Every target file exists at the exact upstream revision. The 42 occurrences without a fragment have a verified path. Eighty occurrences target content omitted locally. Two MCP site routes lead to files already copied under local names, namely the authorization and basic index pages. They still refer to site-root addresses in the unchanged source. The Git and source-blob checks confirm copied file integrity. The counts describe the pinned partial snapshots.

The sole unresolved fragment is the MCP transport page's `/specification/2026-07-28/basic/index#meta`. The exact basic-index source has the heading `_meta`. Heading normalization in this check preserves the leading underscore, and the source has no explicit `meta` ID. The archived claim is therefore file-path verification with an unverified renderer-specific fragment. The parser tests the heading form used by the affected documents and does not render the hosted MCP site.

## Rendered MCP fragment follow-up

The unresolved `#meta` reference is a link to the pinned basic index, whose heading text is `_meta`. The [follow-up comparison](SNAPSHOT-ROUTES-01/compare-renderers.py) verifies the exact tracked and upstream blob identities for the transport and target pages, and checks whether the destination is resolved by two independent accessible checks. The public GitHub HTML representation supplies actual heading IDs. The local Lychee control checks both requested fragment spellings against the exact source. The deployed route is probed separately because its pinned upstream configuration specifies Mintlify.

```mermaid
flowchart LR
    M["Exact MCP transport and basic-index blobs"] --> G["GitHub rendering of the pinned source"]
    M --> L["Lychee local fragment lookup"]
    C["Pinned Mintlify configuration"] --> H["Probe the official deployed route"]
    G --> R["Observe the underscore fragment"]
    L --> R
    H --> U["Hosted anchor remains unverified after CONNECT refusal"]
```

| Surface | Observation |
| --- | --- |
| Pinned source | The transport link requests `#meta`. The target's Markdown heading is `_meta`. |
| GitHub HTML for the exact revision | The heading link has `href="#_meta"` and `id="user-content-_meta"`. There is no plain `meta` heading anchor in the returned HTML. |
| Lychee 0.24.2 local control | `#_meta` resolves. `#meta` produces `Cannot find fragment`. |
| Official Mintlify deployment | The proxy refused CONNECT with 403, leaving the hosted HTML and its heading IDs unobserved. The upstream config contains no exact redirect for this route. |

These results locate the mismatch for the checked GitHub and local renderings. They do not establish which heading ID or alias the official deployment emits. The source and transport claims that use the heading remain attributed to the exact pinned basic-index blob. The copied sources and historical link-error receipt are preserved.

The [follow-up receipt](SNAPSHOT-ROUTES-01/renderer-evidence.json) captures the exact source and configuration identities, the returned GitHub HTML digest, both local outcomes and the hosted connectivity disposition. Use CPython 3.12.14, the GitHub CLI, curl and Lychee 0.24.2. Both observed runs agree under hash seeds 37 and 91. A subsequent hosted connection or different HTML representation can change its observed fields. Mermaid paths were inspected against the tool calls. Hosted diagram rendering was not exercised.

```sh
study=research/research-management/RT-00/SNAPSHOT-ROUTES-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/compare-renderers.py" "$LYCHEE" > "$out"
cmp "$study/renderer-evidence.json" "$out"
```

## Reproduce

Use Git 2.56.1 and CPython 3.12.14 on Linux x86-64. Fetch the three immutable trees into separate bare repositories or supply existing repositories with the pinned objects. The runner verifies the tree hashes before reading files. All 82 source entries, links, destination paths and blob IDs are in the [evidence ledger](SNAPSHOT-ROUTES-01/evidence.json). Two seeds produced identical receipts. No upstream documents or assets were added.

```sh
study=research/research-management/RT-00/SNAPSHOT-ROUTES-01
upstream=$(mktemp -d)
while read -r key repository revision; do
  git init --quiet --bare "$upstream/$key" || exit 1
  git -C "$upstream/$key" fetch --quiet --depth=1 --no-tags \
    "https://github.com/$repository.git" "$revision" || exit 1
done <<'SOURCES'
mcp modelcontextprotocol/modelcontextprotocol 5f5440bb26a62e2cf3440b92da5a667efa03b267
oci opencontainers/image-spec 4feed4a6674e59d301b9294f187ac46acb2de99f
alive2 AliveToolkit/alive2 3bdd4f5e1cefa47057e93110e707acd11cfe08e4
SOURCES
PYTHONHASHSEED=11 python3 -B "$study/check.py" \
  --mcp "$upstream/mcp" --oci "$upstream/oci" --alive2 "$upstream/alive2" \
  > "$upstream/evidence.json" &&
  cmp "$study/evidence.json" "$upstream/evidence.json"
```
