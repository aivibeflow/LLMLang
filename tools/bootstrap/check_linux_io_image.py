"""Inspect a pinned offline v6.12 image. No runtime or publication authority."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import struct
import subprocess

CONFIG = "c5ddc841f60a52b9facfccc91adbc6d0bd9140b7963aeb8a0833ef7e4c3ce497"
IMAGE = "6cb2774eb586283e7c15db8747dc49e4b56e431d3cbe32aedd80d529ad6b05fe"

# These are ordered instruction landmarks, not a single execution trace.
PATHS = {
    "entry_SYSCALL_64": ["<do_syscall_64>", "<__irqentry_text_end>", "sysretq"],
    "common_interrupt_return": ["swapgs", "<native_irq_return_iret>", "iretq"],
    "fixup_exception": [
        "<search_exception_tables>",
        "movzbl %al,%eax",
        "dec %eax",
        "jmp *-0x7ebf7e38(,%rax,8)",
        "<ex_handler_default.isra.0>",
    ],
    "ex_handler_default.isra.0": [
        "movslq 0x4(%rdi),%rax",
        "lea 0x4(%rdi,%rax,1),%rax",
        "mov %rax,0x80(%rsi)",
        "ret",
    ],
    "do_syscall_64": ["<x64_sys_call>", "<syscall_exit_to_user_mode>", "ret"],
    "syscall_exit_to_user_mode": [
        "<syscall_exit_to_user_mode_prepare>",
        "<arch_do_signal_or_restart>",
        "ret",
    ],
    "arch_do_signal_or_restart": [
        "movq $0xfffffffffffffffc,0x50(%rbx)",
        "subq $0x2,0x80(%rbx)",
        "subq $0x2,0x80(%rbx)",
        "ret",
    ],
    "kernelmode_fixup_or_oops.constprop.0": ["<fixup_exception>"],
    "__x64_sys_read": ["<ksys_read>"],
    "__x64_sys_write": ["<ksys_write>"],
    "ksys_read": ["<fdget_pos>", "<vfs_read>", "<fdput_pos>", "ret"],
    "ksys_write": ["<fdget_pos>", "<vfs_write>", "<fdput_pos>", "ret"],
    "vfs_read": ["call *0x28(%r8)", "ret"],
    "vfs_write": ["mov 0x30(%rax),%rdx", "call *%rdx", "ret"],
    "generic_file_read_iter": ["<filemap_read>"],
    "filemap_read": [
        "<copy_page_to_iter>",
        "add %rax,%rbp",
        "cmp %rdx,%rax",
        "jae ",
        "mov $0xfffffff2,%r13d",
        "test %rbp,%rbp",
        "jne ",
        "movslq %r13d,%rbp",
        "mov %rbp,%rax",
        "ret",
    ],
    "copy_page_to_iter": ["<_copy_to_iter>", "ret"],
    "generic_file_write_iter": ["<__generic_file_write_iter>", "ret"],
    "__generic_file_write_iter": ["<generic_perform_write>", "<generic_perform_write>", "ret"],
    "generic_perform_write": [
        "<fault_in_iov_iter_readable>",
        "call *0x28(%rax)",
        "<copy_page_from_iter_atomic>",
        "call *0x30(%rax)",
        "<iov_iter_revert>",
        "add %r14,%r13",
        "mov $0xfffffffffffffff2,%r14",
        "mov $0xfffffffffffffffc,%r14",
        "test %r13,%r13",
        "je ",
        "mov %r13,%r14",
        "mov %r14,%rax",
        "ret",
    ],
    "simple_write_end": ["mov %r8,%rbp", "<folio_unlock>", "mov %ebp,%eax", "ret"],
    "fault_in_iov_iter_readable": ["<fault_in_readable>", "ret"],
    "__x64_sys_openat": ["or $0x80,%dh", "<do_sys_open>"],
    "do_sys_open": ["<build_open_how>", "<do_sys_openat2>", "ret"],
    "do_sys_openat2": [
        "<build_open_flags>",
        "<getname>",
        "<get_unused_fd_flags>",
        "<do_filp_open>",
        "<put_unused_fd>",
        "<fd_install>",
        "<putname>",
        "ret",
    ],
    "putname": ["decl 0x10(%rdi)", "jne ", "<kmem_cache_free>", "<kfree>", "<kmem_cache_free>", "ret"],
    "getname": ["<getname_flags>"],
    "getname_flags": [
        "mov $0xfe0,%edx",
        "<strncpy_from_user>",
        "cmp $0xfe0,%eax",
        "<strncpy_from_user>",
        "movl $0x1,0x10(%rbx)",
        "mov %r12,0x8(%rbx)",
        "ret",
    ],
    "strncpy_from_user": ["mov (%rax,%rsi,1),%r8", "mov (%rax,%rsi,1),%dl", "mov $0xfffffffffffffff2,%rax"],
    "fault_in_readable": ["mov (%rdi),%al", "mov (%rax),%sil"],
    "_copy_to_iter": ["<__access_ok>", "rep movsb"],
    "copy_page_from_iter_atomic": ["<__access_ok>", "rep movsb"],
}
REPS = {"_copy_to_iter": (0x57, 0xC6), "copy_page_from_iter_atomic": (0xB2, 0x124)}


def require(ok, name):
    if not ok:
        raise ValueError(name)


def output(*cmd):
    return subprocess.check_output(cmd, text=True)


class Image:
    def __init__(self, path):
        self.path = path
        self.data = bytearray(path.read_bytes())
        rows = re.findall(
            r"\[\s*\d+\]\s+(\S+)\s+\S+\s+([\da-f]+)\s+([\da-f]+)\s+([\da-f]+)", output("readelf", "-SW", path)
        )
        self.sections = {name: tuple(int(n, 16) for n in fields) for name, *fields in rows}
        self.symbols = {}
        for line in output("nm", "-S", "--defined-only", path).splitlines():
            row = line.split()
            if len(row) == 4:
                addr, size, _, name = row
                self.symbols.setdefault(name, []).append((int(addr, 16), int(size, 16)))

    def span(self, name):
        (span,) = self.symbols[name]
        return span

    def offset(self, addr):
        for start, off, size in self.sections.values():
            if start <= addr < start + size:
                return off + addr - start
        raise ValueError(hex(addr))

    def rows(self, name, fmt):
        start, off, size = self.sections[name]
        for i, fields in enumerate(struct.iter_unpack(fmt, self.data[off : off + size])):
            here = start + i * struct.calcsize(fmt)
            a, b, *rest = fields
            yield here + a, here + 4 + b, here, *rest

    def instructions(self, name):
        start, size = self.span(name)
        dis = output(
            "objdump",
            "-d",
            "--no-show-raw-insn",
            f"--start-address={start}",
            f"--stop-address={start+size}",
            self.path,
        )
        return {
            int(addr, 16) - start: " ".join(op.split())
            for addr, op in re.findall(r"^([a-f0-9]+):\t(.+)$", dis, re.M)
        }


def return_calls(ops, base):
    """Enumerate direct call sequences in these acyclic wrappers only.

    Explore both branch arms. Assume calls return normally and leave no
    exceptional edges in the wrapper. No inference about callee effects.
    """
    following = dict(zip(ops, list(ops)[1:]))
    result = set()

    def visit(pc, seen, calls):
        require(pc not in seen, "cyclic wrapper")
        seen = seen | {pc}
        op = ops[pc]
        if op == "ret":
            result.add(calls)
            return
        if op.startswith("call "):
            name = re.fullmatch(r"call [a-f0-9]+ <(\w+)>", op)
            require(name, op)
            calls += (name[1],)
        if op.startswith("j"):
            visit(int(op.split()[1], 16) - base, seen, calls)
            if op.startswith("jmp "):
                return
        visit(following[pc], seen, calls)

    visit(0, set(), ())
    return sorted(result)


def check_calls(image, report):
    prefix = ("build_open_flags", "getname", "get_unused_fd_flags")
    paths = {
        "do_sys_openat2": [
            prefix[:1],
            prefix[:2],
            prefix + ("putname",),
            prefix + ("do_filp_open", "put_unused_fd", "putname"),
            prefix + ("do_filp_open", "fd_install", "putname"),
        ]
    }
    for role in ("read", "write"):
        paths["ksys_" + role] = [("fdget_pos",), ("fdget_pos", "vfs_" + role, "fdput_pos")]
    for name, expected in paths.items():
        calls = return_calls(image.instructions(name), image.span(name)[0])
        require(calls == sorted(expected), name)
        report[name]["normal_calls"] = calls


def inspect(image):
    address = lambda name: image.span(name)[0]
    paths = dict(PATHS)
    paths["ramfs_get_inode"] = [
        f"movq ${address('ram_aops'):#x},0x60(%rax)",
        f"movq ${address('ramfs_file_operations'):#x},0x130(%rbx)",
    ]
    for name in REPS:
        paths[name] = paths[name] + [
            "mov %rbp,%rax",
            "sub %rcx,%rax",
            "add 0x18(%rbx),%rcx",
            "add %rax,0x8(%rbx)",
            "sub %rbp,%rcx",
            "mov %rcx,0x18(%rbx)",
        ]
    report = {}
    for name, markers in paths.items():
        ops = image.instructions(name)
        it = iter(ops.items())
        sites = []
        for marker in markers:
            where = next((i for i, op in it if marker in op), None)
            require(where is not None, (name, marker))
            sites.append(where)
        report[name] = {
            "start": hex(address(name)),
            "sites": sites,
            "returns": [i for i, v in ops.items() if v in ("ret", "sysretq", "iretq")],
        }
    check_calls(image, report)
    switch = image.instructions("x64_sys_call")
    require(
        list(switch.values())[:4]
        == [
            "cmp $0x1ce,%esi",
            "ja ffffffff81000a03 <x64_sys_call+0x2b3>",
            "mov %esi,%esi",
            "jmp *-0x7ebffea0(,%rsi,8)",
        ],
        "switch header",
    )
    # The switch indexes type-1. Type 3 reaches the default fixup,
    # updating the saved instruction pointer from the relative fixup.
    checks = {
        "uaccess dispatch": (
            (1 << 64) - 0x7EBF7E38 + 8 * (3 - 1),
            struct.pack("<Q", address("fixup_exception") + 0x61),
        )
    }
    require(image.instructions("fixup_exception")[0x61] == "mov %rbx,%rsi", "uaccess entry")
    require(
        image.instructions("entry_SYSCALL_64")[report["entry_SYSCALL_64"]["sites"][1]]
        == f"je {address('common_interrupt_return'):x} <__irqentry_text_end>",
        "iret fallback",
    )
    for nr, role in [(0, "read"), (1, "write"), (257, "openat")]:
        name = "__x64_sys_" + role
        (site,) = [i for i, op in switch.items() if op.startswith("jmp ") and op.endswith("<" + name + ">")]
        report[name]["switch_offset"] = site
        checks["dispatch " + role] = (
            (1 << 64) - 0x7EBFFEA0 + 8 * nr,
            struct.pack("<Q", address("x64_sys_call") + site),
        )
        checks["syscall " + role] = (address("sys_call_table") + 8 * nr, struct.pack("<Q", address(name)))
    for table, names in [
        ("ramfs_file_operations", ["generic_file_read_iter", "generic_file_write_iter"]),
        ("ram_aops", ["simple_write_begin", "simple_write_end"]),
    ]:
        checks[table] = (address(table) + 0x28, struct.pack("<QQ", *map(address, names)))
    checks["legacy ops"] = (address("ramfs_file_operations") + 0x18, bytes(16))
    faults = {
        "fault_in_readable": [(0x29, 0x6C), (0x5C, 0x6F)],
        "strncpy_from_user": [(0x45, 0x98), (0x8B, 0xA2)],
    }
    alts = list(image.rows(".altinstructions", "<iiIBB"))
    for name, offsets in REPS.items():
        base, size = image.span(name)
        selected = [row for row in alts if base <= row[0] < base + size and row[3] & 0xFFFF == 580]
        require(
            [row[0] - base for row in selected] == list(offsets) and report[name]["sites"][1] == offsets[0],
            name,
        )
        for i, (src, dst, here, flags, n, m) in enumerate(selected):
            # ALT_NOT(X86_FEATURE_FSRM). The alternative uses a rel32 call.
            checks[name + str(i) + " flag"] = (here + 8, struct.pack("<IBB", 65536 + 580, 5, 5))
            checks[name + str(i) + " default"] = (src, bytes.fromhex("f3 a4 90 90 90"))
            checks[name + str(i) + " fallback"] = (
                dst,
                struct.pack("<Bi", 0xE8, address("rep_movs_alternative") - dst - 5),
            )
        faults[name] = [(i, i + 5) for i in offsets]
    exceptions = list(image.rows("__ex_table", "<iiI"))
    for name, pairs in faults.items():
        base = address(name)
        report[name]["uaccess"] = pairs
        for i, j in pairs:
            (here,) = [here for src, dst, here, kind in exceptions if src == base + i]
            checks[name + hex(i)] = (here + 4, struct.pack("<iI", base + j - here - 4, 3))
    validate_bytes(image, checks)
    require(sha256(image.data).hexdigest() == IMAGE, "image digest")
    return report, checks


def validate_bytes(image, checks):
    for name, (addr, expected) in checks.items():
        pos = image.offset(addr)
        require(image.data[pos : pos + len(expected)] == expected, name)


def controls(image, checks):
    # Exercise each field independently of the whole-image pin.
    for name, (addr, _) in checks.items():
        pos = image.offset(addr)
        image.data[pos] ^= 1
        try:
            validate_bytes(image, checks)
        except ValueError as error:
            require(str(error) == name, name)
        else:
            raise ValueError("undetected mutation " + name)
        finally:
            image.data[pos] ^= 1


def arithmetic():
    """Conditional byte bounds. Removing each designated premise must break its goal."""
    queries = []
    for label, context, premise, goal in [
        # p is the offset inside this loan. m-u bytes have actually copied.
        (
            "rep",
            "(<= 0 p n 16384) (<= 0 u m) (= k (- m u))",
            "(<= m (- n p))",
            "(and (<= p (+ p k) n) (= (- (+ (- n p) u) m) (- n (+ p k))) (=> (<= 0 i) (=> (< i m) (< (+ p i) n))))",
        ),
        ("rollback", "(<= 0 p n 16384) (<= 0 k (- n p))", "(<= 0 u k)", "(<= p (- (+ p k) u) n)"),
        # a is the loan start. For a positive size the first byte is valid.
        # Later candidates are page aligned and below PAGE_ALIGN(a+n).
        (
            "prefault",
            "(<= 0 a i) (<= 1 n 16384) (= (mod i 4096) 0)",
            "(< i (* 4096 (div (+ a n 4095) 4096)))",
            "(< i (+ a n))",
        ),
        # j is the first NUL. The last attempted word may start at j.
        (
            "pathname",
            "(<= 1 j 255) (<= 0 i j) (= (mod i 8) 0) (<= 0 k 7)",
            "(= n (+ j 8))",
            "(and (< (+ i k) n) (< j 4064))",
        ),
    ]:
        for conditions in [
            f"{context} {premise}",
            f"{context} {premise} (not {goal})",
            f"{context} (not {goal})",
        ]:
            queries.append(f"(push) (assert (and {conditions})) (check-sat) (pop) ; {label}")
    query = (
        "(set-logic QF_LIA)\n"
        + "".join(f"(declare-const {x} Int)\n" for x in "apnmukij")
        + "\n".join(queries)
        + "\n"
    )
    results = subprocess.check_output(["z3", "-in"], input=query, text=True, timeout=15).split()
    require(results == ["sat", "unsat", "sat"] * 4, results)
    return sha256(query.encode()).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("build", type=Path)
    args = p.parse_args()
    require(sha256((args.build / ".config").read_bytes()).hexdigest() == CONFIG, "config digest")
    path = args.build / "vmlinux"
    require(sha256(path.read_bytes()).hexdigest() == IMAGE, "image digest")
    image = Image(path)
    report, checks = inspect(image)
    controls(image, checks)
    print(
        json.dumps(
            dict(
                status="OFFLINE_COMPARISON_ONLY",
                arithmetic=arithmetic(),
                image=IMAGE,
                config=CONFIG,
                paths=report,
                byte_checks=len(checks),
            ),
            sort_keys=True,
            indent=2,
        )
    )


if __name__ == "__main__":
    main()
