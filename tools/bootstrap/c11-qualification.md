# Why the compiler C11 differential remains unqualified

The [diagnostic](c11-qualification.json) compares the Wave 18 source
(`90ee6d3c`) with the isolated C11 checkpoint (`b2f9ff2e`). Both use
the same maintained compiler tree `592744b316f68366a649e874e7f22d375cf13c38`
and Linux provider tree `43ec5586a46aed39b18be27e082c72087819ef43`.
The publication fixture has SHA-256
`866f02f618ee137fe7fd9075a5ef3ea31537ca01cf0342e558a96b8e3d81c49f`.
The archive, its workload assertions and the C11 qualification gate remain
unchanged. No new certificate, publication or acceptance receipt was issued.

## What the 37 lookups mean

| File verification | Local hits | Misses | Direct Z3 starts | History hits | History misses |
| --- | ---: | ---: | ---: | ---: | ---: |
| Wave 18 cold | 6 | 25 | 25 | 23 | 0 |
| Current cold | 12 | 25 | 25 | 16 | 6 |
| Current reopened | 37 | 0 | 0 | 16 | 6 |

Both cold runs started the same 16 emission, eight parser and one frame
capacity checks. The six common hits cover stride and signed read twice
each, helper spans and frame spans. The frame spans check kept its wire
and acquired a different query hash through its linked frame. Both cold
runs rechecked both reported compiler package certificates.

[ADR 040](../../draft/adr/040-native-primitive-contracts.md) binds the
runtime to the primitive assumptions. Only `native.rs` and
`native_local_tasks.rs` changed among its 16 runtime inputs. Recomputing
the runtime and applying the registered trap model to implementation
`211017b738173b852d702f73b7b2626c5e0acbea3a37d408198be12f49d7f8a2`
changes the trap assumption from `1a5229bc…` to `756ac137…`.
The body, contract, rule and solver wire of each affected stdlib
check stayed fixed. Its verification context changed because
`verification_runs::sequence_context` includes the primitive premises.
None of the four new obligation IDs occurs in the published stdlib
obligations. [ADR 069](../../draft/adr/069-package-verification-run-history.md)
requires matching premises before reuse. Equal equations alone cannot
authorize the old runs.

| stdlib check | New Z3 starts during initial provider verification | Additional local hits at zero-based workspace trace positions |
| --- | ---: | --- |
| `clones_sequence(value)` | 1 | 0, 4, 41, 46 |
| `owns_utf8_copy(value)` | 1 | 3 |
| `owns_c_string(input)` | 1 | 6 |
| `appends_utf8(value, other)` | 0 | none |

The last check shares its wire with `appends_utf8_scalar(value, other)`.
Wave 18 had a scoped certificate and rechecked it even after seeing
that wire. The current check has a prior result and no scoped candidate.
The existing `sequence_proof::solve` batch rule returns the prior result
before either lookup. This accounts for the seventh lost history hit.
The other six are now history misses followed by exact local receipt hits.
The fresh File proof cache contains 32 files, three beyond the 29 assumed
by the separate misplaced-receipt control. That control also remains strict.

## Launcher

The launcher SHA-256 in the original publication is `afc25b98…`.
The local Wave 18 verification produced `b06a08fe…`. Current verification
and the cold catalog build produced `d93da351…`. The two local subjects
differ only in `frame_receipt`. Independently hashing the frame and launcher
subjects reproduces both inner digests and the catalog serialization
reproduces both outer hashes. The frame subject differences are confined
to stdio provider and ownership query hashes. The checked File cleanup
uses the conditional close provider. Its raw syscall premise changes
from `754255c9…` to `23b2a842…` under the new runtime. The JSON records
the exact differing inputs of the cleanup hash and the resulting frame
fields. This explains the difference between the two local runs.

The fixture retains the outer hash only. The historical launcher subject
and exact producing environment are needed to explain the remaining
archive-to-local difference. A local Wave 18 verification alone cannot
attest the archived build. Do not infer that a particular host path or
tool version caused it. Keep the original publication gate until the
original inputs can be replayed or an authorized provider and compiler
publication refresh has independently passed the paired gates. That
refresh needs applicable stdlib history under all four new contexts
and the downstream proof-file, compiler ledger and self-build checks.

## How the evidence was checked

Use fresh File stores, Rust 1.91.1, Z3 4.13.3 and the solver path and
mapped file identities in the JSON. Build each server in its own checkout.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline \
  --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server
```

For the current server, use an empty output directory outside the tree.

```sh
export PYTHONPATH=draft/build/server/tests
export LLMLANG_CI_CACHE_JOURNAL="$out/journal.jsonl" LLMLANG_CI_CACHE_TRACE=cold
python3 -B - "$out" <<'PY'
import json, sys
from pathlib import Path
import current_compiler_proofs_e2e as p
server = Path("draft/build/server/target/debug/llmlang-server").resolve()
root = Path(sys.argv[1]).resolve()
tables, replies, _ = p.current_replay(server, root / "state", "file",
                                     json.loads(p.FIXTURE.read_bytes()))
(root / "paired.json").write_text(json.dumps([tables, replies]))
PY
```

For each cold probe use the same import order and version checks in
`current_replay`, followed by one workspace verification. The diagnostic
used separate disposable observation builds. The first recorded the
input check, wire, receipt key, fingerprint, history hit and discharge
decision immediately before `let result = if discharged` in
`sequence_proof::solve`. The second also recorded `trace_identity`,
`prior.is_some()` and `scoped_recheck` before batch reuse, and the
arguments of `llmlang-file-cleanup-provider/v6` in `stdio_shape.rs`.
No observation code was added to the maintained server. Binary identities
are separate because instrumentation changes local toolchain keys.

Recompute the canonical and local keys as in `proof_receipts.rs`, using
the check before certificate evidence, checked certificate and reuse
metadata are attached. The diagnostic recomputed every observed key.
It compared the exact old certificate payloads with the selected stdlib
runs, recomputed their obligation IDs, and independently sent each of the
four recorded wires to Z3 with `(check-sat)`. All returned `unsat`.
These equation checks do not certify the new contexts.

For the three new starts, the unmodified journal's Z3 obligation is the
SHA-256 of the JSON-encoded wire. The next sequence event binds the new
context, obligation and actual receipt fingerprint. Recomputing the key
with that fingerprint located each recorded cache file and verified its
full encoded bytes including the digest of the key and proof. The journal
has a bounded event buffer. The six-hit multiplicity comes from the full
observer trace, cross-checked against the unmodified counters. The local
cache files and binary hashes are environment-specific. This diagnostic
confers no authority to reuse them elsewhere.

The following read-only check ties the recorded wires and premise changes
to a fresh replay. Run it from the repository root after the command
above. This exact comparison requires the recorded solver, server and
environment fingerprints. A different toolchain requires its own
investigation.

```sh
python3 -B - "$out" <<'PY'
import hashlib, json, re, subprocess, sys
from pathlib import Path

def h(value):
    data = json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
    return hashlib.sha256(data.encode()).hexdigest()

root = Path(sys.argv[1])
data = json.loads(Path("tools/bootstrap/c11-qualification.json").read_bytes())
server = Path("draft/build/server/target/debug/llmlang-server")
assert hashlib.sha256(server.read_bytes()).hexdigest() == data["new_binary"]
tables, replies = json.loads((root / "paired.json").read_bytes())
for reply in replies:
    report = reply["report"]["report"]
    assert report["sequence_solver"]["fingerprint"] == data["solver"]
    launcher, = report["ordinary_compiler_launcher"].values()
    frame, = report["ordinary_run_frame"].values()
    assert launcher["digest"] == h(["llmlang-ordinary-launcher/v1", launcher["subject"]])
    assert frame["digest"] == launcher["subject"]["frame_receipt"]
    assert frame["digest"] == h(["llmlang-ordinary-run-frame-linked-rust/v1", frame["subject"]])
    encoded = json.dumps(launcher, sort_keys=True).encode()
    assert hashlib.sha256(encoded).hexdigest() == data["linked"][1]["launcher_sha256"]
stdlib = tables["stdlib"]
journal = list(map(json.loads, (root / "journal.jsonl").read_bytes().splitlines()))
events = journal[0]["trace"]["events"]
trap = "211017b738173b852d702f73b7b2626c5e0acbea3a37d408198be12f49d7f8a2"
contract = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
for era, link in zip(("old", "new"), data["linked"], strict=True):
    def source(name):
        spec = data[era + "_commit"] + ":draft/src/server/" + name
        return subprocess.check_output(["git", "show", spec]).decode()
    registry = json.loads(source("primitive_contracts.json"))
    model, = (v for v in registry["contracts"].values()
              if v["primitive"] == "builtin__trap" and v["provided_contract_hash"] == contract)
    inputs = source("primitive_contracts.rs").split("let runtime = hash(&[")[1].split("])?")[0]
    files = re.findall(r'include_str!\("([^"]+)"\)', inputs)
    runtime = "sha256:" + h(["llmlang-primitive-runtime/v3", *map(source, files)])
    assert runtime == link["runtime"]
    for row in data["checks"]:
        premise = [registry["schema"], registry["target"], trap, runtime,
                   row["language"], row["registry"], model]
        assert row[era + "_assumptions"] == ["sha256:" + h(premise)]
for row in data["checks"]:
    pin = row["implementation"]
    assert stdlib["functions"][pin]["bodyHash"] == row["body"]
    assert h(row["wire"]) == row["wire_digest"]
    assert h(["llmlang-bool-enumeration/v1", row["language"], row["registry"],
              row["wire"]]) == row["certificate_query"]
    run = stdlib["verification_runs"][row["old_run"]]
    assert h(run["certificate"]) == row["certificate_digest"]
    assert run["obligationHash"] == row["old_obligation"]
    assert run["toolchainDigest"] == row["old_toolchain"]
    for era in ("old", "new"):
        subject = dict(kind="body_conformance", caller_impl_hash=pin,
                       verification_context_hash=row[era + "_context"])
        assert h(["llmlang-verification-obligation/v1", subject]) == row[era + "_obligation"]
    assert row["new_obligation"] not in stdlib["verification_obligations"]
    if "prior_same_wire" in row:
        assert all(e["obligation"] != row["new_obligation"] for e in events)
        continue
    i, = (i for i,e in enumerate(events) if e["obligation"] == row["wire_digest"])
    solver, lookup = events[i:i+2]
    assert solver == row["unmodified_z3"]
    assert lookup == row["unmodified_sequence"]
    check = dict(kind="body_conformance", implementation_hash=pin, predicate=row["predicate"],
                 contract_hash=row["contract"], rule_hash=row["rule"],
                 primitive_assumptions=row["new_assumptions"])
    if "c_string_providers" in row:
        check["c_string_providers"] = row["c_string_providers"]
    query = h(["llmlang-canonical-proof-query/v1", ["llmlang-sequence-query/v1",
               row["language"], row["registry"], row["wire"], check]])
    assert query == row["new_query"]
    key = h(["llmlang-local-verdict/v1", query, lookup["toolchain"]])
    path = root / "state" / "proof-cache" / key
    integrity = h([key, {"status":"VERIFIED"}]).encode()
    assert path.read_bytes() == (b"H\x01RJ\n\x06digest:@" + integrity +
                                 b"R\x1d\n\x05proofH\x01R\x12\n\x06status:\x08VERIFIED")
    assert key == row["unmodified_cache_key"]
    assert hashlib.sha256(path.read_bytes()).hexdigest() == row["receipt_sha256"]
PY
```
