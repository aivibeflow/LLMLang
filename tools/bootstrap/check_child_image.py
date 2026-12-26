"""Compare 0007's historical control contracts and the pinned LP64 image offline."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from check_pipe_image import PINS as LINUX

DRAFT = Path(__file__).resolve().parents[2] / "draft"
TABLE = "src/arch/x86/entry/syscalls/syscall_64.tbl"
PINS = {
    **{key: LINUX[key] for key in (TABLE, "build/.config", "build/vmlinux")},
    "src/kernel/fork.c": "90342b5b1d7708052564b95a8855a19b3925fe0d1c3f018b472dc66045328433",
    "src/kernel/exit.c": "7c28bfc644117470b9cbe6d46c84580de98225755bbb227e61d638ea7104025d",
    "src/fs/exec.c": "98f1bd0885d273637457bd6709d393b8deefd2b009ac273f9fc3d26d8509ccb5",
    "src/arch/x86/kernel/process.c": "d2b8971f18fbf9e601d9712b6f9d0aca05aea1aa430ac5162aefb155621a3d7c",
    "build/kernel/fork.o": "cee26414b387ebdf48029462640193f9ece85b041db830e401bc22a8c3347bee",
    "build/kernel/exit.o": "f112ce80b5693af5f9367b3cdcf81a54c0a731b914f48041525220a319e01eb1",
    "build/fs/exec.o": "9d6b925037852479531a632bfa30a2c3be5a1efe93bc97d71cae3dc5ff938ab7",
}

SITES = {
    "__x64_sys_fork": ["<kernel_clone>"],
    "__x64_sys_execve": ["<getname>", "<do_execveat_common>"],
    "__x64_sys_exit": ["81 e7 00 ff 00 00", "<do_exit>"],
    "__x64_sys_wait4": ["<__do_sys_wait4>"],
    "__do_sys_wait4": ["<kernel_wait4>"],
    "kernel_wait4": [
        "<do_wait>",
        "<put_pid>",
        "4d 85 ff",
        "7e 1c",
        "48 85 ed",
        "74 17",
        "<__put_user_4>",
        "49 c7 c7 f2 ff ff ff",
    ],
}

ENTRY = {
    "fork": (57, "fork_continuations"),
    "execve": (59, "replace_process_image"),
    "exit": (60, "no_normal_return"),
    "wait4": (61, "value_range"),
}
DEDICATED = {
    "vfork": (58, "shared_stack_child"),
    "rt_sigreturn": (15, "restore_signal_context"),
    "uretprobe": (335, "return_probe_trampoline"),
}
CATALOG = "6372edaf3aa019175412c9f7451fc591939dde8be61b440dbe73c7994c8cec28"


def read(path):
    return json.loads((DRAFT / path).read_bytes())


def selected():
    return sorted(
        (
            r
            for r in read("packages/syscalls/contract_rules.json")
            if r["predicate"].get("syscallBoundary", {}).get("entry", {}).get("recorded", {}).get("syscall")
            in ENTRY | DEDICATED
        ),
        key=lambda r: r["ruleHash"],
    )


def digest(rows):
    return hashlib.sha256(json.dumps(rows, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def catalog(rows, table):
    assert digest(rows) == CATALOG
    functions = {r["implHash"] for r in read("packages/syscalls/functions.json")}
    bindings = {r["implHash"] for r in read("packages/syscalls/bindings.json")}
    calls = {
        r["calleeImplHash"]
        for r in read("examples/0007-syscall-child/verification_obligations.json")
        if r["kind"] == "call_compatibility"
    }
    seen = set()
    for rule in rows:
        boundary = rule["predicate"]["syscallBoundary"]
        assert boundary["kernelCommit"] == "adc218676eef25575469234709c2d87185ca223a"
        item = boundary["entry"]["recorded"]
        name = item["syscall"]
        assert name not in seen
        seen.add(name)
        number, kind = (ENTRY | DEDICATED)[name]
        assert item["number"] == number
        assert [
            str(number),
            "64" if name in ("execve", "rt_sigreturn") else "common",
            name,
            "sys_" + name,
        ] in table
        impl = boundary["implementationHash"]
        assert impl in functions
        outcome = item["outcome"]
        if name in ENTRY:
            assert impl in calls and impl in bindings and outcome["kind"] == kind
            if name == "wait4":
                assert outcome == dict(
                    canFail=True,
                    kind="value_range",
                    minSuccess="0",
                    maxSuccess="2147483647",
                    meaning="process_id",
                )
        else:
            assert impl not in calls and impl not in bindings
            assert outcome["kind"] == "dedicated_continuation"
            assert (
                outcome["continuation"]["kind"] == kind
                and outcome["availability"] == "unavailable_in_generic_adapter"
            )
    assert seen == set(ENTRY) | set(DEDICATED)


def check(root):
    for file, expected in PINS.items():
        with (root / file).open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != expected:
                raise ValueError("changed comparison input " + file)
    catalog(selected(), [line.split()[:4] for line in (root / TABLE).read_text().splitlines()])
    for symbol, sites in SITES.items():
        asm = subprocess.check_output(
            ["objdump", "-d", "--disassemble=" + symbol, str(root / "build/vmlinux")], text=True, timeout=20
        )
        for site in sites:
            _, found, asm = asm.partition(site)
            assert found, (symbol, site)
    print(
        "7 contract identities,",
        len(PINS),
        "pinned inputs and",
        sum(map(len, SITES.values())),
        "instruction landmarks checked. No process or memory authority issued.",
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    if not __debug__:
        parser.error("requires assertions")
    check(parser.parse_args().root.resolve())
