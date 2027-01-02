//! Checked Linux File open branches and their complete source projection.

use super::{
    file_open_active::{Inputs, KIND, SITES},
    AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use quote::format_ident;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

// These Linux x86-64 ABI literals are not part of a provider's
// VersionHash. Reconstruct each typed declaration under its selected
// owner and use the same identities in source matching and AST replay.
struct OpenConstants {
    dirfd: String,
    mode: String,
    cloexec: String,
    nonblock: String,
    noctty: String,
}

impl OpenConstants {
    fn for_owner(owner: &str) -> Result<Self> {
        use crate::constant::{row, Declaration};

        let pin = |name: &str, ty: &str, value: i32| -> Result<String> {
            let declaration = Declaration::Literal {
                kind: ty.into(),
                value: json!(value.to_string()),
            };
            row(&format!("{owner}.{name}"), &declaration)?["constant_hash"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("missing open constant identity"))
        };
        Ok(Self {
            dirfd: pin("LINUX_AT_FDCWD", "I32", -100)?,
            mode: pin("LINUX_CREATION_MODE", "U16", 0o666)?,
            cloexec: pin("LINUX_O_CLOEXEC", "I32", 0o2000000)?,
            nonblock: pin("LINUX_O_NONBLOCK", "I32", 0o4000)?,
            noctty: pin("LINUX_O_NOCTTY", "I32", 0o400)?,
        })
    }

    fn selected() -> Result<Self> {
        Self::for_owner(&crate::linux_review::selected()?.descriptor.owner)
    }
}

pub(super) fn branch_tree(record: &str, inputs: &Inputs) -> Result<Value> {
    let fixed = OpenConstants::selected()?;
    let words = crate::linux_stat::StatWords::current()?;
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "types": {
                "file": record, "open_options": inputs.options, "access": inputs.access,
                "creation": inputs.creation, "error": inputs.error
            },
            "preflight": {
                "reject": "readonly_with_nonexisting_creation_mode_truncate_or_append",
                "path": "cstring_from_bytes_once",
                "error": "InvalidInput"
            },
            "flags": {
                "fixed": [fixed.cloexec, fixed.nonblock, fixed.noctty],
                "access": [["ReadOnly", 0], ["WriteOnly", 1], ["ReadWrite", 2]],
                "creation": [["OpenExisting", 0], ["OpenOrCreate", 64], ["CreateNew", 192]],
                "truncate": 512, "append": 1024, "combine": "bitwise_or"
            },
            "open": {
                "arguments": [fixed.dirfd, "borrowed_c_string", "flags", fixed.mode],
                "acquire": {"resource": "file", "access": "options_access"},
                "specific_errors": [
                    {"status": -2, "error": "NotFound"},
                    {"status": -17, "when": "CreateNew", "error": "AlreadyExists"},
                    {"status": -21, "error": "NotRegularFile"},
                    {"status": -36, "error": "InvalidInput"},
                    {"status": -6, "branch": "stat_path"}
                ]
            },
            "metadata": {
                "allocation": {"element": "u64", "count": words.elements, "initial": 0, "borrow": "exclusive"},
                "mode": {"index": words.mode, "mask": 0o170000u64, "regular": 0o100000u64},
                "stat": {
                    "arguments": ["borrowed_c_string", "metadata"],
                    "status": "zero", "nonregular": "NotRegularFile", "otherwise": "Other"
                },
                "fstat": {
                    "arguments": ["borrowed_file_descriptor_u32", "metadata"],
                    "negative": "map_errno", "nonregular": "NotRegularFile",
                    "error_exit": "dispose_file", "success": "return_owned_file"
                }
            },
            "errno": [
                {"values": [-1, -13, -30], "error": "PermissionDenied"},
                {"values": [-4], "error": "Interrupted"},
                {"values": [-28, -122], "error": "StorageFull"},
                {"values": [-38, -95], "error": "Unsupported"}
            ],
            "otherwise": "Other"
        }
    }))
}

pub(super) fn check_source(
    source: &str,
    record: &str,
    signature: &Value,
    inputs: &Inputs,
    references: &[super::PackageCall],
) -> Result<String> {
    let words = crate::linux_stat::StatWords::current()?;
    let length = words.length();
    let mode_index = words.mode_index();
    let [(_, allocation), (_, by_path), (_, by_descriptor)] = SITES;
    let [open, stat, fstat] = references else {
        return Err(invalid("File open requires three syscall references"));
    };
    let openat_path = crate::linux_review::path(allocation.call_role(open)?)?;
    let stat_path = crate::linux_review::path(by_path.call_role(stat)?)?;
    let fstat_path = crate::linux_review::path(by_descriptor.call_role(fstat)?)?;
    crate::check_hash(record)?;
    let file = format_ident!("Record_{record}");
    let access = format_ident!("Constant_{}", inputs.access);
    let creation = format_ident!("Constant_{}", inputs.creation);
    let error = format_ident!("Constant_{}", inputs.error);
    let fixed = OpenConstants::selected()?;
    let dirfd = format_ident!("Constant_{}", fixed.dirfd);
    let mode = format_ident!("Constant_{}", fixed.mode);
    let cloexec = format_ident!("Constant_{}", fixed.cloexec);
    let nonblock = format_ident!("Constant_{}", fixed.nonblock);
    let noctty = format_ident!("Constant_{}", fixed.noctty);
    let convert = super::file_open_active::conversion_path(source)?;
    let expected: Block = parse_quote!({
        if options.access == #access::ReadOnly
            && (options.creation != #creation::OpenExisting || options.truncate || options.append)
        {
            return Err(#error::InvalidInput);
        }
        let native_path = match #convert(path) {
            Ok(path) => path,
            Err(_) => return Err(#error::InvalidInput),
        };
        let access_mode = match options.access {
            #access::ReadOnly => 0i32,
            #access::WriteOnly => 1i32,
            #access::ReadWrite => 2i32,
        };
        let creation = match options.creation {
            #creation::OpenExisting => 0i32,
            #creation::OpenOrCreate => 64i32,
            #creation::CreateNew => 192i32,
        };
        let truncate = if options.truncate { 512i32 } else { 0i32 };
        let append = if options.append { 1024i32 } else { 0i32 };
        let flags = #cloexec | #nonblock | #noctty | access_mode | creation | truncate | append;
        let file = match resource::acquire(
            #file { access: options.access },
            unsafe { #openat_path(#dirfd, native_path, flags, #mode) },
        ) {
            Ok(file) => file,
            Err(opened) => return Err(match opened {
                -2i64 => #error::NotFound,
                -17i64 if options.creation == #creation::CreateNew => #error::AlreadyExists,
                -21i64 => #error::NotRegularFile,
                -36i64 => #error::InvalidInput,
                -6i64 => {
                    let mut metadata = [0u64; #length];
                    let status = unsafe { #stat_path(native_path, &mut metadata) };
                    if status == 0 && metadata[#mode_index] & 0o170000u64 != 0o100000u64 {
                        #error::NotRegularFile
                    } else {
                        #error::Other
                    }
                },
                -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                -4i64 => #error::Interrupted,
                -28i64 | -122i64 => #error::StorageFull,
                -38i64 | -95i64 => #error::Unsupported,
                _ => #error::Other,
            }),
        };
        let mut metadata = [0u64; #length];
        let status = unsafe { #fstat_path(resource::get(&file) as U32, &mut metadata) } as I64;
        if status < 0i64 {
            return Err(match status {
                -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                -4i64 => #error::Interrupted,
                -28i64 | -122i64 => #error::StorageFull,
                -38i64 | -95i64 => #error::Unsupported,
                _ => #error::Other,
            });
        }
        if metadata[#mode_index] & 0o170000u64 != 0o100000u64 {
            return Err(#error::NotRegularFile);
        }
        Ok(file)
    });
    let actual: Block = syn::parse_str(source).map_err(|_| invalid("invalid File open source"))?;
    super::lexical::matched_parameters(&actual, expected, signature, &["path", "options"])
        .ok_or_else(|| invalid("named File open body differs"))
}
