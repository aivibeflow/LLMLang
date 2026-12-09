"""Bounded link-input evidence for the GCC/GNU ld glibc host probe."""

from hashlib import sha256
from pathlib import Path
import os
import re
import shutil
import subprocess


ENV = {"PATH": os.defpath, "LC_ALL": "C"}
STARTUP = ("Scrt1.o", "crti.o", "crtbeginS.o", "crtendS.o", "crtn.o")
SCRIPTS = ("libc.so", "libgcc_s.so")
ARCHIVES = ("libc_nonshared.a", "libgcc.a")
SHARED = ("libc.so.6", "libgcc_s.so.1", "ld-linux-x86-64.so.2")
TRACE_MEMBER = re.compile(r"\((/[^\s()]+)\)([A-Za-z0-9_.+-]+)")
MAP_MEMBER = re.compile(r"^(/[^\s()]+)\(([A-Za-z0-9_.+-]+)\)(?=\s|$)", re.MULTILINE)


class LinkRefusal(ValueError):
    """Evidence does not match the declared probe link."""


def run(*args):
    return subprocess.check_output(args, env=ENV, timeout=15)


def file_path(spelling):
    path = Path(spelling)
    if not path.is_absolute() or not path.is_file():
        raise LinkRefusal(f"unresolved link input {spelling}")
    return path.resolve(strict=True)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compiler_profile(cc):
    compiler = file_path(shutil.which(cc) or cc)
    linker_name = shutil.which("ld.bfd", path=ENV["PATH"])
    linker = file_path(linker_name or "ld.bfd")
    options = [f"-B{Path(linker_name).parent}/", "-fuse-ld=bfd", "-fno-use-linker-plugin",
               "-fno-lto", "-pie"]
    versions = {role: run(path, "--version").decode().splitlines()[0]
                for role, path in (("compiler", compiler), ("linker", linker))}
    if (run(compiler, "-dumpmachine").strip() != b"x86_64-linux-gnu"
            or "gcc" not in compiler.name or not versions["linker"].startswith("GNU ld ")
            or file_path(run(compiler, *options, "-print-prog-name=ld.bfd").decode().strip()) != linker):
        raise LinkRefusal("expected the Linux x86-64 GCC/GNU ld.bfd driver profile")

    selected = {name: file_path(run(compiler, *options, f"-print-file-name={name}").decode().strip())
                for name in (*STARTUP, *SCRIPTS, *ARCHIVES, *SHARED)}

    def script(name):
        return re.sub(r"/\*.*?\*/", "", selected[name].read_text(encoding="ascii"), flags=re.S).strip()

    libc = re.fullmatch(r"OUTPUT_FORMAT\(elf64-x86-64\)\s+GROUP\s*\(\s*(/[^\s()]+)"
                        r"\s+(/[^\s()]+)\s+AS_NEEDED\s*\(\s*(/[^\s()]+)\s*\)\s*\)",
                        script("libc.so"))
    if (not libc or tuple(map(file_path, libc.groups())) != tuple(
            selected[name] for name in ("libc.so.6", "libc_nonshared.a", "ld-linux-x86-64.so.2"))
            or not re.fullmatch(r"GROUP\s*\(\s*libgcc_s\.so\.1\s+-lgcc\s*\)",
                                script("libgcc_s.so"))):
        raise LinkRefusal("glibc or libgcc linker script outside the probe grammar")
    return compiler, options, selected, {
        role: {"path": str(path), "version": versions[role], "sha256": digest(path)}
        for role, path in (("compiler", compiler), ("linker", linker))
    }


def link(profile, objects, output):
    compiler, options, _, _ = profile
    link_map = output.with_suffix(".map")
    args = [str(compiler), *options, *map(str, objects), f"-Wl,-t,-t,-Map,{link_map}",
            "-o", str(output)]
    trace = run(*args)
    output.with_suffix(".trace").write_bytes(trace)
    return args, trace, link_map.read_bytes()


def inputs_from_link(trace, link_map):
    observed = []
    members = set()
    for line in trace.decode("ascii").splitlines():
        member = TRACE_MEMBER.fullmatch(line)
        if member is not None:
            pair = (file_path(member[1]), member[2])
            if pair[0] not in observed or pair in members:
                raise LinkRefusal(f"orphan or duplicate archive member {line}")
            members.add(pair)
        else:
            observed.append(file_path(line))
    preamble, separator, memory_map = link_map.decode("ascii").partition("Linker script and memory map\n")
    if not separator or not preamble.startswith("Archive member included to satisfy reference"):
        raise LinkRefusal("unrecognized GNU ld map sections")
    loads = [file_path(line[5:]) for line in memory_map.splitlines() if line.startswith("LOAD ")]
    selected_members = [(file_path(path), name) for path, name in MAP_MEMBER.findall(preamble)]
    map_members = set(selected_members)
    # Group rescans can repeat trace entries without repeating the map's LOAD.
    if set(observed) != set(loads) or members != map_members or len(selected_members) != len(map_members):
        raise LinkRefusal("GNU ld trace and map disagree on selected inputs")
    return set(observed), members


def input_identity(path, role):
    with path.open("rb") as source:
        head = source.read(20)
    if role in {"runtime_archive", "project_archive"} and not head.startswith(b"!<arch>\n"):
        raise LinkRefusal(f"expected a regular archive: {path}")
    if role in {"startup_object", "direct_object", "shared_object"}:
        elf_type = 3 if role == "shared_object" else 1
        if (not head.startswith(b"\x7fELF\x02\x01\x01") or
                head[16:20] != bytes((elf_type, 0, 62, 0))):
            raise LinkRefusal(f"expected the declared x86-64 ELF input class: {path}")
    return {"role": role, "sha256": digest(path)}


def declaration(profile, caller, host_archive):
    _, _, selected, _ = profile
    roles = {name: "startup_object" for name in STARTUP}
    roles.update(dict.fromkeys(SCRIPTS, "linker_script"))
    roles.update(dict.fromkeys(ARCHIVES, "runtime_archive"))
    roles.update(dict.fromkeys(SHARED, "shared_object"))
    declared = {selected[name]: role for name, role in roles.items()}
    declared[caller] = "direct_object"
    declared[host_archive] = "project_archive"
    return {path: input_identity(path, role) for path, role in declared.items()}


def elf_dependencies(output, profile):
    text = run("readelf", "-l", "-d", output).decode()
    needed = re.findall(r"Shared library: \[([^]]+)\]", text)
    interpreter = re.findall(r"\[Requesting program interpreter: ([^]]+)\]", text)
    if (needed != ["libc.so.6"] or len(interpreter) != 1
            or file_path(interpreter[0]) != profile[2]["ld-linux-x86-64.so.2"]):
        raise LinkRefusal("unexpected ELF dynamic dependencies or interpreter")
    return {"needed": needed, "interpreter": str(file_path(interpreter[0])),
            "sha256": digest(output)}


def verify(profile, output, actual, declared, host_archive, host_object):
    args, trace, link_map = actual
    observed, members = inputs_from_link(trace, link_map)
    unexpected, missing = observed - declared.keys(), declared.keys() - observed
    if unexpected or missing:
        raise LinkRefusal(f"unexpected link inputs: {sorted(map(str, unexpected))}; "
                          f"missing declared inputs: {sorted(map(str, missing))}")
    name = host_object.name
    if members != {(host_archive, name)}:
        raise LinkRefusal(f"unexpected extracted archive members: {members}")
    listing = run("ar", "t", host_archive).decode().splitlines()
    if listing != [name]:
        raise LinkRefusal("ambiguous project archive member identity")
    content = run("ar", "p", host_archive, name)
    if content != host_object.read_bytes():
        raise LinkRefusal("extracted project archive member changed")
    for path, row in declared.items():
        if row["sha256"] != digest(path):
            raise LinkRefusal(f"input changed during link: {path}")
    return {
        "version": 1,
        "tools": profile[3],
        "link_arguments": args,
        "inputs": [{"path": str(path), **declared[path]} for path in sorted(observed)],
        "archive_members": [{"archive": str(host_archive), "name": name,
                             "sha256": sha256(content).hexdigest()}],
        "trace_sha256": sha256(trace).hexdigest(),
        "map_sha256": sha256(link_map).hexdigest(),
        "elf": elf_dependencies(output, profile),
    }
