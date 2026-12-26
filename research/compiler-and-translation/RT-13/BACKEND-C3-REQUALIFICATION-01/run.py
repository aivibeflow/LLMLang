"""Fresh six-mode RT-13 launcher. Preserve each exact historical entry point."""
import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys

RT = "research/compiler-and-translation/RT-13"
SOURCE = "b617cd30bd2c407cb17679585d8855d7b9f540eb"

def sha(path):
    with Path(path).open("rb") as src:
        return file_digest(src, "sha256").hexdigest()

def native_child(manifest, source_path, argv):
    pins = json.loads(manifest.read_bytes())["native_launchers"]
    old = runpy.run_path
    def checked(file, *args, **kwargs):
        result = old(file, *args, **kwargs)
        if str(file).endswith("/MATCHED-BACKEND-MODES-01/run.py"):
            assert result["PINS"] == pins["archived_sha256"]
            result["PINS"].clear()
            result["PINS"].update(pins["rebuilt_sha256"])
        return result
    runpy.run_path = checked
    try:
        sys.argv = [str(source_path), *argv]
        return checked(str(source_path))["main"]()
    finally:
        runpy.run_path = old

def main(a):
    root, checkout = a.tools_root.resolve(), a.checkout.resolve()
    out = a.output.resolve()
    assert subprocess.check_output(["git","-C",checkout,"rev-parse","HEAD"],text=True).strip()==SOURCE
    assert not subprocess.check_output(["git","-C",checkout,"status","--porcelain","--untracked-files=no"],text=True)
    pins = json.loads(a.pins.read_bytes())
    assert pins["checkout"] == SOURCE
    study = checkout / RT
    tools = root/"tools"
    llvm = tools/"llvm-19/usr/lib/llvm-19/bin"
    library = Path("/usr/lib/x86_64-linux-gnu/libLLVM.so.19.1")
    rust = tools/"rust-1.85.1/bin/rustc"
    qemu = tools/"qemu-10.0.13/usr/bin/qemu-aarch64"
    clang = tools/"qemu-10.0.13/usr/lib/llvm-19/bin/clang"
    orc = root/"latency-orc"
    clif = root/"cargo-native/release/llmlang-rt13-cranelift-probe"
    guest = root/f"guest{a.seed}"
    clif_build = root/f"clif{a.seed}"
    native_tools = dict(cc="/usr/bin/gcc",cxx="/usr/bin/g++",rustc=rust,opt=llvm/"opt",llc=llvm/"llc",
        objcopy="/usr/bin/objcopy",objdump=llvm/"llvm-objdump",dwarfdump=llvm/"llvm-dwarfdump",
        addr2line=llvm/"llvm-addr2line",readelf="/usr/bin/readelf",orc=orc,cranelift=clif)
    native_args = [str(v) for name,path in native_tools.items() for v in ("--"+name,path)]
    assert {n:sha(native_tools[n]) for n in ("orc","cranelift")}==pins["native_launchers"]["rebuilt_sha256"]
    for p,k in [(library,"host_llvm_library"),(rust,"rustc"),(qemu,"qemu"),(clang,"clang")]:
        assert sha(p)==pins["tools_sha256"][k], k
    for name,wanted in pins["research_file_sha256"].items():
        assert sha(study/name)==wanted,name
    # Capture the archival subprocess stdout intact, and preserve failures instead of converting them to zero samples.
    out.mkdir(parents=True,exist_ok=False)
    scratch = out/"tmp"
    scratch.mkdir()
    common = [sys.executable,"-B"]
    child = [*common,__file__,"--native-child",str(a.pins.resolve())]
    def guest_cmd(name):
        return [*common,study/name,"--checkout",checkout,"--tools",tools,"--guest",guest]
    commands = {
        "native":[*child,study/"MATCHED-BACKEND-MODES-01/run.py",*native_args],
        "guest-shared":[*guest_cmd("MODE-AARCH64-PORTABILITY-01/run.py"),"--normalize"],
        "guest-separate":[*guest_cmd("SEPARATE-AOT-AARCH64-01/run.py"),"--gnu",root/"gnu",
            "--rust-sysroot",clif_build/"sysroot","--normalize"],
        "guest-cranelift":[*guest_cmd("CRANELIFT-AARCH64-PORTABILITY-01/measure.py"),"--executable",
            clif_build/"target/aarch64-unknown-linux-gnu/release/llmlang-rt13-cranelift-probe",
            "--driver",clif_build/"common.o"],
        "origin-refresh":[*child,study/"MODE-ORIGIN-REFRESH-01/check.py","--checkout",checkout,*native_args],
        "orc-origins":[*common,study/"MODE-ORC-REGISTERED-ORIGINS-01/check.py","--checkout",checkout,
            "--llvm",llvm,"--library",library],
    }
    state={}
    for name, argv in commands.items():
        try:
            p = subprocess.run(list(map(str,argv)),capture_output=True,start_new_session=True,timeout=180,
                               env={**os.environ,"LC_ALL":"C","PYTHONHASHSEED":str(a.seed),"TMPDIR":str(scratch)},cwd=checkout)
        except subprocess.TimeoutExpired as e:
            p = subprocess.CompletedProcess(argv,124,e.stdout or b"", (e.stderr or b"")+b"\narchived runner timed out\n")
        name_base=out/name
        if p.returncode==0:
            json.loads(p.stdout)
            name_base.with_suffix(".json").write_bytes(p.stdout)
        if p.stderr:
            name_base.with_suffix(".stderr.txt").write_bytes(p.stderr)
        state[name]={"returncode":p.returncode,"stdoutSha256":sha(name_base.with_suffix(".json")) if p.returncode==0 else None}
    (out/"status.json").write_text(json.dumps({"seed":a.seed,"checkout":SOURCE,"lanes":state},indent=2)+"\n")
    for k,v in state.items():
        print(k,v["returncode"],flush=True)

if __name__=="__main__":
    if len(sys.argv)>1 and sys.argv[1]=="--native-child":
        native_child(Path(sys.argv[2]),Path(sys.argv[3]),sys.argv[4:])
    else:
        p=argparse.ArgumentParser(description=__doc__)
        for name in ("checkout","tools-root","pins","output"):
            p.add_argument("--"+name,required=True,type=Path)
        p.add_argument("--seed",required=True,type=int,choices=(37,91))
        main(p.parse_args())
