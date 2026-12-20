# RT-00 — External citations in the pinned research corpus

PLAN §0.1 asks whether researchers can recover the sources cited across the corpus. The [earlier reconciliation](RT-00-CORPUS-RECONCILIATION-2026-12-18.md) inventories local files and checks 17 curated external links and 13 exact upstream snapshot files. This pass uses the same immutable main revision, `9176a0144c43833b77511af6c1c71bdcea6d6797`, and maps every HTTP(S) URL emitted as a rendered Markdown link or image under the declared parser. The goal is to locate candidate evidence gaps and recover exact sources where feasible.

```mermaid
flowchart LR
    G["Pinned Markdown and MDX blobs"] --> P["Markdown parser and source block references"]
    P --> I["Group occurrences by URL, retain each fragment"]
    I --> H["Probe initial HEAD status"]
    H --> R["Identify missing, redirected or inaccessible sources"]
    R --> F["Verify selected public source replacements and record affected claims"]
```

The [catalog](CORPUS-CITATION-REACHABILITY-01/catalog.json) retains each containing path, Git blob ID and block start line. It removes fragments from HTTP requests, retaining them alongside the occurrences. It covers explicit links, reference links, image targets, absolute autolinks and visible URLs with an explicit HTTP(S) scheme. Inline HTML, executable MDX expressions, Markdown deployment rewrites, code examples and text heuristically linked as a bare domain are outside this extraction. Those choices keep common file names such as `PLAN.md` out of the external acquisition set. The parser covers 1,249 documents and yields 2,467 occurrences across 1,205 distinct request URLs and 179 host names.

## Observations

The [request ledger](CORPUS-CITATION-REACHABILITY-01/heads.ndjson) pins the catalog hash, acquisition window, status and transport disposition. Requests run in order per host without following redirects. The URL identifies the request target and the catalog provides its exact affected blocks. HTTP status concerns availability on this host at the recorded time.

| Initial disposition | URLs | Citation occurrences |
| --- | ---: | ---: |
| HTTP 200 | 492 | 1,313 |
| Redirect | 37 | 63 |
| HTTP 404 | 3 | 4 |
| HTTP 405 on HEAD | 1 | 2 |
| No HTTP response, curl exit 56 | 671 | 1,084 |
| Excluded query parameter | 1 | 1 |

Thirty-one redirect responses point from GitHub Actions artifact routes to another GitHub route. A status on the initial URL leaves artifact access and retained bytes unverified. Transport errors dominate sources such as Rust, Swift, POSIX and standards publishers on this host. Those rows establish failed acquisition, without establishing that the cited page is missing. An independent GET still failed for the selected Swift and Linux man-pages controls. The Arm documentation query carried an unrecognized parameter name and was outside the request roster.

Three initial 404s have different consequences.

- The pinned Lean tactic citation had an extra path component. The corrected source at the same commit returned HTTP 200 and confirms the LRAT verification and native reflection explanation. The report now links the correct path. [RT-13 checked add evidence](../../compiler-and-translation/RT-13/RT-13-LLVM-CHECKED-ADD-LEAN-2026-11-25.md)
- Zig's moving `master` path for `std.fs.Dir.close` was inaccessible. The recovered 0.15.2 commit sources show its void return, call to `posix.close`, assignment of `undefined` to the wrapper and the POSIX wrapper's lack of returned failure. The RT-04 discussion now scopes these claims to that revision. [RT-04 ownership and cleanup comparison](../../language-design/RT-04/RESEARCH-COR-13-TYPED-OWNERSHIP-ACROSS-CALLS.md#18-explicit-close-versus-implicit-destruction-in-rust-zig-and-c)
- The AIVibeFlow integration document could not be recovered from the public URL. The RT-15 and RT-22 citations describe cross-repository division of responsibility. They remain linked to their original source, with its availability and current contract details unresolved. [RT-15](../../toolchain-and-collaboration/RT-15/GIT-REPRESENTATION-AND-SEMANTIC-MERGE.md) · [RT-22](../../toolchain-and-collaboration/RT-22/RT-22-LLMLANG-GIT-REPOSITORY-AND-WORKTREE-MCP.md)

A declared Go JSON release index returned HTTP 200 even though HEAD on the download index returned 405. It provides a current acquisition alternative. The exact compiler versions in the affected RT-04 and RT-05 reports still derive from their own ledgers. The [follow-up receipts](CORPUS-CITATION-REACHABILITY-01/followup.json) record source hashes, literal checks and the public availability controls.

## Reproduction and limits

Run from the repository root with CPython 3.12.14, markdown-it-py 4.0.0, linkify-it-py 2.0.3 and curl 8.14.1. The index rebuild is deterministic across Python hash seeds. Each network run yields a fresh acquisition ledger. HTTP status supplies no guarantee that a redirect target, fragment, rendered document or exact claim remains valid. Verification of local upstream snapshot bytes is documented in the earlier reconciliation. Supersession and contradictions also require claim-level interpretation. The Mermaid flow was reviewed against the source. GitHub rendering remains unverified.

```sh
fixture=research/research-management/RT-00/CORPUS-CITATION-REACHABILITY-01
PYTHONHASHSEED=37 python3 -B "$fixture/catalog.py" > citations.json
cmp "$fixture/catalog.json" citations.json
python3 -B "$fixture/probe.py" citations.json heads.ndjson
python3 -B "$fixture/followup.py" > followup.json
```
