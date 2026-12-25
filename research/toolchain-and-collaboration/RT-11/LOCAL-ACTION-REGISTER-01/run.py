import gzip, json, os, platform, re, runpy, shutil, subprocess, sys, tempfile, tomllib
from pathlib import Path
from time import monotonic_ns as now

here = Path(__file__).resolve().parent
repo = here.parents[3]
old = runpy.run_path(str(here.parent / "ORDINARY-COMPILED-ACTION-BOUNDARY-01/run.py"))
prior = runpy.run_path(str(old["PRIOR"]))
from c_import_target import make_archive, binding, declaration, PLAIN, local
original = prior["export"]
def exports(name, package, provided):
    ops = original(name, package, provided)
    if name == "entry":
        ops += [PLAIN, declaration("transform", "transform", "librtprobe.a"),
                *binding("transform", target=True),
                {"op": "put_function", "id": "reenter", "signature": "(value: I32) -> I32",
                 "canonical_body": "{ action_consumer::transform(value) }", "provided_contract": local("plain")},
                *binding("reenter", exported=True)]
    return ops


def digest(path):
    return old["sha"](Path(path).read_bytes())


def key(obj):
    return old["sha"](json.dumps(obj, sort_keys=True, separators=(",", ":")).encode())


def build(directory, case, version, delta, arm):
    start = now()
    driver = directory / "rustc"
    os.environ["LC_ALL"] = "C.UTF-8" if case == "locale" else "C"
    with old["daemon"](server, driver, directory) as view:
        driver.write_bytes((here/"driver.py").read_bytes() + (b"# alternate\n" if case == "tool" else b""))
        driver.chmod(0o755)
        client = view[0]
        client.state_dir = directory/"state"
        subject = data["subjects"][version]
        old["load"](client, subject)
        header = directory/"delta.h"
        header.write_text(f"#define DELTA {delta}\n")
        prep = now()
        archive = make_archive(directory, "rtprobe",
            '#include "delta.h"\nint transform(int x){return x+DELTA;}\n', "-MD", "-MF", directory/"deps")
        client.install_archives(archive)
        prep_ns = now()-prep
        installed = client.state_dir/"native-libraries/linux-x86_64/librtprobe.a"
        row = old["build"](view, subject, version, arm)
        capture = json.loads((directory/"capture").read_bytes())
        trace = (directory/"trace").read_text()
        opened = sorted(set(re.findall(r'openat\(.*?O_RDONLY.*?\)\s+= \d+<(/[^>]+)>', trace)))
        executed = re.findall(r'execve\("([^"]+)".*?\)\s+= 0', trace)
        external = {p:digest(p) for p in sorted(set(opened+executed))
                    if not p.startswith(("/tmp/", "/proc/", "/dev/")) and Path(p).is_file()}
        deps = (directory/"deps").read_text()
        inputs = {p.replace(str(directory), "$C"): digest(p)
                  for p in deps.split(":",1)[1].replace(chr(92),"").split()}
        args = [a.replace(capture["cwd"], "$STAGE") for a in capture["args"]]
        args[args.index("-o")+1] = "$OUT"
        action = dict(request=row["request"], packages=data["packages"][version],
                      registry=data["registry"], tools=data["tools"], host=data["host"],
                      abi="linux-x86_64-sysv", driver=digest(driver), env=capture["env"],
                      argv=args, c=inputs, archive=digest(installed),
                      staged={p:old["sha"](bytes.fromhex(v)) for p,v in capture["staged"].items()},
                      source=old["sha"](capture["source"].encode()), external=external)
        outputs = {k:Path(p).read_bytes() for k,p in row["file_paths"].items()}
        row["independent"] = {k:old["invoke"]("sha256sum", p).split()[0] for k,p in row["file_paths"].items()}
        row.update(case=case, capture=capture, deps=deps, archive=installed.read_bytes().hex(),
                   opened=opened, execs=[s for s in trace.splitlines() if "execve(" in s],
                   external=external, c=inputs, driver=driver.read_text(), prep_ns=prep_ns,
                   second=old["invoke"](sys.executable,"-c",
                    "import ctypes,sys;print(ctypes.CDLL(sys.argv[1]).llmlang_c_reenter(7))",
                    row["file_paths"]["artifact"]), key=key(action), weak=key(row["request"]))
        data["rows"].append(row)
    row["total_ns"] = now()-start
    return outputs


def run(root):
    fixture = old["FIXTURE"]
    assert fixture == json.loads((here.parent/"STATIC-IMPORT-CONTRACT-01/fixture.json").read_bytes())
    del fixture["versions"]["3"]
    prior.update(export=exports, verify=lambda *args: None)
    subjects = author/"subjects.json"
    if not subjects.exists():
        os.environ.update(author_env)
        authored = old["author"](prior, server, rustc, author)
        subjects.write_text(json.dumps(authored))
        os.environ.clear()
        os.environ.update(PATH="/usr/bin:/bin", REAL=str(rustc), LC_ALL="C")
    data["subjects"] = json.loads(subjects.read_text())
    for version, subject in data["subjects"].items():
        packages = {}
        for role in ("provider","consumer"):
            path = Path(subject[role]["package_path"])
            packages[role] = {str(p.relative_to(path)):digest(p) for p in path.rglob("*") if p.is_file()}
        data["packages"][version] = packages
    outputs = []
    for case, version, delta in zip(["prime","contract","header","tool","locale"],"12111",[1,1,9,1,1]):
        for arm in ("candidate","fresh"):
            outputs.append(build(root/(case+arm), case, version, delta, arm))
            save()
    from register import exercise
    data["writes"] = []
    data["checks"] = exercise(data["rows"], outputs, data["registry"], data["writes"])


def save():
    data["elapsed_ns"] = now()-start_all
    dest.write_bytes(old["serial"](data))


server, dest, author = [Path(p).resolve() for p in sys.argv[1:]]
author_env = {k:os.environ[k] for k in ("PATH","DOTNET_ROOT","HOME","DOTNET_CLI_HOME","Z3","BOOGIE") if k in os.environ}
start_all = now()
rustc = Path(old["invoke"]("rustup","which","rustc"))
os.environ.clear()
os.environ.update(PATH="/usr/bin:/bin", REAL=str(rustc), LC_ALL="C")
data = dict(rows=[], packages={}, host=platform.uname()._asdict(),
            registry=tomllib.loads((repo/"language-components.toml").read_text())["components"],
            tools={p:digest(p) for p in [str(server),str(rustc),"/usr/bin/python3",
                   *[shutil.which(t) for t in "cc ar objcopy readelf ld strace".split()]]},
            versions=[old["invoke"](p,flag) for p,flag in [(rustc,"-vV"),("cc","--version"),
                       ("ld","--version"),("strace","-V")]], python=sys.version)
del data["host"]["node"]
try:
    with tempfile.TemporaryDirectory() as scratch:
        run(Path(scratch))
finally:
    save()
