"""Witness actual solver inheritance and receipt invalidation in a disposable store."""
import argparse
import os
from pathlib import Path
from shlex import quote
from shutil import which
from unittest.mock import patch

from check_selected_float_groups import DEFERRED, apply, lib, scope, session, verify
from check_selected_float_package import REPORTS, launch_environment, read, save


def exercise(binary, out, store):
    out.mkdir(parents=True)
    state = out / "state"
    inventory = read(REPORTS / "implementation-080-extended-float.json")["inventory"]
    pins = inventory["bindings"]
    provider, public, _ = pins["sqrt_f32"]
    other = pins["abs_f32"][0]
    selected = {pins[n][0] for n in ("abs_f32", "to_bits_f32", "from_bits_f32")}
    focus = ",".join(sorted(selected | {"public:" + provider}))
    solver = which(os.environ.get("Z3", "z3"))
    assert solver
    wrapper = out / "probe-z3"
    trace = out / "observed"
    script = f'''#!/bin/sh
echo "${{CODEX_TOOL_CALL_ID+present}}:${{PROBE_SEED}}" >> {quote(str(trace))}
exec {quote(solver)} "$@" "smt.random_seed=${{PROBE_SEED}}"
'''
    wrapper.write_text(script)
    wrapper.chmod(0o700)
    summary = {}
    for phase in ("inherited", "clean", "restart", "seed", "damaged", "image", "restored"):
        if phase == "damaged":
            # Only damage a receipt produced by this disposable test.
            path, = [p for p in clean_receipts if provider.encode() in p.read_bytes()
                     and api.encode() in p.read_bytes() and b"public_refinement" in p.read_bytes()]
            path.write_bytes(b"damaged")
        if phase == "image":
            wrapper.write_text(script + "# changed launcher image\n")
        if phase == "restored":
            wrapper.write_text(script)
        seed = "1" if phase == "seed" else "0"
        trace.write_text("")
        with patch.dict(os.environ, CODEX_TOOL_CALL_ID=phase):
            env = os.environ.copy() if phase == "inherited" else launch_environment()
        env.update(Z3=str(wrapper), PROBE_SEED=seed, LLMLANG_FLOAT_PROOF_FOCUS=focus)
        with session(binary, state, store, env=env) as (c, _):
            if phase == "inherited":
                lib.check_publication(c.call("import_package", dict(path=str(lib.CORE / "libm"))))
                t = lib.package_tables(c, "libm")
                api, = [k for k, v in t["interfaces"].items() if v["name"] == "libm.sqrt_f32"]
                ws = c.call("open_workspace", dict(package_name="libm"))
            before = set((state / "proof-cache").glob("*"))
            result = verify(c, ws, out, phase, t)
            observations = set(trace.read_text().splitlines())
            assert observations == {("present" if phase == "inherited" else "") + ":" + seed}
            assert all(r["status"] == "VERIFIED" for r in result["rows"] if r.get("diagnostic") != DEFERRED)
            stats = result["cache"]
            starts = stats["direct_z3_checks_started"]
            summary[phase] = dict(observed=sorted(observations), starts=starts, verdicts=stats["verdicts"],
                                  toolchains=sorted({r["toolchainDigest"] for r in result["runs"]}))
            print(phase, summary[phase], flush=True)
            if phase == "clean":
                clean_receipts = set((state / "proof-cache").glob("*")) - before
            if phase in ("restart", "restored"):
                assert starts == stats["verdicts"]["misses"] == 0
            elif phase == "damaged":
                assert starts > 0 and stats["verdicts"]["misses"] == 1
            else:
                assert starts > 0 and stats["verdicts"]["hits"] == 0
            if phase != "restored":
                continue
            bind = dict(op="bind", interface=api, implementation=other, expected_implementation=provider)
            stale = apply(c, ws, "stale", [dict(bind, implementation=provider, expected_implementation=other)],
                          succeeds=False)
            assert stale["code"] == "Conflict" and provider in stale["message"]
            changed = apply(c, ws, "wrong_provider", [bind])
            rejected = verify(c, changed, out, "wrong", t)
            failed, = [r for r in rejected["rows"] if r["status"] == "REJECTED"]
            assert failed["failed"] == "provider-guarantee" and not failed.get("reused")
            assert failed["implementation_hash"] == other and failed["contract_hash"] == public
            assert c.call("commit_workspace", scope(changed), succeeds=False)["code"] == "VerificationFailed"
            summary["provider"] = dict(stale=stale["code"], failed=failed,
                                       starts=rejected["cache"]["direct_z3_checks_started"])
    save(out / "summary.json", summary)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    exercise(args.binary.resolve(), args.out.resolve() / args.store, args.store)
