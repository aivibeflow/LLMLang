# RT-33 — Checked same-name replacement after an accepted preview

**CHECKED-REPLACEMENT-01** · vcg-08-paired-benchmark c3 and c4, both
open. Mixed formal and executable evidence, 2026-12-25. Completed for
one package, one consumer-free graph and one interleaving on each store.

**Result.** In both File and SQLite, removing overflow evidence at commit
after a successful preview returned `VerificationFailed / RT33 INCOMPLETE`.
Every one of the 37 live package files retained its digest. A restarted
reader selected the original version and ran its native function. A
complete proof checked afresh at commit switched the same name once.
A competing workspace with its own successful preview lost its right
to commit, including after restart.

This result applies to a **disposable research overlay**. The default
build returned `UnsupportedProfile` pending AG-3. The stock build with
`unified-conformance` published without the extra Lean packet. All
native builds reported `unchecked`. No production checked receipt was
created. V7 and production adoption remain open.

## Protocol and question

Does the previous [checked increment experiment](../CHECKED-INCREMENT-01/REPORT.md)
preserve the active selection when the rejected candidate would replace
that very name? Its original control added a different name. Here an
unexpected version, changed files on refusal, stale activation, missing
valid switch or incorrect result would falsify the corresponding claim.

Research base `ec5f665bd3f86b253d9b70ee72a31c0c381832dc`, isolated branch
`work-1098-checked-replacement-dec25`. Follow plan-verification §4 at
#1099 `778aaeb9bd0471940ac1dde7f6adcfb13404fcae` and
[ADR-075](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/075-content-addressed-binding-versions.md).
The research branch's legacy server selects labels. To exercise real
one-active publication we extracted the #1069 draft at
`0fc8baf6988f36760b8086f334a5d7acd3333ed8`. No product files changed.

Published and read back the remote branch after each freeze.

1. [Protocol](protocol.md) and [inputs](inputs.py) at
   `c38d3bf4ffeb59204cd1b48ef9c2b7c784dffd81`. Isolated uncommitted
   schema pilots supplied the [two SPGs](profile.json). They are
   excluded from observed publication counts.
2. Executable registration at `5ace2964621987ccc41e9ab9b41eb47934951635`.
   The [first run](first.json.gz) finished File stock and stopped on
   `UNSUPPORTED_PROFILE` at the first overlay request. The backend
   also checked the retained unselected function. The earlier review
   expected a singleton.
3. Amendment at `5babad930a437fe7e4b6e13219ce2fdb65d6bac0` pinned both
   implementation mappings, both IR objects and all four inhabited
   domains. Require verified body and refinement checks on each.
   The [complete rerun](raw.json.gz) started from empty stores. Count
   only this collection, 119 MCP calls including one profile probe,
   16 per stock arm and 43 per overlay arm including archive replay.

## Evidence and limits

| Criterion and test | Observed | Next discriminating test |
|---|---|---|
| c3 · Missing obligations, changed evidence, stale writer, replacement and recovery | Both overlays refused every negative and made one replacement. Both stock comparators committed without Lean. [Audit](audit.txt) checks all rosters and joins. | Exercise maintained strict admission, persistent retrieval and affected dependency closures, including concurrent publication and crash recovery. |
| c4 · Measure preview, commit, separate proof stages and cold read | [Run](run.py) captured wall times, checks, cache counters and high water. One trial per store and arm. | Separate solver, encoding, memory and checker costs across repeated matched trials and required families. |

```mermaid
flowchart LR
  S[Old selected] --> P[Successful preview]
  P --> O[Success only]
  O --> F[Commit refused]
  F --> C[Cold old execution]
  C --> V[Restage and prove]
  V --> N[Cold new execution]
  V --> X[Rival refused twice]
  S --> A[Saved package in separate reader]
```

All authoring used HTTP MCP with package `checked_replace`, interface
`checked_replace.f`, no imports and no manual version. We opened the
active package by name and rebound the exact interface with the expected
old implementation. The old body uses a local for the checked addition.
The new body directly returns it. Their **results intentionally agree**.
We distinguish selections by the actual stored AST, binding, version,
build inputs, generated Rust digest and called export. The original
received ordinary Boogie verification. The gate proves the selected
direct replacement only.

| Identity | Original | Direct replacement |
|---|---|---|
| VersionHash | `d8f1c292d495a4bed37fc852ce8a790e25b8fce462fd02331e567eb814b3945e` | `22216cdcae2f49452acc9bfcef723d2dad4ed7f4e04297dd1b630c887f8dfde3` |
| BodyHash | `f969bae94b75999ef684086bdc718fd1189d37af733951433bef3ac5096c86b7` | `9a70eff98079d0593b146484f9544cce49115aed6048316763e11437ae4a6af6` |
| ImplHash | `61591658228102deb8d711781eaf599aa8d7b4d68d066edf7cc51cc1dfcf1a2b` | `1f1ab7d2af1b54ffacdf62e3e7f3c99cec89fe512aea3dae9846081d62c2fca8` |
| BPL SHA-256 | `36a78248cb13593c625118cee557b21e62e7b2f4e1fde9c070882d4c9049e6d2` | `814decbadad8e184cac03ea2f38bd33ac14d75a0904088f2758a73798b004fb8` |
| Generated source SHA-256 | `ddf61260737ace2d14a12878f1a225154ba8f44d3680722069d1444c08501b5f` | `0f1b1ea071f340c4b08a0572e3dde322ba35534a8312d77d734b33c48d137331` |

Both use contract `bed742efff4d08cdb95de8b210b568a4f075bc375b638275ac566a3625b26838`.
In each store workspace-2 revision 1 accepted the preview. Removing
the overflow row and substituting a Lean-valid success-only certificate
changed the commit result. The original stayed active through all later
refusals. Restaging the same implementation advanced the revision to 2.
The packet changed despite unchanged body and proof.

* Revision 1 packet `51b1fc3c19c5bea9752704bb436f961ab8337f38d491c9c8c2f99a8155bfcc1e`.
* Revision 2 packet `b871703b30d3c1d591bc23e01dd998f2aa1e132b78e2b27aba04a9196e620079`.
* Complete certificate SHA-256 `ac662ab5e009a32ed851d502c09a167aba6ca423872455a7edc0b89d75f88915`.
* Success-only SHA-256 `ef85c1c42830967035ad479654260c7878b43ae0f44c0566335bf9935ed48aee`.
* Lean object SHA-256 `c88dd0d702250bdf6417e98c02a2ee7a37877cee2ddf584d863705662e11b6cd`.

| Negative intervention | Observed on both stores |
|---|---|
| Absent packet, then deleted overflow after preview | MISSING_EVIDENCE, INCOMPLETE |
| Wrong body adding 2 | Ordinary REJECTED, commit VerificationFailed |
| Remove ensures from both contracts | REQUIREMENTS_REVIEW on preview and commit |
| Swap workspace or reuse revision 1 packet at revision 2 | STALE_SUBJECT |
| Change query or exclude maximum | STALE_QUERY, STALE_ASSUMPTIONS |
| Change certificate or rule, force short budget | UNCHECKABLE_CERTIFICATE, UNSUPPORTED_RULE, TIMEOUT |
| Commit revision 1 after restaging | StaleRevision |
| Commit the other approved preview after the winner, then restart and repeat | Conflict, superseded base each time |
| Build by name expecting old hash after switch | MissingDependency |

The publication API returned a name, VersionHash and import map, with
no historical snapshot ID. Only the new version was selected. Its SPG
retained the old unbound function and ordinary verification history.
Old package bytes saved before replacement imported and ran in an empty,
separate reader. This proves external replay for those inputs. It does
not establish a built-in historical snapshot service. The competitor
was an interleaved second workspace. There was no simultaneous disk
writer or kill during publication.

## Independent checks

[Adapter](adapter.py) requires the exact predecessor, projection, typed
AST, named text and reviewed contract. The [hook](hook.rs) runs only
after ordinary success. A one-case mapping converts the exact stored
`{ return (n + 1); }` AST and text to the earlier reference grammar
`{ return n + 1; }`. This mapping and the Python/Rust bridge are trusted.
The gate regenerates evidence before comparing submissions. Modified
proof text never runs. The normal budget is 55 seconds. The timeout
control uses one microsecond.

[Clean reconstruction](prove.py) checked the [Lean replay](replay.json)
apart from the daemon. For every signed I64 input and initial model
cell, successful return gives the mathematical successor, and maximum
gives ArithmeticOverflow with unchanged cell. The wrong-body proof
failed with unsolved goals. Reduction at zero gives 2 instead of 1.
The ordinary verifier independently found 9223372036854775806 where
adding 2 overflows. The [audit](audit.py) reconstructs that mutant's
implementation hash and the two selected manifests, validates the
stored and emitted identities and checks the Lean logs. Only propext,
Classical.choice and Quot.sound occur in the accepted theorem audits.
Seven receipt mutations were rejected.

Fourteen native cold executions linked a fresh Rust caller to the
artifact by the exact exported function. The O0 results at MIN, -1, 0,
1, MAX−1 and MAX were MIN+1, 0, 1, 2, MAX and ArithmeticOverflow.
A supplemental [recovery](recover.py) reconstructed the saved bytes
after omission and after success on each store in four new readers.
All [four imports and runs](recovery.json.gz) reproduced file digests,
binding, generated source and results. This additional check followed
collection. Its initial Python import selected the earlier audit module
and failed before any calls. Explicit local module selection fixed it.
The scripts are independent checks by the study author. Peer review,
a universal source/compiler theorem, persistent checked evidence and
native verifier qualification remain open. The hook relies on trusted
tools, single-client private files and prepared modules. Archive hashes
check consistency and do not authenticate the machine.

## Elapsed seconds

| Store | Stock preview / commit | Checked preview / incomplete commit | Final checked preview / commit | Lean inside final pair | Cold old after refusal / new |
|---|---|---|---|---|---|
| File | 0.887 / 1.166 | 2.673 / 1.452 | 2.485 / 2.206 | 0.930 / 0.779 | 0.756 / 0.934 |
| SQLite | 1.195 / 0.881 | 2.299 / 1.468 | 2.368 / 3.209 | 0.786 / 1.459 | 0.651 / 0.559 |

Final envelope generation took 0.550 / 0.505 s and 0.646 / 0.632 s,
respectively. Lean child high water on final commits was 454808 and
446648 KiB. Clean complete proof after imports took 0.837 s. Child
maxima include earlier subprocesses of that parent. Cold time includes
daemon startup, SPG inspection, build, link and execution with generated
artifacts moved aside. OS disk caches were uncontrolled. Total paired
collection 90.343 s. No performance inference.

## Reproduction

Use Linux x86-64, Rust 1.85.1, Lean 4.36.0, Boogie 3.5.5, .NET 8,
Z3 4.13.3 and cached Cargo dependencies for the pinned #1069 object.
Run from the research checkout with DOTNET_ROOT set. Use the adjacent
Lean toolchain executable instead of a version manager shim.

```sh
R=research/formal-verification/RT-33/CHECKED-REPLACEMENT-01
export LEAN="$(lean --print-prefix)/bin/lean" BOOGIE="$(command -v boogie)" Z3="$(command -v z3)"
python3 -B "$R/audit.py" | diff -u "$R/audit.txt" -
out=$(mktemp -d)
python3 -B "$R/prove.py" > "$out/replay.json"
git fetch origin 0fc8baf6988f36760b8086f334a5d7acd3333ed8
python3 -B "$R/build.py" "$out/build"
timeout 1200 python3 -B "$R/run.py" "$out/build" "$out/fresh.gz"
python3 -B "$R/audit.py" "$out/fresh.gz"
python3 -B "$R/recover.py" "$out/build" "$out/recovery.gz"
```

The original binaries were compiled sequentially in an extracted tree,
using the overlay-only build step after the first two builds. The default
build script automates all three. Rebuild paths, tool hashes, timings,
run records and packet hashes may vary. The retained complete ledger
SHA-256 is `ee671ac5b3e926f5c412ebe4fc8dcc44e4f200bcd4a02cc8abbb26fcc7e4734b`.
