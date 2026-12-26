"""Verify, restore and run the unified ADR-032 argument dispatch."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from active_linux_io_boundary_e2e import LINUX_IO
from bootstrap_c11_validator_scope_e2e import borrowed_and_call_cases, loop_cases, storage_cases
from bootstrap_decimal_reference import arithmetic as ast_arithmetic, binding, compare, guard, integer, local as ast_local, logical, return_value, write_local
from bootstrap_length_reference import fingerprint
from bootstrap_scalar_lsx_e2e import constant, program, record as frame_record
from bootstrap_scalar_own_validator_e2e import cases as archived_validator_cases
from bootstrap_u149_repin_e2e import run_bound_queries
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness


PACKAGE = "startup_dispatch"
SIGNATURE = "(args: LaunchArgs) -> ExitStatus"
LAUNCHER = "006411aad9003952729bc9d717a10e96c6988a4e37dbd81de493d90fd37dc7c4"
RUN_FRAME = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
VALIDATOR = "8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4"
VALIDATOR_BODY_HASH = "5fea4848435da4f3cf5837036cba40b307235c3ebc97f40a099eded75e6d8676"
RENDERER = "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"
PINNED_RENDERER_CALLER = "71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0"
EMPTY_CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
STDLIB_VERSION = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1"

DISPATCH = r"""{
    match slice::len(args) {
        0 => return 3,
        1 if &args[0][..] == b"\xff" => return 7,
        2 if &args[1][..] == b"" => return 9,
        2 if &args[1][..] == b"" => return 12,
        _ => return 1,
    }
}"""
MODE = r"""{
    let mode: U8 = match slice::len(args) {
        0 => 3,
        1 if &args[0][..] == b"\xff" => 255,
        2 if &args[1][..] == b"" => 9,
        2 if &args[1][..] == b"" => 12,
        _ => return 1,
    };
    return mode as I32;
}"""
CASES = [
    ([], 3), ([b""], 1), ([b"\xff"], 255), ([b"\xc3\xbf"], 1),
    ([b"\xff", b""], 9), ([b"", b"\xff"], 1), ([b"x", b"", b"x"], 1),
]


def operations(source, *, signature=SIGNATURE, arch="x86_64", os_name="linux", rules=()):
    rows = public_function(PACKAGE, "main", signature, source)
    for operation in rows:
        if operation["op"] in ("put_function", "bind"):
            operation.update(arch=arch, os=os_name)
    return [{"op": "put_contract", "id": "plain", "rules": list(rules)}, *rows]


def stored(client, pin):
    tables = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    row = tables["functions"][pin]
    assert tables["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"] == SIGNATURE
    assert pin == digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"],
        "body_hash": row["bodyHash"],
        "provided_contract_hash": row["providedContractHash"],
        "arch": "x86_64",
        "os": "linux",
    })
    return row


def exact_mode_dispatch(package):
    compiler = {row["implHash"]: row for row in json.loads((package / "functions.json").read_text())}
    signatures = {item["functionSignatureHash"]: item["functionSignatureContent"]
                  for item in json.loads((package / "function_signatures.json").read_text())}
    row = compiler[LAUNCHER]
    frame = compiler[RUN_FRAME]
    assert signatures[row["functionSignatureHash"]] == SIGNATURE
    assert signatures[frame["functionSignatureHash"]] == "() -> U8"
    assert frame["providedContractHash"] == EMPTY_CONTRACT and (frame["arch"], frame["os"]) == ("x86_64", "linux")
    calls = re.findall(r'\bcall\s*\(\s*"([0-9a-f]{64})"\s*,\s*"([0-9a-f]{64})"', frame["canonicalBody"])
    assert [pin for pin, _ in calls] == [VALIDATOR, VALIDATOR, RENDERER, RENDERER, VALIDATOR, RENDERER]
    for pin, required in calls:
        assert compiler[pin]["providedContractHash"] == required == EMPTY_CONTRACT
    verify_frame_windows(frame["canonicalBody"])
    source = row["canonicalBody"]
    stdlib = package.parent / "stdlib"
    names = set(re.findall(r"stdlib\s*::\s*io\s*::\s*(\w+)", source))
    assert names == LINUX_IO.keys()
    interfaces = {interface["interfaceHash"]: interface
                  for interface in json.loads((stdlib / "interfaces.json").read_text())}
    functions = {function["implHash"]: function
                 for function in json.loads((stdlib / "functions.json").read_text())}
    for name, pin in LINUX_IO.items():
        function = functions[pin]
        assert (function["arch"], function["os"]) == ("x86_64", "linux")
        binding, = (binding for binding in json.loads((stdlib / "bindings.json").read_text())
                    if binding["implHash"] == pin and interfaces[binding["interfaceHash"]]["name"] == f"stdlib.io.{name}")
        assert binding["versionHash"] == STDLIB_VERSION
        assert interfaces[binding["interfaceHash"]]["publicContractHash"] == function["providedContractHash"]
    print(json.dumps({"historical_linux_io": LINUX_IO, "stdlib_version": STDLIB_VERSION}, sort_keys=True))
    mode = re.search(r"let mode\s*:\s*U8\s*=\s*match\s+slice\s*::\s*len\s*\(args\)\s*\{.*?\}\s*;", source, re.S)[0]
    # Observe the selected mode as an exit status. The stock launcher's
    # subsequent processing and I/O stay outside this dispatch witness.
    cases = [([], 0), ([b"project-call"], 1), ([b"bad"], 1)]
    for length, flag, status in re.findall(r'(\d+) if &\s*args\s*\[0\]\s*\[\.\.\]\s*== b"([^"]+)"\s*=>\s*(\d+)', mode):
        args = [flag.encode(), *([b"\xff"] * (int(length) - 1))]
        cases.extend(((args, int(status)), (args + [b""], 1), ([b"?" + args[0], *args[1:]], 1)))
    assert len(cases) == 36, cases
    start, stop = source.index("let full_lowerer ="), source.index("let mut input")
    preflight = source[start:stop]
    exact_pins = [value.encode() for value in re.findall(r'b"([0-9a-f]{64})"', preflight)]
    assert len(exact_pins) == 5
    arguments = [b"project-launcher-projector", *exact_pins]
    cases.append((arguments, 11))
    for offset in range(1, len(arguments)):
        modified = arguments.copy()
        modified[offset] = b"f" * 64
        cases.append((modified, 11 if offset == 1 else 1))
    cases.append(([b"project-validator-projector", *exact_pins], 10))
    return "{ " + mode + " " + preflight + " return mode as I32; }", cases, source


def check_file_resource_dependencies(launcher):
    stdlib = launcher.parent / "stdlib"
    syscalls = launcher.parent / "syscalls"
    if not (syscalls / "contract_rules.json").exists():
        raise AssertionError("stock frame evidence requires the exact adjacent syscalls package")
    functions = {row["implHash"]: row for row in json.loads((stdlib / "functions.json").read_text())}
    rules = json.loads((syscalls / "contract_rules.json").read_text())
    boundaries = {rule["predicate"]["syscallBoundary"]["entry"]["recorded"]["syscall"]:
                  (rule["contractHash"], rule["predicate"]["syscallBoundary"])
                  for rule in rules if "recorded" in rule["predicate"].get("syscallBoundary", {}).get("entry", {})}
    fcntl_hash, fcntl = boundaries["fcntl"]
    close_hash, close = boundaries["close"]
    assert fcntl_hash == "afe38c12c55ab7b2e28a13d8dff242329c55aa5295c4d2c31704a9660c4a483a"
    assert close_hash == "83e947b82534fa4e8700e0efc081f956d5aee0d3d39795dc4da274a0d5a165e3"
    assert fcntl["implementationHash"] == "c930fee5b24eff685fac413254799c9a87339c1d349b5158a92ec136194830ed"
    assert close["implementationHash"] == "f110cded299a0c02ce07b3155baa9b8967a466786208f8aa0d16841fbf6b1fdd"
    fcntl_row = fcntl["entry"]["recorded"]
    close_row = close["entry"]["recorded"]
    assert (fcntl_row["number"], close_row["number"]) == (72, 3)
    assert "control_descriptor" in fcntl_row["effects"] and "may_close_descriptor" in close_row["effects"]
    assert close_row["outcome"] == {"kind": "value_range", "minSuccess": "0", "maxSuccess": "0",
                                    "meaning": "status", "canFail": True}
    commands = {name: value for group in fcntl_row["outcome"]["groups"]
                for name, value in group["commands"].items()}
    assert commands["F_DUPFD_CLOEXEC"] == 1030 and commands["F_GETFL"] == 3

    for name, fd in (("stdin", 0), ("stdout", 1)):
        source = "".join(functions[LINUX_IO[name]]["canonicalBody"].split())
        assert f"syscalls::fcntl({fd}u32,1030u32,3u64)" in source
        assert "syscalls::fcntl(resource::get(&stream)asU32,3u32,0u64)" in source
        assert source.index("resource::acquire(") < source.index("letflags=") < source.index("Ok(stream)}")
        assert "ifflags<0i64" in source and "letmode=flags&3i64" in source
        assert f"flags&0x200000i64!=0i64||(mode!={fd}i64&&mode!=2i64)" in source
    cleanup = functions["c5a8150dd3cedc57b118bd05ccf800ddfbe32a73f5aff0b76f18ae68eb35d7ac"]["canonicalBody"]
    assert "".join(cleanup.split()) == "{let_=resource::release(self,|fd|unsafe{syscalls::close(fd)});}"
    print("Exact historical File path uses F_DUPFD_CLOEXEC, F_GETFL and close")


def check_stock_frame_receive(server, work, launcher):
    check_file_resource_dependencies(launcher)
    compiler = {row["implHash"]: row for row in json.loads((launcher / "functions.json").read_text())}
    row = compiler[RUN_FRAME]
    original = row["canonicalBody"]
    source = re.sub(r"\bUsize\b", "USize", original)
    assert source != original and row["providedContractHash"] == EMPTY_CONTRACT
    cases = [
        ("exact", source, "exact stdlib version pin"),
        ("old-spelling", original, "exact owned file, bounded buffer and shared prefix"),
        ("wrong-capacity", source.replace("let limit: USize = 1285", "let limit: USize = 1286"),
         "exact owned file, bounded buffer and shared prefix"),
        ("wrong-prefix", re.sub(r"buffer\s*\[\s*\.\.\s*used\s*\]", "buffer[..limit]", source),
         "exact owned file, bounded buffer and shared prefix"),
        ("shared-input", re.sub(r"&\s*mut input", "&input", source),
         "preserve exclusive bounds, progress and outcome order"),
        ("wrong-advance", source.replace("used += count", "used += 1 + count"),
         "preserve exclusive bounds, progress and outcome order"),
        ("retry-becomes-break", source.replace("Interrupted) => continue", "Interrupted) => break"),
         "preserve exclusive bounds, progress and outcome order"),
        ("short-header", source.replace("used < 5", "used < 4"),
         "preserve the ordered header and both bounded record windows"),
        ("wrong-window", source.replace("used - split < 9", "used - split < 8"),
         "preserve the ordered header and both bounded record windows"),
        ("write-wrong-result", source.replace("Ok (()) => 0", "Ok (()) => 2"),
         "preserve its exclusive file and both exit outcomes"),
        ("write-shared-file", re.sub(r"&\s*mut stdout", "&stdout", source),
         "preserve its exclusive file and both exit outcomes"),
    ]
    for backend in ("file", "sqlite"):
        with session(server, work / backend, backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            workspace = create(client, "bootstrap_rust_compiller")
            for name, text, boundary in cases:
                assert name == "exact" or text != source, name
                error = apply(client, workspace, name, [
                    {"op": "put_contract", "id": "plain", "rules": []},
                    {"op": "put_function", "id": "run_frame", "signature": "() -> U8",
                     "canonical_body": text, "provided_contract": {"local": "plain"},
                     "arch": "x86_64", "os": "linux"},
                ], succeeds=False)
                assert boundary in error["message"], (name, error)
            current = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
            assert current["revision"] == workspace["revision"] and not current["exports"]
    print(f"Exact stock receive {RUN_FRAME}: {len(cases)} authoring conditions per cold backend")


def check_frame_scalar_dependencies(server, work, launcher):
    rows = {row["implHash"]: row for row in json.loads((launcher / "functions.json").read_text())}
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in json.loads((launcher / "function_signatures.json").read_text())}

    def number(value):
        return integer(value, "i32")

    def checked(operator, left, right):
        return {"kind": "checked_arithmetic", "operator": operator, "left": left, "right": right}

    index, limit = binding(0), binding(1)
    failed = return_value(number(-1))
    expectations = {
        "bounded_capacity": (
            "5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90",
            fingerprint(["i32", "i32"], "i32", guard(compare("less", limit, index), return_value(number(0))),
                        return_value(number(1))),
        ),
        "stride_offset": (
            "40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139",
            fingerprint(["i32"], "i32", guard(compare("less", index, number(0)), failed),
                        guard(compare("less", number(255), index), failed),
                        return_value(checked("add", number(4), checked("multiply", index, number(5))))),
        ),
    }
    name = "frame_scalar_prerequisites"
    with session(server, work / "author") as client:
        workspace = create(client, name)
        changes = [{"op": "put_contract", "id": "plain", "rules": []}]
        for leaf, (pin, _) in expectations.items():
            row = rows[pin]
            assert row["providedContractHash"] == EMPTY_CONTRACT and not row["arch"] and not row["os"]
            changes.extend(public_function(name, leaf, signatures[row["functionSignatureHash"]], row["canonicalBody"]))
        staged = apply(client, workspace, "frame-scalar-prerequisites", changes)
        verify(client, staged)
        package = publish(client, staged)
        table_rows = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]["functions"]
        for leaf, (_, expected) in expectations.items():
            row = table_rows[staged["identities"][leaf]]
            assert row["canonicalTextVersion"] == 1 and row["bodyHash"] == expected, (leaf, row, expected)
            assert row["providedContractHash"] == EMPTY_CONTRACT
        offset_row = rows[expectations["stride_offset"][0]]
        changed = offset_row["canonicalBody"].replace("* 5_i32", "* 6_i32")
        assert changed != offset_row["canonicalBody"]
        changed_workspace = create(client, "changed_frame_stride")
        changed_staged = apply(client, changed_workspace, "changed-stride", [
            changes[0],
            *public_function("changed_frame_stride", "stride_offset",
                             signatures[offset_row["functionSignatureHash"]], changed),
        ])
        changed_graph = client.call("inspect_spg", {"workspace_id": changed_workspace["workspace_id"],
                                                   "mode": "raw"})["tables"]["functions"]
        assert changed_graph[changed_staged["identities"]["stride_offset"]]["bodyHash"] != expectations["stride_offset"][1]
        build = {"package_name": name, "target": "linux-x86_64"}
        receipts = {level: client.call("build_package", {**build, "optimize": bool(level)})["build_inputs"]
                    for level in (0, 3)}

    for backend in ("file", "sqlite"):
        restored = clean_git_package(work / backend, package)
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            assert client.call("import_package", {"path": str(restored)})["version_hash"] == package["version_hash"]
            for level, receipt in receipts.items():
                artifact = client.call("build_package", {**build, "optimize": bool(level),
                                                         "expected_build_inputs": receipt})
                capacity, stride = (artifact["exports"][f"{name}.{leaf}"] for leaf in expectations)
                run_native_witness(work, artifact, level, f"{backend}_frame_scalars", f"""
fn main() {{
    for length in [i32::MIN, -1, 0, 9, 1284, 1285, i32::MAX] {{
        for capacity in [i32::MIN, 0, 9, 1284, i32::MAX] {{
            assert_eq!(llmlang_native::{capacity}(length, capacity).unwrap(), i32::from(length <= capacity));
        }}
    }}
    for index in [i32::MIN, -1, 256, i32::MAX].into_iter().chain(0..=255) {{
        let expected = if (0..=255).contains(&index) {{ 4 + 5 * index }} else {{ -1 }};
        assert_eq!(llmlang_native::{stride}(index).unwrap(), expected);
    }}
}}
""")
    print(f"Exact frame scalar prerequisites {package['version_hash']}: {expectations}; 295 cases per build")


def layout_identity(stride, read):
    def number(value):
        return integer(value, "i32")

    def call(pin, signature, *args):
        return dict(kind="direct_call", reference=dict(impl_hash=pin, required_contract_hash=EMPTY_CONTRACT),
                    signature=signature, arguments=list(args))

    def load(offset):
        return call(read, dict(parameters=["Sequence<U8>", "i32"], argument_roles=["shared", "value"],
                               result="i32"), binding(0), binding(offset))

    def add(a, b):
        return ast_arithmetic("add", a, b)

    failed = return_value(number(0))
    join = 1 << 31
    captured = dict(kind="match",
                    scrutinee=call(stride, dict(checked_scalar=dict(parameters=["i32"], result="i32")), binding(2)),
                    arms=[
                        dict(pattern=dict(kind="ok", payload=binding(4)),
                             statements=[dict(kind="temp_let", id=join, ty="i32", initializer=binding(4))]),
                        dict(pattern=dict(kind="err", payload=dict(kind="wildcard")), statements=[failed]),
                    ])
    loop = dict(kind="while", condition=compare("less", binding(2), binding(1)),
                measure=dict(counter=2, bound=binding(1), direction="increment_to_bound"),
                body=[
                    captured, ast_local(5, "i32", binding(join)),
                    guard(logical("logical_or", compare("less", binding(5), number(0)),
                                  compare("greater", binding(5), number(1279))), failed),
                    ast_local(6, "i32", add(binding(5), number(4))),
                    guard(compare("less", load(6), number(0)), failed),
                    write_local(3, add(binding(6), number(1))),
                    write_local(2, add(binding(2), number(1))),
                ])
    return fingerprint(
        ["Sequence<U8>", "i32"], "i32",
        guard(logical("logical_or", compare("less", binding(1), number(1)),
                      compare("greater", binding(1), number(256))), failed),
        ast_local(2, "i32", number(0)), ast_local(3, "i32", number(4)), loop,
        guard(compare("greater_or_equal", load(3), number(0)), failed), return_value(number(1)),
    )


def check_validator_frame_bounds(source):
    """Check the stock window and loop bounds using the three admitted helper bodies."""
    compact = "".join(source.split())
    clauses = (
        "iflength>2_147_483_647{returnfalse;}", "letsize=lengthasI32;",
        "9_i32,size),", "size,1284_i32),", "(Ok(1),Ok(1))=>(),_=>returnfalse",
        "letcount=(length-4)/5;", "input,countasI32)!=1{returnfalse;}",
        "whileindex<count{", "indexasI32)", "input,offsetasI32)",
        "input[offset+1]", "input[offset+2]", "input[offset+3]", "input[offset+4]",
        "first<index{kinds[first]}", "second<index{kinds[second]}",
        "kinds[count-1]",
    )
    positions = [compact.index(clause) for clause in clauses]
    assert positions == sorted(positions)
    arithmetic = """
(declare-const length Int)
(declare-const index Int)
(declare-const first Int)
(declare-const second Int)
(define-fun count () Int (div (- length 4) 5))
(define-fun offset () Int (+ 4 (* 5 index)))
(define-fun framed () Bool (and (<= 9 length 1284) (= length (+ 4 (* 5 count)))))
(define-fun in-loop () Bool (and (<= 0 index) (< index count)))
"""
    cases = (
        ("header-after-two-capacity-successes", "(<= 9 length 1284)",
         "(and (< 3 length) (<= 0 length 2147483647) (<= 1 count 256))", "unsat"),
        ("four-operand-bytes-after-layout-success", "(and framed in-loop)",
         "(and (<= 0 offset (+ offset 4)) (< (+ offset 4) length) (<= offset 2147483647))", "unsat"),
        ("last-kind-after-layout-success", "framed", "(<= 0 (- count 1) 255)", "unsat"),
        ("prior-kind-lookups", "(and framed in-loop (<= 0 first) (<= 0 second))",
         "(and (=> (< first index) (<= 0 first 255)) (=> (< second index) (<= 0 second 255)))", "unsat"),
        ("capacity-does-not-imply-exact-layout", "(= length 10)",
         "(= length (+ 4 (* 5 count)))", "sat"),
        ("stride-count-guard-required", "(and (= count 257) (= index 256))",
         "(<= index 255)", "sat"),
    )
    print(run_bound_queries([(name, f"{arithmetic}\n(assert {premise})\n(assert (not {goal}))", outcome)
                             for name, premise, goal, outcome in cases]))


def check_renderer_guarded_callers(rows):
    """Bind the conditional frame premise to the exact four renderer call sites."""
    def call(pin, operands):
        return f'call("{pin}","{EMPTY_CONTRACT}",{operands})'

    def validate(frame, arity):
        return "!" + call(VALIDATOR, f"{frame},{arity}")

    def render(frame, helper, arity):
        return call(RENDERER, f"{frame},{helper},{arity}")

    def body(pin):
        return re.sub(r"\s+", "", rows[pin]["canonicalBody"])

    call_edges = re.compile(r'\bcall\("([0-9a-f]{64})","([0-9a-f]{64})",(\w+)')
    launcher = body(RUN_FRAME)
    assert call_edges.findall(launcher) == [(pin, EMPTY_CONTRACT, view) for pin, view in (
        (VALIDATOR, "helper_body"), (VALIDATOR, "caller_body"),
        (RENDERER, "helper_body"), (RENDERER, "caller_body"),
        (VALIDATOR, "bytes"), (RENDERER, "bytes"),
    )]
    helper_check = validate("helper_body", "no_callee")
    caller_check = validate("caller_body", "callee_arity")
    assert "letno_callee=255_u8;" in launcher
    assert "letcallee_arity=helper_body[3];if" + helper_check + "||" + caller_check + "{return1;}" + (
        "letmutmodule=" + render("helper_body", "true", "no_callee")
        + ";letcaller=" + render("caller_body", "false", "callee_arity") + ";"
    ) in launcher, "helper or caller body has a changed validation/rendering edge"
    assert "}else{if" + validate("bytes", "no_callee") + "{return1;}" + (
        render("bytes", "false", "no_callee") + "};"
    ) in launcher, "single-frame path has a changed validation/rendering edge"

    detached = body(PINNED_RENDERER_CALLER)
    assert call_edges.findall(detached) == [
        (VALIDATOR, EMPTY_CONTRACT, "frame"), (RENDERER, EMPTY_CONTRACT, "frame"),
    ]
    assert detached.startswith(
        "{letno_callee=255_u8;if" + validate("frame", "no_callee")
        + '{returnstdlib::to_vec(b"");}letsource='
        + render("frame", "false", "no_callee") + ";"
    ), "detached renderer rewrite has a changed validation/rendering edge"


def check_renderer_call_bounds(rows):
    """Separate caller-established frame safety from the renderer's empty contract."""
    validator = "".join(rows[VALIDATOR]["canonicalBody"].split())
    renderer = "".join(rows[RENDERER]["canonicalBody"].split())
    assert "letcapacity=first*256+second;ifcapacity==0||capacity>1285{returnfalse;}" in validator
    assert "hex[length/256]" in renderer and "(firstasUsize)*256+(secondasUsize)" in renderer
    assert "input[2]" in renderer and "input[3]" in renderer
    assert "whilebyte_offset<=4{letbyte=input[offset+byte_offset]" in renderer
    assert "letmutoffset:Usize=4;letmutindex:Usize=0;" in renderer
    assert "whileoffset<length{" in renderer and "letlast=index-1;" in renderer
    assert "offset+=5;index+=1;" in renderer
    assert "input[3]>2" in validator and "b'p'iffirst<(arityasUsize)&&unary_padding" in validator
    assert "letparameter=[b'p',b'0'+first]" in renderer
    assert rows[RENDERER]["providedContractHash"] == EMPTY_CONTRACT

    check_renderer_guarded_callers(rows)
    for pin, before, after in (
        (RUN_FRAME, "|| ! call", "&& ! call"),
        (RUN_FRAME, "caller_body , false , callee_arity", "caller_body , false , no_callee"),
        (PINNED_RENDERER_CALLER, "frame, false, no_callee", "frame, true, no_callee"),
    ):
        source = rows[pin]["canonicalBody"]
        altered = source.replace(before, after, 1)
        assert altered != source, before
        changed = {**rows, pin: {**rows[pin], "canonicalBody": altered}}
        try:
            check_renderer_guarded_callers(changed)
        except AssertionError:
            pass
        else:
            raise AssertionError(f"accepted changed renderer edge in {pin}: {after}")
    # This frame is long enough but its wide allocation has capacity 4096.
    # It reaches the renderer's high hex digit if validation is bypassed.
    invalid = b"LSW\x00A\x10\x00\x00\x00c\x00\x00\x00\x00"
    assert len(invalid) == 14
    high_digit = int.from_bytes(invalid[5:7], "big") // 256
    assert high_digit == 16
    prelude = """
(declare-const count Int)
(declare-const index Int)
(declare-const cursor Int)
(declare-const slot Int)
(declare-const first Int)
(declare-const second Int)
(declare-const arity Int)
(define-fun length () Int (+ 4 (* 5 count)))
(define-fun offset () Int (+ 4 (* 5 index)))
(define-fun capacity () Int (+ (* 256 first) second))
(define-fun invariant () Bool
  (and (<= 1 count 256) (<= 0 index count) (= cursor offset)))
"""
    cases = (
        ("renderer-header-after-validator", "(<= 1 count 256)", "(< 3 length)", "unsat"),
        ("renderer-record-and-constant-after-validator",
         "(and (<= 1 count 256) (<= 0 index) (< index count) (<= 1 slot 4))",
         "(and (<= 4 offset) (< (+ offset slot) length) (<= (+ offset 5) length))", "unsat"),
        ("renderer-stride-initializes", "(and (<= 1 count 256) (= index 0) (= cursor 4))",
         "invariant", "unsat"),
        ("renderer-stride-preserves-cursor-and-index", "(and invariant (< cursor length))",
         "(and (= (+ cursor 5) (+ 4 (* 5 (+ index 1)))) (<= 1 (+ index 1) count) "
         "(< (- length (+ cursor 5)) (- length cursor)) (<= 0 (+ cursor 5) 1284))", "unsat"),
        ("renderer-final-digits-after-loop", "(and invariant (>= cursor length))",
         "(and (= index count) (<= 0 (- index 1) 255) (<= 0 (div (- index 1) 16) 15) "
         "(<= 0 (mod (- index 1) 16) 15))", "unsat"),
        ("renderer-unit-stride-breaks-correspondence", "(and invariant (< cursor length))",
         "(= (+ cursor 1) (+ 4 (* 5 (+ index 1))))", "sat"),
        ("renderer-digits-after-wide-capacity-guard", "(<= 1 capacity 1285)",
         "(<= 0 (div capacity 256) 15)", "unsat"),
        ("renderer-narrow-capacity-digits", "(<= 0 first 255)",
         "(<= 0 (div (+ first 1) 256) 15)", "unsat"),
        ("renderer-parameter-byte-after-arity-check", "(and (<= 0 first) (<= 0 arity 2) (< first arity))",
         "(<= 48 (+ 48 first) 49)", "unsat"),
        ("renderer-parameter-byte-without-arity-check", "(= first 255)",
         "(<= (+ 48 first) 255)", "sat"),
        ("renderer-digits-without-wide-capacity-guard", "(and (= first 16) (= second 0))",
         "(<= 0 (div capacity 256) 15)", "sat"),
        ("direct-empty-renderer-input", "(= count 0)", "(<= 0 (- count 1) 255)", "sat"),
    )
    print(run_bound_queries([(name, f"{prelude}\n(assert {premise})\n(assert (not {claim}))", outcome)
                             for name, premise, claim, outcome in cases]))


def check_validator_state_bounds(source):
    """Check array indices and block transitions under successful frame layout."""
    assert sha256(source.encode()).hexdigest() == (
        "ddbc14e4b513295cb68d9ab6af9e8b0b430093f38f734a3cefc27775cf2a15f6"
    ), "review the block model against the changed stock validator"
    compact = "".join(source.split())
    clauses = (
        "letmutkinds=[0_u8;256];letmutmutable=[false;256];",
        "letmutblock_start:Usize=0;letmutblock_end:Usize=0;",
        "letmutindex:Usize=0;whileindex<count{",
        "letends_block=block_end==index+1;",
        "&&second>index+1&&second<count=>{block_start=index+1;block_end=second;",
        "mutable[index]=true;",
        "&&mutable[first]&&trailing_zero=>0",
        "&&first>index+2&&first<count=>{block_start=index+1;block_end=first;",
        "&&third<index&&kinds[third]==b'i'",
        "&&third<index&&kinds[third]==b'i'",
        "&&third<index&&kinds[third]==b'u'",
        "&&third<index&&kinds[third]==b'i'",
        "ifends_block{whileblock_start<index{kinds[block_start]=0;block_start+=1;}"
        "block_end=0;closer=0;}kinds[index]=kind;index+=1;",
    )
    # Scan forward so identical guarded reads must occur at distinct sites.
    pos = 0
    for clause in clauses:
        pos = compact.index(clause, pos) + len(clause)
    assert "input[offset+1]asUsize" in compact
    assert "input[offset+2]asUsize" in compact
    assert "input[offset+3]asUsize" in compact
    arithmetic = """
(declare-const count Int)
(declare-const index Int)
(declare-const start Int)
(declare-const end Int)
(declare-const cursor Int)
(declare-const first Int)
(declare-const second Int)
(declare-const third Int)
(define-fun byte ((i Int)) Bool (<= 0 i 255))
(define-fun state ((i Int) (s Int) (e Int)) Bool
  (and (<= 0 s i count)
       (or (= e 0) (and (< s e) (< i e count)))))
(define-fun current () Bool (and (<= 1 count 256) (state index start end) (< index count)))
(define-fun next () Int (+ index 1))
(define-fun closes () Bool (= end next))
"""
    cases = (
        ("validator-block-initialization", "(<= 1 count 256)", "(state 0 0 0)", "unsat"),
        ("validator-current-record-writes", "current", "(byte index)", "unsat"),
        ("validator-mutable-read", "(byte first)", "(<= 0 first 255)", "unsat"),
        ("validator-prior-kind-reads", "(and current (<= 0 first) (<= 0 second) (<= 0 third))",
         "(and (=> (< first index) (byte first)) (=> (< second index) (byte second)) "
         "(=> (< third index) (byte third)))", "unsat"),
        ("validator-branch-open", "(and current (= end 0) (< next second count))",
         "(state next next second)", "unsat"),
        ("validator-loop-open", "(and current (= end 0) (< (+ index 2) first count))",
         "(state next next first)", "unsat"),
        ("validator-ordinary-step", "(and current (not closes))",
         "(state next start end)", "unsat"),
        ("validator-clear-initialization", "(and current closes)",
         "(<= 0 start index)", "unsat"),
        ("validator-clear-step", "(and current closes (<= start cursor) (< cursor index))",
         "(and (byte cursor) (<= start (+ cursor 1) index) (< (- index (+ cursor 1)) (- index cursor)))",
         "unsat"),
        ("validator-clear-finish", "(and current closes (<= start cursor index) (>= cursor index))",
         "(and (= cursor index) (state next cursor 0))", "unsat"),
        ("validator-outer-progress", "current",
         "(and (<= 0 (- count next)) (< (- count next) (- count index)))", "unsat"),
        ("validator-open-needs-strict-record-bound", "(and current (= end 0) (< next second) (= second count))",
         "(state next next second)", "sat"),
        ("validator-close-needs-reset", "(and current closes)", "(state next start end)", "sat"),
        ("validator-clear-needs-progress", "(and current closes (<= start cursor) (< cursor index))",
         "(< (- index cursor) (- index cursor))", "sat"),
        ("validator-current-index-needs-loop-guard", "(and (= count 256) (state index start end) (= index count))",
         "(byte index)", "sat"),
    )
    print(run_bound_queries([(name, f"{arithmetic}\n(assert {premise})\n(assert (not {claim}))", outcome)
                             for name, premise, claim, outcome in cases]))


def capacity_match_witness(source, implementation, contract, symbol):
    """Run the stock tuple branch with restored providers and a scripted trace."""
    matched = re.search(r"\bmatch\s*\(\s*call\(.*?\)\s*\{[^{}]*\}", source, re.S)
    assert matched is not None
    branch = matched[0]
    operands = re.compile(
        rf'\bcall\("{implementation}",\s*"{contract}",\s*(\w+),\s*(\w+)\)'
    )
    assert operands.findall(branch) == [("9_i32", "size"), ("size", "1284_i32")], branch
    branch = operands.sub(r"checked(\1, \2)", branch)
    assert re.sub(r"\s+", "", branch) == (
        "match(checked(9_i32,size),checked(size,1284_i32),)"
        "{(Ok(1),Ok(1))=>(),_=>returnfalse,}"
    ), branch
    return f"""
fn stock_capacity(size: i32, mut checked: impl FnMut(i32, i32) -> Result<i32, ()>) -> bool {{
    {branch}
    true
}}

fn check_stock_capacity() {{
    for size in [i32::MIN, -1, i32::MAX].into_iter().chain(0..=1285) {{
        let allowed = stock_capacity(size, |left, right| {{
            llmlang_native::{symbol}(left, right).map_err(|_| ())
        }});
        assert_eq!(allowed, (9..=1284).contains(&size));
    }}

    let results = [Ok(1), Ok(0), Ok(-1), Err(())];
    for size in [i32::MIN, 0, 8, 9, 1284, 1285, i32::MAX] {{
        let expected = [(9, size), (size, 1284)];
        for first in results {{
            for second in results {{
                let mut trace = Vec::new();
                let mut replies = [first, second].into_iter();
                let allowed = stock_capacity(size, |left, right| {{
                    trace.push((left, right));
                    replies.next().unwrap()
                }});
                assert_eq!(trace, expected);
                assert_eq!(allowed, first == Ok(1) && second == Ok(1));
            }}
        }}
    }}

    let mut short_trace = Vec::new();
    let mut first_fails = |left, right| {{
        short_trace.push((left, right));
        Err::<i32, ()>(())
    }};
    assert!(!(first_fails(9, 42) == Ok(1) && first_fails(42, 1284) == Ok(1)));
    assert_eq!(short_trace, [(9, 42)]);
    assert_ne!(short_trace, [(9, 42), (42, 1284)]);

    let mut reversed_trace = Vec::new();
    let mut record = |left, right| {{
        reversed_trace.push((left, right));
        Ok::<i32, ()>(1)
    }};
    assert!(matches!((record(42, 1284), record(9, 42)), (Ok(1), Ok(1))));
    assert_ne!(reversed_trace, [(9, 42), (42, 1284)]);
}}
"""


def check_validator_provider_facts(facts, call_sites, providers, archived_providers):
    """Compare the typed provider facts to the archived named leaves and frame format."""
    bodies = {role: "".join(row["canonicalBody"].split()) for role, row in archived_providers.items()}
    pins = dict(call_sites)
    assert bodies["capacity"] == "{ifcapacity<length{return0_i32;}return1_i32;}"
    stride = re.fullmatch(
        r"{ifindex<(-?\d+)_i32{return(-?\d+)_i32;}if(\d+)_i32<index{return\2_i32;}"
        r"return(\d+)_i32\+index\*(\d+)_i32;}", bodies["stride"],
    )
    assert stride is not None, bodies["stride"]
    low, rejected, high, base, width = map(int, stride.groups())
    products = [index * width for index in range(low, high + 1)]
    offsets = [base + product for product in products]
    assert offsets == list(range(4, 1284, 5))
    assert bodies["read"] == (
        "{ifoffset<0_i32{return-1_i32;}letindex=offsetasUsize;"
        "ifindex>=slice::len(input){return-1_i32;}returninput[index]asI32;}"
    )
    assert "ifcount<1_i32||count>256_i32{return0_i32;}" in bodies["layout"]
    layout_reads = re.findall(
        rf'call\("{archived_providers["read"]["implHash"]}","{EMPTY_CONTRACT}",input,(\w+)\)',
        bodies["layout"],
    )
    assert layout_reads == ["last", "end"]
    sizes = [offset + width for offset in offsets]
    expected = {
        "capacity": {
            "lower_argument": 0, "upper_argument": 1, "relation": "lower_less_or_equal_upper",
            "accepted_result": 1, "rejected_result": 0, "arithmetic_can_fail": False,
        },
        "stride": {
            "index_argument": 0, "index_min": low, "index_max": high, "base": base, "stride": width,
            "product_min": min(products), "product_max": max(products), "result_min": min(offsets),
            "result_max": max(offsets), "rejected_result": rejected, "arithmetic_can_fail": False,
        },
        "read": {
            "input_binding": 0, "offset_binding": 1, "converted_index_binding": 2,
            "index_type": "USize", "minimum_converted_index": 0, "maximum_converted_index": 2**31 - 1,
            "valid_index_condition": "0 <= offset && offset < length(input)",
            "invalid_result": -1, "valid_result_source": "input[converted_index] widened from U8 to I32",
            "minimum_valid_result": 0, "maximum_valid_result": 2**8 - 1,
            "invalid_input_reads": 0, "valid_input_reads": 1, "input_writes": 0,
        },
        "layout": {
            "status": "CONDITIONAL", "count_min": 1, "count_max": len(sizes),
            "header_bytes": base, "record_bytes": width, "record_offset_min": min(offsets),
            "record_offset_max": max(offsets), "input_length_min": min(sizes),
            "input_length_max": max(sizes), "success_implies_exact_length": True,
            "premises": [
                {"implementation_hash": pins["stride"], "required_contract_hash": EMPTY_CONTRACT,
                 "semantics": "for index in [0, 255], any successful stride returns 4 + 5*index"},
                {"implementation_hash": pins["read"], "required_contract_hash": EMPTY_CONTRACT,
                 "semantics": "on normal return the signed reader yields a nonnegative result exactly "
                              "at in-range offsets and preserves the shared input"},
            ],
        },
    }
    pins["capacity"] = pins["capacity_minimum"]
    assert pins["capacity_maximum"] == pins["capacity"], call_sites
    assert set(facts) == expected.keys() | {"scope", "layout_premises_supported"}, facts
    assert facts["scope"] == "CANONICAL_AST" and facts["layout_premises_supported"] is True, facts
    for role, values in expected.items():
        assert facts[role] == {"body_hash": providers[pins[role]]["bodyHash"], **values}, (role, facts[role])


def check_validator_memory_accesses(archived_source, report):
    """Recount indexed accesses from named source independently of the typed AST walker."""
    indices = {
        ("input", str(slot)): {"header": slot} for slot in range(4)
    } | {
        ("input", f"offset+{slot}"): {"operand": slot} for slot in range(1, 5)
    } | {
        ("kinds", "first"): "operand_byte",
        ("kinds", "second"): "operand_byte",
        ("kinds", "third"): "operand_byte",
        ("mutable", "first"): "operand_byte",
        ("mutable", "index"): "record",
        ("kinds", "index"): "record",
        ("kinds", "block_start"): "clear_cursor",
        ("kinds", "count-1"): "last_record",
    }
    expected = []
    for array, index, assigned in re.findall(
        r"\b(input|kinds|mutable)\s*\[([^\]]+)\](\s*=(?!=))?", archived_source,
    ):
        expected.append({
            "kind": "write" if assigned else "read",
            "extent": "input" if array == "input" else {"array": 256},
            "index": indices[array, "".join(index.split())],
        })
    assert report["status"] == "CHECKED_UNDER_EXPLICIT_PREMISES", report
    assert report["body_hash"] == VALIDATOR_BODY_HASH and report["array_extent"] == 256, report
    assert report["premises"] == {
        "capacity_success": {"minimum_input_length": 9, "maximum_input_length": 1284},
        "layout_success": {
            "minimum_record_count": 1, "maximum_record_count": 256,
            "header_length": 4, "record_width": 5,
            "input_length": "header_length + record_width * record_count",
        },
        "record_loop": "0 <= record < record_count",
        "checked_stride_success": "offset = header_length + record_width * record",
        "clear_loop": "0 <= clear_cursor < record",
        "unsigned_byte": {"minimum": 0, "maximum": 255},
    }, report
    assert report["premise_sources"] == {
        "capacity_success": {
            "call_sites": ["capacity_minimum", "capacity_maximum"], "requires_provider_conformance": True,
        },
        "layout_success": {"call_sites": ["layout"], "requires_provider_conformance": True},
        "checked_stride_success": {"call_sites": ["stride"], "requires_provider_conformance": True},
        "record_loop": {"body_hash": VALIDATOR_BODY_HASH, "requires_path_proof": True},
        "clear_loop": {"body_hash": VALIDATOR_BODY_HASH, "requires_path_proof": True},
        "unsigned_byte": {"type": "u8", "minimum": 0, "maximum": 255},
    }, report
    accesses = report["accesses"]
    paths = [access["path"] for access in accesses]
    assert report["site_count"] == len(expected) == len(accesses) == len(set(paths)) == 26, accesses
    assert all(path.startswith("/body/statements/") for path in paths), paths
    assert Counter(json.dumps(access, sort_keys=True) for access in expected) == Counter(
        json.dumps({key: value for key, value in access.items() if key != "path"}, sort_keys=True)
        for access in accesses
    ), accesses
    checks = {check["path"]: check for check in report["checks"]}
    assert len(report["checks"]) == len(checks) == len(accesses) and checks.keys() == set(paths), report
    classes = Counter()
    for access in accesses:
        index = access["index"]
        if isinstance(index, dict):
            (category, offset), = index.items()
            if category == "header":
                minimum, maximum, slack = offset, offset, 9 - offset
            else:
                positions = [(4 + 5 * count, 4 + 5 * record + offset)
                             for count in range(1, 257) for record in range(count)]
                minimum = min(position for _, position in positions)
                maximum = max(position for _, position in positions)
                slack = min(length - position for length, position in positions)
        else:
            category = index
            minimum, maximum = 0, 254 if category == "clear_cursor" else 255
            slack = 256 - maximum
        classes[category] += 1
        assert 0 <= minimum <= maximum and slack > 0
        assert checks[access["path"]] == {
            "path": access["path"], "kind": access["kind"], "class": category,
            "minimum_index": minimum, "maximum_index": maximum,
            "minimum_extent_minus_index": slack,
        }, (access, checks[access["path"]])
    assert report["class_counts"] == dict(classes), report
    check_validator_memory_paths(archived_source, accesses, report["path_facts"])


def check_validator_memory_paths(source, accesses, facts):
    """Check that named guards and reported paths dominate the same access groups."""
    compact = "".join(source.split())
    guards = (
        "iflength>2_147_483_647{returnfalse;}", "(Ok(1),Ok(1))=>(),_=>returnfalse",
        "input,countasI32)!=1{returnfalse;}", "whileindex<count{",
        "Ok(value)ifvalue>=0=>valueasUsize,_=>returnfalse",
        "ifselected<0{returnfalse;}", "ifends_block{whileblock_start<index{",
        "kinds[count-1]==b'i'",
    )
    source_order = [compact.index(guard) for guard in guards]
    assert source_order == sorted(set(source_order)), source_order
    assert facts["status"] == "CHECKED_DIRECT_ACCESS_GUARDS" and facts["body_hash"] == VALIDATOR_BODY_HASH, facts
    path_roles = {
        "length_guard", "capacity_rejection", "layout_rejection", "record_loop", "stride_match",
        "negative_reader_rejection", "clearing_loop", "final_return",
    }
    assert facts.keys() == path_roles | {"status", "body_hash"}, facts
    assert len({facts[role] for role in path_roles}) == len(path_roles), facts

    prefix = "/body/statements/"

    def position(path):
        assert path.startswith(prefix), path
        return int(path.removeprefix(prefix).split("/", 1)[0])

    length = position(facts["length_guard"])
    capacity = position(facts["capacity_rejection"])
    layout = position(facts["layout_rejection"])
    loop = position(facts["record_loop"])
    final = position(facts["final_return"])
    assert length < capacity < layout < loop < final, facts
    assert facts["capacity_rejection"].startswith(f"{prefix}{capacity}/statements/"), facts
    body = facts["record_loop"] + "/body/"
    stride = re.fullmatch(re.escape(body) + r"(\d+)", facts["stride_match"])
    negative = re.fullmatch(re.escape(body) + r"(\d+)", facts["negative_reader_rejection"])
    clear = re.fullmatch(re.escape(body) + r"(\d+)/then_branch/\d+", facts["clearing_loop"])
    assert stride and negative and clear and int(stride[1]) < int(negative[1]) < int(clear[1]), facts
    for access in accesses:
        path, index = access["path"], access["index"]
        if isinstance(index, dict) and "header" in index:
            assert capacity < position(path) < layout, access
        elif index == "clear_cursor":
            assert path.startswith(facts["clearing_loop"] + "/body/"), access
        elif index == "last_record":
            assert path.startswith(facts["final_return"] + "/value/"), access
        else:
            assert path.startswith(body), access
            assert int(path.removeprefix(body).split("/", 1)[0]) > int(negative[1]), access


def check_validator_numeric_bounds(source, report, guards):
    """Compare numeric sites and checked ranges with the archived named validator."""
    assert report is not None, "missing validator numeric bounds"
    assert report["body_hash"] == VALIDATOR_BODY_HASH and report["scope"] == "CANONICAL_AST", report
    assert report["status"] == "CHECKED_UNDER_EXPLICIT_PREMISES", report
    source_without_byte_literals = re.sub(r"b'[^']+'", "", source)
    operators = {"+": "add", "-": "subtract", "*": "multiply", "/": "divide"}
    arithmetic = Counter(operators[op] for op in re.findall(r"[+*/-]", source_without_byte_literals))
    conversions = Counter(re.findall(r"\bas\s+(I32|Usize|U8)\b", source))
    assert arithmetic == {"add": 13, "subtract": 2, "multiply": 1, "divide": 1}, arithmetic
    assert conversions == {"I32": 4, "Usize": 5, "U8": 1}, conversions
    assert report["arithmetic_count"] == sum(arithmetic.values()), report
    assert report["proof_conversion_count"] == sum(conversions.values()), report
    compact = "".join(source.split())
    assert compact.index("iflength>2_147_483_647{returnfalse;}") < compact.index("letsize=lengthasI32;")
    assert compact.index("letsize=lengthasI32;") < compact.index("9_i32,size)")
    assert compact.index("letcapacity=first*256+second;") < compact.index("ifcapacity==0||capacity>1285")
    assert compact.index("ifselected<0{returnfalse;}") < compact.index("letopcode=selectedasU8;")
    capacity_roles = ["capacity_minimum", "capacity_maximum"]
    assert report["range_sources"] == {
        "guarded_length": {"guard": guards["length_guard"]},
        "frame_length": {"guard": guards["capacity_rejection"], "call_sites": capacity_roles},
        "count": {"guard": guards["capacity_rejection"], "call_sites": capacity_roles},
        "record": {"guard": guards["record_loop"], "call_sites": ["layout"]},
        "offset": {"guard": guards["stride_match"], "call_sites": ["stride"]},
        "signed_stride": {"guard": guards["stride_match"], "call_sites": ["stride"]},
        "signed_opcode": {"guard": guards["negative_reader_rejection"], "call_sites": ["read"]},
        "clear_cursor": {"guard": guards["clearing_loop"]},
        "frame_byte": {"type": "u8"},
        "reader_byte": {"type": "u8", "guard": guards["negative_reader_rejection"], "call_sites": ["read"]},
    }, report
    checks = report["checks"]
    paths = [check["path"] for check in checks]
    assert report["site_count"] == len(checks) == len(set(paths)) == 27, checks
    assert all(path.startswith("/body/statements/") for path in paths), paths
    assert Counter(check["operation"] for check in checks
                   if isinstance(check["operation"], str)) == arithmetic, checks
    assert Counter(check["target_type"].replace("USize", "Usize") for check in checks
                   if isinstance(check["operation"], dict)) == conversions, checks

    def interval(bounds):
        return bounds["minimum"], bounds["maximum"]

    observed = Counter()
    for check in checks:
        operation = check["operation"]
        operands = tuple(interval(bounds) for bounds in check["operands"])
        result = interval(check["result"])
        types = check["source_type"], check["target_type"]
        if isinstance(operation, dict):
            assert operation == {"convert": {"source": types[0].lower(), "target": types[1].lower()}}, check
            operation = "convert"
        observed[(operation, types, operands, result)] += 1

    byte = (0, 255)
    usize = ("USize", "USize")
    capacity = (9, 1284)
    count = (1, 256)
    offset = (4, 1279)
    guarded_length = (0, 2**31 - 1)
    expected_premises = {
        "guarded_length": guarded_length, "frame_length": capacity, "count": count, "record": byte,
        "offset": offset, "signed_stride": offset, "signed_opcode": byte, "frame_byte": byte,
        "reader_byte": byte, "clear_cursor": (0, 254),
    }
    premises = report["premises"]
    assert premises["usize_width"] == 64 and report["method"] == "checked_integer_interval_endpoints", report
    assert {role: interval(bounds) for role, bounds in premises.items() if role != "usize_width"} == (
        expected_premises
    ), premises
    expected = Counter({
        ("subtract", usize, (capacity, (4, 4)), (5, 1280)): 1,
        ("divide", usize, ((5, 1280), (5, 5)), count): 1,
        ("multiply", usize, (byte, (256, 256)), (0, 65280)): 1,
        ("add", usize, ((0, 65280), byte), (0, 65535)): 1,
        ("add", usize, (byte, (1, 1)), (1, 256)): 6,
        ("add", usize, (byte, (2, 2)), (2, 257)): 1,
        ("add", usize, ((0, 254), (1, 1)), (1, 255)): 1,
        ("subtract", usize, (count, (1, 1)), byte): 1,
    })
    for slot in range(1, 5):
        expected[("add", usize, (offset, (slot, slot)), (offset[0] + slot, offset[1] + slot))] = 1
    for types, bounds, occurrences in (
        (("USize", "I32"), guarded_length, 1),
        (("USize", "I32"), count, 1),
        (("USize", "I32"), byte, 1),
        (("I32", "USize"), offset, 1),
        (("USize", "I32"), offset, 1),
        (("I32", "U8"), byte, 1),
        (("U8", "USize"), byte, 4),
    ):
        expected[("convert", types, (bounds,), bounds)] = occurrences
    assert observed == expected, (observed - expected, expected - observed)
    assert [site["path"] for site in report["sites"]] == paths, report
    previous = {}
    dependencies = Counter()
    for site, check in zip(report["sites"], checks, strict=True):
        assert site["operation"] == check["operation"], (site, check)
        for operand, bounds in zip(site["operands"], check["operands"], strict=True):
            if isinstance(operand, str):
                expected_bounds = expected_premises[operand]
            elif "literal" in operand:
                expected_bounds = (operand["literal"],) * 2
            else:
                child = operand["numeric_site"]
                assert child in previous and child.startswith(site["path"] + "/"), site
                checked_child = previous[child]
                assert checked_child["target_type"] == check["source_type"], (site, checked_child)
                expected_bounds = interval(checked_child["result"])
                dependencies[(checked_child["operation"], site["operation"])] += 1
            assert interval(bounds) == expected_bounds, (site, bounds, expected_bounds)
        previous[site["path"]] = check
    assert dependencies == {("subtract", "divide"): 1, ("multiply", "add"): 1}, dependencies


def check_validator_state_facts(source, state, memory, numeric):
    """Check the reported transition sites against stock source and its memory report."""
    assert state["status"] == "CHECKED_AST_TRANSITIONS" and state["body_hash"] == VALIDATOR_BODY_HASH, state
    compact = "".join(source.split())
    initialized = re.search(
        r"letmutkinds=\[0_u8;(\d+)\];letmutmutable=\[false;\1\];"
        r"letmutblock_start:Usize=0;letmutblock_end:Usize=0;letmutcloser=0_u8;"
        r"letmutsaw_exit=false;letmutindex:Usize=0;whileindex<count\{",
        compact,
    )
    assert initialized, source
    extent = int(initialized[1])
    assert state["counts_checked"] == extent and state["record_index_max"] == extent - 1, state
    assert state["clear_index_max"] == extent - 2, state
    assert state["outer_variant"] == "count - index" and state["clearing_variant"] == "index - cursor", state
    assert "0 <= start <= index <= count" in state["invariant"], state
    assert "index < end < count" in state["invariant"], state
    assert state["clearing_invariant"] == "0 <= entry_start <= cursor <= index < count", state
    assert len(state["remaining"]) == 3 and "whole-body verification" in state["remaining"][-1], state
    steps = (
        "letends_block=block_end==index+1;",
        "ifends_block{ifopcode!=closer{returnfalse;}}elseifopcode==b'r'||opcode==b'e'{returnfalse;}",
        "&&second>index+1&&second<count=>{block_start=index+1;block_end=second;closer=b'r';",
        "&&first<count=>{block_start=index+1;block_end=first;closer=b'e';saw_exit=false;",
        "ifends_block{whileblock_start<index{kinds[block_start]=0;block_start+=1;}"
        "block_end=0;closer=0;}kinds[index]=kind;index+=1;",
    )
    positions = [compact.index(step, initialized.end()) for step in steps]
    assert positions == sorted(set(positions)), positions

    paths = state["paths"]
    record_loop = memory["path_facts"]["record_loop"]
    parent, position = record_loop.rsplit("/", 1)
    assert paths["initialization"] == [f"{parent}/{ordinal}" for ordinal in range(int(position) - 7, int(position))]
    assert paths["clear_loop"] == memory["path_facts"]["clearing_loop"], paths
    closing, _ = paths["clear_loop"].rsplit("/", 1)
    assert (paths["reset_end"], paths["reset_closer"]) == (f"{closing}/1", f"{closing}/2"), paths
    body = f"{record_loop}/body/"
    memo, guard, clear, write, increment = (
        int(re.fullmatch(re.escape(body) + r"(\d+)", path)[1])
        for path in (paths["closing_memo"], paths["closer_guard"], closing.removesuffix("/then_branch"),
                     paths["record_write"], paths["outer_increment"])
    )
    branch, loop = (
        re.fullmatch(re.escape(body) + r"(\d+)/statements/(\d+)", paths[role])
        for role in ("branch_open", "loop_open")
    )
    assert branch and loop and branch[1] == loop[1] and int(branch[2]) < int(loop[2]), paths
    assert guard == memo + 1 and guard < int(branch[1]) < clear and (write, increment) == (clear + 1, clear + 2), paths
    assert any(access["path"].startswith(paths["record_write"] + "/")
               and access["kind"] == "write" and access["index"] == "record"
               for access in memory["accesses"]), paths
    assert any(site["path"].startswith(paths["outer_increment"] + "/")
               and site["operation"] == "add" and site["operands"] == ["record", {"literal": 1}]
               for site in numeric["sites"]), paths


def check_validator_dispatch_facts(source, dispatch, guards, state):
    """Recount the ordered opcode alternatives from the archived source."""
    assert dispatch["status"] == "CHECKED_TYPED_DISPATCH" and dispatch["body_hash"] == VALIDATOR_BODY_HASH
    assert all(word in dispatch["scope"] for word in ("provider", "numeric", "memory", "block-state"))
    start = source.index("let kind = match opcode {")
    end = source.index("if ends_block {", start)
    arms = re.findall(r"^            (b'[^']'(?:\s*\|\s*b'[^']')*)\s+(?:if\s|=>)",
                      source[start:end], re.MULTILINE)
    expected_opcodes = ["".join(re.findall(r"b'(.)'", pattern)) for pattern in arms]
    assert len(expected_opcodes) == 25
    assert [arm["opcodes"] for arm in dispatch["arms"]] == expected_opcodes
    parent = dispatch["dispatch"]
    assert re.fullmatch(re.escape(guards["record_loop"]) + r"/body/\d+", parent), dispatch
    assert dispatch["arms"] == [
        {"path": f"{parent}/statements/{position}", "opcodes": opcodes}
        for position, opcodes in enumerate(expected_opcodes, start=1)
    ]
    assert dispatch["fallback"] == f"{parent}/statements/{len(expected_opcodes) + 1}"
    assert dispatch["final_return"] == guards["final_return"]
    assert dispatch["header_rejection"] != guards["capacity_rejection"]
    arm_paths = {arm["opcodes"]: arm["path"] for arm in dispatch["arms"]}
    assert state["paths"]["branch_open"] == arm_paths["b"]
    assert state["paths"]["loop_open"] == arm_paths["w"]


def assert_stock_validator_refused(client, package_name, signature, source, *,
                                   call_sites, providers, archived_stride_pin):
    """Distinguish unfinished whole-body evidence from rejected validator inputs."""
    workspace = client.call("open_workspace", {"package_name": package_name})
    scope = {"workspace_id": workspace["workspace_id"]}
    query = {**scope, "mode": "raw"}
    before = client.call("inspect_spg", query)["tables"]
    pending = "frame validator whole-body verification is required"
    final_test = "kinds[count - 1] == b'i'"
    wide_product = "first * 256"
    call_arity = "match callee_arity"
    stride_pin = dict(call_sites)["stride"]
    assert source.count(stride_pin) == 1 and stride_pin != archived_stride_pin
    assert source.count(final_test) == source.count(wide_product) == source.count(call_arity) == 1
    reformatted = source.replace("let length = slice::len(input);",
                                 "// Source formatting is not part of the typed body.\n    let length=slice::len(input);")
    assert reformatted != source
    cases = (
        ("exact-validator-dependencies", source, [], {}, pending),
        ("reformatted-validator-dependencies", reformatted, [], {}, pending),
        ("archived-validator-stride", source.replace(stride_pin, archived_stride_pin), [], {}, None),
        ("changed-validator-final-test", source.replace(final_test, "kinds[count - 1] != b'i'"), [], {},
         "frame validator requires its exact canonical body"),
        ("changed-validator-wide-product", source.replace(wide_product, "first * 257"), [], {},
         "frame validator requires its exact canonical body"),
        ("changed-validator-call-arity", source.replace(call_arity, "match arity"), [], {},
         "frame validator requires its exact canonical body"),
        ("changed-validator-contract", source, [{"kind": "ensures", "predicate": True}], {},
         "frame validator requires its exact empty provided contract"),
        ("wrong-validator-target", source, [], {"arch": "aarch64", "os": "macos"},
         "the frame validator requires portable scope"),
    )
    verdict = None
    for label, candidate, rules, target, diagnostic in cases:
        operations = public_function(package_name, "validator", signature, candidate)
        for operation in operations:
            if operation["op"] in ("put_function", "bind"):
                operation.update(target)
        error = apply(client, workspace, label, [
            {"op": "put_contract", "id": "plain", "rules": rules},
            *operations,
        ], succeeds=False)
        assert error["code"] in {"InvalidArguments", "ValidationFailed", "MissingReference"}, (label, error)
        if diagnostic is not None:
            assert diagnostic in error["message"], (label, error)
        if label == "exact-validator-dependencies":
            assert (error["code"], error["message"]) == ("InvalidArguments", pending), error
            verdict = error["verification"]["frame_validator"]
            assert verdict["status"] == "REQUIRES_WHOLE_BODY_VERIFICATION", verdict
            assert verdict["body_hash"] == VALIDATOR_BODY_HASH and verdict["signature"] == signature, verdict
            rendered = verdict["canonical_source"]
            assert rendered.startswith("{\n    let length = slice::len(input);\n"), rendered
            assert final_test in rendered and wide_product in rendered, rendered
            for _, implementation in call_sites:
                assert rendered.count(implementation) == sum(pin == implementation for _, pin in call_sites), rendered
            assert verdict["target"] == {"arch": "", "os": ""}, verdict
            assert verdict["provided_contract_hash"] == EMPTY_CONTRACT, verdict
            assert verdict["call_sites"] == [
                {"role": role, "implementation_hash": implementation, "required_contract_hash": EMPTY_CONTRACT}
                for role, implementation in call_sites
            ], verdict
            observed = verdict["providers"]
            assert len(observed) == len(providers) == 4, verdict
            assert {row["implementation_hash"]: row for row in observed} == {
                implementation: {
                    "implementation_hash": implementation, "body_hash": row["bodyHash"],
                    "function_signature_hash": row["functionSignatureHash"],
                    "provided_contract_hash": row["providedContractHash"],
                }
                for implementation, row in providers.items()
            }, verdict
        elif label == "reformatted-validator-dependencies":
            assert (error["code"], error["message"]) == ("InvalidArguments", pending), error
            assert error["verification"]["frame_validator"] == verdict
        else:
            assert pending not in error["message"], (label, error)
            assert "does not admit the ByteSlice type" not in error["message"], (label, error)
            assert "frame_validator" not in error.get("verification", {}), (label, error)
        after = client.call("inspect_workspace", scope)
        assert after["revision"] == workspace["revision"], (label, after)
        tables = client.call("inspect_spg", query)["tables"]
        assert tables == before, (label, sorted(key for key in tables.keys() | before.keys()
                                               if tables.get(key) != before.get(key)))
    return verdict


def check_stock_layout_projection(server, work, launcher):
    opcode_cases = validator_opcode_cases()
    rows = {row["implHash"]: row for row in json.loads((launcher / "functions.json").read_text())}
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in json.loads((launcher / "function_signatures.json").read_text())}
    pins = {
        "stride": "40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139",
        "read": "c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c",
        "layout": "5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274",
    }
    source = rows[pins["layout"]]["canonicalBody"]
    compact = "".join(source.split())
    for predicate in ("count<1_i32||count>256_i32", "whileindex<count",
                      "letoffset=matchcall(", "Ok(value)=>value", "Err(_)=>return0_i32",
                      "offset<0_i32||offset>1279_i32", "letlast=offset+4_i32", "end=last+1_i32", "index+=1_i32"):
        assert predicate in compact, (predicate, source)
    stride = "".join(rows[pins["stride"]]["canonicalBody"].split())
    assert stride == "{ifindex<0_i32{return-1_i32;}if255_i32<index{return-1_i32;}return4_i32+index*5_i32;}"
    arithmetic = """
(declare-const index Int)
(declare-const count Int)
(declare-const length Int)
(define-fun offset () Int (+ 4 (* index 5)))
(define-fun last () Int (+ offset 4))
(define-fun end () Int (+ last 1))
(define-fun cursor () Bool (and (<= 0 index) (< index count)))
"""
    known = "(and cursor (<= 1 count 256))"
    cases = (
        ("stride-input", known, "(<= 0 index 255)", "unsat"),
        ("stride-and-last-fit", known, "(and (<= 4 offset 1279) (<= 8 last 1283))", "unsat"),
        ("progress-and-end", known, "(and (<= 1 (+ index 1) count) (<= 9 end 1284))", "unsat"),
        ("missing-count-upper-bound", "(and cursor (= count 257))", "(<= index 255)", "sat"),
        ("short-input-reaches-rejection", f"(and {known} (= length 8))", "(< last length)", "sat"),
    )
    print(run_bound_queries([(name, f"{arithmetic}\n(assert {premise})\n(assert (not {goal}))", outcome)
                             for name, premise, goal, outcome in cases]))
    name = "bootstrap_rust_compiller"
    with session(server, work / "author") as client:
        workspace = create(client, name)
        plain = {"op": "put_contract", "id": "plain", "rules": []}
        operations = [plain]
        for leaf in ("stride", "read"):
            row = rows[pins[leaf]]
            operations.extend(public_function(
                name, leaf, signatures[row["functionSignatureHash"]],
                re.sub(r"\bUsize\b", "USize", row["canonicalBody"]),
            ))
        staged = apply(client, workspace, "actual-leaves", operations)
        leaves = staged["identities"]
        for leaf in ("stride", "read"):
            source = source.replace(pins[leaf], leaves[leaf])
        signature = signatures[rows[pins["layout"]]["functionSignatureHash"]]
        altered = create(client, "frame_altered_stride")
        stride_row = rows[pins["stride"]]
        overflow = stride_row["canonicalBody"].replace("* 5_i32", "* 2147483647_i32")
        assert overflow != stride_row["canonicalBody"]
        overflow_stage = apply(client, altered, "changed-overflow-provider", [
            plain,
            public_function("frame_altered_stride", "stride",
                            signatures[stride_row["functionSignatureHash"]], overflow)[0],
        ])
        overflow_pin = overflow_stage["identities"]["stride"]
        assert overflow_pin != leaves["stride"]
        for label, bad, diagnostic in (
            ("wrong-stride-pin", source.replace(staged["identities"]["stride"], pins["stride"]),
             "checked stride"),
            ("wrong-read-pin", source.replace(staged["identities"]["read"], pins["read"]),
             "signed byte call requires its exact pin"),
            ("changed-error", source.replace("Err(_) => return 0_i32", "Err(_) => return 1_i32"), None),
            ("lost-error", source.replace("Err(_) => return 0_i32,", ""), None),
            ("changed-bound", source.replace("count > 256_i32", "count > 257_i32"), None),
        ):
            assert bad != source, label
            error = apply(client, staged, label, [plain, *public_function(name, "layout", signature, bad)],
                          succeeds=False)
            assert diagnostic is None or diagnostic in error["message"], (label, error)
        bad_contract = public_function(name, "layout", signature, source)
        bad_contract[0]["provided_contract"] = {"local": "bad"}
        error = apply(client, staged, "false-contract", [
            plain, {"op": "put_contract", "id": "bad", "rules": [{"kind": "ensures", "predicate": False}]},
            *bad_contract,
        ], succeeds=False)
        assert "exact empty provided contract" in error["message"], error

        staged = apply(client, staged, "exact-layout", [plain, *public_function(name, "layout", signature, source)])
        pin = staged["identities"]["layout"]
        capacity = rows["5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90"]
        staged = apply(client, staged, "validator-capacity", [
            plain, *public_function(name, "capacity",
                                    signatures[capacity["functionSignatureHash"]], capacity["canonicalBody"]),
        ])
        capacity_pin = staged["identities"]["capacity"]
        assert capacity_pin == "1e7222ad99ceb96ed99a992df63c941a42c8d6f14cd0718c5ee3d677ba17ada7", capacity_pin
        report = verify(client, staged)["report"]["report"]
        proof, = (check for check in report["sequence_checks"] if check["kind"] == "checked_frame_layout")
        assert proof["status"] == "VERIFIED" and proof["implementation_hash"] == pin, report
        assert {provider["callee_impl_hash"] for provider in proof["providers"]} == {leaves["stride"], leaves["read"]}
        package = publish(client, staged)
        graph = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]
        stored = graph["functions"][pin]
        expected = layout_identity(leaves["stride"], leaves["read"])
        assert stored["bodyHash"] == expected and stored["canonicalTextVersion"] == 1, (stored, expected)
        assert stored["providedContractHash"] == EMPTY_CONTRACT
        for named in ("let mut index", "let mut end", "let offset", "Ok (value) => value",
                      "Err (_) => return 0_i32", "let last"):
            assert named in stored["canonicalBody"], (named, stored)
        exact = {row["calleeImplHash"] for row in graph["verification_obligations"].values()
                 if row["kind"] == "call_compatibility" and row["callerImplHash"] == pin}
        assert exact == {leaves["stride"], leaves["read"]}
        args = {"package_name": name, "target": "linux-x86_64"}
        receipts = {level: client.call("build_package", {**args, "optimize": bool(level)})["build_inputs"]
                    for level in (0, 3)}

        validator = rows[VALIDATOR]
        validator_signature = signatures[validator["functionSignatureHash"]]
        assert validator_signature == "(input: ByteSlice, callee_arity: U8) -> Bool"
        check_validator_frame_bounds(validator["canonicalBody"])
        check_validator_state_bounds(validator["canonicalBody"])
        check_renderer_call_bounds(rows)
        validator_source = re.sub(r"\bUsize\b", "USize", validator["canonicalBody"])
        for historical, active in ((pins["layout"], pin), (pins["stride"], leaves["stride"]),
                                   (pins["read"], leaves["read"]),
                                   (capacity["implHash"], capacity_pin)):
            assert historical in validator_source
            validator_source = validator_source.replace(historical, active)
        providers = {implementation: graph["functions"][implementation]
                     for implementation in (pin, leaves["stride"], leaves["read"], capacity_pin)}
        assert len(providers) == 4 and all(row["canonicalTextVersion"] == 1 for row in providers.values())
        call_sites = [
            ("capacity_minimum", capacity_pin), ("capacity_maximum", capacity_pin),
            ("layout", pin), ("stride", leaves["stride"]), ("read", leaves["read"]),
        ]
        refusal = assert_stock_validator_refused(
            client, name, validator_signature, validator_source,
            call_sites=call_sites, providers=providers, archived_stride_pin=pins["stride"],
        )
        check_validator_provider_facts(refusal["provider_facts"], call_sites, providers, {
            "capacity": capacity, **{role: rows[implementation] for role, implementation in pins.items()},
        })
        memory = refusal["memory_bounds"]
        check_validator_memory_accesses(validator["canonicalBody"], memory)
        numeric = refusal.get("numeric_bounds")
        guards = memory["path_facts"]
        check_validator_numeric_bounds(validator["canonicalBody"], numeric, guards)
        check_validator_state_facts(validator["canonicalBody"], refusal["state_facts"], memory, numeric)
        dispatch = refusal["dispatch_facts"]
        check_validator_dispatch_facts(validator["canonicalBody"], dispatch, guards, refusal["state_facts"])
        invalid_dispatch = {**dispatch, "arms": dispatch["arms"][:-1]}
        try:
            check_validator_dispatch_facts(validator["canonicalBody"], invalid_dispatch, guards, refusal["state_facts"])
        except AssertionError:
            pass
        else:
            raise AssertionError("accepted an incomplete validator dispatch report")
        for invalid in (None, {**numeric, "body_hash": VALIDATOR}):
            try:
                check_validator_numeric_bounds(validator["canonicalBody"], invalid, guards)
            except AssertionError:
                continue
            raise AssertionError("accepted missing or stale validator numeric evidence")
        print(f"Stock validator {VALIDATOR} with four active dependencies: {refusal['status']} "
              f"for BodyHash {refusal['body_hash']}")

    for backend in ("file", "sqlite"):
        restored = clean_git_package(work / backend, package)
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            assert client.call("import_package", {"path": str(restored)})["version_hash"] == package["version_hash"]
            current = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]["functions"]
            assert {implementation: current[implementation] for implementation in providers} == providers
            assert assert_stock_validator_refused(
                client, name, validator_signature, validator_source,
                call_sites=call_sites, providers=providers, archived_stride_pin=pins["stride"],
            ) == refusal
            for level, receipt in receipts.items():
                artifact = client.call("build_package", {**args, "optimize": bool(level),
                                                         "expected_build_inputs": receipt})
                assert artifact["build_inputs"] == receipt
                symbol = artifact["exports"][f"{name}.layout"]
                capacity_symbol = artifact["exports"][f"{name}.capacity"]
                capacity_match = capacity_match_witness(
                    validator_source, capacity_pin, EMPTY_CONTRACT, capacity_symbol
                )
                validator_state = validator_state_witness(validator_source, {
                    capacity_pin: (capacity_symbol, True),
                    leaves["stride"]: (artifact["exports"][f"{name}.stride"], True),
                    leaves["read"]: (artifact["exports"][f"{name}.read"], False),
                    pin: (symbol, False),
                }, opcode_cases, stride_pin=leaves["stride"], reader_pin=leaves["read"])
                run_native_witness(work, artifact, level, f"{backend}_checked_frame_layout",
                                   capacity_match + validator_state + f"""
fn main() {{
    check_stock_capacity();
    check_stock_validator_state();
    check_stock_validator_record_calls();
    check_stock_signed_reader();
    let bytes: Vec<u8> = (0..1285).map(|i| (i * 17) as u8).collect();
    for count in 1..=256 {{
        let end = 4 + 5 * count as usize;
        for length in [0, end - 1, end, end + 1] {{
            assert_eq!(llmlang_native::{symbol}(&bytes[..length], count).unwrap(), i32::from(length == end));
        }}
    }}
    for count in [i32::MIN, -1, 0, 257, i32::MAX] {{
        assert_eq!(llmlang_native::{symbol}(&bytes, count).unwrap(), 0);
    }}
}}
""")
    print(f"Published exact layout {pins['layout']} as {pin}, BodyHash {expected}, "
          f"VersionHash {package['version_hash']}, 1029 layout, 1289 capacity, "
          f"112 scripted order, {521 + len(opcode_cases)} validator state, "
          "4 record-call and 265 signed-reader cases per build")


def validator_opcode_cases():
    """Reuse independent archived frame expectations for selected opcode families."""
    programs = archived_validator_cases()
    _, loops = loop_cases(programs)
    _, storage = storage_cases(programs)
    _, borrowed, _, calls = borrowed_and_call_cases(programs)
    loop_and_storage = loops | storage
    binary_prefix = (constant(4), frame_record("t", 1))
    return {
        **{name: programs[name] for name in (
            "scalar arithmetic", "mutable countdown", "guard closes", "use local outside guard",
        )},
        **{name: (loop_and_storage[name][0], 255, loop_and_storage[name][1]) for name in (
            "Bool mutation", "small array conversion and read/write",
            "maximum array with length and checked cursor advance",
            "cursor advance amount is U8", "cursor advance amount is not earlier",
        )},
        **{name: borrowed[name] for name in (
            "authentic borrowed byte read", "borrowed profile arity one", "forward fallback",
            "borrowed slice as fallback",
        )},
        **{name: calls[name] for name in (
            "zero arguments", "one integer argument", "two integer arguments", "unsupported callee arity",
            "reverse two well-typed slots", "arity one with second argument",
            "byte in first argument", "byte in second argument",
        )},
        **{name: (program(*binary_prefix, frame_record("+", first, second)), 255, valid)
           for name, first, second, valid in (
            ("binary integer operands beside a Bool", 0, 0, True),
            ("binary Bool left operand", 1, 0, False),
            ("binary Bool right operand", 0, 1, False),
        )},
    }


def validator_state_witness(source, links, opcode_cases, *, stride_pin, reader_pin):
    """Run exact archived control flow with the restored native helpers in a Rust adapter."""
    stride = links[stride_pin][0]
    reader = links[reader_pin][0]

    def link(call):
        implementation, arguments = call.groups()
        symbol, checked = links[implementation]
        seen.append(implementation)
        if implementation == stride_pin:
            assert checked
            return f"read_stride({arguments})"
        if implementation == reader_pin:
            assert not checked
            return f"read_signed_byte({arguments})"
        invocation = f"llmlang_native::{symbol}({arguments})"
        return invocation if checked else f"validator_value({invocation})"

    seen = []
    body = re.sub(rf'\bcall\("([0-9a-f]{{64}})",\s*"{EMPTY_CONTRACT}",\s*([^()]*)\)', link, source)
    assert len(seen) == 5 and set(seen) == links.keys()
    assert seen.count(stride_pin) == seen.count(reader_pin) == 1
    assert body.count("validator_value(") == 1
    assert "call(" not in body
    opcode_checks = "".join(
        f"    assert_eq!(stock_validator(&{list(frame)}, {arity}), "
        f"{str(valid).lower()}, {json.dumps(name)});\n"
        for name, (frame, arity, valid) in opcode_cases.items()
    )
    return f"""
type I32 = i32;
type U8 = u8;
type USize = usize;

fn validator_value<T, E>(value: Result<T, E>) -> T {{
    value.ok().expect("unchecked helper must succeed inside the validated frame")
}}

fn stock_validator_with_readers<E>(
    input: &[u8],
    callee_arity: u8,
    mut read_stride: impl FnMut(i32) -> Result<i32, E>,
    mut read_signed_byte: impl FnMut(&[u8], i32) -> i32,
) -> bool {body.replace("slice::len(input)", "input.len()")}

fn stock_validator(input: &[u8], callee_arity: u8) -> bool {{
    stock_validator_with_readers(input, callee_arity, llmlang_native::{stride},
        |bytes, offset| validator_value(llmlang_native::{reader}(bytes, offset)))
}}

fn check_stock_validator_record_calls() {{
    #[derive(Debug, PartialEq)]
    enum Outcome {{ Success, StrideError, NegativeOffset, NegativeByte }}

    let frame = b"LS1\\0c\\0\\0\\0\\0c\\0\\0\\0\\0c\\0\\0\\0\\0";
    let complete = [('s', 0), ('r', 4), ('s', 1), ('r', 9), ('s', 2), ('r', 14)];
    for (outcome, accepted, invocations) in [
        (Outcome::Success, true, 6),
        (Outcome::StrideError, false, 3),
        (Outcome::NegativeOffset, false, 3),
        (Outcome::NegativeByte, false, 4),
    ] {{
        let trace = std::cell::RefCell::new(Vec::new());
        let result = stock_validator_with_readers(frame, 0,
            |index| {{
                trace.borrow_mut().push(('s', index));
                let actual = llmlang_native::{stride}(index).map_err(|_| ());
                if index != 1 {{ return actual; }}
                match outcome {{
                    Outcome::StrideError => Err(()),
                    Outcome::NegativeOffset => Ok(-1),
                    _ => actual,
                }}
            }},
            |bytes, offset| {{
                trace.borrow_mut().push(('r', offset));
                let actual = validator_value(llmlang_native::{reader}(bytes, offset));
                if outcome == Outcome::NegativeByte && offset == 9 {{ -1 }} else {{ actual }}
            }},
        );
        assert_eq!(result, accepted, "{{outcome:?}}");
        assert_eq!(trace.into_inner(), complete[..invocations], "{{outcome:?}}");
    }}
}}

fn check_stock_signed_reader() {{
    let mut bytes = [0xfe_u8; 1284];
    for opcode in 0..=u8::MAX {{
        bytes[4 + 5 * usize::from(opcode)] = opcode;
    }}
    for opcode in 0..=u8::MAX {{
        let index = i32::from(opcode);
        let offset = llmlang_native::{stride}(index).unwrap();
        assert_eq!(offset, 4 + 5 * index, "record {{index}}");
        assert_eq!(validator_value(llmlang_native::{reader}(&bytes, offset)), index,
            "widened opcode at record {{index}}");
    }}
    assert_eq!(validator_value(llmlang_native::{reader}(&bytes, 1283)), 254);
    for offset in [i32::MIN, -1, 1284, 1285, i32::MAX] {{
        assert_eq!(validator_value(llmlang_native::{reader}(&bytes, offset)), -1,
            "out-of-window offset {{offset}}");
    }}
    for offset in [-1, 0] {{
        assert_eq!(validator_value(llmlang_native::{reader}(&[], offset)), -1);
    }}
    let last = llmlang_native::{stride}(255).unwrap();
    assert_eq!(last, 1279);
    assert_eq!(validator_value(llmlang_native::{reader}(&bytes[..1279], last)), -1,
        "same stride offset falls outside a shorter borrowed view");
}}
""" + """
fn check_stock_validator_state() {
    OPCODE_CHECKS
    let frame = |profile, records: &[[u8; 5]]| {
        let mut bytes = vec![b'L', b'S', profile, 0];
        bytes.extend(records.iter().flatten().copied());
        bytes
    };
    let constant = *b"c\\0\\0\\0\\0";
    for count in 1..=256 {
        let bytes = frame(b'1', &vec![constant; count]);
        assert!(stock_validator(&bytes, 0), "whole frame with {count} records");
        assert!(!stock_validator(&bytes[..bytes.len() - 1], 0), "incomplete record");
    }

    let mut branch = [constant, *b"t\\x01\\0\\0\\0", *b"b\\x01\\x05\\0\\0", constant,
                      *b"r\\x03\\0\\0\\0", *b"i\\0\\0\\0\\0"];
    assert!(stock_validator(&frame(b'X', &branch), 0));
    branch[5][1] = 3;
    assert!(!stock_validator(&frame(b'X', &branch), 0), "cleared branch binding");
    branch[5][1] = 0;
    branch[2][2] = 6;
    assert!(!stock_validator(&frame(b'X', &branch), 0), "end outside the frame");

    let mut loop_records = [constant, *b"t\\x01\\0\\0\\0", *b"w\\x06\\0\\0\\0",
                            *b"x\\x01\\x06\\0\\0", constant, *b"e\\x02\\0\\0\\0",
                            *b"i\\0\\0\\0\\0"];
    assert!(stock_validator(&frame(b'L', &loop_records), 0));
    loop_records[6][1] = 4;
    assert!(!stock_validator(&frame(b'L', &loop_records), 0), "cleared loop binding");

    let mut assignment = [constant, *b"m\\0\\0\\0\\0", constant, *b"s\\x01\\x02\\0\\0",
                          *b"i\\x01\\0\\0\\0"];
    assert!(stock_validator(&frame(b'L', &assignment), 0));
    assignment[3][1] = 0;
    assert!(!stock_validator(&frame(b'L', &assignment), 0), "immutable binding");

    let mut wide = [constant, *b"A\\x05\\x05\\0\\0", *b"d\\x01\\0\\0\\0"];
    assert!(stock_validator(&frame(b'W', &wide), 0));
    wide[2][3] = 2;
    assert!(!stock_validator(&frame(b'W', &wide), 0), "third operand must precede this record");
}
""".replace("    OPCODE_CHECKS\n", opcode_checks)


def verify_frame_windows(source):
    normalized = "".join(source.split())
    assert "letsplit=5+(bytes[3]asUsize)*256+(bytes[4]asUsize)" in normalized
    assert "ifsplit<14||split>used||used-split<9{return1;}" in normalized
    assert "Ok(())=>0,Err(_)=>2" in normalized
    prelude = """
(set-logic QF_LIA)
(declare-const used Int)
(declare-const hi Int)
(declare-const lo Int)
(define-fun split () Int (+ 5 (* 256 hi) lo))
(assert (<= 5 used 1284))
(assert (<= 0 hi 255))
(assert (<= 0 lo 255))
(assert (<= 14 split used))
"""
    queries = [
        ("two-borrowed-frames", "(>= (- used split) 9)", "(and (<= 5 split used) (<= 9 (- split 5)) (<= 9 (- used split)))", "unsat"),
        ("truncated-caller", "(< (- used split) 9)", "(<= 9 (- used split))", "sat"),
    ]
    observed = run_bound_queries([
        (name, f"{prelude}\n(assert {condition})\n(assert (not {claim}))", expected)
        for name, condition, claim, expected in queries
    ])
    print(f"Historical run_frame windows and call order: {observed}", flush=True)


def check_launcher_read_window(source):
    """Prove launcher arithmetic conditional on the existing read contract."""
    capacity = int(re.search(r"\[0_u8;\s*(\d+)\]", source)[1])
    limits = re.search(r"let limit:\s*Usize\s*=\s*match mode\s*\{([^}]+)\}", source)[1]
    limits = [int(value) for value in re.findall(r"=>\s*(\d+)", limits)]
    assert limits and max(limits) == capacity
    assert "buffer[used..limit]" in source and "if used == limit { return 1 ; }" in source
    prelude = f"""
(set-logic QF_LIA)
(declare-const limit Int)
(declare-const used Int)
(declare-const count Int)
(assert (or {' '.join(f'(= limit {limit})' for limit in limits)}))
(assert (<= 0 used))
(assert (< used limit))
"""
    edge = "(<= 1 count (- limit used))"
    tests = [
        ("exclusive-destination", "true", f"(<= 0 used limit {capacity})", "unsat"),
        ("successful-read", edge, "(< used (+ used count) (+ limit 1))", "unsat"),
        ("short-read-preserves-next-window", f"(and {edge} (< (+ used count) limit))",
         "(<= 0 (+ used count) limit)", "unsat"),
        ("full-read-exit", f"(and {edge} (= (+ used count) limit))", "(not (< (+ used count) limit))", "unsat"),
        ("fabricated-success-nine-for-eight", "(and (= (- limit used) 8) (= count 9))",
         "(<= (+ used count) limit)", "sat"),
    ]
    return run_bound_queries([
        (name, f"{prelude}\n(assert {premise})\n(assert (not {goal}))", outcome)
        for name, premise, goal, outcome in tests
    ])


def exercise(server, work, launcher, frame_control=False):
    source, cases, full = exact_mode_dispatch(launcher) if launcher else (MODE, CASES, None)
    native = {"package_name": PACKAGE, "target": "linux-x86_64"}
    with session(server, work / "author", "file") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        workspace = create(client, PACKAGE)
        for label, candidate, reason in (
            ("out-of-bounds", MODE.replace("args[0]", "args[1]"), "below the matched count"),
            ("mutable-borrow", MODE.replace("&args[0]", "&mut args[0]"), "ordered LaunchArgs"),
            ("wrong-mode-type", MODE.replace("mode: U8", "mode: USize"), "requires U8"),
            ("mode-overflow", MODE.replace("=> 255", "=> 256"), "too large to fit"),
            ("wrong-binding", MODE.replace("return mode", "return unbound_mode"), "selected mode binding"),
            ("wrong-result", MODE.replace("mode as I32", "mode as U8"), "lossless U8 to I32"),
        ):
            error = apply(client, workspace, label, operations(candidate), succeeds=False)
            assert reason in error["message"], (label, error)

        if full is not None:
            arm = '6 if &args[0][..] == b"project-launcher-projector"'
            assert source.count(arm) == 1
            shortened = source.replace(arm, "4" + arm[1:])
            error = apply(client, workspace, "insufficient-mode-count", operations(shortened), succeeds=False)
            assert "exceeds a selected mode's count" in error["message"], error
            error = apply(client, workspace, "original-full-launcher", operations(full), succeeds=False)
            assert "missing exact unified Linux binding for bootstrap_rust_compiller.run_frame" in error["message"], error
            print(f"Exact launcher {LAUNCHER}: {error['message']}", flush=True)
            print(json.dumps({"conditional_read_window": check_launcher_read_window(full)}, sort_keys=True))
        frame_pin = None
        if frame_control:
            if not full:
                source = source.replace("0 => 3", "0 => 0", 1)
            provider = public_function(PACKAGE, "run_frame", "() -> U8", "{ return 42u8; }")
            for operation in provider:
                if operation["op"] in ("put_function", "bind"):
                    operation.update(arch="x86_64", os="linux")
            workspace = apply(client, workspace, "frame-provider", [
                {"op": "put_contract", "id": "plain", "rules": []}, *provider,
            ])
            frame_pin = workspace["identities"]["run_frame"]
            contract = workspace["identities"]["plain"]
            continuation = "let full_lowerer" if full else "return mode as I32;"
            source = source.replace(continuation,
                                    f"if mode == 0 {{ return {PACKAGE}::run_frame() as I32; }} {continuation}", 1)
            wrong = source.replace(f"{PACKAGE}::run_frame()", f'call("{ "f" * 64 }", "{contract}")')
            refused = apply(client, workspace, "wrong-frame-pin", operations(wrong), succeeds=False)
            assert "missing exact unified run_frame implementation" in refused["message"], refused
            old = source.replace(f"{PACKAGE}::run_frame()", f'call("{RUN_FRAME}", "{contract}")')
            refused = apply(client, workspace, "historical-frame-pin", operations(old), succeeds=False)
            assert "missing exact unified run_frame implementation" in refused["message"], refused
            wrong_contract = source.replace(f"{PACKAGE}::run_frame()", f'call("{frame_pin}", "{ "f" * 64 }")')
            refused = apply(client, workspace, "wrong-frame-contract", operations(wrong_contract), succeeds=False)
            assert "exact unified Linux provider and contract" in refused["message"], refused
            cases = [(args, 42 if not args else code) for args, code in cases]
        stage = apply(client, workspace, "startup-dispatch", operations(source))
        verify(client, stage)
        package = publish(client, stage)
        pin = stage["identities"]["main"]
        original = stored(client, pin)
        assert original["canonicalTextVersion"] == 1
        assert "let mode: U8 = match slice::len(args)" in original["canonicalBody"]
        body = original["semanticBody"]["body"]
        assert body["parameters"] == ["LaunchArgs"]
        count, decision, mode, *preflight, result = body["statements"]
        assert count == {"kind": "let", "id": 1, "ty": "usize",
                         "initializer": {"kind": "slice_len", "operand": {"kind": "binding", "id": 0}}}
        assert mode == {"kind": "let", "id": 2, "ty": "u8",
                        "initializer": {"kind": "binding", "id": 2**31}}
        assert result == {"kind": "return", "value": {"kind": "integer_conversion", "source": "u8",
                          "target": "i32", "mode": "proof", "operand": {"kind": "binding", "id": 2}}}
        selected = []
        while decision["kind"] == "if":
            arm, = decision["then_branch"]
            assert arm["kind"] == "temp_let" and arm["id"] == 2**31 and arm["ty"] == "u8"
            selected.append(int(arm["initializer"]["value"]))
            decision, = decision["else_branch"]
        assert decision == {"kind": "return", "value": {"kind": "integer", "ty": "i32", "value": "1"}}
        if frame_control:
            call_branch, *preflight = preflight
            call = call_branch["then_branch"][0]["value"]["operand"]
            assert call["reference"]["impl_hash"] == frame_pin
            assert call["reference"]["required_contract_hash"] == contract
            assert call["signature"] == {"parameters": [], "result": "u8"}
            package_rows = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
            reference, = (row for row in package_rows["verification_obligations"].values()
                          if row["kind"] == "call_compatibility" and row["callerImplHash"] == pin)
            assert reference["calleeImplHash"] == frame_pin
        if full:
            binding, guard = preflight
            assert binding["kind"] == "let" and binding["id"] == 3 and binding["ty"] == "bool"
            assert binding["initializer"]["kind"] == "logical_and"
            assert guard["kind"] == "if" and guard["condition"]["left"] == {"kind": "binding", "id": 3}
            assert "let full_lowerer = mode == 11" in original["canonicalBody"]
        else:
            assert not preflight
        assert selected == (list(range(12)) if full else [0 if frame_control else 3, 255, 9, 12])
        assert original["bodyHash"] == digest("llmlang-semantic-ast/v1", original["semanticBody"])
        receipts = {level: client.call("build_package", {**native, "optimize": bool(level),
                   "expected_version_hash": package["version_hash"]})["build_inputs"] for level in (0, 3)}

    for backend in ("file", "sqlite"):
        path = clean_git_package(work / backend, package)
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            assert client.call("import_package", {"path": str(path)})["version_hash"] == package["version_hash"]
            assert stored(client, pin) == original
            refused = client.call("build_package", {**native, "expected_version_hash": "f" * 64}, succeeds=False)
            assert refused["code"] == "MissingDependency", refused
            for level, receipt in receipts.items():
                built = client.call("build_package", {**native, "optimize": bool(level), "expected_build_inputs": receipt})
                assert built["build_inputs"] == receipt
                for args, status in cases:
                    process = subprocess.run([built["artifact"], *args], timeout=10, capture_output=True)
                    assert (process.returncode, process.stdout, process.stderr) == (status, b"", b""), (args, process)
    return {"implementation": pin, "body_hash": original["bodyHash"], "version": package["version_hash"],
            "cases_per_build": len(cases)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--launcher-package", type=Path)
    parser.add_argument("--frame-control", action="store_true")
    parser.add_argument("--stock-receive", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-launch-arguments-") as directory:
        if args.stock_receive:
            if args.launcher_package is None:
                parser.error("--stock-receive requires --launcher-package")
            server = args.server.resolve(strict=True)
            check_stock_frame_receive(server, Path(directory) / "receive", args.launcher_package)
            check_frame_scalar_dependencies(server, Path(directory) / "prerequisites", args.launcher_package)
            check_stock_layout_projection(server, Path(directory) / "layout", args.launcher_package)
        else:
            print(json.dumps(exercise(args.server.resolve(strict=True), Path(directory), args.launcher_package, args.frame_control), sort_keys=True))
