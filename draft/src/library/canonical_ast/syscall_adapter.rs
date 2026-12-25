//! ADR-074 conformance codec for a Linux x86-64 consumer of builtin.syscall.
//! The call retains the external prototype. Parameter slots express the ABI
//! conversion and padding after local names have been resolved. Admission of
//! a provider, its target and its ADR-059 facts remains a graph obligation.

use super::{check_encoding_version, PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, semantic_identity::interface_hash, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{ext::IdentExt, parse::{Parse, ParseStream}, Ident, LitInt, Token};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Integer {
    I32,
    I64,
    U16,
    U32,
    U64,
    Usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Pointee(pub String);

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
pub enum Word {
    Zero,
    Integer {
        parameter: u8,
        source: Integer,
    },
    CString {
        parameter: u8,
        nullable: bool,
    },
    CStringArray {
        parameter: u8,
        nullable: bool,
    },
    Pointer {
        parameter: u8,
        mutable: bool,
        nullable: bool,
        pointee: Pointee,
    },
    Buffer {
        parameter: u8,
        writable: bool,
        length_parameter: u8,
    },
}

/// Only ordinary package calls can cross this boundary. In particular,
/// the signal restorer retains the trap's own interface and contract pins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Transfer {
    Return,
    RestoreSignalContext { on_return: PackageCall },
    SharedStackChild,
    ReturnProbeTrampoline,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyscallAdapter {
    pub call: PackageCall,
    pub number_operand: u16,
    pub words: Vec<Word>,
    pub transfer: Transfer,
}

// Parse the exact call grammar directly. Five shipped declarations use
// "type" as a local name. Rust expression syntax would reject that name,
// while a global substitution could also rewrite an interface or a literal.
pub struct SyscallTail {
    pub main: String,
    pub number: u16,
    pub args: Vec<Ident>,
    pub fallback: Option<String>,
}

impl Parse for SyscallTail {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        fn path(stream: ParseStream<'_>) -> syn::Result<String> {
            let slot: Ident = stream.parse()?;
            stream.parse::<Token![::]>()?;
            let interface: Ident = stream.parse()?;
            Ok(format!("{slot}::{interface}"))
        }
        let block;
        syn::braced!(block in input);
        let main = path(&block)?;
        let operands;
        syn::parenthesized!(operands in block);
        let literal: LitInt = operands.parse()?;
        if !literal.to_string().bytes().all(|c| c.is_ascii_digit()) {
            return Err(syn::Error::new(
                literal.span(),
                "expected an unsigned decimal number",
            ));
        }
        let number = literal.base10_parse()?;
        let mut args = Vec::new();
        while !operands.is_empty() {
            operands.parse::<Token![,]>()?;
            args.push(operands.call(Ident::parse_any)?);
        }
        let fallback = if block.is_empty() {
            None
        } else {
            block.parse::<Token![;]>()?;
            let name = path(&block)?;
            let empty;
            syn::parenthesized!(empty in block);
            if !empty.is_empty() || !block.is_empty() {
                return Err(block.error("expected a single nullary fallback"));
            }
            Some(name)
        };
        Ok(Self {
            main,
            number,
            args,
            fallback,
        })
    }
}

impl SyscallTail {
    fn byte_transfer_names(&self) -> Result<[String; 3]> {
        if self.main != "builtin::syscall" || self.fallback.is_some()
            || !matches!(self.number, 0 | 1)
        {
            return Err(invalid("expected a single returning Linux read/write syscall"));
        }
        let [fd, buffer, count] = self.args.as_slice() else {
            return Err(invalid("expected exactly three read/write operands"));
        };
        if fd == buffer || fd == count || buffer == count {
            return Err(invalid("read/write operands must be distinct parameters"));
        }
        Ok([fd.to_string(), buffer.to_string(), count.to_string()])
    }

    pub fn check_byte_transfer_signature(&self, typed: &Value) -> Result<()> {
        let names = self.byte_transfer_names()?;
        let access = if self.number == 0 { crate::ByteBufferAccess::Write } else { crate::ByteBufferAccess::Read };
        let signature = crate::FunctionSignature { typed: typed.clone() };
        let buffers = signature.dependent_byte_buffers()?;
        if typed["result"] != "I64"
            || typed.get("safety").is_some()
            || typed.get("callable_kind").is_some()
            || typed.get("type_parameters").is_some()
            || !typed["parameters"].as_array().is_some_and(|parameters| {
                parameters.len() == 3 && parameters[0]["type"] == "U32"
                    && parameters.iter().zip(&names).all(|(param, name)| param["name"] == *name)
            })
        {
            return Err(invalid("read/write requires the exact ordered dependent signature and operands"));
        }
        if buffers.len() != 1 {
            return Err(invalid("read/write requires a single dependent byte buffer"));
        }
        let required = crate::DependentByteBuffer { parameter: 1, length_parameter: 2, access };
        crate::check_forwarded_byte_buffers(&buffers, &[required], &[Some(0), Some(1), Some(2)])
            .map_err(|_| invalid("read/write requires the exact ordered dependent signature and operands"))
    }

    /// Print the parsed identifiers directly, including LLMLang parameter
    /// names such as `type`. This does not select or authorize a provider.
    pub fn render_named(&self) -> String {
        let mut operands = self.number.to_string();
        for argument in &self.args {
            operands.push_str(", ");
            operands.push_str(&argument.to_string());
        }
        let fallback = self.fallback.as_ref().map(|path| format!("; {path}()")).unwrap_or_default();
        format!("{{ {}({operands}){fallback} }}", self.main)
    }

    pub fn render_byte_transfer(&self) -> Result<String> {
        let [fd, buffer, count] = self.byte_transfer_names()?;
        Ok(format!("{{ builtin::syscall({}, {fd}, {buffer}, {count}) }}", self.number))
    }

    /// The single tail call limits the buffer borrow to the transfer. The
    /// caller still needs registry evidence for the selected provider and
    /// the complete adapter before this body can be admitted.
    pub fn byte_transfer(&self, call: PackageCall) -> Result<SyscallAdapter> {
        self.byte_transfer_names()?;
        check_call(&call, "builtin.syscall")?;
        crate::primitive::wrapper_body("builtin__syscall", &call.required_contract_hash)?;
        Ok(SyscallAdapter {
            call,
            number_operand: self.number,
            words: vec![
                Word::Integer { parameter: 0, source: Integer::U32 },
                Word::Buffer { parameter: 1, writable: self.number == 0, length_parameter: 2 },
                Word::Integer { parameter: 2, source: Integer::Usize },
                Word::Zero, Word::Zero, Word::Zero,
            ],
            transfer: Transfer::Return,
        })
    }
}

/// U124 retains this codec for comparison. Active graphs use the general
/// dependent-call route after its verification and publication gates pass.
pub fn check_admission(ast: &Value) -> Result<()> {
    if ast["body"]["kind"] == "syscall_adapter" {
        return Err(invalid("functions: dedicated syscall adapter is comparison-only; unified publication requires verified ordinary dependent calls"));
    }
    Ok(())
}

fn check_call(call: &PackageCall, name: &str) -> Result<()> {
    call.validate()?;
    if call.package_slot != "builtin"
        || call.qualified_interface != name
        || call.required_interface_hash
            != interface_hash(
                name,
                &call.required_contract_hash,
                &call.function_signature_hash,
            )?
    {
        return Err(invalid(format!("expected the exact {name} prototype")));
    }
    Ok(())
}

impl SyscallAdapter {
    fn check_words(&self) -> Result<()> {
        if self.words.len() != 6 {
            return Err(invalid("expected exactly six syscall word slots"));
        }
        let mut padding = false;
        for (index, word) in self.words.iter().enumerate() {
            let parameter = match word {
                Word::Zero => {
                    padding = true;
                    continue;
                }
                Word::Integer { parameter, .. }
                | Word::CString { parameter, .. }
                | Word::CStringArray { parameter, .. } => parameter,
                Word::Pointer {
                    parameter, pointee, ..
                } => {
                    // In-memory callers may construct a Pointee directly.
                    Pointee::try_from(pointee.0.clone()).map_err(invalid)?;
                    parameter
                }
                Word::Buffer {
                    parameter,
                    length_parameter,
                    ..
                } => {
                    // The declared count may precede or follow the buffer.
                    // ADR-059 further constrains its type for byte_count.
                    if !matches!(
                        self.words.get(usize::from(*length_parameter)),
                        Some(Word::Integer {
                            source: Integer::I32 | Integer::U64 | Integer::Usize,
                            ..
                        })
                    ) {
                        return Err(invalid("expected a syscall buffer length slot"));
                    }
                    parameter
                }
            };
            if padding || usize::from(*parameter) != index {
                return Err(invalid(
                    "expected ordered syscall parameters followed by zeroes",
                ));
            }
        }
        Ok(())
    }

    /// Construct a v1 semantic envelope. This does not select or authorize
    /// any implementation, syscall outcome or continuation adapter.
    pub fn canonical_body(&self) -> Result<Value> {
        check_call(&self.call, "builtin.syscall")?;
        self.check_words()?;
        match (self.number_operand, &self.transfer) {
            (15, Transfer::RestoreSignalContext { on_return }) => {
                check_call(on_return, "builtin.trap")?;
            }
            (58, Transfer::SharedStackChild) | (335, Transfer::ReturnProbeTrampoline) => {}
            (15 | 58 | 335, _) => return Err(invalid("expected a dedicated syscall continuation")),
            (_, Transfer::Return) => {}
            _ => return Err(invalid("unexpected syscall continuation")),
        }
        if self.transfer != Transfer::Return && self.words.iter().any(|w| *w != Word::Zero) {
            return Err(invalid(
                "dedicated syscall continuations have no parameters",
            ));
        }
        let mut body = serde_json::to_value(self)?;
        body["kind"] = json!("syscall_adapter");
        Ok(json!({ "encoding_version": AST_ENCODING_VERSION, "body": body }))
    }
}

/// Parsing and reconstructing the envelope also rejects noncanonical
/// spellings and extra fields on externally supplied unit variants.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Envelope {
        encoding_version: u32,
        body: Body,
    }
    #[derive(Deserialize)]
    #[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
    enum Body {
        SyscallAdapter(SyscallAdapter),
    }
    let Envelope {
        encoding_version,
        body: Body::SyscallAdapter(adapter),
    } = serde_json::from_value(ast.clone())?;
    check_encoding_version(encoding_version)?;
    let canonical = adapter.canonical_body()?;
    if canonical != *ast {
        return Err(invalid("noncanonical syscall adapter"));
    }
    Ok(canonical)
}

/// Return JSON pointers relative to the adapter node and the original
/// package references in evaluation order. Validate the entire transfer
/// before exposing either site, even when called outside the AST decoder.
pub fn call_sites(node: &Value) -> Result<Vec<(&'static str, &Value)>> {
    canonical_body(&json!({"encoding_version": AST_ENCODING_VERSION, "body": node}))?;
    let mut sites = vec![("/call", &node["call"])];
    if let Some(trap) = node["transfer"].get("on_return") {
        sites.push(("/transfer/on_return", trap));
    }
    Ok(sites)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};
    use crate::semantic_identity::body_hash;

    fn call(name: &str) -> PackageCall {
        let contract = "aa".repeat(32);
        let signature = "bb".repeat(32);
        PackageCall {
            package_slot: "builtin".into(),
            qualified_interface: name.into(),
            required_interface_hash: interface_hash(name, &contract, &signature).unwrap(),
            required_contract_hash: contract,
            function_signature_hash: signature,
        }
    }

    fn read() -> SyscallAdapter {
        SyscallAdapter {
            call: call("builtin.syscall"),
            number_operand: 0,
            words: vec![
                Word::Integer {
                    parameter: 0,
                    source: Integer::I32,
                },
                Word::Buffer {
                    parameter: 1,
                    writable: true,
                    length_parameter: 2,
                },
                Word::Integer {
                    parameter: 2,
                    source: Integer::Usize,
                },
                Word::Zero,
                Word::Zero,
                Word::Zero,
            ],
            transfer: Transfer::Return,
        }
    }

    fn round_trip(adapter: &SyscallAdapter) -> String {
        let ast = adapter.canonical_body().unwrap();
        let bytes = encode_body(&ast).unwrap();
        assert_eq!(decode_body(&bytes).unwrap(), ast);
        body_hash(&ast).unwrap()
    }

    #[test]
    fn call_sites_borrow_the_validated_references_in_transfer_order() {
        for (number, transfer) in [
            (0, Transfer::Return),
            (
                15,
                Transfer::RestoreSignalContext {
                    on_return: call("builtin.trap"),
                },
            ),
            (58, Transfer::SharedStackChild),
            (335, Transfer::ReturnProbeTrampoline),
        ] {
            let ast = SyscallAdapter {
                number_operand: number,
                transfer,
                words: vec![Word::Zero; 6],
                ..read()
            }
            .canonical_body()
            .unwrap();
            let node = &ast["body"];
            let sites = call_sites(node).unwrap();
            assert_eq!(sites.len(), 1 + usize::from(number == 15));
            assert_eq!(sites[0].0, "/call");
            if number == 15 {
                assert_eq!(sites[1].0, "/transfer/on_return");
            }
            for (path, site) in sites {
                assert!(std::ptr::eq(site, node.pointer(path).unwrap()));
            }
            assert!(call_sites(&ast).is_err());
            let mut changed = node.clone();
            changed["transfer"]["on_return"] = json!(call("builtin.syscall"));
            assert!(call_sites(&changed).is_err());
            let mut changed = node.clone();
            changed["words"][0] = json!({"kind": "zero", "parameter": 0});
            assert!(call_sites(&changed).is_err());
        }
    }

    #[test]
    fn read_vector_commits_to_operand_role_extent_and_type() {
        let adapter = read();
        // Calculated independently using sorted JSON keys and the v1
        // semantic AST domain, with synthetic contract and signature pins.
        let digest = round_trip(&adapter);
        assert_eq!(
            digest,
            "306753b99cfb8da7028617b0cd80a733a8fd4b23a73c951b23ced2f5e3f0fd48"
        );
        let mut changed = adapter.clone();
        changed.number_operand = 1;
        assert_ne!(round_trip(&changed), digest);
        for (index, word) in [
            (
                0,
                Word::Integer {
                    parameter: 0,
                    source: Integer::U32,
                },
            ),
            (
                1,
                Word::Buffer {
                    parameter: 1,
                    writable: false,
                    length_parameter: 2,
                },
            ),
            (
                1,
                Word::Buffer {
                    parameter: 1,
                    writable: true,
                    length_parameter: 0,
                },
            ),
            (
                2,
                Word::Integer {
                    parameter: 2,
                    source: Integer::U64,
                },
            ),
        ] {
            let mut changed = adapter.clone();
            changed.words[index] = word;
            assert_ne!(round_trip(&changed), digest);
        }
    }

    #[test]
    fn typed_addresses_with_distinct_access_have_distinct_identities() {
        let mut adapter = read();
        adapter.words = vec![
            Word::CString {
                parameter: 0,
                nullable: false,
            },
            Word::CStringArray {
                parameter: 1,
                nullable: true,
            },
            Word::Pointer {
                parameter: 2,
                mutable: true,
                nullable: false,
                pointee: Pointee("I32".into()),
            },
            Word::Integer {
                parameter: 3,
                source: Integer::U16,
            },
            Word::Integer {
                parameter: 4,
                source: Integer::I64,
            },
            Word::Integer {
                parameter: 5,
                source: Integer::U32,
            },
        ];
        let digest = round_trip(&adapter);
        for (mutable, nullable, name) in [
            (false, false, "I32"),
            (true, true, "I32"),
            (true, false, "U32"),
        ] {
            adapter.words[2] = Word::Pointer {
                parameter: 2,
                mutable,
                nullable,
                pointee: Pointee(name.into()),
            };
            assert_ne!(round_trip(&adapter), digest);
        }
        adapter.words[2] = Word::Pointer {
            parameter: 2,
            mutable: true,
            nullable: false,
            pointee: Pointee("Unknown".into()),
        };
        assert!(adapter.canonical_body().is_err());
    }

    #[test]
    fn dedicated_profiles_require_the_exact_transfer_and_no_parameters() {
        for (number_operand, transfer) in [
            (
                15,
                Transfer::RestoreSignalContext {
                    on_return: call("builtin.trap"),
                },
            ),
            (58, Transfer::SharedStackChild),
            (335, Transfer::ReturnProbeTrampoline),
        ] {
            let mut adapter = SyscallAdapter {
                number_operand,
                transfer,
                words: vec![Word::Zero; 6],
                ..read()
            };
            round_trip(&adapter);
            let mut wrong = adapter.clone();
            wrong.transfer = Transfer::Return;
            assert!(wrong.canonical_body().is_err());
            wrong = adapter.clone();
            wrong.number_operand = 57;
            assert!(wrong.canonical_body().is_err());
            if let Transfer::RestoreSignalContext { on_return } = &mut wrong.transfer {
                wrong.number_operand = 15;
                *on_return = call("builtin.syscall");
                assert!(wrong.canonical_body().is_err());
                let mut ast = adapter.canonical_body().unwrap();
                ast["body"]["transfer"]["on_return"]["required_contract_hash"] =
                    json!("cc".repeat(32));
                assert!(body_hash(&ast).is_err());
            }
            adapter.words[0] = Word::Integer {
                parameter: 0,
                source: Integer::Usize,
            };
            assert!(adapter.canonical_body().is_err());
        }
    }

    #[test]
    fn malformed_adapters_have_no_body_hash() {
        let ast = read().canonical_body().unwrap();
        for (path, replacement) in [
            ("/encoding_version", json!(2)),
            ("/body/number_operand", json!(65536)),
            ("/body/call/package_slot", json!("other")),
            ("/body/call", json!(call("builtin.trap"))),
            ("/body/call/function_signature_hash", json!("cc".repeat(32))),
            ("/body/words", json!([Word::Zero])),
            ("/body/words/0", json!(Word::Zero)),
            ("/body/words/1/parameter", json!(0)),
            ("/body/words/1/writable", json!("true")),
            ("/body/words/1/length_parameter", json!(1)),
            ("/body/words/1/length_parameter", json!(3)),
            ("/body/words/1/length_parameter", json!(255)),
            ("/body/words/2/source", json!("i64")),
            ("/body/words/2/source", json!("u32")),
            ("/body/words/2/source", json!("u8")),
            (
                "/body/words/3",
                json!({"kind":"pointer", "parameter":3,
                "pointee":"Unknown", "nullable":false, "mutable":true}),
            ),
        ] {
            let mut changed = ast.clone();
            *changed.pointer_mut(path).unwrap() = replacement;
            assert!(body_hash(&changed).is_err(), "{path}");
        }
        for path in [
            "",
            "/body",
            "/body/call",
            "/body/words/0",
            "/body/words/3",
            "/body/transfer",
        ] {
            let mut changed = ast.clone();
            changed.pointer_mut(path).unwrap()["provider_version"] =
                json!("not a semantic operand");
            assert!(body_hash(&changed).is_err(), "{path}");
        }
    }
}
