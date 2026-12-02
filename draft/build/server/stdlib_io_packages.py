"""Publish the Linux x86-64 stdlib.io package or its syscall constants dependency."""

import argparse
import json
from pathlib import Path

from mcp_client import connect


DRAFT = Path(__file__).resolve().parents[2]
EDITION = "2.5.8.1.1"
VERSION = "0.9.0"
CONSTANTS_PACKAGE = "linux.syscalls.constants"
CONSTANTS_VERSION = "1.0.0"
DEPENDENCIES = {
    "builtin": "0.3.4",
    "linux.syscalls": "v6.12-5",
    CONSTANTS_PACKAGE: CONSTANTS_VERSION,
}

TARGET = {"arch": "x86_64", "os": "linux"}
FILE = "Structure<stdlib.File>"
FILE_BORROW = json.dumps({"borrow": "exclusive", "type": FILE}, separators=(",", ":"))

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
            let status = unsafe { linux::syscalls::stat(native_path, &mut metadata) };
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
    let native_path = match builtin::cstring_from_bytes(path) {{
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
    let flags = constant::linux::syscalls::constants::LINUX_O_CLOEXEC
        | constant::linux::syscalls::constants::LINUX_O_NONBLOCK
        | constant::linux::syscalls::constants::LINUX_O_NOCTTY | access_mode | creation | truncate | append;
    let file = match resource::acquire(
        record::stdlib::File {{ access: options.access }},
        unsafe {{ linux::syscalls::openat(
            constant::linux::syscalls::constants::LINUX_AT_FDCWD,
            native_path,
            flags,
            constant::linux::syscalls::constants::LINUX_CREATION_MODE
        ) }},
    ) {{
        Ok(file) => file,
        Err(opened) => return Err({error_mapping('opened', open_errors)}),
    }};
    let mut metadata = [0u64; 18];
    let status = unsafe {{
        linux::syscalls::fstat(resource::get(&file) as U32, &mut metadata)
    }} as I64;
    if status < 0i64 {{
        return Err({error_mapping('status')});
    }}
    if metadata[3] & 0o170000u64 != 0o100000u64 {{
        return Err(constant::stdlib::IoError::NotRegularFile);
    }}
    Ok(file)
}}"""


def bodies():
    # The published ABI maps seek errors with more context than other calls.
    seek_errors = """\
        -22i64 | -75i64 => constant::stdlib::IoError::InvalidInput,
        -29i64 => constant::stdlib::IoError::Unsupported,
"""
    return {
        "open": open_body(),
        "read": f"""{{
    let count = builtin::len(dst);
    if count == 0 {{ return Ok(constant::stdlib::ReadOutcome::EmptyRequest); }}
    if file.access == constant::stdlib::FileAccess::WriteOnly {{ return Err(constant::stdlib::IoError::InvalidAccess); }}
    let result = unsafe {{ linux::syscalls::read(resource::get(file) as U32, dst, count) }} as I64;
    if result < 0i64 {{ return Err({error_mapping('result')}); }}
    if result == 0i64 {{ return Ok(constant::stdlib::ReadOutcome::Eof); }}
    Ok(constant::stdlib::ReadOutcome::Bytes(result as U64))
}}""",
        "write": f"""{{
    let count = builtin::len(src);
    if count == 0 {{ return Ok(0u64); }}
    if file.access == constant::stdlib::FileAccess::ReadOnly {{ return Err(constant::stdlib::IoError::InvalidAccess); }}
    let result = unsafe {{ linux::syscalls::write(resource::get(file) as U32, src, count) }} as I64;
    if result < 0i64 {{ return Err({error_mapping('result')}); }}
    if result == 0i64 {{ return Err(constant::stdlib::IoError::WriteZero); }}
    Ok(result as U64)
}}""",
        "seek": f"""{{
    let (offset, origin) = match from {{
        constant::stdlib::SeekFrom::Start(offset) => {{
            if offset > 9223372036854775807u64 {{ return Err(constant::stdlib::IoError::InvalidInput); }}
            (offset as I64, 0u32)
        }},
        constant::stdlib::SeekFrom::Current(offset) => (offset, 1u32),
        constant::stdlib::SeekFrom::End(offset) => (offset, 2u32),
    }};
    let position = unsafe {{ linux::syscalls::lseek(resource::get(file) as U32, offset, origin) }} as I64;
    if position < 0i64 {{ return Err({error_mapping('position', seek_errors)}); }}
    Ok(position as U64)
}}""",
        "close": f"""{{
    let mut file = file;
    let status = resource::release(&mut file, |fd| unsafe {{ linux::syscalls::close(fd) }});
    if status < 0i64 {{ return Err({error_mapping('status')}); }}
    Ok(())
}}""",
        "dispose": """{
    let _ = resource::release(self, |fd| unsafe { linux::syscalls::close(fd) });
}""",
        "read_exact": """{
    let mut transferred = 0u64;
    let length = builtin::len(dst) as U64;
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
    let length = builtin::len(src) as U64;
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


def operations():
    signature = {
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
        {"op": "set_version", "version": VERSION, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *({"op": "pin_dependency", "name": name, "version": version, "expected_version": None}
          for name, version in DEPENDENCIES.items()),
        {"op": "put_structure", "id": "file", "name": "stdlib.File", "parents": [],
         "fields": [{"name": "fd", "type": "I32"},
                    {"name": "access", "type": {"constant_hash": {"local": "FileAccess"}}}],
         "copy_policy": "forbidden", "cleanup": "dispose",
         "resource": {"field": "fd", "profile": "linux_file_descriptor"}},
        {"op": "bind_structure", "name": "stdlib.File", "structure": {"local": "file"},
         "expected_structure": None, **TARGET},
        *value_declarations(),
    ]
    for name, body in bodies().items():
        interface = f"{name}_interface"
        declarations.extend([
            {"op": "put_function", "id": name, "signature": f"safe {signature[name]}",
             "canonical_body": body,
             "provided_contract": plain, **TARGET},
            {"op": "put_interface", "id": interface,
             "name": f"stdlib.File.{name}" if name == "dispose" else f"stdlib.io.{name}",
             "public_contract": plain},
            {"op": "bind", "interface": {"local": interface}, "implementation": {"local": name},
             "expected_implementation": None, **TARGET},
        ])
    # Preserve the portable helpers from stdlib 0.6.3.
    for name, signature, body in (
        ("is_ascii_digit", "(value: U8) -> Bool", "{ value >= 48u8 && value <= 57u8 }"),
        ("is_empty", "<T>(value: Sequence<T>) -> Bool", "{ builtin::len(value) == 0 }"),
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
    return call("commit_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": updated["revision"],
    })


def publish_linux_constants(call):
    values = {
        "LINUX_AT_FDCWD": ("I32", -100),
        "LINUX_O_CLOEXEC": ("I32", 0o2000000),
        "LINUX_O_NONBLOCK": ("I32", 0o4000),
        "LINUX_O_NOCTTY": ("I32", 0o400),
        "LINUX_CREATION_MODE": ("U16", 0o666),
    }
    declarations = [
        {"op": "set_version", "version": CONSTANTS_VERSION, "expected_version": None},
        *(
            {"op": "put_constant", "id": name, "name": f"{CONSTANTS_PACKAGE}.{name}",
             "type": kind, "value": str(value)}
            for name, (kind, value) in values.items()
        ),
    ]
    return publish_declarations(call, CONSTANTS_PACKAGE, CONSTANTS_VERSION, declarations)


def publish(call):
    for name, version in DEPENDENCIES.items():
        dependency = call("import_package", {"path": str(DRAFT / "packages" / name)})
        if dependency["version"] != version:
            raise RuntimeError(f"expected {name} version {version}, got {dependency['version']}")
    return publish_declarations(call, "stdlib", VERSION, operations())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, type=Path)
    parser.add_argument("--state-dir", required=True, type=Path)
    parser.add_argument("--python", default="python3")
    parser.add_argument("--package", choices=("stdlib", CONSTANTS_PACKAGE), default="stdlib")
    args = parser.parse_args()
    with connect([args.server, "--state-dir", args.state_dir, "--python", args.python]) as client:
        def call(name, arguments):
            reply = client.call_tool(name, arguments)
            result = json.loads(reply["content"][0]["text"])
            if reply.get("isError"):
                raise RuntimeError(f"{name}: {result}")
            return result

        publisher = publish if args.package == "stdlib" else publish_linux_constants
        print(json.dumps(publisher(call), indent=2))


if __name__ == "__main__":
    main()
