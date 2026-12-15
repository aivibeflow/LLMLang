//! Conformance-only Linux x86-64 ABI operands. Local spellings disappear
//! after resolving a buffer's length to a parameter slot. Pointee names are
//! identities from the declared ABI, not local names or layout claims.

use crate::{native, validation, Result};
use quote::{format_ident, quote, ToTokens};
use serde::{Deserialize, Serialize};
use syn::{parse_quote, Expr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Integer {
    I32,
    I64,
    U16,
    U32,
    U64,
    Usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub(super) struct Pointee(String);

impl TryFrom<String> for Pointee {
    type Error = String;

    fn try_from(name: String) -> std::result::Result<Self, Self::Error> {
        // Closed vocabulary of the shipped provider. Opaque structs are
        // forwarded by address. No size, alignment or dereference is implied.
        const NAMES: &[&str] = &[
            "CChar",
            "ConstPtr<Void>",
            "I32",
            "I64",
            "MutPtr<iocb>",
            "MutPtr<robust_list_head>",
            "U32",
            "U64",
            "U8",
            "Usize",
            "Void",
            "__aio_sigset",
            "__kernel_itimerspec",
            "__kernel_old_itimerval",
            "__kernel_old_timeval",
            "__kernel_timespec",
            "__kernel_timex",
            "__user_cap_data_struct",
            "__user_cap_header_struct",
            "bpf_attr",
            "cachestat",
            "cachestat_range",
            "clone_args",
            "epoll_event",
            "fd_set",
            "file_handle",
            "futex_waitv",
            "getcpu_cache",
            "io_event",
            "io_uring_params",
            "iocb",
            "iovec",
            "kexec_segment",
            "landlock_ruleset_attr",
            "linux_dirent",
            "linux_dirent64",
            "lsm_ctx",
            "mmsghdr",
            "mnt_id_req",
            "mount_attr",
            "mq_attr",
            "msgbuf",
            "msqid_ds",
            "new_utsname",
            "open_how",
            "perf_event_attr",
            "pollfd",
            "rlimit",
            "rlimit64",
            "robust_list_head",
            "rseq",
            "rusage",
            "sched_attr",
            "sched_param",
            "sembuf",
            "shmid_ds",
            "sigaction",
            "sigevent",
            "siginfo",
            "siginfo_t",
            "sigset_t",
            "sockaddr",
            "stack_t",
            "stat",
            "statfs",
            "statmount",
            "statx",
            "sysinfo",
            "timezone",
            "tms",
            "user_msghdr",
            "ustat",
            "utimbuf",
        ];
        if NAMES.contains(&name.as_str()) {
            Ok(Self(name))
        } else {
            Err(format!("unsupported syscall pointer target {name}"))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Word {
    Zero,
    Integer { parameter: u8, source: Integer },
    CString { parameter: u8, nullable: bool },
    CStringArray { parameter: u8, nullable: bool },
    Pointer { parameter: u8, mutable: bool, nullable: bool, pointee: Pointee },
    Buffer { parameter: u8, writable: bool, length_parameter: u8 },
}

type Parameters = [(String, String)];

fn check_parameters(parameters: &Parameters) -> Result<()> {
    if parameters.len() > 6 {
        return Err(validation("too many syscall parameters"));
    }
    for (index, (name, _)) in parameters.iter().enumerate() {
        let mut bytes = name.bytes();
        if !matches!(bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
            || !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || name.starts_with("builtin__")
            || parameters[..index].iter().any(|(earlier, _)| earlier == name)
        {
            return Err(validation("invalid or duplicate syscall parameter"));
        }
    }
    Ok(())
}

fn length_slot(parameters: &Parameters, name: &str) -> Result<u8> {
    // The catalog has lengths on either side of the buffer, including
    // signed I32 lengths. Only the ADR-059 byte_count subset requires Usize.
    parameters
        .iter()
        .position(|(parameter, kind)| parameter == name && matches!(kind.as_str(), "I32" | "U64" | "Usize"))
        .map(|i| i as u8)
        .ok_or_else(|| validation("invalid syscall buffer length parameter"))
}

fn inner<'a>(kind: &'a str, prefix: &str) -> Option<&'a str> {
    kind.strip_prefix(prefix)?.strip_suffix('>')
}

/// Candidate projection directly from the typed wrapper signature.
pub(super) fn project(parameters: &Parameters) -> Result<Vec<Word>> {
    check_parameters(parameters)?;
    let mut words = Vec::with_capacity(6);
    for (index, (_, kind)) in parameters.iter().enumerate() {
        let parameter = index as u8;
        let optional = inner(kind, "Nullable<");
        let nullable = optional.is_some();
        let kind = optional.unwrap_or(kind);
        let word = if kind == "CString" {
            Word::CString { parameter, nullable }
        } else if kind == "NulTerminatedArray<CString>" {
            Word::CStringArray { parameter, nullable }
        } else if let Some(target) = inner(kind, "MutPtr<").or_else(|| inner(kind, "ConstPtr<")) {
            Word::Pointer {
                parameter,
                nullable,
                mutable: kind.starts_with("MutPtr<"),
                pointee: Pointee::try_from(target.to_owned()).map_err(validation)?,
            }
        } else if nullable {
            return Err(validation("unsupported nullable syscall type"));
        } else if let Some(length) = inner(kind, "WriteBuffer<").or_else(|| inner(kind, "ReadBuffer<")) {
            Word::Buffer {
                parameter,
                writable: kind.starts_with("WriteBuffer<"),
                length_parameter: length_slot(parameters, length)?,
            }
        } else {
            let source = match kind {
                "I32" => Integer::I32,
                "I64" => Integer::I64,
                "U16" => Integer::U16,
                "U32" => Integer::U32,
                "U64" => Integer::U64,
                "Usize" => Integer::Usize,
                _ => return Err(validation(format!("unsupported syscall type {kind}"))),
            };
            Word::Integer { parameter, source }
        };
        words.push(word);
    }
    words.resize(6, Word::Zero);
    Ok(words)
}

/// Recover the access mode from the real emitted cast. The Rust cast
/// erases the pointee, extent and nullability, so those must come from
/// the historical signature even when two ABI words happen to be equal.
fn observed_word(parameters: &Parameters, index: usize, input: &Expr, cast: &Expr) -> Result<Word> {
    let parameter = index as u8;
    let original = &parameters[index].1;
    let optional = inner(original, "Nullable<");
    let nullable = optional.is_some();
    let kind = optional.unwrap_or(original);
    let actual = cast.to_token_stream().to_string();
    if actual == quote!((#input) as usize).to_string() {
        if kind == "CString" {
            return Ok(Word::CString { parameter, nullable });
        }
        let source = match llmlang_spg::scalar_integer_kind(original) {
            Some("i32") => Integer::I32,
            Some("i64") => Integer::I64,
            Some("u16") => Integer::U16,
            Some("u32") => Integer::U32,
            Some("u64") => Integer::U64,
            None if original == "Usize" => Integer::Usize,
            _ => return Err(validation("unrecognized historical syscall scalar")),
        };
        return Ok(Word::Integer { parameter, source });
    }
    let mutable = if actual == quote!((#input) as *mut _ as *mut u8 as usize).to_string() {
        true
    } else if actual == quote!((#input) as *const _ as *const u8 as usize).to_string() {
        false
    } else {
        return Err(validation("unrecognized native syscall operand or argument order"));
    };
    let (outer, target) = kind
        .strip_suffix('>')
        .and_then(|s| s.split_once('<'))
        .ok_or_else(|| validation("malformed syscall pointer type"))?;
    match outer {
        "NulTerminatedArray" if target == "CString" && !mutable => {
            Ok(Word::CStringArray { parameter, nullable })
        }
        "MutPtr" | "ConstPtr" => Ok(Word::Pointer {
            parameter,
            mutable,
            nullable,
            pointee: Pointee::try_from(target.to_owned()).map_err(validation)?,
        }),
        "ReadBuffer" | "WriteBuffer" if !nullable => Ok(Word::Buffer {
            parameter,
            writable: mutable,
            length_parameter: length_slot(parameters, target)?,
        }),
        _ => Err(validation("unrecognized historical syscall address")),
    }
}

/// Exercise the native argument lowerer and wrapper padding independently
/// of the candidate. C strings arrive as pointers after any caller borrow.
pub(super) fn historical(parameters: &Parameters) -> Result<Vec<Word>> {
    check_parameters(parameters)?;
    let slots: Vec<_> = (0..parameters.len()).map(|i| format_ident!("word_{i}")).collect();
    let mut inputs: Vec<Expr> = parameters
        .iter()
        .zip(&slots)
        .map(|((_, kind), slot)| {
            if matches!(kind.as_str(), "CString" | "Nullable<CString>") {
                parse_quote!(#slot.as_ptr())
            } else {
                parse_quote!(#slot)
            }
        })
        .collect();
    let operands = native::probe_syscall_operands(parameters, &inputs)?;
    if operands.len() != slots.len() {
        return Err(validation("native syscall operand count changed"));
    }
    let mut words = Vec::new();
    for token in native::syscall_slots(&slots) {
        let token = token.to_string();
        if token == "0" {
            words.push(Word::Zero);
        } else {
            let index = slots
                .iter()
                .position(|name| name == &token)
                .ok_or_else(|| validation("unknown native syscall operand slot"))?;
            words.push(observed_word(parameters, index, &inputs[index], &operands[index])?);
        }
    }
    if parameters.iter().any(|(_, ty)| ty.starts_with("Nullable<")) {
        for (index, (_, ty)) in parameters.iter().enumerate() {
            if ty.starts_with("Nullable<") {
                inputs[index] = parse_quote!(null);
            }
        }
        let lowered = native::probe_syscall_operands(parameters, &inputs)?;
        if lowered.len() != inputs.len() {
            return Err(validation("nullable syscall operand count changed"));
        }
        for (index, (_, ty)) in parameters.iter().enumerate() {
            if ty.starts_with("Nullable<") && lowered[index].to_token_stream().to_string() != "0usize" {
                return Err(validation("nullable syscall argument did not lower to zero"));
            }
        }
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(types: &[(&str, &str)]) -> Vec<Word> {
        let parameters: Vec<_> = types.iter().map(|(name, ty)| (name.to_string(), ty.to_string())).collect();
        let candidate = project(&parameters).unwrap();
        assert_eq!(historical(&parameters).unwrap(), candidate);
        let wire = serde_json::to_vec(&candidate).unwrap();
        assert_eq!(serde_json::from_slice::<Vec<Word>>(&wire).unwrap(), candidate);
        candidate
    }

    #[test]
    fn word_operands_preserve_signed_width_native_size_and_padding() {
        assert_eq!(checked(&[]), vec![Word::Zero; 6]);
        let all =
            checked(&[("a", "U16"), ("b", "I32"), ("c", "U32"), ("d", "I64"), ("e", "U64"), ("f", "Usize")]);
        assert_eq!(
            all,
            [Integer::U16, Integer::I32, Integer::U32, Integer::I64, Integer::U64, Integer::Usize]
                .into_iter()
                .enumerate()
                .map(|(i, source)| Word::Integer { parameter: i as u8, source })
                .collect::<Vec<_>>()
        );
        let signed = checked(&[("fd", "I32")]);
        assert_ne!(signed, checked(&[("fd", "U32")]));
        assert_eq!(signed[1..], vec![Word::Zero; 5]);
    }

    #[test]
    fn buffer_extent_is_a_slot_not_a_variable_name_or_constant() {
        let row = checked(&[("a", "Usize"), ("dst", "WriteBuffer<n>"), ("n", "I32")]);
        assert_eq!(row[1], Word::Buffer { parameter: 1, writable: true, length_parameter: 2 });
        assert_eq!(row, checked(&[("x", "Usize"), ("b", "WriteBuffer<count>"), ("count", "I32")]));
        assert_ne!(row, checked(&[("a", "Usize"), ("dst", "WriteBuffer<a>"), ("n", "I32")]));
        assert_ne!(row, checked(&[("a", "Usize"), ("src", "ReadBuffer<n>"), ("n", "I32")]));
        let early = checked(&[("size", "U64"), ("buf", "ReadBuffer<size>")]);
        assert_eq!(early[1], Word::Buffer { parameter: 1, writable: false, length_parameter: 0 });
    }

    #[test]
    fn pointer_casts_preserve_pointee_nullability_and_c_string_shape() {
        let pointer = checked(&[("p", "ConstPtr<I32>")]);
        for kind in ["MutPtr<I32>", "ConstPtr<U32>", "Nullable<ConstPtr<I32>>", "CString"] {
            assert_ne!(pointer, checked(&[("p", kind)]), "{kind}");
        }
        let mixed = checked(&[
            ("v", "Nullable<NulTerminatedArray<CString>>"),
            ("s", "Nullable<CString>"),
            ("pages", "MutPtr<ConstPtr<Void>>"),
        ]);
        assert_eq!(mixed[0], Word::CStringArray { parameter: 0, nullable: true });
        assert_eq!(mixed[1], Word::CString { parameter: 1, nullable: true });
        assert_eq!(
            mixed[2],
            Word::Pointer {
                parameter: 2,
                mutable: true,
                nullable: false,
                pointee: Pointee("ConstPtr<Void>".to_owned())
            }
        );
    }

    #[test]
    fn a_changed_native_cast_or_reordered_operand_cannot_match_the_signature() {
        let parameters = [("dst".into(), "MutPtr<Void>".into())];
        let expected = project(&parameters).unwrap();
        let input = parse_quote!(word_0);
        let readonly = parse_quote!((word_0) as *const _ as *const u8 as usize);
        let reordered = parse_quote!((word_1) as *mut _ as *mut u8 as usize);
        assert_ne!(observed_word(&parameters, 0, &input, &readonly).unwrap(), expected[0]);
        assert!(observed_word(&parameters, 0, &input, &reordered).is_err());
    }

    #[test]
    fn unsupported_or_ambiguous_signature_never_receives_words() {
        for kind in [
            "",
            "U128",
            "I32 ",
            "Ptr<U32>",
            "ConstPtr<NewRecord>",
            "MutPtr<>",
            "Nullable<Usize>",
            "Nullable<Nullable<CString>>",
            "NulTerminatedArray<U32>",
            "ReadBuffer<missing>",
            "WriteBuffer<buf>",
            "WriteBuffer<path>",
            "ReadBuffer<>",
            "WriteBuffer<len>>",
            "Nullable<WriteBuffer<len>>",
        ] {
            let parameters = [
                ("buf".into(), kind.into()),
                ("path".into(), "CString".into()),
                ("len".into(), "Usize".into()),
            ];
            assert!(project(&parameters).is_err(), "{kind}");
            assert!(historical(&parameters).is_err(), "{kind}");
        }
        for names in [vec!["a", "a"], vec!["a", "b", "c", "d", "e", "f", "g"], vec![""], vec!["9param"]] {
            let parameters: Vec<_> = names.into_iter().map(|n| (n.into(), "Usize".into())).collect();
            assert!(project(&parameters).is_err());
            assert!(historical(&parameters).is_err());
        }
    }
}
