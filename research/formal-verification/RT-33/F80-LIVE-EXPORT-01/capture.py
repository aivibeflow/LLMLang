"""Run the maintained ordinary scenario and observe the selected build and link."""
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys
from types import SimpleNamespace

if not __debug__:
    raise SystemExit("assertions required")

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
OLD = HERE.parent / "F80-COPYSIGN-CORRESPONDENCE-01"
sys.path.insert(0, str(OLD))
import check

sys.path.insert(0, str(ROOT / check.TESTS))
out = Path(sys.argv[1]).resolve()
out.mkdir()
rust = sp.check_output(["rustup", "which", "rustc"], text=True).strip()
wrapper = out / "rustc"
wrapper.write_text(f"""#!/usr/bin/env python3
import json, os, pathlib, shutil, sys
args = sys.argv[1:]
if args and args[-1].endswith('/package.rs'):
    stem = pathlib.Path(__file__).parent / ('O3' if 'opt-level=3' in args else 'O0')
    shutil.copyfile(args[-1], stem.with_suffix('.rs'))
    stem.with_suffix('.json').write_text(json.dumps(args) + '\\n')
os.execv({rust!r}, [{rust!r}] + args)
""")
wrapper.chmod(0o700)
args = SimpleNamespace(checkout=ROOT, server=ROOT/"draft/build/server/target/debug/llmlang-server",
                       solver=Path(shutil.which("z3")), rustc=wrapper, output=out)

LIVE = """
    use std::os::unix::fs::FileExt;
    let addr = llmlang_native::SELECTED_EXPORT as usize as u64;
    let mut code = [0u8; 72];
    std::fs::File::open("/proc/self/mem")?.read_exact_at(&mut code, addr)?;
    for line in std::fs::read_to_string("/proc/self/maps")?.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        let bounds: Vec<_> = fields[0].split('-').map(|x| u64::from_str_radix(x,16).unwrap()).collect();
        if bounds[0] <= addr && addr + 72 <= bounds[1] {
            assert_eq!(fields[1], "r-xp");
            assert_eq!(std::path::Path::new(fields[5]), std::env::current_exe()?);
            eprintln!("{} {} {:?}", addr, line, code);
        }
    }
"""


def native(args, client, published, scratch):
    snapshot = {"snapshot_id": published["snapshot_id"]}
    graph = client.call("inspect_spg", snapshot)["tables"]
    (out/"graph.json").write_text(json.dumps(graph, sort_keys=True, indent=2) + "\n")
    inputs = check.corpus()
    builds = []
    for level in ("0", "3"):
        request = dict(snapshot, target="linux-x86_64", optimize=level == "3")
        build = client.call("build_package", request)
        export = build["exports"]["f80_sign_copy.copy_sign"]
        assert check.re.fullmatch(r"llmlang_source_[0-9a-f]{64}", export)
        artifact = Path(build["artifact"])
        stem = out / ("O" + level)
        probe = (OLD/"probe.rs").read_text()
        if level == "3":
            probe = probe.replace("    let mut inputs", LIVE + "    let mut inputs")
        source = stem.with_suffix(".probe.rs")
        source.write_text(probe.replace("SELECTED_EXPORT", export))
        link = [rust, "--crate-name", "observer", "--edition=2021", "-C", "opt-level="+level,
                "--extern", f"llmlang_native={artifact}", str(source), "-o", str(stem)]
        sp.run(link, check=True, timeout=30)
        run = sp.run([stem], input=inputs, capture_output=True, timeout=15, check=True)
        stem.with_suffix(".out").write_bytes(run.stdout)
        stem.with_suffix(".log").write_bytes(run.stderr)
        shutil.copyfile(artifact, stem.with_suffix(".rlib"))
        builds.append(dict(request=request, reply=build, link=link))
    return builds


check.native = native
receipt = check.ordinary(args)
receipt["tools"] = {str(p): check.digest(p.read_bytes()) for p in
                    (args.server, args.solver, Path(rust))}
(out/"ordinary.json").write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
wrapper.unlink()
