"""Run callable Rust emitted by the LLMLang launcher against independent controls."""

import json
import os
import subprocess

from bootstrap_current_unified_boundary_e2e import archived_function_rows, probe
from bootstrap_scoped_command_projector_e2e import emitted_item
from bootstrap_renderer_reference import render
from bootstrap_stock_launcher_process_e2e import COMPILER
from mcp_e2e import DRAFT


RUNTIME = (DRAFT / "src/server/native_runtime_std.rs").read_bytes()
ERROR_ABI = b"#[derive(Debug, PartialEq, Eq)] pub enum LlmlangError { ArithmeticOverflow, DivisionByZero, InvalidInput, AllocationDenied }\n"
VECTOR_RUNTIME = (DRAFT / "src/server/bootstrap_vector_runtime.rs").read_bytes()
VECTOR_MEMBERS = (
    "authenticated_source", "emit_join", "emit_offset", "emit_read", "emit_validator",
    "rewrite_launcher", "rewrite_renderer", "row_projector", "command_dispatch",
    "command_full", "command_leaf", "command_multi", "guard_dispatch", "guard_rewrite",
    "project_call", "validator",
)
OWNER_MEMBERS = ("render_reserved", "project_helper")
INTERNAL = "--internal-bootstrap-callable-v1"


def build(directory, name, source, level):
    rust = directory / f"{name}.rs"
    rust.write_bytes(source)
    binary = directory / name
    compiled = subprocess.run([
        os.getenv("RUSTC", "rustc"), "--edition=2021", "--target=x86_64-unknown-linux-gnu",
        "-C", "overflow-checks=yes", "-C", f"opt-level={level}", "--cap-lints", "allow",
        rust, "-o", binary,
    ], capture_output=True, timeout=90)
    assert compiled.returncode == 0, compiled.stderr.decode()[:4000]
    return binary


def compile_and_run(directory, rust, native, symbols, level, observer):
    (capacity, convert, stride, signed_read, field_end, layout, scan, operator,
     quoted_pin, binary, read_decimal, reserve, operand_guard, call_operands) = symbols
    reference = b"\n".join(emitted_item(native, symbol) for symbol in symbols)
    for index, symbol in enumerate(symbols):
        reference = reference.replace(symbol.encode(), f"reference_{index}".encode())
    check = rf"""
fn main() {{
    match std::env::args().nth(1).as_deref() {{
        Some("deny-owned") => {{ assert!(matches!({reserve}(7649, 37), Ok(Err(37)))); return; }}
        Some("deny-native") => {{ assert!(matches!(reference_11(7649, 37), Ok(Err(37)))); return; }}
        _ => (),
    }}
    for length in [i32::MIN, -7, 0, 4, i32::MAX] {{
        for capacity in [i32::MIN, -7, 0, 4, i32::MAX] {{
            let expected = Ok(i32::from(capacity >= length));
            assert_eq!(reference_0(length, capacity), expected);
            assert_eq!({capacity}(length, capacity), expected);
        }}
    }}
    for index in [i32::MIN, -1, 256, i32::MAX].into_iter().chain(0..=255) {{
        let expected = Ok(if (0..256).contains(&index) {{ 4 + index * 5 }} else {{ -1 }});
        assert_eq!(reference_2(index), expected);
        assert_eq!({stride}(index), expected);
    }}
    for input in [&[][..], &[0, 255, 1, 128][..]] {{
        for offset in [i32::MIN, -1, 0, 1, 2, 3, 4, i32::MAX] {{
            let expected = Ok(usize::try_from(offset).ok().and_then(|i| input.get(i))
                              .copied().map(i32::from).unwrap_or(-1));
            assert_eq!(reference_3(input, offset), expected);
            assert_eq!({signed_read}(input, offset), expected);
        }}
    }}
    for count in [0u32, 1, 4, 5, 255, 256, 65536, 1 << 24, u32::MAX] {{
        let mut input = [0u8; 11];
        input[3..7].copy_from_slice(&count.to_le_bytes());
        for length in 0..=input.len() {{
            let input = &input[..length];
            for start in (0..=12).chain([u64::MAX]) {{
                let expected = usize::try_from(start).ok().and_then(|offset| input.get(offset..))
                    .and_then(|remaining| {{
                        let (prefix, payload) = remaining.split_at_checked(4)?;
                        let count = u32::from_le_bytes(prefix.try_into().ok()?) as usize;
                        (count <= payload.len()).then(|| start + 4 + count as u64)
                    }}).unwrap_or(input.len() as u64 + 1);
                assert_eq!(reference_4(input, start), Ok(expected));
                assert_eq!({field_end}(input, start), Ok(expected));
            }}
        }}
    }}
    for count in [-1, 0, 1, 2, 255, 256, 257] {{
        let exact = 4 + count.max(1) as usize * 5;
        for length in [0, exact - 1, exact, exact + 1] {{
            let input = vec![255u8; length];
            let expected = Ok(i32::from((1..=256).contains(&count) && length == exact));
            assert_eq!(reference_5(&input, count), expected);
            assert_eq!({layout}(&input, count), expected);
        }}
    }}
    for (input, offset, token, expected) in [
        (&b"\t hello!"[..], 0, &b"hello"[..], 7),
        (&b"hello_2"[..], 0, &b"hello"[..], 8),
        (&b"abc\xff"[..], 0, &b"abc"[..], 5),
        (&b" \n+"[..], 1, &b"+"[..], 3),
        (&b"x"[..], u64::MAX, &b""[..], 2),
    ] {{
        assert_eq!(reference_6(input, offset, token), Ok(expected));
        assert_eq!({scan}(input, offset, token), Ok(expected));
    }}
    for (input, offset, expected) in [
        (&b"   +"[..], 0, b'+'), (&b"-"[..], 0, b'-'), (&b" *"[..], 0, b'*'),
        (&b"/"[..], 0, 0), (&b"+"[..], u64::MAX, 0),
    ] {{
        assert_eq!(reference_7(input, offset), Ok(expected));
        assert_eq!({operator}(input, offset), Ok(expected));
    }}
    let pin = [b'0'; 64];
    let mut quoted = vec![b' ', b'"'];
    quoted.extend(pin);
    quoted.push(b'"');
    for (input, offset, expected) in [(&quoted[..], 0, 67), (&quoted[..66], 0, 67), (&quoted[..], 2, 68)] {{
        assert_eq!(reference_8(input, offset, &pin), Ok(expected));
        assert_eq!({quoted_pin}(input, offset, &pin), Ok(expected));
    }}
    for (input, expected) in [
        (&b"{{return left + right;}}"[..], b'+'), (&b"{{ return left * right ; }}"[..], b'*'),
        (&b"{{return left / right;}}"[..], 0), (&b"{{return left + right;}} extra"[..], 0),
    ] {{
        assert_eq!(reference_9(input), Ok(expected));
        assert_eq!({binary}(input), Ok(expected));
    }}
    for (input, number) in [
        (&b"0_i32"[..], Some(0u32)), (&b" 2147483647_i32"[..], Some(2147483647)),
        (&b"2147483648_i32"[..], None), (&b"01_i32"[..], None), (&b"10_i32x"[..], None),
        (&b""[..], None),
    ] {{
        for width in [3, 4, 5] {{
            let mut actual = [0x99u8; 5];
            let mut expected = actual;
            let success = number.filter(|_| width == 4);
            if let Some(value) = success {{ expected[..4].copy_from_slice(&value.to_be_bytes()); }}
            let position = if success.is_some() {{ input.len() }} else {{ input.len() + 1 }} as u64;
            let mut reference = [0x99u8; 5];
            assert_eq!(reference_10(input, 0, &mut reference[..width]), Ok(position));
            assert_eq!({read_decimal}(input, 0, &mut actual[..width]), Ok(position));
            assert_eq!(reference, expected);
            assert_eq!(actual, expected);
        }}
    }}
    let valid = b"{{if length < capacity {{return 0_i32;}} return 1_i32;}}";
    for (width, input, expected) in [
        (4, &valid[..], true), (3, &valid[..], false), (4, &b""[..], false),
    ] {{
        let mut left = [0xff; 4];
        let mut right = left;
        assert_eq!(reference_12(input, &mut left[..width]), Ok(expected));
        assert_eq!({operand_guard}(input, &mut right[..width]), Ok(expected));
        assert_eq!(left, right);
        if expected {{ assert_eq!(right, [0, 1, 0, 1]); }}
    }}
    let implementation = [b'a'; 64];
    let contract = [b'b'; 64];
    let call = format!(r#"{{{{let delta = call("{{}}", "{{}}", left, right); return delta + 1_i32;}}}}"#,
        std::str::from_utf8(&implementation).unwrap(), std::str::from_utf8(&contract).unwrap());
    for (width, input, expected) in [
        (3, call.as_bytes(), true), (2, call.as_bytes(), false), (3, &b""[..], false),
    ] {{
        let mut left = [0xff; 3];
        let mut right = left;
        assert_eq!(reference_13(input, &implementation, &contract, &mut left[..width]), Ok(expected));
        assert_eq!({call_operands}(input, &implementation, &contract, &mut right[..width]), Ok(expected));
        assert_eq!(left, right);
        if expected {{ assert_eq!(right, [0, 1, b'+']); }}
    }}
    for size in [0, 1, 1023] {{
        for allocation in [{reserve}(size, 37), reference_11(size, 37)] {{
            let owner = allocation.unwrap().unwrap();
            assert!(llmlang_allocation_capacity(&owner) >= size as usize);
            assert!(llmlang_allocation_prefix(&owner).is_empty());
        }}
    }}
    for sample in [&[][..], &[0][..], &[0, 255, 1, 128][..]] {{
        let mut actual_input = llmlang_allocate_values(16).unwrap();
        let mut reference_input = llmlang_allocate_values(16).unwrap();
        for &byte in sample {{
            llmlang_allocation_push(&mut actual_input, byte).unwrap();
            llmlang_allocation_push(&mut reference_input, byte).unwrap();
        }}
        let data = llmlang_allocation_prefix(&actual_input).as_ptr();
        let actual = {convert}(actual_input).unwrap();
        let expected = reference_1(reference_input).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual, sample);
        assert_eq!(actual.as_ptr(), data);
    }}
}}
""".encode()
    support = b"type I32 = i32;\n" + ERROR_ABI + RUNTIME
    compiled = build(directory, "callable-consumer", support + reference + b"\n".join(rust) + check, level)
    result = subprocess.run([compiled], capture_output=True, timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (0, b"", b""), result
    for mode in ("deny-owned", "deny-native"):
        denied = subprocess.run([compiled, mode], capture_output=True, timeout=10, env={
            **os.environ, "LD_PRELOAD": str(observer), "LLMLANG_TEST_DENY_BYTES": "7649",
        })
        assert (denied.returncode, denied.stdout, denied.stderr) == (
            0, b"", b"launcher reservation denied\n",
        ), denied


def compile_vectors(directory, emitted, native, members, level, bundle):
    """Use the checked emitted symbols for all owned edges in this closed graph."""
    names = {
        leaf: f"llmlang_source_{members[f'{COMPILER}.{leaf}']['implementation']}"
        for leaf in emitted
    }
    # Keep independent native references and their dependencies under separate
    # symbols. Emitted definitions below use only the emitted owned graph.
    wrapper = b"fn main () { use std :: os :: unix :: ffi :: OsStringExt"
    assert native.count(wrapper) == 1
    reference = native.replace(wrapper, wrapper.replace(b"fn main", b"fn reference_main"), 1)
    error_context = b"pub enum LlmlangError { ArithmeticOverflow , DivisionByZero , InvalidInput }"
    assert reference.count(error_context) == 1
    reference = reference.replace(error_context, error_context[:-2] + b" , AllocationDenied }")
    for leaf, member in sorted(members.items()):
        leaf = leaf.removeprefix(f"{COMPILER}.")
        symbol = f"llmlang_source_{member['implementation']}"
        reference = reference.replace(symbol.encode(), f"reference_{leaf}".encode())
    owned = b"\n".join(value for value in emitted.values())
    archived = archived_function_rows(bundle / COMPILER)

    def byte_literal(data):
        return 'b"' + ''.join(f'\\x{byte:02x}' for byte in data) + '"'

    def named_literal(leaf):
        row = members[f"{COMPILER}.{leaf}"]
        return byte_literal(archived[row["implementation"]][-1].encode())

    reserved = ""
    if "render_reserved" in names:
        frame = b"LSW\x00c\x00\x00\x00\x00"
        for_helper = b"LSW\x00c\x00\x00\x00\x07"
        expected = render(frame, False, 255)
        expected_helper = render(for_helper, True, 255)
        expected_pair = expected_helper + render(frame, False, for_helper[3])
        assert expected.startswith(b"pub fn scalar")
        pinned = b"fn pinned_implementation_contract" + expected[len(b"pub fn scalar"):]
        reserved = rf"""
    let frame = {byte_literal(frame)};
    let helper_frame = {byte_literal(for_helper)};
    for (input, helper, wanted) in [
        (&frame[..], false, &{byte_literal(expected)}[..]),
        (&helper_frame[..], true, &{byte_literal(expected_helper)}[..]),
    ] {{
        let owner = llmlang_allocate_values(164931).unwrap();
        let pointer = llmlang_allocation_prefix(&owner).as_ptr();
        let before = REQUESTS.load(Ordering::Relaxed);
        let emitted = {names['render_reserved']}(input, helper, 255, owner).unwrap().unwrap();
        assert_eq!(REQUESTS.load(Ordering::Relaxed), before);
        assert_eq!(llmlang_allocation_prefix(&emitted).as_ptr(), pointer);
        assert_eq!(llmlang_allocation_prefix(&emitted), wanted);
        let reference = reference_render_reserved(input, helper, 255,
            llmlang_allocate_values(164931).unwrap()).unwrap().unwrap();
        assert_eq!(llmlang_allocation_prefix(&reference), wanted);
    }}
    let pair = llmlang_allocate_values(329862).unwrap();
    let pointer = llmlang_allocation_prefix(&pair).as_ptr();
    let before = REQUESTS.load(Ordering::Relaxed);
    let pair = {names['render_reserved']}(helper_frame, true, 255, pair).unwrap().unwrap();
    let pair = {names['render_reserved']}(frame, false, helper_frame[3], pair).unwrap().unwrap();
    assert_eq!(REQUESTS.load(Ordering::Relaxed), before);
    assert_eq!(llmlang_allocation_prefix(&pair).as_ptr(), pointer);
    assert_eq!(llmlang_allocation_prefix(&pair), {byte_literal(expected_pair)});
    assert!(matches!({names['render_reserved']}(frame, false, 255,
        llmlang_allocate_values(1).unwrap()), Ok(Err(2))));
    let mut output = llmlang_allocate_values(164942 + 22).unwrap();
    llmlang_allocation_push(&mut output, b'!').unwrap();
    DENY.store(164931, Ordering::Relaxed);
    let before = REFUSED.load(Ordering::Relaxed);
    assert_eq!({names['project_helper']}(frame, b"implementation", b"contract", &mut output), Ok(2));
    assert_eq!(REFUSED.load(Ordering::Relaxed), before + 1);
    assert_eq!(llmlang_allocation_prefix(&output), b"!");
    assert_eq!({names['project_helper']}(b"invalid", b"implementation", b"contract", &mut output), Ok(1));
    assert_eq!(llmlang_allocation_prefix(&output), b"!");
    assert_eq!({names['project_helper']}(frame, b"implementation", b"contract", &mut output), Ok(0));
    assert_eq!(llmlang_allocation_prefix(&output), {byte_literal(b"!" + pinned)});
"""
    stride = members[f"{COMPILER}.stride"]
    read = members[f"{COMPILER}.signed_read"]
    links = (stride["implementation"] + stride["contract"] + read["implementation"] + read["contract"]).encode()
    compare = rf"""
use std::alloc::{{GlobalAlloc, Layout, System}};
use std::sync::atomic::{{AtomicUsize, Ordering}};
static DENY: AtomicUsize = AtomicUsize::new(0);
static REFUSED: AtomicUsize = AtomicUsize::new(0);
static REQUESTS: AtomicUsize = AtomicUsize::new(0);
struct FaultAllocator;
impl FaultAllocator {{
    fn deny(size: usize) -> bool {{
        REQUESTS.fetch_add(1, Ordering::Relaxed);
        if DENY.compare_exchange(size, 0, Ordering::Relaxed, Ordering::Relaxed).is_ok() {{
            REFUSED.fetch_add(1, Ordering::Relaxed);
            true
        }} else {{ false }}
    }}
}}
unsafe impl GlobalAlloc for FaultAllocator {{
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {{
        if Self::deny(layout.size()) {{ core::ptr::null_mut() }}
        else {{ unsafe {{ System.alloc(layout) }} }}
    }}
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {{
        unsafe {{ System.dealloc(ptr, layout) }}
    }}
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {{
        if Self::deny(size) {{ core::ptr::null_mut() }}
        else {{ unsafe {{ System.realloc(ptr, layout, size) }} }}
    }}
}}
#[global_allocator]
static ALLOCATOR: FaultAllocator = FaultAllocator;

fn main() {{
    let hint = b"(input: ByteSlice, links: ByteSlice) -> ByteVec";
    let prefix = b"fn lower_authenticated_source(input: &[u8], links: &[u8]) -> Vec<u8> ";
    match std::env::args().nth(1).as_deref() {{
        Some("deny-copy") => {{
            DENY.store(prefix.len(), Ordering::Relaxed);
            let failed = {names['authenticated_source']}(b"", hint);
            assert!(matches!(failed, Err(LlmlangError::AllocationDenied)));
            assert_eq!(REFUSED.load(Ordering::Relaxed), 1);
            return;
        }}
        Some("deny-append") => {{
            DENY.store(prefix.len() + 257, Ordering::Relaxed);
            let failed = {names['authenticated_source']}(&[b'x'; 257], hint);
            assert!(matches!(failed, Err(LlmlangError::AllocationDenied)));
            assert_eq!(REFUSED.load(Ordering::Relaxed), 1);
            return;
        }}
        _ => (),
    }}
    for (source, wanted) in [
        (&b""[..], &b""[..]),
        (&b"{{ slice::len(input) }}"[..], &b"{{ <[_]>::len(input) }}"[..]),
        (&br#"{{ "slice::len(" }}"#[..], &br#"{{ "slice::len(" }}"#[..]),
    ] {{
        let mut expected = prefix.to_vec();
        expected.extend_from_slice(wanted);
        assert_eq!(reference_authenticated_source(source, hint), Ok(expected.clone()));
        assert_eq!({names['authenticated_source']}(source, hint), Ok(expected));
    }}
    let pin = [b'0'; 64];
    for sample in [&b""[..], &b"x"[..], &b"{{ return input[0] as I32; }}"[..]] {{
        assert_eq!({names['emit_read']}(sample), reference_emit_read(sample));
        assert_eq!({names['emit_offset']}(sample), reference_emit_offset(sample));
        assert_eq!({names['emit_join']}(sample, &pin), reference_emit_join(sample, &pin));
        assert_eq!({names['emit_validator']}(sample, &pin), reference_emit_validator(sample, &pin));
        assert_eq!({names['rewrite_launcher']}(sample), reference_rewrite_launcher(sample));
        assert_eq!({names['rewrite_renderer']}(sample), reference_rewrite_renderer(sample));
        assert_eq!({names['row_projector']}(sample, &pin, &pin, &pin, 4, &pin),
                   reference_row_projector(sample, &pin, &pin, &pin, 4, &pin));
        assert_eq!({names['project_call']}(sample), reference_project_call(sample));
        assert_eq!({names['validator']}(sample, 255), reference_validator(sample, 255));
        assert_eq!({names['command_dispatch']}(sample, &pin, &pin, &pin, &pin, false),
                   reference_command_dispatch(sample, &pin, &pin, &pin, &pin, false));
        assert_eq!({names['command_full']}(sample, &pin, &pin, &pin, &pin),
                   reference_command_full(sample, &pin, &pin, &pin, &pin));
        assert_eq!({names['command_leaf']}(sample), reference_command_leaf(sample));
        assert_eq!({names['command_multi']}(sample, b"", &pin, &pin, &pin, false),
                   reference_command_multi(sample, b"", &pin, &pin, &pin, false));
        assert_eq!({names['guard_dispatch']}(sample, &pin, &pin, &pin, &pin),
                   reference_guard_dispatch(sample, &pin, &pin, &pin, &pin));
        assert_eq!({names['guard_rewrite']}(sample, b"", &pin, &pin, &pin),
                   reference_guard_rewrite(sample, b"", &pin, &pin, &pin));
    }}
    {reserved}
    let named_reader = {named_literal('signed_read')};
    let named_stride = {named_literal('stride')};
    let named_layout = {named_literal('layout')};
    let links = b"{links.decode()}";
    for (product, reference, prefix) in [
        ({names['emit_read']}(named_reader), reference_emit_read(named_reader), &b"LSR"[..]),
        ({names['emit_offset']}(named_stride), reference_emit_offset(named_stride), &b"LSX"[..]),
        ({names['emit_join']}(named_layout, links), reference_emit_join(named_layout, links), &b"pub fn scalar"[..]),
    ] {{
        assert_eq!(product, reference);
        assert!(product.unwrap().starts_with(prefix));
    }}
}}
""".encode()
    compiler = build(directory, "vector-consumer",
                     reference + b"\n" + VECTOR_RUNTIME + b"\n" + owned + b"\n" + compare, level)
    result = subprocess.run([compiler], capture_output=True, timeout=15)
    assert (result.returncode, result.stdout, result.stderr) == (0, b"", b""), result
    for label in ("deny-copy", "deny-append"):
        denied = subprocess.run([compiler, label], capture_output=True, timeout=15)
        assert (denied.returncode, denied.stdout, denied.stderr) == (0, b"", b""), denied


def requested_scope(scope):
    assert scope in (["", ""], ["x86_64", "linux"])
    return "portable" if scope == ["", ""] else "linux-x86_64"


def emission_controls(executable, unit, cases, pin, members, directory, observer, level, owner=False, hosted=False):
    scope = {
        "capacity": "portable", "convert_reserved_output": "linux-x86_64",
        "stride": "portable", "signed_read": "portable", "field_end": "portable",
        "layout": "portable", "scan": "portable", "operator": "portable",
        "quoted_pin": "portable", "binary": "portable", "read_decimal": "portable",
        "reserve_output": "linux-x86_64", "operand_guard": "portable", "call_operands": "portable",
    }
    previous = tuple(scope)
    extended = (*VECTOR_MEMBERS, *OWNER_MEMBERS) if owner else VECTOR_MEMBERS
    scope.update((leaf, "linux-x86_64") for leaf in extended)
    if hosted:
        scope.update((leaf, "linux-x86_64") for leaf in ("main", "rewrite_prefix", "run_frame"))
    results = {}
    by_name = {}
    items = []
    symbols = []
    bundle = cases["exact"][0]
    for leaf, wanted in scope.items():
        name = f"{COMPILER}.{leaf}"
        member = members[name]
        assert requested_scope(member["scope"]) == wanted
        arguments = ["--emit-package-callable", bundle, pin, name, member["implementation"], wanted]
        results[leaf], emitted = probe(executable, arguments, directory, f"emit-{leaf}")
        symbol = f"llmlang_source_{member['implementation']}"
        assert emitted.returncode == 0 and not emitted.stderr and emitted.stdout.startswith(f"pub fn {symbol}(".encode())
        assert b"core::result::Result<" in emitted.stdout
        by_name[leaf] = emitted.stdout
        if leaf in previous:
            symbols.append(symbol)
            items.append(emitted.stdout)

    if owner:
        for leaf in OWNER_MEMBERS:
            member = members[f"{COMPILER}.{leaf}"]
            append, = (
                call for call in member["calls"]
                if call["binding"] and call["binding"]["interface"]["name"] == "stdlib.append_bytes"
            )
            assert f"llmlang_source_{append['callee_impl_hash']}(".encode() in by_name[leaf]
    compile_and_run(directory, items, unit, symbols, level, observer)
    closed = {leaf: by_name[leaf] for leaf in (*previous, *extended)}
    compile_vectors(directory, closed, unit, members, level, bundle)
    name = f"{COMPILER}.capacity"
    implementation = members[name]["implementation"]
    normal = ["--emit-package-callable", bundle, pin, name, implementation, "portable"]
    rejected = {
        "wrong-implementation": [*normal[:4], "0" * 64, "portable"],
        "wrong-scope": [*normal[:5], "linux-x86_64"],
        "wrong-version": [*normal[:2], "0" * 64, *normal[3:]],
        "unauthenticated-handoff": [INTERNAL, implementation, "(a: I32, b: I32) -> I32", "{return a;}"],
    }
    for path in ("wrong-provider-content", "malformed-index", "changed-text-same-claimed-identity"):
        rejected[path] = ["--emit-package-callable", cases[path][0], *normal[2:]]
    if owner:
        renderer = f"{COMPILER}.render_reserved"
        member = members[renderer]
        for path in ("wrong-provider-index", "wrong-provider-content", "missing-transitive-provider"):
            rejected[f"renderer-{path}"] = [
                "--emit-package-callable", cases[path][0], pin, renderer, member["implementation"], scope["render_reserved"],
            ]
    for fullname, owner in members.items():
        leaf = fullname.removeprefix(f"{COMPILER}.")
        if leaf not in scope:
            rejected[leaf] = ["--emit-package-callable", bundle, pin, fullname, owner["implementation"],
                              requested_scope(owner["scope"])]
    for label, args in rejected.items():
        results[label], result = probe(executable, args, directory, f"emit-refuse-{label}")
        assert (result.returncode, result.stdout, result.stderr) == (1, b"", b""), label

    # The selected emitted item is larger than the handoff argument copies.
    for leaf in ("capacity", "field_end"):
        member_name = f"{COMPILER}.{leaf}"
        member = members[member_name]
        args = ["--emit-package-callable", bundle, pin, member_name, member["implementation"], scope[leaf]]
        size = len(items[list(scope).index(leaf)])
        env = {**os.environ, "LD_PRELOAD": str(observer), "LLMLANG_TEST_DENY_BYTES": str(size)}
        denied = subprocess.run([executable, *args], capture_output=True, timeout=20, env=env)
        assert (denied.returncode, denied.stdout, denied.stderr) == (2, b"", b"launcher reservation denied\n"), denied
        results[f"{leaf}-output-reservation-denial"] = {"status": 2, "bytes": size, "output_bytes": 0}
    return results


def syntax_controls(unit, directory, owner_profile=False):
    """Invoke the same named launcher on raw controls only in an isolated test image."""
    wrapper = b"fn main () { use std :: os :: unix :: ffi :: OsStringExt"
    assert unit.count(wrapper) == 1
    patched = unit.replace(wrapper, wrapper.replace(b"fn main", b"fn checked_package_main"), 1) + b"""
fn main() {
    use std::os::unix::ffi::OsStringExt;
    std::process::exit(llmlang_main(std::env::args_os().skip(1).map(OsStringExt::into_vec).collect()));
}
"""
    harness = build(directory, "syntax-probe", patched, 0)
    signature = "(a: I32, b: I32) -> I32"
    owner = "(input: Allocation<U8>) -> ByteVec"
    pin = "a" * 64
    cases = {
        "shared-multiple-guards": (signature, "{ if a <= b { return b; } if b != a {return 5_i32;} return a; }", 0),
        "overflowing-literal": (signature, "{ return 2147483648_i32; }", 1),
        "negative-overflowing-literal": (signature, "{ return -2147483649_i32; }", 1),
        "unknown-binding": (signature, "{return other;}", 1),
        "wrong-index-type": ("(data: ByteSlice, i: I32) -> U8", "{data[i]}", 1),
        "wrong-index-base": ("(data: USize, i: USize) -> U8", "{data[i]}", 1),
        "wrong-short-circuit-type": (signature, "{if a || b {return a;} return b;}", 1),
        "mixed-arithmetic-types": (signature, "{return a + 1_u8;}", 1),
        "unmatched-index": ("(data: ByteSlice, i: USize) -> I32", "{data[i) as I32}", 1),
        "wrong-exact-call-pins": (signature, f'{{call("{pin}", "{pin}", a)}}', 1),
        "wrong-explicit-literal-type": (signature, "{return 4_u64;}", 1),
        "bad-type": ("(a: U32, b: I32) -> I32", "{return a;}", 1),
        "missing-terminal-return": (signature, "{ if a > b { return a; } }", 1),
        "unknown-operation": (owner, "{ allocation::copy_values(input) }", 1),
        "owner-borrow": (owner, "{ allocation::into_values(&input) }", 1),
        "double-transfer": (owner, "{ allocation::into_values(input); allocation::into_values(input) }", 1),
    }
    if owner_profile:
        borrowed = '(input: "&mut Allocation<U8>") -> USize'
        cases.update({
            "allocation-query-scalar": ("(input: USize) -> USize", "{ allocation::len(input) }", 1),
            "allocation-query-no-argument": (borrowed, "{ allocation::len() }", 1),
            "allocation-query-result-type": (borrowed, "{ return allocation::capacity(input) == 0; }", 1),
            "wrong-borrowed-allocation-type": ("(input: ByteSlice) -> USize", "{ allocation::len(input) }", 1),
        })
    records = {}
    for label, (prototype, body, expected) in cases.items():
        records[label], result = probe(harness, [INTERNAL, pin, prototype, body, b"\x01"], directory, label)
        assert result.returncode == expected and not result.stderr, label
        if expected:
            assert not result.stdout, label
        else:
            symbol = f"llmlang_source_{pin}"
            consumer = (ERROR_ABI + result.stdout + f"""
fn main() {{
    assert_eq!({symbol}(5, 6), Ok(6));
    assert_eq!({symbol}(3, 3), Ok(3));
    assert_eq!({symbol}(20, 19), Ok(5));
}}
""".encode())
            binary = build(directory, "shared-guard-consumer", consumer, 0)
            assert subprocess.run([binary], capture_output=True, timeout=10, check=True).stdout == b""
    runtime_cases = {
        "minimum-signed-literal": (signature, "{-2147483648_i32}", "(0, 0)", "Ok(i32::MIN)"),
        "typed-shadowing": (signature, "{let b = [2_u8; 2]; return a + (b[0] as I32);}",
                            "(5, 99)", "Ok(7)"),
        "checked-addition": (signature, "{a + b}", "(i32::MAX, 1)", "Err(LlmlangError::ArithmeticOverflow)"),
        "checked-subtraction": (signature, "{a - b}", "(i32::MIN, 1)", "Err(LlmlangError::ArithmeticOverflow)"),
        "checked-multiplication": (signature, "{a * b}", "(i32::MAX, 2)", "Err(LlmlangError::ArithmeticOverflow)"),
        "checked-index": ("(data: ByteSlice, i: USize) -> U8", "{data[i]}", "(&[], 0)", "Err(LlmlangError::InvalidInput)"),
        "fixed-byte-array": (signature, "{let mut bytes = [0_u8; 4]; bytes[2] = 1; return bytes[2] as I32;}",
                             "(0, 0)", "Ok(1)"),
        "fixed-bool-array": ("() -> Bool", "{let mut flags = [false; 3]; flags[1] = true; flags[1]}",
                             "()", "Ok(true)"),
        "checked-fixed-array": (signature, "{let bytes = [0_u8; 2]; return bytes[2] as I32;}",
                                "(0, 0)", "Err(LlmlangError::InvalidInput)"),
        "short-circuit-index": ("(data: ByteSlice, n: USize) -> Bool",
                                "{n > 0 || data[n] as USize == 0}", "(&[], 1)", "Ok(true)"),
    }
    for label, (prototype, body, args, outcome) in runtime_cases.items():
        records[label], result = probe(harness, [INTERNAL, pin, prototype, body, b"\x01"], directory, label)
        assert result.returncode == 0 and not result.stderr and result.stdout, label
        consumer = ERROR_ABI + result.stdout + (
            f"fn main() {{ assert_eq!(llmlang_source_{pin}{args}, {outcome}); }}".encode()
        )
        binary = build(directory, f"{label}-consumer", consumer, 0)
        assert subprocess.run([binary], capture_output=True, timeout=10, check=True).stdout == b""
    direct = f'{{ return call("{pin}", "{pin}", a); }}'
    ticket = b"\x01" + pin.encode() * 2 + bytes([1, 1, 1]) + b" " * (15 + 96)
    call_inputs = [
        ("exact-call", direct, ticket, 0),
        ("wrong-call-contract", direct.replace(f', "{pin}"', f', "{"b" * 64}"'), ticket, 1),
        ("wrong-call-provider", direct.replace(f'("{pin}"', f'("{"b" * 64}"'), ticket, 1),
        ("wrong-call-argument", direct.replace(", a)", ", 2_u8)"), ticket, 1),
        ("wrong-call-arity", direct.replace(", a)", ", a, b)"), ticket, 1),
        ("truncated-call-ticket", direct, ticket[:-1], 1),
    ]
    for label, body, pins, expected in call_inputs:
        records[label], result = probe(harness, [INTERNAL, "c" * 64, signature, body, pins],
                                       directory, label)
        assert (result.returncode, bool(result.stdout), result.stderr) == (expected, not expected, b""), label
    if owner_profile:
        prototype = '(dest: "&mut Allocation<U8>", input: ByteSlice) -> Bool'
        source = "{ stdlib::append_bytes(dest, input) }"
        bindings = b"stdlibappend_bytes"
        ticket = b"\x01" + pin.encode() * 2 + bytes([5, 2, 25, 4]) + b" " * 14
        ticket += bytes([6, 12]) + bindings + b" " * (94 - len(bindings))
        for label, body, selected in [
            ("wrong-qualified-name", source.replace("append_bytes", "write_bytes"), ticket),
            ("wrong-exclusive-argument", source.replace("dest, input", "input, input"), ticket),
            ("missing-allocation-provider", source, b"\x01"),
        ]:
            records[label], result = probe(harness, [INTERNAL, pin, prototype, body, selected], directory, label)
            assert (result.returncode, result.stdout, result.stderr) == (1, b"", b""), label
    first = [pin, signature, "{ return a; }", b"\x01"]
    second = ["b" * 64, signature, "{ return b; }", b"\x01"]
    records["complete-batch"], result = probe(harness, [INTERNAL, *first, *second], directory, "complete-batch")
    assert result.returncode == 0 and result.stdout.count(b"pub fn llmlang_source_") == 2
    second[2] = "{ return 2147483648_i32; }"
    records["declined-batch"], result = probe(harness, [INTERNAL, *first, *second], directory, "declined-batch")
    assert (result.returncode, result.stdout, result.stderr) == (1, b"", b"")
    (directory / "syntax-controls.json").write_text(json.dumps(records, sort_keys=True, indent=2) + "\n")
