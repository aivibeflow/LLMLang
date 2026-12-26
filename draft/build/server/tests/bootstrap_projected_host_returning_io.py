"""Check the exact returning I/O paths in the emitted projected-host provider library."""

from contextlib import contextmanager
from hashlib import sha256
import json
import os
import re
import sys
from unittest.mock import patch

from mcp_e2e import DRAFT

APPROVED = DRAFT / "reports/implementation-073-075-linux-transfer-review.json"
SYMBOL = "llmlang_source_"
SUCCESS_CAP = 2_147_479_552
MAXIMUM_WORD = (1 << 64) - 1


@contextmanager
def capture_emission(work, rustc):
    """Observe the actual normal build source without replacing its compiler."""
    source = work / "captured-package.rs"
    wrapper = work / "capture-rustc"
    wrapper.write_text(f"""#!{sys.executable}
import os
from pathlib import Path
import sys

for argument in sys.argv[1:]:
    path = Path(argument)
    if path.name == "package.rs" and path.is_file():
        Path({str(source)!r}).write_bytes(path.read_bytes())
os.execv({rustc!r}, [{rustc!r}, *sys.argv[1:]])
""", encoding="utf-8")
    wrapper.chmod(0o700)
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}):
        yield source


def body(source, function):
    """Read a unique emitted item body for a pinned symbol."""
    matches = list(re.finditer(rf"\bfn\s+{re.escape(function)}\s*\(", source))
    assert len(matches) == 1, function
    first = source.index("{", matches[0].end())
    depth = 0
    for end in range(first, len(source)):
        depth += int(source[end] == "{") - int(source[end] == "}")
        if depth == 0:
            return re.sub(r"\s+", "", source[first + 1:end])
    raise AssertionError(f"Unterminated emitted body for {function}")


def check_native_returns(source, stdio, selected, raw):
    """Match only the reached checked I/O items and their local return channels."""
    for role, arguments in {"stdin":"", "read":"file,dst", "stdout":"", "write_all":"file,src"}.items():
        info = stdio[role]
        assert body(source, SYMBOL + info["implementation"]) == f"{SYMBOL}{info['provider']}({arguments})"

    assert body(source, SYMBOL + raw) == (
        "(unsafe{invoke_syscall(number,[arg0,arg1,arg2,arg3,arg4,arg5])})asi64"
    )
    direct = body(source, "invoke_syscall")
    assert re.fullmatch(
        r"ifmatches!\(number,15\|58\|335\)\{return-38;[^}]*\}unsafe\{raw_syscall\(number,words\)\}",
        direct,
    ), direct
    raw_body = body(source, "raw_syscall")
    assert raw_body.startswith('letmutresult=numberasisize;unsafe{asm!("syscall",inlateout("rax")result,')
    assert raw_body.endswith("options(nostack),);}result")

    abi = {
        "fcntl": (72, ["fd", "cmd", "arg", "0u64", "0u64", "0u64"]),
        "close": (3, ["fd", "0u64", "0u64", "0u64", "0u64", "0u64"]),
        "read": (0, ["fd", "buf.as_mut_ptr()", "count", "0u64", "0u64", "0u64"]),
        "write": (1, ["fd", "buf.as_ptr()", "count", "0u64", "0u64", "0u64"]),
    }
    for role, (number, operands) in abi.items():
        prefix = "assert!(count<=buf.len()asu64);" if role in ("read", "write") else ""
        args = ",".join(f"{word}asusize" for word in [f"{number}u64", *operands])
        assert body(source, SYMBOL + selected[role]) == (
            f"{prefix}core::result::Result::Ok(unsafe{{{SYMBOL}{raw}({args})}})"
        ), role

    for role, descriptor, access in (("stdin", 0, "ReadOnly"), ("stdout", 1, "WriteOnly")):
        acquisition = body(source, SYMBOL + stdio[role]["provider"])
        fcntl = SYMBOL + selected["fcntl"]
        assert f"{fcntl}({descriptor}u32,1030u32,3u64)?;" in acquisition
        assert f"{fcntl}(stream.__llmlang_resource_get()asu32,3u32,0u64)?;" in acquisition
        assert f"::{access},duplicateasisize)" in acquisition
        assert acquisition.endswith("Ok(Ok(stream))")
        assert acquisition.count("?") == 2 and not re.search(r"return(?!Ok\()", acquisition)
        assert "panic!" not in acquisition and "unwrap(" not in acquisition
    assert "assert!(raw<=i32::MAXasisize);" in body(source, "__llmlang_resource_acquire")
    cleanup = stdio["stdin"]["cleanup"]
    assert cleanup == stdio["stdout"]["cleanup"] == stdio["write_all"]["cleanup"]
    assert body(source, SYMBOL + cleanup) == (
        f"if{{owner.__llmlang_resource_release_checked(|fd|{SYMBOL}{selected['close']}(fdasu32))}}"
        ".is_err(){std::process::abort();}"
    )
    assert body(source, "drop") == f"{SYMBOL}{cleanup}(self);"

    writer_pin = stdio["write_all"]["loop_edge"]
    writer = body(source, SYMBOL + writer_pin)
    reader = body(source, SYMBOL + stdio["read"]["provider"])
    for role, item, slice_name in (("read", reader, "dst"), ("write", writer, "src")):
        assert f"letcount={slice_name}.len()asu64;" in item
        assert f"{SYMBOL}{selected[role]}(file.__llmlang_resource_get()asu32,{slice_name},count)?;" in item
        assert item.count("?") == 1 and not re.search(r"return(?!Ok\()", item), role
    assert "ifcount==0{returnOk(Ok(0u64));}" in writer
    assert "ifresult==0i64{returnOk(Err(" in writer and "::WriteZero));}" in writer
    assert writer.endswith("Ok(Ok(resultasu64))")
    assert "Bytes(resultasu64)" in reader

    loop = body(source, SYMBOL + stdio["write_all"]["provider"])
    assert "letmuttransferred=0u64;letlength=src.len()asu64;whiletransferred<length" in loop
    assert f"match{SYMBOL}{writer_pin}(file,&src[transferredasusize..])?" in loop
    assert "ifcount==0||count>length-transferred{returnErr(LlmlangError::InvalidInput);}" in loop
    assert "transferred+=count;" in loop and loop.endswith("Ok(Ok(()))")
    assert loop.count("?") == 1 and loop.count("LlmlangError::") == 1


def check_progress():
    """Replay an independent linear certificate over length, transferred and returned count."""
    # Each row is (a, b, c, bound) for a*length+b*transferred+c*count <= bound.
    premises = ((1, 0, 0, MAXIMUM_WORD), (0, -1, 0, 0), (-1, 1, 0, -1), (0, 0, -1, -1), (-1, 1, 1, 0))
    combinations = {
        "remaining_nonempty": ((2,), (-1, 1, 0, -1)),
        "nonzero_progress": ((3,), (0, 0, -1, -1)),
        "count_at_most_remaining": ((4,), (-1, 1, 1, 0)),
        "updated_prefix_nonnegative": ((1, 3), (0, -1, -1, -1)),
        "updated_prefix_representable": ((0, 4), (0, 1, 1, MAXIMUM_WORD)),
    }
    for terms, goal in combinations.values():
        assert tuple(sum(premises[index][column] for index in terms) for column in range(4)) == goal

    def defensive(remaining, count):
        return count == 0 or count > remaining

    assert not defensive(1, 1) and not defensive(MAXIMUM_WORD, SUCCESS_CAP)
    assert defensive(1, 0) and defensive(1, 2)
    return {"premises":premises, "certificates":combinations}


def checked_source(source_bytes, expected_digest):
    assert sha256(source_bytes).hexdigest() == expected_digest
    return source_bytes.decode("utf-8")


def check(source_bytes, build, stdio, catalog):
    """Derive the conditional absence of the outer error for returning selected calls."""
    approved = json.loads(APPROVED.read_bytes())
    for role, access in (("read", "writable"), ("write", "readable_initialized")):
        rule = approved["transfers"][role]["historical"]["rule"]
        assert rule["assumptions"] == ["native_linux_x86_64", "no_return_interposition"]
        assert rule["entry"]["outcome"] == {
            "kind":"byte_count", "buffer_parameter":"buf", "count_parameter":"count",
            "max_success":SUCCESS_CAP, "buffer_access":access,
        }
    registrations = catalog["syscall_implementations"]
    selected = {role:registrations[role]["implementation_hash"] for role in ("fcntl", "read", "write", "close")}
    assert all(registrations[role]["status"] == "CONDITIONAL" for role in selected)
    raw = approved["descriptor_catalog"]["selected_builtin_implementation"]
    assert approved["descriptor_catalog"]["selected_builtin_version"] == catalog["publications"]["builtin"]["version_hash"]

    inputs = build["build_inputs"]
    expected = stdio["build_inputs"]["3" if inputs["optimize"] else "0"]
    assert inputs == expected
    assert inputs["version_hash"] == stdio["version_hash"] and inputs["imports"] == stdio["imports"]
    assert set(selected.values()) | {raw} <= {entry["impl_hash"] for entry in inputs["bindings"]}

    source = checked_source(source_bytes, inputs["generated_source_sha256"])
    check_native_returns(source, stdio, selected, raw)

    def reject(mutated, build_inputs):
        try:
            check_native_returns(mutated, stdio, build_inputs, raw)
        except AssertionError:
            return
        raise AssertionError("Changed selected native I/O semantics passed the local implication")

    zero_as_success, count = re.subn(
        r"if result == 0i64 \{ return Ok \(Err \(Constant_[0-9a-f]{64} :: WriteZero\)\) ; \}",
        "if result == 0i64 { return Ok(Ok(0u64)); }", source,
    )
    assert count == 1
    wrong_extent, count = re.subn(
        r"let count = src \. len \(\) as u64 ;",
        "let count = src.len() as u64 + 1;", source,
    )
    assert count == 1
    for changed in (zero_as_success, wrong_extent):
        # Rehash a test-only candidate to exercise the independent native shape gate.
        changed_bytes = changed.encode("utf-8")
        test_digest = sha256(changed_bytes).hexdigest()
        assert test_digest != inputs["generated_source_sha256"]
        reject(checked_source(changed_bytes, test_digest), selected)
    stale = dict(selected)
    stale["write"] = selected["read"]
    reject(source, stale)
    return {
        "scope":"returning_selected_stdio_calls",
        "outer_error":"unreachable_under_selected_linux_returning_capabilities",
        "generated_source_sha256":inputs["generated_source_sha256"], "success_cap":SUCCESS_CAP,
        "primitive":raw, "syscall_implementations":selected, "arithmetic":check_progress(),
        "negative_controls":["changed_zero_write_result", "changed_write_count", "stale_write_selection"],
    }
