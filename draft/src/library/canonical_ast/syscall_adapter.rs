//! ADR-074 conformance codec for a Linux x86-64 syscall consumer.
//! The call retains the external prototype. Parameter slots express the ABI
//! conversion and padding after local names have been resolved. Admission of
//! a provider, its target and its ADR-059 facts remains a graph obligation.

use super::{scoped_syscall::{self, Operand, Width}, check_encoding_version, PackageCall, AST_ENCODING_VERSION};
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
            let mut segments = vec![slot.to_string()];
            while stream.peek(Token![::]) {
                stream.parse::<Token![::]>()?;
                segments.push(stream.parse::<Ident>()?.to_string());
            }
            if segments.len() < 2 {
                return Err(stream.error("expected a qualified syscall interface"));
            }
            Ok(segments.join("::"))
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
    // The historical codec has no provider selection authority. Use the
    // same declared returning operands as the ordinary dependent-call path.
    fn transfer_operands(&self) -> Result<[Operand; 7]> {
        let (_, family, parameters) = scoped_syscall::declaration(self.number)?;
        if self.fallback.is_some() || family != scoped_syscall::Family::Transfer
            || self.args.len() != parameters.len()
            || self.args.iter().enumerate().any(|(i, name)| self.args[..i].contains(name))
        {
            return Err(invalid("expected one returning transfer with distinct ordered parameters"));
        }
        scoped_syscall::ordered_operands(self.number, parameters)
    }

    pub fn check_byte_transfer_signature(&self, typed: &Value) -> Result<()> {
        let expected = self.transfer_operands()?;
        let signature = crate::FunctionSignature { typed: typed.clone() };
        if scoped_syscall::project_operands(self, &signature)? != expected {
            return Err(invalid("changed byte-transfer operands"));
        }
        Ok(())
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
        self.transfer_operands()?;
        Ok(self.render_named())
    }

    /// Bind the authored path to its retained interface without selecting an
    /// implementation. The server checks the selected primitive separately.
    pub fn check_reference(&self, call: &PackageCall) -> Result<()> {
        if !crate::unified_imports::same_qualified_path(&self.main, &call.qualified_interface)? {
            return Err(invalid("syscall source differs from its retained interface"));
        }
        check_call(call, crate::primitive::SYSCALL_I64_SIGNATURE)
    }

    /// The single tail call limits the buffer borrow to the transfer. The
    /// caller still needs registry evidence for the selected provider and
    /// the complete adapter before this body can be admitted.
    pub fn byte_transfer(&self, call: PackageCall) -> Result<SyscallAdapter> {
        let operands = self.transfer_operands()?;
        self.check_reference(&call)?;
        crate::primitive::wrapper_body("builtin__syscall", &call.required_contract_hash)?;
        SyscallAdapter::from_scoped_words(call, operands)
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

pub(super) fn check_call(call: &PackageCall, prototype: &str) -> Result<()> {
    call.validate()?;
    if call.required_interface_hash != interface_hash(
        &call.qualified_interface, &call.required_contract_hash, &call.function_signature_hash,
    )? {
        return Err(invalid("syscall interface identity mismatch"));
    }
    crate::resolve_function_signature(
        &super::file_acquisition::manifest(), &call.function_signature_hash, prototype,
    )?;
    Ok(())
}

impl SyscallAdapter {
    /// Encode the complete ordinary word vector for comparison only.
    /// The consumer still checks the call, canonical form and review pins.
    pub fn from_scoped_words(call: PackageCall, operands: [Operand; 7]) -> Result<Self> {
        let [Operand::Literal {
            value: number_operand,
        }, arguments @ ..] = operands
        else {
            return Err(invalid("missing constant byte-transfer number"));
        };
        let words = arguments
            .into_iter()
            .map(|argument| {
                Ok(match argument {
                    Operand::Literal { value: 0 } => Word::Zero,
                    Operand::Literal { .. } => {
                        return Err(invalid("nonzero byte-transfer padding"))
                    }
                    Operand::Unsigned { parameter, width } => Word::Integer {
                        parameter,
                        source: match width {
                            Width::U16 => Integer::U16,
                            Width::U32 => Integer::U32,
                            Width::U64 => Integer::U64,
                            Width::USize => Integer::Usize,
                        },
                    },
                    Operand::SignedI32 { parameter } => Word::Integer { parameter, source: Integer::I32 },
                    Operand::SignedI64 { parameter } => Word::Integer { parameter, source: Integer::I64 },
                    Operand::StatOutputAddress { parameter } => Word::Pointer {
                        parameter, mutable: true, nullable: false,
                        pointee: "stat".to_owned().try_into().map_err(invalid)?,
                    },
                    Operand::CStringAddress { parameter } => Word::CString { parameter, nullable: false },
                    Operand::BufferAddress {
                        parameter,
                        extent_parameter,
                        writable,
                    } => Word::Buffer {
                        parameter,
                        length_parameter: extent_parameter,
                        writable,
                    },
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            call,
            number_operand,
            words,
            transfer: Transfer::Return,
        })
    }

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
        check_call(&self.call, crate::primitive::SYSCALL_I64_SIGNATURE)?;
        self.check_words()?;
        match (self.number_operand, &self.transfer) {
            (15, Transfer::RestoreSignalContext { on_return }) => {
                check_call(on_return, "() -> Never")?;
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
        let signature = crate::signature::digest(
            &super::super::file_acquisition::manifest(),
            if name == "builtin.trap" { "() -> Never" } else { crate::primitive::SYSCALL_I64_SIGNATURE },
        );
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
    fn named_transfers_require_the_declared_access_and_exact_argument_order() {
        for (number, buffer, other) in [(0, "WriteBuffer", "ReadBuffer"), (1, "ReadBuffer", "WriteBuffer")] {
            let source = format!("{{ gateway::invoke({number}, channel, storage, available) }}");
            let tail = syn::parse_str::<SyscallTail>(&source).unwrap();
            let typed = |kind| json!({"parameters":[
                {"name":"channel","type":"U32"},
                {"name":"storage","type":format!("{kind}<available>")},
                {"name":"available","type":"USize"}
            ],"result":"I64"});
            tail.check_byte_transfer_signature(&typed(buffer)).unwrap();
            assert!(tail.check_byte_transfer_signature(&typed(other)).is_err());
            let swapped = source.replace("storage, available", "available, storage");
            assert!(syn::parse_str::<SyscallTail>(&swapped).unwrap()
                .check_byte_transfer_signature(&typed(buffer)).is_err());
            let mut expected = read();
            expected.number_operand = number;
            expected.words[0] = Word::Integer { parameter: 0, source: Integer::U32 };
            expected.words[1] = Word::Buffer { parameter: 1, writable: number == 0, length_parameter: 2 };
            assert_eq!(SyscallAdapter::from_scoped_words(expected.call.clone(), tail.transfer_operands().unwrap()).unwrap(), expected);
        }
        for body in ["{ gateway::invoke(3, channel) }", "{ gateway::invoke(1, fd, data, fd) }",
                     "{ gateway::invoke(0, fd, data, length); gateway::stop() }"] {
            assert!(syn::parse_str::<SyscallTail>(body).unwrap().render_byte_transfer().is_err());
        }
    }

    #[test]
    fn read_vector_commits_to_operand_role_extent_and_type() {
        let adapter = read();
        // Calculated independently using sorted JSON keys and the v1
        // semantic AST domain, with a synthetic contract and the registered ABI.
        let digest = round_trip(&adapter);
        assert_eq!(
            digest,
            "1cb3136c64775d29171f7311decc125ca127524d41ee2c3ec77cf2277972e056"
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
