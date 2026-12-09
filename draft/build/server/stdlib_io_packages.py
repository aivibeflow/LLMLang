"""Publish one stdlib.io version for Linux x86-64 and Apple Silicon.

Run against a daemon through the bundled client's daemon manager:
`stdlib_io_packages.py --state-dir PATH --server BIN` ensures a daemon for
the state directory (starting one from BIN when none is running) and
publishes `stdlib` into its catalog. A manager-started daemon uses the
default memory store, so the publication lives for that daemon's lifetime
and this CLI is one-shot per catalog: committing the same stdlib version
into a catalog that already holds it fails with `Conflict` (the version
already identifies another snapshot). To publish into a catalog that
survives daemon restarts, start a persistent daemon yourself
(`--state-store json` or `sqlite`) and pass its state directory. The
`publish` function takes a parsed MCP caller and stays the entry point for
the integration suites.
"""

import argparse

from decimal_package import stdlib_decimal_declarations
import json
from pathlib import Path

from mcp_client import connect_state_dir


DRAFT = Path(__file__).resolve().parents[2]
EDITION = "2.5.8.1.1"
VERSION = "0.9.21"
DEPENDENCIES = {
    "builtin": "0.4.15",
    "syscalls": "v6.12-22",
}

TARGET = {"arch": "x86_64", "os": "linux"}
DARWIN_TARGET = {"arch": "aarch64", "os": "macos"}
LINUX_BASE_VERSION = "0.9.41"
UNIFIED_VERSION = "0.9.42"
DARWIN_BOUNDARY_VERSION = "0.3.0"
DARWIN_BUILTIN_VERSION = "0.4.32"
FILE = "Structure<stdlib.File>"
FILE_BORROW = json.dumps({"borrow": "exclusive", "type": FILE}, separators=(",", ":"))
UNSIGNED_ABS_BODY = """{
    total_scalar({
        if value >= 0 {
            let nonnegative: U64 = value;
            return nonnegative;
        }
        let one_less: U64 = 0 - (value + 1);
        return one_less + 1u64;
    })
}"""
POSITION_BODY = """{
    let mut index: Usize = 0;
    let length = slice::len(value);
    while index < length {
        if predicate(&value[index]) { return Some(index); }
        index = index + 1;
    }
    None
}"""
POSITION_ITER_BODY = """{
    let mut index: Usize = 0;
    for item in value {
        if predicate(item) { return Some(index); }
        index = index + 1;
    }
    None
}"""


ITER_BODY = """{
    let mut index: Usize = 0;
    let length = slice::len(value);
    iterator::from_fn(move || {
        if index == length { return None; }
        let item = &value[index];
        index = index + 1;
        Some(item)
    })
}"""


def iter_declarations(body=ITER_BODY):
    contract = {"local": "cursor_contract"}
    return [
        {"op": "put_contract", "id": "cursor_contract", "rules": [
            {"kind": "ensures", "predicate": "enumerates_slice(value)"},
        ]},
        {"op": "put_function", "id": "cursor", "signature": "<T>(value: Sequence<T>) -> Iterator<Shared<T>>",
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "cursor_api", "name": "stdlib.iter", "public_contract": contract},
        {"op": "bind", "interface": {"local": "cursor_api"}, "implementation": {"local": "cursor"},
         "expected_implementation": None},
    ]


ITER_MUT_BODY = """{
    let mut remaining = Some(value);
    iterator::from_fn(move || {
        let Some(rest) = option::take(&mut remaining) else { return None; };
        let Some((item, tail)) = slice::split_first_mut(rest) else { return None; };
        remaining = Some(tail);
        Some(item)
    })
}"""


def iter_mut_declarations(body=ITER_MUT_BODY):
    contract = {"local": "mut_cursor_contract"}
    return [
        {"op": "put_contract", "id": "mut_cursor_contract", "rules": [
            {"kind": "ensures", "predicate": "enumerates_mut_slice(value)"},
        ]},
        {"op": "put_function", "id": "mut_cursor",
         "signature": "<T>(value: MutSequence<T>) -> Iterator<Exclusive<T>>",
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "mut_cursor_api", "name": "stdlib.iter_mut",
         "public_contract": contract},
        {"op": "bind", "interface": {"local": "mut_cursor_api"},
         "implementation": {"local": "mut_cursor"}, "expected_implementation": None},
    ]


ZIP_BODY = """{
    let mut left = left;
    let mut right = iterator::into_iter(right);
    iterator::from_fn(move || {
        for a in &mut left {
            for b in &mut right { return Some((a, b)); }
            return None;
        }
        None
    })
}"""


SPLIT_BODY = """{
    let length = slice::len(value);
    let mut start: Usize = 0;
    let mut done = false;
    iterator::from_fn(move || {
        if done { return None; }
        let mut end: Usize = start;
        while end < length {
            if predicate(&value[end]) {
                let segment = &value[start..end];
                start = end + 1;
                return Some(segment);
            }
            end = end + 1;
        }
        done = true;
        Some(&value[start..length])
    })
}"""


def zip_declarations(body=ZIP_BODY):
    contract = {"local": "zip_contract"}
    return [
        {"op": "put_contract", "id": "zip_contract", "rules": [
            {"kind": "ensures", "predicate": "pairs_in_order(left, right)"},
        ]},
        {"op": "put_function", "id": "zip",
         "signature": "<T, U>(left: Iterator<T>, right: IntoIterator<U>) -> Iterator<Pair<T,U>>",
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "zip_api", "name": "stdlib.zip", "public_contract": contract},
        {"op": "bind", "interface": {"local": "zip_api"}, "implementation": {"local": "zip"},
         "expected_implementation": None},
    ]


FILTER_BODY = """{
    let mut value = value;
    let mut predicate = predicate;
    iterator::from_fn(move || {
        for item in &mut value {
            if predicate(&item) { return Some(item); }
        }
        None
    })
}"""


def filter_declarations(body=FILTER_BODY):
    contract = {"local": "filter_contract"}
    return [
        {"op": "put_contract", "id": "filter_contract", "rules": [
            {"kind": "ensures", "predicate": "filters_in_order(value, predicate)"},
        ]},
        {"op": "put_function", "id": "filter",
         "signature": "<T>(value: Iterator<T>, predicate: CallableMut<Shared<T>,Bool>) -> Iterator<T>",
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "filter_api", "name": "stdlib.filter", "public_contract": contract},
        {"op": "bind", "interface": {"local": "filter_api"}, "implementation": {"local": "filter"},
         "expected_implementation": None},
    ]


def split_declarations(body=SPLIT_BODY):
    contract = {"local": "split_contract"}
    return [
        {"op": "put_contract", "id": "split_contract", "rules": [
            {"kind": "ensures", "predicate": "splits_slice(value, predicate)"},
        ]},
        {"op": "put_function", "id": "split", "signature":
         "<T>(value: Sequence<T>, predicate: CallableMut<Shared<T>,Bool>) -> Iterator<Sequence<T>>",
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "split_api", "name": "stdlib.split", "public_contract": contract},
        {"op": "bind", "interface": {"local": "split_api"}, "implementation": {"local": "split"},
         "expected_implementation": None},
    ]


APPEND_BYTE_SIGNATURE = '(dst: "&mut [U8]", prefix: Usize, byte: U8) -> Usize'
APPEND_BYTE_BODY = """{
    let capacity = slice::len(dst);
    if prefix < capacity {
        dst[prefix] = byte;
        prefix + 1
    } else {
        prefix
    }
}"""


def append_byte_declarations(body=APPEND_BYTE_BODY):
    contract = {"local": "append_byte_contract"}
    return [
        {"op": "put_contract", "id": "append_byte_contract", "rules": [
            {"kind": "ensures", "predicate": "append_initialized_byte(dst, prefix, byte)"},
        ]},
        {"op": "put_function", "id": "append_byte", "signature": APPEND_BYTE_SIGNATURE,
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "append_byte_api", "name": "stdlib.append_byte",
         "public_contract": contract},
        {"op": "bind", "interface": {"local": "append_byte_api"},
         "implementation": {"local": "append_byte"}, "expected_implementation": None},
    ]


COPY_BYTES_BODY = """{
    let room = allocation::capacity(output) - allocation::len(output);
    if slice::len(input) > room { return false; }
    for byte in input {
        if let Err(_) = allocation::push(output, *byte) { return false; }
    }
    true
}"""


def copy_bytes_declarations(body=COPY_BYTES_BODY, *, package_name="stdlib"):
    contract = {"local": "copy_bytes_contract"}
    return [
        {"op": "put_contract", "id": "copy_bytes_contract", "rules": [{
            "kind": "ensures", "predicate": "appends_bytes_within_capacity(output, input)",
        }]},
        {"op": "put_function", "id": "copy_bytes",
         "signature": '(output: "&mut Allocation<U8>", input: Sequence<U8>) -> Bool',
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "copy_bytes_api", "name": f"{package_name}.append_bytes",
         "public_contract": contract},
        {"op": "bind", "interface": {"local": "copy_bytes_api"},
         "implementation": {"local": "copy_bytes"}, "expected_implementation": None},
    ]


JOIN_BYTES_SIGNATURE = "(values: Sequence<ByteVec>, separator: U8) -> ByteVec"
JOIN_BYTES_BODY = """{
    let maximum: Usize = !0usize;
    let mut capacity: Usize = 0;
    let mut has_previous = false;
    for value in values {
        if has_previous {
            if capacity == maximum { builtin::trap(); }
            capacity = capacity + 1;
        }
        let count = slice::len(value);
        if count > maximum - capacity { builtin::trap(); }
        capacity = capacity + count;
        has_previous = true;
    }
    let mut output: Allocation<U8> = allocation::values(capacity);
    has_previous = false;
    for value in values {
        if has_previous {
            if let Err(_) = allocation::push(&mut output, separator) { builtin::trap(); }
        }
        if !stdlib::append_bytes(&mut output, value) { builtin::trap(); }
        has_previous = true;
    }
    allocation::into_values(output)
}"""


def join_bytes_declarations(body=JOIN_BYTES_BODY):
    contract = {"local": "join_bytes_contract"}
    return [
        {"op": "put_contract", "id": "join_bytes_contract", "rules": [{
            "kind": "ensures", "predicate": "joins_byte_sequences(values, separator)",
        }]},
        {"op": "put_function", "id": "join_bytes", "signature": JOIN_BYTES_SIGNATURE,
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "join_bytes_api", "name": "stdlib.join",
         "public_contract": contract},
        {"op": "bind", "interface": {"local": "join_bytes_api"},
         "implementation": {"local": "join_bytes"}, "expected_implementation": None},
    ]


TO_VEC_SIGNATURE = "<T>(value: CloneSequence<T>) -> Vector<T>"
TO_VEC_BODY = """{
    let mut output = allocation::values(slice::len(value));
    for element in value {
        if let Err(_) = allocation::push(&mut output, value::clone(element)) { builtin::trap(); }
    }
    allocation::into_values(output)
}"""


def to_vec_declarations(body=TO_VEC_BODY, *, copy_only=False):
    contract = {"local": "to_vec_contract"}
    signature = TO_VEC_SIGNATURE
    predicate = "clones_sequence(value)"
    if copy_only:
        signature = signature.replace("CloneSequence", "CopySequence")
        predicate = "copies_sequence(value)"
    return [
        {"op": "put_contract", "id": "to_vec_contract", "rules": [{
            "kind": "ensures", "predicate": predicate,
        }]},
        {"op": "put_function", "id": "to_vec", "signature": signature,
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "to_vec_api", "name": "stdlib.to_vec",
         "public_contract": contract},
        {"op": "bind", "interface": {"local": "to_vec_api"},
         "implementation": {"local": "to_vec"}, "expected_implementation": None},
    ]


EXTEND_FROM_SLICE_SIGNATURE = "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit"
EXTEND_FROM_SLICE_BODY = """{
    vector::reserve(output, slice::len(source));
    for element in source {
        vector::push(output, value::clone(element));
    }
}"""


OWN_TEXT_BODY = """{
    let bytes = text::bytes(value);
    let mut owner: Allocation<U8> = allocation::values(slice::len(bytes));
    if !stdlib::append_bytes(&mut owner, bytes) { builtin::trap(); }
    match allocation::into_utf8(owner) {
        Ok(text) => text,
        Err(_) => builtin::trap(),
    }
}"""


def extend_from_slice_declarations(body=EXTEND_FROM_SLICE_BODY):
    contract = {"local": "extend_from_slice_contract"}
    return [
        {"op": "put_contract", "id": "extend_from_slice_contract", "rules": [{
            "kind": "ensures", "predicate": "appends_clones_in_order(output, source)",
        }]},
        {"op": "put_function", "id": "extend_from_slice", "signature": EXTEND_FROM_SLICE_SIGNATURE,
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "extend_from_slice_api", "name": "stdlib.extend_from_slice",
         "public_contract": contract},
        {"op": "bind", "interface": {"local": "extend_from_slice_api"},
         "implementation": {"local": "extend_from_slice"}, "expected_implementation": None},
    ]


PUSH_VALUE_SIGNATURE = "<T>(output: MutVector<T>, value: T) -> Unit"
PUSH_VALUE_BODY = """{
    vector::reserve(output, 1);
    vector::push(output, value);
}"""


def push_value_declarations(body=PUSH_VALUE_BODY):
    contract = {"local": "push_value_contract"}
    return [
        {"op": "put_contract", "id": "push_value_contract", "rules": [{
            "kind": "ensures", "predicate": "moves_to_vector_tail(output, value)",
        }]},
        {"op": "put_function", "id": "push_value", "signature": PUSH_VALUE_SIGNATURE,
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "push_value_api", "name": "stdlib.push_value",
         "public_contract": contract},
        {"op": "bind", "interface": {"local": "push_value_api"},
         "implementation": {"local": "push_value"}, "expected_implementation": None},
    ]


APPEND_TEXT_BODY = """{
    let bytes = text::bytes(other);
    let mut owner = text::take_bytes(value);
    allocation::reserve(&mut owner, slice::len(bytes));
    if !stdlib::append_bytes(&mut owner, bytes) { builtin::trap(); }
    *value = match allocation::into_utf8(owner) {
        Ok(text) => text,
        Err(_) => builtin::trap(),
    };
}"""


PUSH_CHAR_BODY = """{
    let mut buffer = [0u8; 4];
    let encoded = text::encode_scalar(other, &mut buffer);
    stdlib::push_str(value, encoded);
}"""


def text_declarations(*, owned=OWN_TEXT_BODY, appended=APPEND_TEXT_BODY, pushed=PUSH_CHAR_BODY):
    for name, signature, body, predicate in (
        ("to_owned", "(value: Utf8) -> Text", owned, "owns_utf8_copy(value)"),
        ("push_str", '(value: "&mut Text", other: Utf8) -> Unit', appended, "appends_utf8(value, other)"),
        ("push_char", '(value: "&mut Text", other: Char) -> Unit', pushed, "appends_utf8_scalar(value, other)"),
    ):
        contract = {"local": name + "_contract"}
        yield {"op": "put_contract", "id": name + "_contract", "rules": [
            {"kind": "ensures", "predicate": predicate},
        ]}
        yield {"op": "put_function", "id": name, "signature": signature,
               "canonical_body": body, "provided_contract": contract}
        yield {"op": "put_interface", "id": name + "_api", "name": "stdlib." + name,
               "public_contract": contract}
        yield {"op": "bind", "interface": {"local": name + "_api"},
               "implementation": {"local": name}, "expected_implementation": None}


NEXT_SIGNATURE = "<T>(value: MutIterator<T>) -> Option<T>"
NEXT_BODY = """{
    for item in value {
        return Some(item);
    }
    None
}"""


def next_declarations(body=NEXT_BODY):
    contract = {"local": "next_contract"}
    return [
        {"op": "put_contract", "id": "next_contract", "rules": [
            {"kind": "ensures", "predicate": "first_iterator_event(value)"},
        ]},
        {"op": "put_function", "id": "next", "signature": NEXT_SIGNATURE,
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "next_api", "name": "stdlib.next", "public_contract": contract},
        {"op": "bind", "interface": {"local": "next_api"}, "implementation": {"local": "next"},
         "expected_implementation": None},
    ]


def checked_arithmetic_declarations():
    for operation, operator in (("add", "+"), ("sub", "-"), ("mul", "*")):
        name = f"checked_{operation}"
        expression = f"value {operator} other"
        contract = {"local": name + "_contract"}
        yield {"op": "put_contract", "id": contract["local"], "rules": [
            {"kind": "ensures", "predicate": f"result == {expression}"},
            {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
            {"kind": "error_guard", "error_label": "ArithmeticOverflow",
             "predicate": f"{expression} < integer_min or {expression} > integer_max"},
        ]}
        yield {"op": "put_function", "id": name,
               "signature": "<T>(value: FixedInteger<T>, other: T) -> Option<T>",
               "canonical_body": f"{{ return try_arithmetic({expression}); }}",
               "provided_contract": contract}
        yield {"op": "put_interface", "id": name + "_api", "name": f"stdlib.{name}",
               "public_contract": contract}
        yield {"op": "bind", "interface": {"local": name + "_api"},
               "implementation": {"local": name}, "expected_implementation": None}


def unsigned_abs_declarations():
    contract = {"local": "unsigned_abs_contract"}
    return [
        {"op": "put_contract", "id": "unsigned_abs_contract", "rules": [
            {"kind": "ensures",
             "predicate": "(value < 0 and result == -value) or (value >= 0 and result == value)"},
        ]},
        {"op": "put_function", "id": "unsigned_abs", "signature": "(value: I64) -> U64",
         "canonical_body": UNSIGNED_ABS_BODY, "provided_contract": contract},
        {"op": "put_interface", "id": "unsigned_abs_api", "name": "stdlib.unsigned_abs",
         "public_contract": contract},
        {"op": "bind", "interface": {"local": "unsigned_abs_api"},
         "implementation": {"local": "unsigned_abs"}, "expected_implementation": None},
    ]


def position_declarations(body=POSITION_BODY, iterator_body=POSITION_ITER_BODY):
    contract = {"local": "position_contract"}
    declarations = [
        {"op": "put_contract", "id": "position_contract", "rules": [
            {"kind": "ensures", "predicate": "first_observation(value, predicate)"},
        ]},
    ]
    for name, sequence, predicate, source in (
        ("position", "Sequence<T>", "Shared<T>", body),
        ("position_iter", "MutIterator<T>", "T", iterator_body),
    ):
        interface = f"{name}_interface"
        signature = f"<T>(value: {sequence}, predicate: CallableMut<{predicate},Bool>) -> Option<Usize>"
        declarations.extend([
            {"op": "put_function", "id": name, "signature": signature,
             "canonical_body": source, "provided_contract": contract},
            {"op": "put_interface", "id": interface, "name": f"stdlib.{name}",
             "public_contract": contract},
            {"op": "bind", "interface": {"local": interface}, "implementation": {"local": name},
             "expected_implementation": None},
        ])
    return declarations

FIRST_BYTE = """{
    let mut index: Usize = 0;
    let length = slice::len(bytes);
    while index < length {
        if bytes[index] == needle { return Some(index); }
        index = index + 1;
    }
    None
}"""


def first_byte_declarations(name, body=FIRST_BYTE):
    contract = {"local": "first_byte_contract"}
    return [
        {"op": "put_contract", "id": "first_byte_contract", "rules": [
            {"kind": "ensures", "predicate": "first_byte(bytes, needle)"},
        ]},
        {"op": "put_function", "id": "first_byte", "signature": "(bytes: ByteSlice, needle: U8) -> Option<Usize>",
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "first_byte_api", "name": f"{name}.first_byte",
         "public_contract": contract},
        {"op": "bind", "interface": {"local": "first_byte_api"}, "implementation": {"local": "first_byte"},
         "expected_implementation": None},
    ]


OWNED_C_STRING_BODY = """{
    let mut buffer: Allocation<U8> = allocation::values(slice::len(input) + 1);
    let nul_position = @first_byte@(input, 0u8);
    if !@append_bytes@(&mut buffer, input) { builtin::trap(); }
    match nul_position {
        Some(position) => c_string::nul_error(buffer, position),
        None => {
            if !@append_bytes@(&mut buffer, &[0u8]) { builtin::trap(); }
            c_string::from_terminated(buffer)
        }
    }
}"""

def owned_c_string_body(package_name):
    return (OWNED_C_STRING_BODY.replace("@first_byte@", f"{package_name}::first_byte")
            .replace("@append_bytes@", f"{package_name}::append_bytes"))


def c_string_declarations(package_name="stdlib", body=None):
    contract = {"local": "owned_c_string_contract"}
    return [
        {"op": "put_contract", "id": "owned_c_string_contract", "rules": [
            {"kind": "ensures", "predicate": "owns_c_string(input)"},
        ]},
        {"op": "put_function", "id": "cstring_from_bytes",
         "signature": "(input: ByteSlice) -> CStringResult",
         "canonical_body": owned_c_string_body(package_name) if body is None else body,
         "provided_contract": contract},
        {"op": "put_interface", "id": "cstring_from_bytes_api",
         "name": f"{package_name}.cstring_from_bytes", "public_contract": contract},
        {"op": "bind", "interface": {"local": "cstring_from_bytes_api"},
         "implementation": {"local": "cstring_from_bytes"}, "expected_implementation": None},
    ]


# Kernel errors are returned as negative errno values. The common mapping is
# shared at source generation time to avoid adding public helper interfaces.
COMMON_ERROR_ARMS = """\
        -1i64 | -13i64 | -30i64 => constant::stdlib::IoError::PermissionDenied,
        -4i64 => constant::stdlib::IoError::Interrupted,
        -28i64 | -122i64 => constant::stdlib::IoError::StorageFull,
        -38i64 | -95i64 => constant::stdlib::IoError::Unsupported,
        _ => constant::stdlib::IoError::Other,
"""


def error_mapping(expression, specific_arms=""):
    return f"match {expression} {{\n{specific_arms}{COMMON_ERROR_ARMS}    }}"


def open_body():
    # O_CLOEXEC | O_NONBLOCK | O_NOCTTY prevent descriptor inheritance, FIFO
    # waiting, and accidental terminal acquisition. Linux ignores O_NONBLOCK
    # for regular files. The process umask applies to the creation mode.
    # Linux x86-64 struct stat is 144 bytes aligned to 8. st_mode is a
    # 32-bit field at byte offset 24, the low half of word 3 on this target.
    open_errors = """\
        -2i64 => constant::stdlib::IoError::NotFound,
        -17i64 if options.creation == constant::stdlib::FileCreation::CreateNew => constant::stdlib::IoError::AlreadyExists,
        -21i64 => constant::stdlib::IoError::NotRegularFile,
        -36i64 => constant::stdlib::IoError::InvalidInput,
        -6i64 => {
            let mut metadata = [0u64; 18];
            let status = unsafe { syscalls::stat(native_path, &mut metadata) };
            if status == 0 && metadata[3] & 0o170000u64 != 0o100000u64 {
                constant::stdlib::IoError::NotRegularFile
            } else {
                constant::stdlib::IoError::Other
            }
        },
"""
    return f"""{{
    if options.access == constant::stdlib::FileAccess::ReadOnly
        && (options.creation != constant::stdlib::FileCreation::OpenExisting || options.truncate || options.append)
    {{
        return Err(constant::stdlib::IoError::InvalidInput);
    }}
    let native_path = match stdlib::cstring_from_bytes(path) {{
        Ok(path) => path,
        Err(_) => return Err(constant::stdlib::IoError::InvalidInput),
    }};
    let access_mode = match options.access {{
        constant::stdlib::FileAccess::ReadOnly => 0i32,
        constant::stdlib::FileAccess::WriteOnly => 1i32,
        constant::stdlib::FileAccess::ReadWrite => 2i32,
    }};
    let creation = match options.creation {{
        constant::stdlib::FileCreation::OpenExisting => 0i32,
        constant::stdlib::FileCreation::OpenOrCreate => 64i32,
        constant::stdlib::FileCreation::CreateNew => 192i32,
    }};
    let truncate = if options.truncate {{ 512i32 }} else {{ 0i32 }};
    let append = if options.append {{ 1024i32 }} else {{ 0i32 }};
    let flags = constant::syscalls::LINUX_O_CLOEXEC
        | constant::syscalls::LINUX_O_NONBLOCK
        | constant::syscalls::LINUX_O_NOCTTY | access_mode | creation | truncate | append;
    let file = match resource::acquire(
        record::stdlib::File {{ access: options.access }},
        unsafe {{ syscalls::openat(
            constant::syscalls::LINUX_AT_FDCWD,
            native_path,
            flags,
            constant::syscalls::LINUX_CREATION_MODE
        ) }},
    ) {{
        Ok(file) => file,
        Err(opened) => return Err({error_mapping('opened', open_errors)}),
    }};
    let mut metadata = [0u64; 18];
    let status = unsafe {{
        syscalls::fstat(resource::get(&file) as U32, &mut metadata)
    }} as I64;
    if status < 0i64 {{
        return Err({error_mapping('status')});
    }}
    if metadata[3] & 0o170000u64 != 0o100000u64 {{
        return Err(constant::stdlib::IoError::NotRegularFile);
    }}
    Ok(file)
}}"""


def standard_stream_body(fd, access):
    # F_DUPFD_CLOEXEC duplicates the inherited stream with close-on-exec.
    # Start at 3 to keep all standard descriptor numbers reserved.
    # F_GETFL checks the duplicate. O_PATH descriptors cannot transfer bytes.
    # O_RDWR permits transfer in the requested direction without broadening
    # the access recorded on the returned File.
    expected_mode = 0 if access == "ReadOnly" else 1
    access_errors = "-9i64 => constant::stdlib::IoError::InvalidAccess,"
    return f"""{{
    let stream = match resource::acquire(
        record::stdlib::File {{ access: constant::stdlib::FileAccess::{access} }},
        unsafe {{ syscalls::fcntl({fd}u32, 1030u32, 3u64) }},
    ) {{
        Ok(stream) => stream,
        Err(error) => return Err({error_mapping('error', access_errors)}),
    }};
    let flags = unsafe {{ syscalls::fcntl(resource::get(&stream) as U32, 3u32, 0u64) }} as I64;
    if flags < 0i64 {{
        return Err({error_mapping('flags', access_errors)});
    }}
    let mode = flags & 3i64;
    if flags & 0x200000i64 != 0i64 || (mode != {expected_mode}i64 && mode != 2i64) {{
        return Err(constant::stdlib::IoError::InvalidAccess);
    }}
    Ok(stream)
}}"""


# Darwin arm64 SDK constants and off_t/struct stat layout are checked by the native fixture.
DARWIN_ERRNO = "unsafe { *darwin_io::errno_location() } as I64"
DARWIN_TRANSFER_LIMIT = "if count > 2147483647 { 2147483647 } else { count }"
DARWIN_ERROR_ARMS = """\
        1i64 | 13i64 | 30i64 => constant::stdlib::IoError::PermissionDenied,
        4i64 => constant::stdlib::IoError::Interrupted,
        28i64 | 69i64 => constant::stdlib::IoError::StorageFull,
        45i64 | 78i64 | 102i64 => constant::stdlib::IoError::Unsupported,
        _ => constant::stdlib::IoError::Other,
"""


def darwin_error_mapping(expression=DARWIN_ERRNO, specific_arms=""):
    return f"match {expression} {{\n{specific_arms}{DARWIN_ERROR_ARMS}    }}"


def darwin_open_body():
    # The buffer is NUL-terminated below. struct stat is 144 bytes aligned to 8,
    # with a 16-bit st_mode at offset 4 on little-endian Darwin arm64.
    open_errors = """\
        2i64 => constant::stdlib::IoError::NotFound,
        17i64 if options.creation == constant::stdlib::FileCreation::CreateNew => constant::stdlib::IoError::AlreadyExists,
        21i64 => constant::stdlib::IoError::NotRegularFile,
        63i64 | 92i64 => constant::stdlib::IoError::InvalidInput,
        error @ (6i64 | 19i64 | 102i64) => {
            let mut metadata = [0u64; 18];
            let status = unsafe { darwin_io::stat(&native_path, metadata) };
            if status == 0 && ((metadata[0] >> 32) & 0o170000u64) != 0o100000u64 {
                constant::stdlib::IoError::NotRegularFile
            } else if error == 102i64 {
                constant::stdlib::IoError::Unsupported
            } else {
                constant::stdlib::IoError::Other
            }
        },
"""
    return f"""{{
    if options.access == constant::stdlib::FileAccess::ReadOnly
        && (options.creation != constant::stdlib::FileCreation::OpenExisting || options.truncate || options.append)
    {{
        return Err(constant::stdlib::IoError::InvalidInput);
    }}
    let length = slice::len(path);
    if length == 0 {{ return Err(constant::stdlib::IoError::NotFound); }}
    if length >= 1024 {{ return Err(constant::stdlib::IoError::InvalidInput); }}
    let mut native_path = [0u8; 1024];
    let mut index: Usize = 0;
    while index < length {{
        let byte = path[index];
        if byte == 0 {{ return Err(constant::stdlib::IoError::InvalidInput); }}
        native_path[index] = byte;
        index = index + 1;
    }}
    let access = match options.access {{
        constant::stdlib::FileAccess::ReadOnly => 0i32,
        constant::stdlib::FileAccess::WriteOnly => 1i32,
        constant::stdlib::FileAccess::ReadWrite => 2i32,
    }};
    let creation = match options.creation {{
        constant::stdlib::FileCreation::OpenExisting => 0i32,
        constant::stdlib::FileCreation::OpenOrCreate => 0x0200i32,
        constant::stdlib::FileCreation::CreateNew => 0x0a00i32,
    }};
    let truncate = if options.truncate {{ 0x0400i32 }} else {{ 0i32 }};
    let append = if options.append {{ 0x0008i32 }} else {{ 0i32 }};
    let flags = 0x01020004i32 | access | creation | truncate | append;
    let file = match resource::acquire(
        record::stdlib::File {{ access: options.access }},
        unsafe {{ darwin_io::open(&native_path, flags, 0o666i32) }},
    ) {{
        Ok(file) => file,
        Err(_) => return Err({darwin_error_mapping(specific_arms=open_errors)}),
    }};
    let mut metadata = [0u64; 18];
    let status = unsafe {{ darwin_io::fstat(resource::get(&file), metadata) }};
    if status < 0i32 {{ return Err({darwin_error_mapping()}); }}
    if ((metadata[0] >> 32) & 0o170000u64) != 0o100000u64 {{
        return Err(constant::stdlib::IoError::NotRegularFile);
    }}
    Ok(file)
}}"""


def darwin_stream_body(fd, access):
    expected_mode = 0 if access == "ReadOnly" else 1
    errors = "9i64 => constant::stdlib::IoError::InvalidAccess,"
    return f"""{{
    let stream = match resource::acquire(
        record::stdlib::File {{ access: constant::stdlib::FileAccess::{access} }},
        unsafe {{ darwin_io::duplicate({fd}i32, 67i32, 3i32) }},
    ) {{
        Ok(stream) => stream,
        Err(_) => return Err({darwin_error_mapping(specific_arms=errors)}),
    }};
    let flags = unsafe {{ darwin_io::get_flags(resource::get(&stream), 3i32) }};
    if flags < 0i32 {{ return Err({darwin_error_mapping(specific_arms=errors)}); }}
    let mode = flags & 3i32;
    if mode != {expected_mode}i32 && mode != 2i32 {{
        return Err(constant::stdlib::IoError::InvalidAccess);
    }}
    Ok(stream)
}}"""


def bodies(*, darwin=False):
    map_error = (lambda _: darwin_error_mapping()) if darwin else error_mapping
    stream_body = darwin_stream_body if darwin else standard_stream_body
    read_call = (f"darwin_io::read(resource::get(file), &mut dst[..{DARWIN_TRANSFER_LIMIT}])" if darwin else
                 "syscalls::read(resource::get(file) as U32, dst, count)")
    write_call = (f"darwin_io::write(resource::get(file), &src[..{DARWIN_TRANSFER_LIMIT}])" if darwin else
                  "syscalls::write(resource::get(file) as U32, src, count)")
    seek_call = ("darwin_io::lseek(resource::get(file), offset, origin)" if darwin else
                 "syscalls::lseek(resource::get(file) as U32, offset, origin)")
    close_call = "darwin_io::close(fd)" if darwin else "syscalls::close(fd)"
    origin_type = "i32" if darwin else "u32"
    # The published ABI maps seek errors with more context than other calls.
    seek_errors = """\
        -22i64 | -75i64 => constant::stdlib::IoError::InvalidInput,
        -29i64 => constant::stdlib::IoError::Unsupported,
"""
    darwin_seek_errors = """\
        22i64 | 84i64 => constant::stdlib::IoError::InvalidInput,
        29i64 => constant::stdlib::IoError::Unsupported,
"""
    seek_error = (darwin_error_mapping(specific_arms=darwin_seek_errors) if darwin
                  else error_mapping("position", seek_errors))
    return {
        "open": darwin_open_body() if darwin else open_body(),
        "stdin": stream_body(0, "ReadOnly"),
        "stdout": stream_body(1, "WriteOnly"),
        "stderr": stream_body(2, "WriteOnly"),
        "read": f"""{{
    let count = slice::len(dst);
    if count == 0 {{ return Ok(constant::stdlib::ReadOutcome::EmptyRequest); }}
    if file.access == constant::stdlib::FileAccess::WriteOnly {{ return Err(constant::stdlib::IoError::InvalidAccess); }}
    let result = unsafe {{ {read_call} }} as I64;
    if result < 0i64 {{ return Err({map_error('result')}); }}
    if result == 0i64 {{ return Ok(constant::stdlib::ReadOutcome::Eof); }}
    Ok(constant::stdlib::ReadOutcome::Bytes(result as U64))
}}""",
        "write": f"""{{
    let count = slice::len(src);
    if count == 0 {{ return Ok(0u64); }}
    if file.access == constant::stdlib::FileAccess::ReadOnly {{ return Err(constant::stdlib::IoError::InvalidAccess); }}
    let result = unsafe {{ {write_call} }} as I64;
    if result < 0i64 {{ return Err({map_error('result')}); }}
    if result == 0i64 {{ return Err(constant::stdlib::IoError::WriteZero); }}
    Ok(result as U64)
}}""",
        "seek": f"""{{
    let (offset, origin) = match from {{
        constant::stdlib::SeekFrom::Start(offset) => {{
            if offset > 9223372036854775807u64 {{ return Err(constant::stdlib::IoError::InvalidInput); }}
            (offset as I64, 0{origin_type})
        }},
        constant::stdlib::SeekFrom::Current(offset) => (offset, 1{origin_type}),
        constant::stdlib::SeekFrom::End(offset) => (offset, 2{origin_type}),
    }};
    let position = unsafe {{ {seek_call} }} as I64;
    if position < 0i64 {{ return Err({seek_error}); }}
    Ok(position as U64)
}}""",
        "close": f"""{{
    let mut file = file;
    let status = resource::release(&mut file, |fd| unsafe {{ {close_call} }});
    if status < 0i64 {{ return Err({map_error('status')}); }}
    Ok(())
}}""",
        "dispose": f"""{{
    let _ = resource::release(self, |fd| unsafe {{ {close_call} }});
}}""",
        "read_exact": """{
    let mut transferred = 0u64;
    let length = slice::len(dst) as U64;
    while transferred < length {
        match stdlib::io::read(file, &mut dst[transferred as Usize..]) {
            Ok(constant::stdlib::ReadOutcome::Bytes(count)) => transferred += count,
            Ok(constant::stdlib::ReadOutcome::Eof | constant::stdlib::ReadOutcome::EmptyRequest) => return Err(record::stdlib::TransferError {
                cause: constant::stdlib::IoError::UnexpectedEof,
                transferred,
            }),
            Err(constant::stdlib::IoError::Interrupted) => continue,
            Err(cause) => return Err(record::stdlib::TransferError { cause, transferred }),
        }
    }
    Ok(())
}""",
        "write_all": """{
    let mut transferred = 0u64;
    let length = slice::len(src) as U64;
    while transferred < length {
        match stdlib::io::write(file, &src[transferred as Usize..]) {
            Ok(count) => transferred += count,
            Err(constant::stdlib::IoError::Interrupted) => continue,
            Err(cause) => return Err(record::stdlib::TransferError { cause, transferred }),
        }
    }
    Ok(())
}""",
    }



ENUMS = {
    "FileAccess": [("ReadOnly", []), ("WriteOnly", []), ("ReadWrite", [])],
    "FileCreation": [("OpenExisting", []), ("OpenOrCreate", []), ("CreateNew", [])],
    "IoError": [(name, []) for name in (
        "InvalidInput", "InvalidAccess", "NotFound", "AlreadyExists",
        "PermissionDenied", "NotRegularFile", "Interrupted", "UnexpectedEof",
        "WriteZero", "StorageFull", "Unsupported", "Other",
    )],
    "ReadOutcome": [("Bytes", ["U64"]), ("Eof", []), ("EmptyRequest", [])],
    "SeekFrom": [("Start", ["U64"]), ("Current", ["I64"]), ("End", ["I64"])],
}

RECORDS = {
    "OpenOptions": {
        "access": {"constant_hash": {"local": "FileAccess"}},
        "creation": {"constant_hash": {"local": "FileCreation"}},
        "truncate": "Bool",
        "append": "Bool",
    },
    "TransferError": {
        "cause": {"constant_hash": {"local": "IoError"}},
        "transferred": "U64",
    },
}


def value_declarations():
    for name, variants in ENUMS.items():
        yield {"op": "put_enum", "id": name, "name": f"stdlib.{name}", "copy_policy": "copyable",
               "variants": [{"name": variant, "payload": payload} for variant, payload in variants]}
    for name, fields in RECORDS.items():
        yield {
            "op": "put_structure", "id": name, "name": f"stdlib.{name}", "copy_policy": "copyable",
            "parents": [], "fields": [{"name": field, "type": kind} for field, kind in fields.items()],
        }
        yield {"op": "bind_structure", "name": f"stdlib.{name}", "structure": {"local": name},
               "expected_structure": None}


def darwin_boundary_declarations(version):
    yield {"op": "set_version", "version": version, "expected_version": None}
    yield {"op": "put_import", "id": "libsystem", "provider": {
        "abi": "macos-aarch64-c", "linkage": "system_library", "library": "System",
    }}
    for name, symbol, signature, effect, abi in (
        ("open", "open", "(path: ByteSlice, flags: I32, mode: I32) -> I32",
         "acquire_descriptor", {"variadic_after": 2, "pointer_only": [0]}),
        ("duplicate", "fcntl", "(fd: I32, command: I32, minimum: I32) -> I32",
         "acquire_descriptor", {"variadic_after": 2}),
        ("get_flags", "fcntl", "(fd: I32, command: I32) -> I32", None, {"variadic_after": 2}),
        ("stat", "stat", "(path: ByteSlice, result: MutSequence<U64>) -> I32",
         None, {"pointer_only": [0, 1]}),
        ("fstat", "fstat", "(fd: I32, result: MutSequence<U64>) -> I32", None, {"pointer_only": [1]}),
        ("read", "read", '(fd: I32, dst: "&mut [U8]") -> I64', "read_prefix", None),
        ("write", "write", '(fd: I32, src: "&[U8]") -> I64', None, None),
        ("lseek", "lseek", "(fd: I32, offset: I64, origin: I32) -> I64", None, None),
        ("close", "close", "(fd: I32) -> I32", "close_descriptor", None),
        ("errno_location", "__error", "() -> CMutPtr<I32>", None, None),
    ):
        rules = []
        if effect:
            rules.append({"kind": "foreign_effect", "predicate": effect})
        if abi:
            rules.append({"kind": "foreign_abi", "predicate": abi})
        contract = f"{name}_contract"
        yield {"op": "put_contract", "id": contract, "rules": rules}
        interface = f"{name}_interface"
        yield {"op": "put_function", "id": name, "signature": f"unsafe {signature}",
               "canonical_body": {"foreign": {"import": {"local": "libsystem"}, "symbol": symbol}},
               "provided_contract": {"local": contract}, **DARWIN_TARGET}
        yield {"op": "put_interface", "id": interface, "name": f"darwin_io.{name}",
               "public_contract": {"local": contract}}
        yield {"op": "bind", "interface": {"local": interface}, "implementation": {"local": name},
               "expected_implementation": None, **DARWIN_TARGET}


def io_declarations(target, access=None):
    darwin = target == DARWIN_TARGET
    access = access or {"local": "FileAccess"}
    signature = {
        "stdin": f"() -> Result<{FILE},Enum<stdlib.IoError>>",
        "stdout": f"() -> Result<{FILE},Enum<stdlib.IoError>>",
        "stderr": f"() -> Result<{FILE},Enum<stdlib.IoError>>",
        "open": f'(path: ByteSlice, options: Structure<stdlib.OpenOptions>) -> Result<{FILE},Enum<stdlib.IoError>>',
        "read": f'(file: {FILE_BORROW}, dst: "&mut [U8]") -> Result<Enum<stdlib.ReadOutcome>,Enum<stdlib.IoError>>',
        "write": f'(file: {FILE_BORROW}, src: "&[U8]") -> Result<U64,Enum<stdlib.IoError>>',
        "seek": f"(file: {FILE_BORROW}, from: Enum<stdlib.SeekFrom>) -> Result<U64,Enum<stdlib.IoError>>",
        "close": f"(file: {FILE}) -> Result<Unit,Enum<stdlib.IoError>>",
        "dispose": f"(self: {FILE_BORROW}) -> Unit",
        "read_exact": f'(file: {FILE_BORROW}, dst: "&mut [U8]") -> Result<Unit,Structure<stdlib.TransferError>>',
        "write_all": f'(file: {FILE_BORROW}, src: "&[U8]") -> Result<Unit,Structure<stdlib.TransferError>>',
    }
    plain = {"local": "plain"}
    declarations = [
        {"op": "put_structure", "id": "file", "name": "stdlib.File", "parents": [],
         "fields": [{"name": "fd", "type": "I32"},
                    {"name": "access", "type": {"constant_hash": access}}],
         "copy_policy": "forbidden", "cleanup": "dispose",
         "resource": {"field": "fd", "profile": "darwin_file_descriptor" if darwin else "linux_file_descriptor"}},
        {"op": "bind_structure", "name": "stdlib.File", "structure": {"local": "file"},
         "expected_structure": None, **target},
    ]
    for name, body in bodies(darwin=darwin).items():
        implementation = f"io_{target['os']}_{name}"
        interface = f"{implementation}_interface"
        contract = {"local": "read_prefix"} if name == "read" else plain
        declarations.extend([
            {"op": "put_function", "id": implementation, "signature": f"safe {signature[name]}",
             "canonical_body": body,
             "provided_contract": contract, **target},
            {"op": "put_interface", "id": interface,
             "name": f"stdlib.File.{name}" if name == "dispose" else f"stdlib.io.{name}",
             "public_contract": contract},
            {"op": "bind", "interface": {"local": interface}, "implementation": {"local": implementation},
             "expected_implementation": None, **target},
        ])
    return declarations


def operations(*, version=VERSION, dependencies=DEPENDENCIES):
    plain = {"local": "plain"}
    declarations = [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_contract", "id": "read_prefix", "rules": [
            {"kind": "ensures", "predicate": "read_writes_prefix(dst)"},
        ]},
        *({"op": "pin_dependency", "name": name, "version": version, "expected_version": None}
          for name, version in dependencies.items()),
        *value_declarations(),
        *position_declarations(),
        *first_byte_declarations("stdlib"),
        *c_string_declarations(),
        *iter_declarations(),
        *iter_mut_declarations(),
        *zip_declarations(),
        *filter_declarations(),
        *split_declarations(),
        *next_declarations(),
        *append_byte_declarations(),
        *copy_bytes_declarations(),
        *join_bytes_declarations(),
        *to_vec_declarations(),
        *extend_from_slice_declarations(),
        *push_value_declarations(),
        *text_declarations(),
        *stdlib_decimal_declarations(),
        *unsigned_abs_declarations(),
        *checked_arithmetic_declarations(),
    ]
    declarations.extend(io_declarations(TARGET))
    # Preserve the portable helpers from stdlib 0.6.3.
    for name, signature, body in (
        ("is_ascii_digit", "(value: U8) -> Bool", "{ value >= 48u8 && value <= 57u8 }"),
        ("is_empty", "<T>(value: Sequence<T>) -> Bool", "{ slice::len(value) == 0 }"),
        ("ok", "<T, E>(value: Result<T,E>) -> Option<T>",
         "{ match value { Ok(item) => Some(item), Err(_) => None } }"),
        ("and_then", "<T, U>(value: Option<T>, other: Callable<T,Option<U>>) -> Option<U>",
         "{ match value { Some(item) => other(item), None => None } }"),
    ):
        interface = f"{name}_interface"
        declarations.extend([
            {"op": "put_function", "id": name, "signature": signature,
             "canonical_body": body, "provided_contract": plain},
            {"op": "put_interface", "id": interface, "name": f"stdlib.{name}", "public_contract": plain},
            {"op": "bind", "interface": {"local": interface}, "implementation": {"local": name},
             "expected_implementation": None},
        ])
    return declarations


def publish_declarations(call, name, version, declarations):
    workspace = call("create_package", {"name": name, "language_version": EDITION})
    updated = call("apply_change_set", {
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
        "idempotency_key": version, "operations": declarations,
    })
    verification = call("verify_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": updated["revision"],
    })
    report = verification["report"]["report"]
    print(json.dumps({"verify_status": report.get("status"),
                      "ok": verification["report"].get("ok")}, indent=2))
    return call("commit_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": updated["revision"],
    })


def publish(call):
    packages = DRAFT / "packages"
    for name in ("builtin", "syscalls"):
        dependency = call("import_package", {"path": str(packages / name)})
        if name == "builtin" and dependency["version"] != DARWIN_BUILTIN_VERSION:
            raise RuntimeError(f"expected builtin version {DARWIN_BUILTIN_VERSION}, got {dependency['version']}")
    boundary = publish_declarations(call, "darwin_io", DARWIN_BOUNDARY_VERSION,
                                    list(darwin_boundary_declarations(DARWIN_BOUNDARY_VERSION)))
    source = packages / "stdlib"
    base = call("import_package", {"path": str(source)})
    if base["version"] != LINUX_BASE_VERSION:
        raise RuntimeError(f"expected stdlib version {LINUX_BASE_VERSION}, got {base['version']}")
    access, = (row["constantHash"] for row in json.loads((source / "constants.json").read_text())
               if row["name"] == "stdlib.FileAccess")
    workspace = call("open_workspace", {"snapshot_id": base["snapshot_id"]})
    updated = call("apply_change_set", {
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
        "idempotency_key": UNIFIED_VERSION,
        "operations": [
            {"op": "set_version", "version": UNIFIED_VERSION, "expected_version": LINUX_BASE_VERSION},
            {"op": "pin_dependency", "name": "darwin_io", "version": boundary["version"], "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_contract", "id": "read_prefix", "rules": [
                {"kind": "ensures", "predicate": "read_writes_prefix(dst)"},
            ]},
            *io_declarations(DARWIN_TARGET, access),
        ],
    })
    result = call("commit_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": updated["revision"],
    })
    return {**result, "boundary_path": boundary["package_path"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--state-dir", required=True,
                        help="server state directory whose daemon to ensure and use")
    parser.add_argument("--server", metavar="PATH",
                        help="llmlang-server binary used by --state-dir to start a daemon")
    args = parser.parse_args()
    with connect_state_dir(args.state_dir, args.server, timeout=300) as client:
        def call(name, arguments):
            reply = client.call_tool(name, arguments)
            result = json.loads(reply["content"][0]["text"])
            if reply.get("isError"):
                raise RuntimeError(f"{name}: {result}")
            return result

        print(json.dumps(publish(call), indent=2))


if __name__ == "__main__":
    main()
