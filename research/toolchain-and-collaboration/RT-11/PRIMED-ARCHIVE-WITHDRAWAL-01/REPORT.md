# Primed archive withdrawal after a consumed contract edit

The [qualified continuation](QUALIFIED-REPLAY.md) completed both series under a separately published budget. The original preflight below records the first environment.

**RT-11 · PRIMED-ARCHIVE-WITHDRAWAL-01 · 2026-12-26**
[Stage 3 compiler-invalidation/c2](../../../research-management/registry/stage-3.json)
remains open. Inconclusive, prerequisite failure. Exploratory evidence only.
The accepted [native ABI](../../../../draft/adr/019-bidirectional-native-library-abi.md)
and [exact contract binding](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md)
decisions apply.

> Exercise compiler reuse after an edit to a consumed dependency contract. Compare artifacts, invalidated actions and cost with a fresh build and explain every false hit or avoidable miss.

## Question and frozen design

The [previous refusal](../STATIC-IMPORT-CONTRACT-01/REPORT.md) used an empty
catalog. A warm caller may still have a working file after a failed request.
Does withdrawing the selected archive prevent a new delivery when the
edited product remains in place? Can a replacement change the delivered
code? The [protocol and diagram](protocol.md) and [schedule](schedule.json)
freeze five warm/fresh pairs. Predict refusal before rustc on withdrawal
and a native result of 16 instead of 8 on recovery. A stale successful
delivery would refute the prediction. Check the scalar result 41, exact
files, actions and costs separately.

On draft PR #1098 the input baseline is
`de213aca0a2153ff96ad30ad2f81c1f3f19372d3`, the protocol commit is
`d0fb715da990e7771cbad0451f77566bc80883d5` and the [runner](run.py)
and [independent checker](audit.py) are at
`023c590405e6527689e015389b48e3b2ae882f51`. Before the build, fetching
refs/pull/1098/head returned that runner commit and its log included
the protocol. The checkout was clean. No amendments or retries.

## Build evidence and scope

The single permitted shared server build exited 101 after 112,023,617 ns
of elapsed subprocess time including the timeout wrapper. Cargo could
not resolve the direct dependency [fs2](../../../../draft/build/server/Cargo.toml#L25)
offline. The [lock](../../../../draft/build/server/Cargo.lock#L224) pins
0.4.3. There was no server executable at the requested path.
The [build receipt](build.json) records the actual command, compiler
versions, lock digest, tool lookup, archive names and Cargo diagnostic.

| Stage | Observed | Consequence for c2 |
| --- | --- | --- |
| Locked server build | 1 attempt, 0 successes | Shared prerequisite failed |
| Initial and clean series | 0 of 2 started | All 10 warm and 10 fresh calls unavailable |
| Withdrawal and recovery | 0 of 4 withdrawal calls and 0 of 4 recovery calls executed | No refusal, retention, reuse or ELF result observed |
| Independent receipt audit | 0 of 2 series available | No timings, artifact comparisons or mutation verdicts |

The failure occurred before authoring. No MCP request reached
`build_package`. Build preparation time excludes cache copying and tool
discovery. No external runner or paid evaluation was used.

## Independent prerequisite check

A separate TOML and filename comparison against the recorded cache
found 5 of 140 locked registry archive names, leaving 135 absent,
including fs2. This is a lock-wide count. Target-specific requirements
may be smaller. The check shares the recorded inventory and cannot
authenticate its completeness or validate the five files. PATH lookup
also missed dotnet, boogie and z3. Their runtime behavior is unknown.
From the repository root with Python 3.11 or later, the following
executed check prints `5 140 135 112023617`.

~~~python
from hashlib import sha256
import json
from pathlib import Path
import tomllib

root = Path("draft/build/server")
receipt = json.loads(Path("research/toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01/build.json").read_bytes())
lock = (root / "Cargo.lock").read_bytes()
assert sha256(lock).hexdigest() == receipt["lock_sha256"]
assert tomllib.loads((root / "Cargo.toml").read_text())["dependencies"]["fs2"] == "0.4"
packages = tomllib.loads(lock.decode())["package"]
names = {f"{p['name']}-{p['version']}.crate" for p in packages
         if p.get("source", "").startswith("registry+")}
cache = set(receipt["cached_crates"])
assert "fs2-0.4.3.crate" in names - cache
assert receipt["exit"] == 101 and not receipt["server_exists"]
assert "no matching package named `fs2`" in receipt["stderr"]
assert receipt["status"] == "" and receipt["argv"][4:6] == ["--locked", "--offline"]
assert all(receipt["tools"][t] is None for t in ("dotnet", "boogie", "z3"))
print(len(cache & names), len(names), len(names - cache), receipt["elapsed_ns"])
~~~

## Reproduction and remaining work

Use a clean checkout of the runner commit on Linux x86-64 with Rust
1.85.1 and an isolated Cargo home. The observed home contained a copy
of the available registry directory with the five listed crate files.
An exact index snapshot was unavailable for archival. With a different
index the first unresolved dependency can differ.

~~~sh
out=$(mktemp -d)
timeout 900 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server --target-dir "$out"
~~~

For a separately budgeted continuation, first provide the locked offline
dependencies and the normal verifier environment. Verify tool availability
and publish the renewed budget before another build. Use the same binary
across two clean worktrees at the runner commit. With absolute paths for
the binary and receipts, run the first command in the first tree and the
second in the clean replay tree, then audit both. These commands were unavailable during the initial preflight.

~~~sh
d=research/toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01
python3 -B "$d/run.py" "$out/debug/llmlang-server" "$out/first.json.gz"
python3 -B "$d/run.py" "$out/debug/llmlang-server" "$out/clean.json.gz"
python3 -B "$d/audit.py" "$out/first.json.gz" "$out/clean.json.gz"
~~~

Even successful archive reuse would leave compiler admission open
without direct evidence of a maintained action hit.
