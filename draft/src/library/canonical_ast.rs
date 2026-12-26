//! Initial closed scalar subset for ADR-074. Not yet a production wire profile.
//! The existing frontend must establish types, effects and exact references
//! before projection. Unsupported operations must not be encoded as opaque JSON.
use crate::{invalid, Result};
pub use crate::float_literal::{encode_literal, validate_literal_bits, FloatLiteralBits, FloatType};
pub use crate::structure::ReceiverMode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub mod launch_arguments;
pub mod decimal_text;
pub mod owned_text;
pub mod utf8_transfer;
pub mod syscall_adapter;
pub mod scoped_syscall;
pub mod file_acquisition;
pub(crate) mod file_close;
pub mod darwin_file_close;
pub mod darwin_file_source;
pub mod darwin_file_open;
pub mod darwin_file_transfer;
pub mod darwin_stdio_acquisition;
pub mod byte_join;
pub mod c_string;
pub mod errno_framing;
pub mod errno_access_archive;
pub mod libc_io_archive;
pub mod libc_descriptor_archive;
pub mod libc_pthread_archive;
pub mod raw_hello_archive;
pub mod raw_echo_archive;
pub mod raw_copy_archive;
pub mod calculator_archive;
pub mod pipe_poll_archive;
pub mod child_process_archive;
pub mod tcp_echo_archive;
pub mod balance_entry_archive;
pub mod argv_echo_archive;
#[cfg(test)]
mod fixed_abi_loan;
pub mod f80_sqrt_archive;
pub mod borrowed_iterators;
pub mod framing_index;
pub mod framing_collection;
pub mod framing_record;
pub mod framing_spans;
pub mod framing_digest_match_archive;
pub mod framing_hex_key_archive;
pub mod framing_structure_shape_archive;
pub mod framing_identity_archive;
pub(crate) mod framing_program_archive;
pub mod framing_stdout;
pub mod framing_read_file;
pub mod frame_validator;
pub mod frame_validator_archive;
pub mod byte_vector_source;
pub mod byte_program;
pub mod byte_expression_source;
pub mod byte_renderer_source;
pub mod renderer_header;
pub mod shared_byte_match;
pub mod ordinary_validator_source;
pub mod validator_calls_source;
pub mod validator_cells_source;
pub mod validator_dispatch_source;
mod capacity_pair;
mod stride_outcome;
mod signed_opcode;
pub use file_close::close_requirement as owned_file_close_requirement;
pub mod file_transfer;
pub mod file_write_all;
pub mod memory_read;
pub mod file_read_exact;
pub(crate) mod file_read_exact_candidate;
pub mod file_open;
pub mod file_seek;
pub mod file_seek_active;
pub mod file_buffer;
pub mod foreign_tail;
pub mod dispatch;
pub mod file_open_active;
pub mod bootstrap_stdio;
pub mod bootstrap_stdio_forward;
pub mod bootstrap_launcher;
pub mod bootstrap_run_frame;
pub mod ordinary_run_frame;
pub mod ordinary_project_helper;
pub mod owned_linux_projection;
pub mod bootstrap_source_tokens;
pub mod bootstrap_callable;
mod bootstrap_callable_typed;
mod bootstrap_hosted_callable;
pub mod ordinary_launcher;
pub mod stdio_entry;
pub mod hosted;
pub mod errno_adapter;
pub mod byte_output;
pub mod write_loop;
pub mod file_release;
pub mod dependent_call;
pub mod verification_ir;
pub mod fixed_integer_comparison;
pub mod prefix_rewrite;
pub(crate) mod source_rewrite;
pub mod framing_decimal;
pub mod framing_utf8;
pub mod command_rewrite;
pub mod command_dispatch;
pub mod scoped_command_projector;
pub(crate) mod call_projector;
mod command_dispatch_rows;
pub(crate) mod link_join;
pub(crate) mod link_validator;
pub(crate) mod frame_layout;
pub(crate) mod row_projector;
pub mod guard_projector;
pub(crate) mod direct_call;
pub use direct_call::{
    ACTIVE_BOOTSTRAP_CAPACITY, ARCHIVED_BOOTSTRAP_CAPACITY,
    BOOTSTRAP_SCALAR_FRAME_RENDERER, BOOTSTRAP_SCALAR_FRAME_VALIDATOR,
    BOOTSTRAP_QUOTED_LENGTH,
    DirectCallSignature, ARCHIVED_BOOTSTRAP_SIGNED_READ, ARCHIVED_BOOTSTRAP_STRIDE, ACTIVE_BOOTSTRAP_BYTE_ORDER, ACTIVE_BOOTSTRAP_FRAME_LAYOUT, ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE, BOOTSTRAP_BYTE_ORDER, BOOTSTRAP_GUARD_OPERANDS,
    BOOTSTRAP_DECIMAL_RENDERER, BOOTSTRAP_JSON_RENDERER, BOOTSTRAP_VARINT, BOOTSTRAP_FIELD_SPAN, BOOTSTRAP_IDENTIFIER, BOOTSTRAP_LENGTH_CONTRACT, BOOTSTRAP_LENGTH_FIELD, BOOTSTRAP_VERIFY_MATERIAL, BOOTSTRAP_WIRE_FIELD, BOOTSTRAP_WIRE_SPAN,
};
pub(crate) mod package_call;
pub use package_call::{AbiOperand, PackageCallSignature};
mod guarded_byte_range;
pub use guarded_byte_range::GuardedByteRange;

pub const AST_ENCODING_VERSION: u32 = 1;

pub(crate) fn check_encoding_version(version: u32) -> Result<()> {
    if version != AST_ENCODING_VERSION {
        return Err(invalid("unsupported canonical AST encoding version"));
    }
    Ok(())
}

/// A closed generic sequence operation. The sole type binder is shared by
/// the exclusive vector and the shared input. Reservation precedes the
/// traversal and each visited value is cloned exactly once, then pushed.
pub fn vector_extend_body() -> Value {
    serde_json::json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {"kind":"generic_vector_extend",
            "type_parameter":0, "exclusive_vector":0, "shared_clone_sequence":1}
    })
}

/// Reserve one element and move the by-value parameter into the exclusive vector.
pub fn vector_push_body() -> Value {
    serde_json::json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {"kind":"generic_vector_push",
            "type_parameter":0, "exclusive_vector":0, "moved_value":1}
    })
}

/// Allocate one owner sized for the shared source, clone in order, and
/// consume the owner into the result. The failed push calls the exact trap.
pub fn vector_clone_body(trap: PackageCall) -> Result<Value> {
    trap.validate()?;
    let name = "builtin.trap";
    let manifest = crate::Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    crate::resolve_function_signature(&manifest, &trap.function_signature_hash, "() -> Never")?;
    if trap.package_slot != "builtin" || trap.qualified_interface != name
        || trap.required_interface_hash != crate::semantic_identity::interface_hash(
            name, &trap.required_contract_hash, &trap.function_signature_hash,
        )?
    {
        return Err(invalid("expected the exact builtin.trap interface"));
    }
    crate::primitive::wrapper_body("builtin__trap", &trap.required_contract_hash)?;
    Ok(serde_json::json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {"kind":"generic_vector_clone",
            "type_parameter":0, "shared_clone_sequence":0,
            "on_push_failure":{"kind":"package_call", "reference":trap}}
    }))
}

/// Validate the supported body shape and generate its identity bytes.
pub fn encode_body(ast: &Value) -> Result<Vec<u8>> {
    crate::record::validate_ast_value(ast)?;
    let canonical = if ast.get("foreign").is_some() {
        crate::unified_imports::ForeignDeclaration::from_body(ast)?.canonical_body()?
    } else if let Some(app) = crate::checked_callback::Application::from_body(ast)? {
        app.canonical_body()?
    } else if crate::checked_record_transform::covers(ast) {
        crate::checked_record_transform::canonical(ast)?
    } else if ast["body"]["kind"] == "record_callback_identity" {
        crate::checked_callback::identity_body(true, false)
    } else if ast["body"]["kind"] == "unsafe_record_consumer" {
        crate::checked_callback::identity_body(true, true)
    } else if crate::checked_callback::pointer_identity(ast) {
        crate::checked_callback::pointer_body(false)
    } else if ast["body"]["kind"] == "unsafe_pointer_consumer" {
        crate::checked_callback::pointer_body(true)
    } else if ast["body"]["kind"] == "syscall_adapter" {
        syscall_adapter::canonical_body(ast)?
    } else if ast["body"]["kind"] == "file_release" {
        file_release::FileRelease::from_body(ast)?.canonical_body()?
    } else if ast["body"]["kind"] == file_release::DARWIN_KIND {
        file_release::check_darwin_comparison_body(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == "file_close" {
        file_close::canonical_body(ast)?
    } else if ast["body"]["kind"] == darwin_file_close::KIND {
        darwin_file_close::canonical_body(ast)?
    } else if ast["body"]["kind"] == darwin_file_open::KIND {
        darwin_file_open::canonical_body(ast)?
    } else if ast["body"]["kind"] == darwin_file_transfer::KIND {
        darwin_file_transfer::canonical_body(ast)?
    } else if ast["body"]["kind"] == darwin_stdio_acquisition::KIND {
        darwin_stdio_acquisition::canonical_body(ast)?
    } else if ast["body"]["kind"] == bootstrap_launcher::KIND {
        bootstrap_launcher::canonical_body(ast)?
    } else if ast["body"]["kind"] == bootstrap_run_frame::KIND {
        bootstrap_run_frame::canonical_body(ast)?
    } else if ast["body"]["kind"] == dispatch::KIND {
        dispatch::decode(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == crate::named_function_text::sum_call::KIND {
        crate::named_function_text::sum_call::canonical(ast)?
    } else if ast["body"]["kind"] == crate::named_function_text::nominal::KIND {
        crate::named_function_text::nominal::canonical(ast)?
    } else if ast["body"]["kind"] == crate::named_function_text::record_call::KIND {
        crate::named_function_text::record_call::canonical(ast)?
    } else if ast["body"]["kind"] == crate::named_function_text::parent_record::KIND {
        crate::named_function_text::parent_record::canonical(ast)?
    } else if ast["body"]["kind"] == crate::named_function_text::transaction::KIND {
        crate::named_function_text::transaction::canonical(ast)?
    } else if ast["body"]["kind"] == crate::named_function_text::managed_read::KIND {
        crate::named_function_text::managed_read::canonical(ast)?
    } else if ast["body"]["kind"] == crate::named_function_text::managed::KIND {
        crate::named_function_text::managed::canonical(ast)?
    } else if ast["body"]["kind"] == crate::named_function_text::record_mutation::KIND {
        crate::named_function_text::record_mutation::canonical(ast)?
    } else if crate::named_function_text::scoped_read::covers(ast) {
        crate::named_function_text::scoped_read::canonical(ast)?
    } else if ast["body"]["kind"] == file_buffer::KIND {
        file_buffer::decode(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == ordinary_run_frame::KIND {
        ordinary_run_frame::Frame::from_body(ast)?.canonical_body()?
    } else if ast["body"]["kind"] == ordinary_project_helper::KIND {
        ordinary_project_helper::body(&ordinary_project_helper::requirement(ast)?)?
    } else if ast["body"]["kind"] == ordinary_launcher::KIND {
        ordinary_launcher::body(ordinary_launcher::catalog(ast)?, &ordinary_launcher::requirements(ast)?, ordinary_launcher::receive_window(ast)?,
            &ordinary_launcher::projections(ast)?, ordinary_launcher::token_profile(ast)?.as_ref(), ordinary_launcher::callable_version(ast)?)?
    } else if ast["body"]["kind"] == frame_validator_archive::KIND {
        frame_validator_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == "owned_c_string" {
        c_string::canonical_body(ast)?
    } else if ast["body"]["kind"] == "errno_framing" {
        errno_framing::canonical_body(ast)?
    } else if ast["body"]["kind"] == errno_access_archive::KIND {
        errno_access_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == libc_io_archive::KIND {
        libc_io_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == libc_descriptor_archive::KIND {
        libc_descriptor_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == libc_pthread_archive::KIND {
        libc_pthread_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == raw_hello_archive::KIND {
        raw_hello_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == raw_echo_archive::KIND {
        raw_echo_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == raw_copy_archive::KIND {
        raw_copy_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == calculator_archive::KIND {
        calculator_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == pipe_poll_archive::KIND {
        pipe_poll_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == child_process_archive::KIND {
        child_process_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == tcp_echo_archive::KIND {
        tcp_echo_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == balance_entry_archive::KIND {
        balance_entry_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == argv_echo_archive::KIND {
        argv_echo_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == f80_sqrt_archive::KIND {
        f80_sqrt_archive::canonical_body(ast)?
    } else if let Some(profile) = borrowed_iterators::Profile::decode(ast) {
        profile.body()
    } else if ast["body"]["kind"] == "borrowed_iterator_comparison" {
        borrowed_iterators::canonical_body(ast)?
    } else if ast["body"]["kind"] == "framing_index_comparison" {
        framing_index::canonical_body(ast)?
    } else if ast["body"]["kind"] == framing_collection::KIND {
        framing_collection::canonical_body(ast)?
    } else if ast["body"]["kind"] == framing_record::KIND {
        framing_record::canonical_body(ast)?
    } else if ast["body"]["kind"] == framing_spans::KIND {
        framing_spans::canonical_body(ast)?
    } else if ast["body"]["kind"] == framing_digest_match_archive::KIND {
        framing_digest_match_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == framing_hex_key_archive::KIND {
        framing_hex_key_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == byte_program::KIND {
        byte_program::canonical_body(ast)?
    } else if ast["body"]["kind"] == framing_identity_archive::KIND {
        framing_identity_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == framing_program_archive::KIND {
        framing_program_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == framing_structure_shape_archive::KIND {
        framing_structure_shape_archive::canonical_body(ast)?
    } else if ast["body"]["kind"] == framing_stdout::KIND {
        framing_stdout::canonical_body(ast)?
    } else if ast["body"]["kind"] == framing_read_file::KIND {
        framing_read_file::canonical_body(ast)?
    } else if ast["body"]["kind"] == byte_join::KIND {
        byte_join::canonical(ast)?
    } else if ast["body"]["kind"] == "checked_c_string" {
        c_string::canonical_active_body(ast)?
    } else if ast["body"]["kind"] == "file_acquisition" {
        file_acquisition::FileAcquisition::from_body(ast)?.canonical_body()?
    } else if file_transfer::Mode::from_body(ast).is_some() {
        file_transfer::FileTransfer::from_body(ast)?.canonical_body()?
    } else if matches!(ast["body"]["kind"].as_str(), Some(memory_read::READ | memory_read::EXACT)) {
        memory_read::canonical(ast)?
    } else if ast["body"]["kind"] == "file_write_all" {
        file_write_all::FileWriteAll::from_body(ast)?.canonical_body()?
    } else if ast["body"]["kind"] == file_read_exact::KIND {
        file_read_exact::canonical_body(ast)?
    } else if ast["body"]["kind"] == file_open::KIND {
        file_open::canonical_body(ast)?
    } else if ast["body"]["kind"] == file_seek::KIND {
        file_seek::canonical_body(ast)?
    } else if ast["body"]["kind"] == file_open_active::KIND {
        file_open_active::canonical_body(ast)?
    } else if ast["body"]["kind"] == foreign_tail::KIND {
        foreign_tail::Tail::decode(ast)?.body()?
    } else if ast["body"]["kind"] == file_seek_active::KIND {
        file_seek_active::canonical_body(ast)?
    } else if ast["body"]["kind"] == bootstrap_stdio::KIND {
        bootstrap_stdio::canonical_body(ast)?
    } else if ast["body"]["kind"] == bootstrap_stdio_forward::KIND || bootstrap_stdio_forward::ordinary(ast).is_some() {
        bootstrap_stdio_forward::canonical_body(ast)?
    } else if let Some(op) = byte_output::Operation::decode(ast) {
        op.body()
    } else if ast["body"]["kind"] == hosted::KIND {
        hosted::check(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == crate::primitive::HOSTED {
        crate::primitive::check_hosted_body(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == errno_adapter::KIND {
        errno_adapter::Op::decode(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == "literal_write_loop" {
        write_loop::WriteLoop::from_body(ast)?.canonical_body()?
    } else if ast["body"]["kind"] == "stdio_entry" {
        stdio_entry::StdioEntry::from_body(ast)?.canonical_body()?
    } else if ast["body"]["kind"] == "generic_vector_extend" {
        vector_extend_body()
    } else if ast["body"]["kind"] == crate::named_function_text::parametric_move::KIND {
        crate::named_function_text::parametric_move::body()
    } else if ast["body"]["kind"] == crate::named_function_text::observation_call::KIND
        || ast["body"]["kind"] == crate::named_function_text::observation_call::ZIP_KIND {
        crate::named_function_text::observation_call::decode(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == crate::named_function_text::vector_call::KIND {
        crate::named_function_text::vector_call::decode(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == crate::named_function_text::zip_consumer::KIND {
        crate::named_function_text::zip_consumer::decode(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == crate::named_function_text::owned_event::KIND {
        crate::named_function_text::owned_event::decode(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == crate::named_function_text::iterator_chain::KIND {
        crate::named_function_text::iterator_chain::decode(ast)?;
        ast.clone()
    } else if ast["body"]["kind"] == "generic_vector_push" {
        vector_push_body()
    } else if let Some(form) = owned_text::Form::of_body(ast) {
        form.rebuild(ast)?
    } else if ast["body"]["kind"] == "decimal_text" {
        decimal_text::canonical_body(ast)?
    } else if ast["body"]["kind"] == "generic_vector_clone" {
        vector_clone_body(serde_json::from_value(ast["body"]["on_push_failure"]["reference"].clone())?)?
    } else {
        let envelope: AstEnvelope = serde_json::from_value(ast.clone())?;
        envelope.validate()?;
        serde_json::to_value(envelope)?
    };
    if canonical != *ast {
        return Err(invalid("noncanonical semantic AST"));
    }
    let mut bytes = Vec::new();
    crate::record::canonical_json(&canonical, &mut bytes)?;
    Ok(bytes)
}

/// Check a canonical BodyHash preimage. Alternate JSON spellings are rejected.
pub fn decode_body(bytes: &[u8]) -> Result<Value> {
    let ast = serde_json::from_slice(bytes)?;
    if encode_body(&ast)? != bytes {
        return Err(invalid("noncanonical semantic AST bytes"));
    }
    Ok(ast)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScalarType {
    Bool, I8, I16, I32, I64, U8, U16, U32, U64, Usize,
    #[serde(rename = "iword")] IWord,
    #[serde(rename = "uword")] UWord,
}

impl ScalarType {
    pub(crate) fn integer_bounds(self) -> Option<(i128, i128)> {
        let (signed, width) = match self {
            Self::Bool | Self::IWord | Self::UWord => return None,
            Self::I8 => (true, 8), Self::I16 => (true, 16),
            Self::I32 => (true, 32), Self::I64 => (true, 64),
            Self::U8 => (false, 8), Self::U16 => (false, 16),
            Self::U32 => (false, 32), Self::U64 => (false, 64),
            // Usize is its own 64-bit unsigned type (owner decision,
            // 2026-12-12), not an alias of U64: it never enters the word
            // surface and never collapses into U64 spellings.
            Self::Usize => (false, 64),
        };
        let limit = 1_i128 << (if signed { width - 1 } else { width });
        Some((if signed { -limit } else { 0 }, limit - 1))
    }

    fn from_integer_tag(tag: &Value) -> Option<Self> {
        match tag.as_str()? {
            "i8" => Some(Self::I8), "i16" => Some(Self::I16),
            "i32" => Some(Self::I32), "i64" => Some(Self::I64),
            "u8" => Some(Self::U8), "u16" => Some(Self::U16),
            "u32" => Some(Self::U32), "u64" => Some(Self::U64),
            "usize" => Some(Self::Usize),
            "iword" => Some(Self::IWord), "uword" => Some(Self::UWord),
            _ => None,
        }
    }

    /// Whether one exact integer value fits this type's range. Usize and the
    /// fixed-width integers admit their full range; Bool and the word-only
    /// surface admit nothing.
    pub fn integer_contains(self, value: i128) -> bool {
        self.integer_bounds().is_some_and(|(low, high)| value >= low && value <= high)
    }

    /// Whether this scalar is a fixed-width integer type (including Usize).
    pub fn is_integer(self) -> bool {
        self.integer_bounds().is_some()
    }

    pub fn validate_integer(self, value: &str) -> Result<()> {
        // I64 retains its existing unique literal node and encoding.
        if self == Self::I64 {
            return Err(invalid("i64 requires the dedicated literal node"));
        }
        let (low, high) = self.integer_bounds().ok_or_else(|| invalid("expected integer type"))?;
        let number = value.parse::<i128>().map_err(|_| invalid("invalid integer literal"))?;
        if number.to_string() != value || !(low..=high).contains(&number) {
            return Err(invalid("noncanonical or out-of-range integer literal"));
        }
        Ok(())
    }
}

/// A body-surface type. Scalar names keep their historical wire spellings
/// byte for byte; the six floating-point formats extend the surface
/// additively without touching the existing encoding. U128 is word-only:
/// it is admitted solely as the bit word of the float fragment's bit
/// operations, and every arithmetic or comparison use fails closed.
///
/// The sum surfaces close the experimental sum family (owner decision,
/// 2026-12-11): `Option` generalizes the minimal integer-option form to any
/// admitted payload and `Result` adds an ok/err pair, with strictly
/// recursive annotation-CamelCase wire spellings and bounded nesting.
/// Fixed-width integer payloads keep their dedicated `some_integer` /
/// `option_none` constructor nodes; `Option<Bool>` becomes decodable,
/// closing the historically unreachable encoding asymmetry without changing
/// any admitted BodyHash. Scalar error labels are not body-surface sums:
/// failures stay `Fail`/outcome semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyType {
    /// The immutable argument owner supplied by ordinary ADR-032 startup.
    LaunchArgs,
    Utf8,
    MutText,
    Text,
    /// The existing checked scalar error payload. Inferred only when
    /// matching a checked call; it cannot be declared in a signature.
    CheckedScalarError,
    /// An inferred, one-shot scalar computation. Local only. Construction
    /// captures arguments and a later await consumes this binding.
    Computation(ScalarType),
    Scalar(ScalarType),
    Float(FloatType),
    U128,
    /// Body-surface option: a tag plus one payload of any admitted body
    /// type. The wire spelling is `Option<payload>` with annotation-CamelCase
    /// payloads, byte-identical to the historical integer-option names.
    Option(Box<BodyType>),
    /// Body-surface result: an ok payload and an err payload, spelled
    /// `Result<ok, err>` with the exact `, ` separator.
    Result(Box<BodyType>, Box<BodyType>),
    /// A body-surface sequence: an element type plus its borrow role
    /// (owner decision, 2026-12-12). The wire spelling is
    /// `Sequence<{element}>` for the shared role and `MutSequence<{element}>`
    /// for the exclusive role. The historical byte-slice spellings collapse
    /// into this surface: `ByteSlice`, `&[U8]` and the borrow-kind objects
    /// project to the shared `Sequence<U8>`, `MutSequence` and
    /// `BorrowedSlice` to the exclusive `MutSequence<U8>`. Sequence elements
    /// are fixed-width scalars other than the word-only U128; generic
    /// payloads and callable markers fail closed.
    Sequence { element: Box<BodyType>, role: BorrowRole },
    /// A byte loan whose extent is the Usize parameter at the given position.
    /// This comparison surface is restricted to returning package calls.
    DependentBytes { extent_parameter: u32, role: BorrowRole },
    /// A borrowed NUL-terminated string available only to a scoped ABI call.
    ScopedCString,
    /// Whole exclusive Linux x86-64 stat output, 18 initialized U64 words.
    ScopedStatOutput,
    /// The affine owner surfaces of the allocation family (increment 2,
    /// owner decision, 2026-12-12): `Allocation<U8>` and `Vector<U8>`. The
    /// element must be the byte scalar in this increment — non-byte owner
    /// elements fail closed. The borrow mode rides in the surface spelling:
    /// an owned owner is the bare spelling, an exclusive owner borrow is
    /// `&mut {spelling}` (the parameter surface of the append and push
    /// operations); a shared owner borrow fails closed. Owners are affine:
    /// they cannot be copied, a consuming operation moves them, and the
    /// use-after-move check stays a production admission obligation.
    Owner { element: Box<BodyType>, kind: OwnerKind, borrow: OwnerBorrow },
    /// A body-surface fixed-length array: an element type and its exact
    /// length. The wire spelling is `[{element}; {length}]`, matching the
    /// source spelling `[0u8; 20]`. Elements follow the sequence rule.
    Array { element: Box<BodyType>, length: u64 },
    /// The body-surface fixed-width vector of the SIMD family: an element
    /// type and its exact lane count over the closed shape set `(U8, 16)`,
    /// `(I16, 8)` and `(I32, 4)` (ADR-049). The wire spelling is
    /// `Vector<U8,16>` — no spaces between the type arguments — and the
    /// single-payload `Vector<U8>` owner spelling stays a distinct surface.
    /// Each value holds exactly `N` initialized lanes in memory order, and
    /// every lane follows the value semantics of its scalar type. The
    /// `ReadBlock<T,N>`/`WriteBlock<T,N>` parameter surfaces are the shared
    /// and exclusive borrow roles over the matching `[T; N]` array; the
    /// roles ride the SIMD operation nodes, not the type surface.
    Vector { element: Box<BodyType>, length: u64 },
    /// The pull-iterator surfaces of increment 3 (owner decision, 2026-12-12):
    /// the cursor lang.md spells `Iterator<T>` for the owning surface and
    /// `Iterator<Shared<T>>` / `Iterator<Exclusive<T>>` for the borrowed
    /// surfaces. The role is identity — the same pull over a shared and an
    /// owning iterator surface hashes differently. Elements are fixed-width
    /// scalars other than the word-only U128; generic payloads, owner
    /// elements and every compound payload fail closed. The frontend's
    /// parameter-kind spelling `MutIterator<T>` stays in the native layer:
    /// the body surface has no historical iterator spellings, so no collapse
    /// form exists.
    Iterator { element: Box<BodyType>, role: Option<BorrowRole> },
    /// The no-value payload of allocation push and the result of a store.
    /// An admitted standalone store completes with Unit. Bindings,
    /// parameters and explicit construction of a Unit value fail closed.
    Unit,
    /// Outcome surfaces confined to the registered primitive wrappers
    /// (PC-8..10). None is a general-purpose scalar or sum payload.
    AbiResult,
    Never,
    CMutPtrI32,
    /// One type variable of the enclosing generic function (owner decision,
    /// 2026-12-12: the body canonicalizes once and commits to the variable's
    /// declaration position, never to its authored spelling). The wire
    /// spelling is the canonical spelling of the declaration position —
    /// `T` for the first declared type parameter, `U` for the second, and so
    /// on through the canonical sequence below — exactly like the generic
    /// package signature spellings. The authored variable name is bound to
    /// its declaration position at the resolved signature boundary and never
    /// reaches the canonical body, so renaming the declared variables
    /// preserves BodyHash while the declaration order (the position and
    /// arity the uses bind to) is identity. A variable is admitted wherever
    /// a payload type is: parameters, results, let bindings, sum payloads,
    /// sequence and iterator elements, and callable input/result payloads —
    /// the real stdlib surfaces (`Option<T>`, `Result<T, E>`,
    /// `Sequence<T>`, `Iterator<Shared<T>>`, `Callable<T, Option<U>>`).
    /// Array elements, owner elements, SIMD shapes and every other closed
    /// element rule keep their concrete-type requirement and fail closed.
    /// A type variable that the enclosing signature does not declare fails
    /// closed at the annotation boundary; nodes whose semantics need a
    /// concrete type (arithmetic, comparisons, conversions) fail closed on
    /// specialization grounds until monomorphic instantiation supplies it.
    TypeVar { name: String },
    /// Exact first-binder shared input in ADR-046 sum headers only.
    /// Never a value, payload, local, result or explicit type argument.
    SharedInput,
    /// An exact record revision: the record's type hash, exactly like the
    /// exact layout query's reference. The revision identity commits to the
    /// declaration; the wire spelling is `Record_<type hash>`, matching the
    /// exact record pin spelling of the native source dialect. The revision
    /// itself is admitted through an authorized structure resolver; the
    /// spelling alone validates only its digest.
    Record(String),
    /// The body-surface marker of one callback parameter: the callable
    /// type's exact non-generic spelling as resolved from the signature.
    /// The wire spelling is `Callable<input, result>` for the once-callable
    /// form and `CallableMut<input, result>` for the repeated-call form —
    /// byte-identical to the signature spelling — so the call sites type
    /// their single argument and result strictly. The parameter's position
    /// in the ordered signature is the identity carrier of the binding, and
    /// the actually bound callable is a runtime binding that never enters
    /// body identity. Generic spellings and nested callable inputs fail
    /// closed; callback markers are admitted only as body parameters.
    Callable { mutable: bool, input: Box<BodyType>, result: Box<BodyType> },
}

/// The borrow role of a body-surface sequence: shared reads or exclusive
/// writes. The role is identity — the same traversal over a shared
/// `Sequence<U8>` and an exclusive `MutSequence<U8>` hashes differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorrowRole { Shared, Exclusive }

/// The kind of an affine owner surface: the fixed-capacity allocation of
/// the hosted profile or the growable vector. The kind is identity —
/// `allocation::into_values` moves an `Allocation<U8>` into a `Vector<U8>`
/// and the kinds hash differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerKind { Allocation, Vector }

/// How an owner surface is held: owned (the affine value itself),
/// exclusively borrowed (the `&mut Allocation<U8>` parameter surface of the
/// push and append operations), or shared (the element surface a shared
/// traversal lends over owner elements). The mode is identity; the shared
/// mode arises only as the derived element binding of a `for` traversal and
/// has no parameter spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerBorrow { Owned, Shared, Exclusive }

impl BorrowRole {
    /// The exclusive role permits element writes; the shared role is
    /// read-only (decision D: a write through a shared borrow fails closed).
    pub fn writable(self) -> bool {
        self == Self::Exclusive
    }
}

/// The canonical type-variable spellings by declaration position: the first
/// declared type parameter canonicalizes to `T`, the second to `U`, and so
/// on through `Z`. The canonical body commits to the declaration position,
/// never to the authored spelling, so the name is outside identity exactly
/// like a bound local's source name (010): renaming the declared variables
/// preserves BodyHash, and the positions the uses bind to are identity. The
/// real generic package signatures spell at most two variables (`<T, U>`),
/// so the seven-spelling bound is ample; more declared variables fail
/// closed. The spellings collide with no admitted body-surface name.
pub(crate) const CANONICAL_TYPE_VARIABLES: [&str; 7] = ["T", "U", "V", "W", "X", "Y", "Z"];

/// The canonical spelling of one declared type variable by its declaration
/// position, or a fail-closed error beyond the canonical sequence.
fn canonical_type_variable(position: usize) -> Result<&'static str> {
    CANONICAL_TYPE_VARIABLES.get(position).copied()
        .ok_or_else(|| invalid("more than seven type parameters fail closed"))
}

/// Resolve one bare annotation name against the enclosing signature's
/// declared type parameters: the declaration position supplies the canonical
/// spelling. The canonical list resolves identity — the wire spellings are
/// already canonical. An undeclared variable returns None and the caller
/// fails closed; a declaration position beyond the canonical sequence fails
/// closed with the arity diagnostic.
fn resolve_type_variable(name: &str, variables: &[String]) -> Result<Option<&'static str>> {
    match variables.iter().position(|variable| variable == name) {
        None => Ok(None),
        Some(position) => canonical_type_variable(position).map(Some),
    }
}

/// A plain annotation identifier: the shape a type-variable use spells.
fn plain_identifier(value: &str) -> bool {
    let mut chars = value.bytes();
    chars.next().is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && chars.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

impl BodyType {
    fn scalar(self) -> Option<ScalarType> {
        match self {
            Self::Scalar(ty) => Some(ty),
            Self::Float(_) | Self::U128 | Self::Option(_) | Self::Result(_, _)
            | Self::Sequence { .. } | Self::DependentBytes { .. } | Self::ScopedCString | Self::ScopedStatOutput | Self::Array { .. } | Self::Vector { .. }
            | Self::Owner { .. } | Self::Record(_) | Self::Callable { .. }
            | Self::LaunchArgs | Self::Utf8 | Self::MutText | Self::Text | Self::Computation(_) | Self::CheckedScalarError | Self::Unit | Self::AbiResult | Self::Never | Self::CMutPtrI32
            | Self::Iterator { .. } | Self::SharedInput | Self::TypeVar { .. } => None,
        }
    }

    fn float(self) -> Option<FloatType> {
        match self {
            Self::Float(ty) => Some(ty),
            Self::Scalar(_) | Self::U128 | Self::Option(_) | Self::Result(_, _)
            | Self::Sequence { .. } | Self::DependentBytes { .. } | Self::ScopedCString | Self::ScopedStatOutput | Self::Array { .. } | Self::Vector { .. }
            | Self::Owner { .. } | Self::Record(_) | Self::Callable { .. }
            | Self::LaunchArgs | Self::Utf8 | Self::MutText | Self::Text | Self::Computation(_) | Self::CheckedScalarError | Self::Unit | Self::AbiResult | Self::Never | Self::CMutPtrI32
            | Self::Iterator { .. } | Self::SharedInput | Self::TypeVar { .. } => None,
        }
    }

    /// The fixed-width integer scalar of this body surface, including Usize;
    /// every other surface returns None.
    pub fn integer_scalar(&self) -> Option<ScalarType> {
        match self {
            Self::Scalar(scalar) if scalar.is_integer() => Some(*scalar),
            _ => None,
        }
    }

    /// The sequence surface of this type: its element and borrow role.
    /// Arrays are not sequences — indexed reads and lengths treat them
    /// separately below.
    fn sequence(self) -> Option<(BodyType, BorrowRole)> {
        match self {
            Self::Sequence { element, role } => Some((*element, role)),
            Self::Scalar(_) | Self::Float(_) | Self::U128 | Self::Option(_)
            | Self::Result(_, _) | Self::DependentBytes { .. } | Self::ScopedCString | Self::ScopedStatOutput | Self::Array { .. } | Self::Vector { .. }
            | Self::Owner { .. } | Self::Record(_) | Self::Callable { .. }
            | Self::LaunchArgs | Self::Utf8 | Self::MutText | Self::Text | Self::Computation(_) | Self::CheckedScalarError | Self::Unit | Self::AbiResult | Self::Never | Self::CMutPtrI32
            | Self::Iterator { .. } | Self::SharedInput | Self::TypeVar { .. } => None,
        }
    }

    /// The array surface of this type: its element and exact length.
    fn array(self) -> Option<(BodyType, u64)> {
        match self {
            Self::Array { element, length } => Some((*element, length)),
            _ => None,
        }
    }

    /// The closed SIMD vector surface of this type: its lane scalar and
    /// lane count. Only the exact `(U8, 16)`, `(I16, 8)` and `(I32, 4)`
    /// shapes of ADR-049 return a shape; every other surface returns None.
    pub fn simd_vector(&self) -> Option<(ScalarType, u64)> {
        match self {
            Self::Vector { element, length } => match (&**element, *length) {
                (BodyType::Scalar(ScalarType::U8), 16) => Some((ScalarType::U8, 16)),
                (BodyType::Scalar(ScalarType::I16), 8) => Some((ScalarType::I16, 8)),
                (BodyType::Scalar(ScalarType::I32), 4) => Some((ScalarType::I32, 4)),
                _ => None,
            },
            _ => None,
        }
    }

    fn integer_bounds(self) -> Option<(i128, i128)> {
        self.scalar()?.integer_bounds()
    }

    /// The bit word of a bit-level operation: the fixed-width integer words
    /// plus the word-only U128. Booleans, floats, sequences and arrays are
    /// not words.
    fn word(self) -> Option<WordType> {
        match self {
            Self::Scalar(ty) => WordType::from_scalar(ty),
            Self::U128 => Some(WordType::U128),
            Self::Float(_) | Self::Option(_) | Self::Result(_, _)
            | Self::Sequence { .. } | Self::DependentBytes { .. } | Self::ScopedCString | Self::ScopedStatOutput | Self::Array { .. } | Self::Vector { .. }
            | Self::Owner { .. } | Self::Record(_) | Self::Callable { .. }
            | Self::LaunchArgs | Self::Utf8 | Self::MutText | Self::Text | Self::Computation(_) | Self::CheckedScalarError | Self::Unit | Self::AbiResult | Self::Never | Self::CMutPtrI32
            | Self::Iterator { .. } | Self::SharedInput | Self::TypeVar { .. } => None,
        }
    }

    fn from_wire_name(name: &str) -> Result<Self> {
        if let Some(ty) = dependent_call::parse_parameter(name)? {
            return Ok(ty);
        }
        // The wire spellings of the type variables are already canonical, so
        // the wire path resolves bare names against the canonical sequence.
        let variables = CANONICAL_TYPE_VARIABLES.iter().map(|name| name.to_string())
            .collect::<Vec<_>>();
        if let Some(vector) = parse_vector_spelling(name)? {
            return Ok(vector);
        }
        if let Some(owner) = parse_owner_spelling_in(name, &variables)? {
            return Ok(owner);
        }
        if let Some(sequence) = parse_sequence_spelling(name, &variables)? {
            return Ok(sequence);
        }
        if let Some(array) = parse_array_spelling(name, &variables)? {
            return Ok(array);
        }
        if let Some(iterator) = parse_iterator_spelling(name, &variables)? {
            return Ok(iterator);
        }
        let scalar = match name {
            "bool" => ScalarType::Bool,
            "i8" => ScalarType::I8,
            "i16" => ScalarType::I16,
            "i32" => ScalarType::I32,
            "i64" => ScalarType::I64,
            "u8" => ScalarType::U8,
            "u16" => ScalarType::U16,
            "u32" => ScalarType::U32,
            "u64" => ScalarType::U64,
            "usize" => ScalarType::Usize,
            "iword" => ScalarType::IWord, "uword" => ScalarType::UWord,
            "u128" => return Ok(Self::U128),
            // The no-value surface rides the wire as the push result's ok
            // payload and the trap primitive's result; binding, parameter
            // and result surfaces reject it in validation.
            "Text" => return Ok(Self::Text),
            "Utf8" => return Ok(Self::Utf8),
            "&mut Text" => return Ok(Self::MutText),
            "LaunchArgs" => return Ok(Self::LaunchArgs),
            "ScopedStatOutput" => return Ok(Self::ScopedStatOutput),
            "ScopedCString" => return Ok(Self::ScopedCString),
            "Unit" => return Ok(Self::Unit),
            "AbiResult" => return Ok(Self::AbiResult),
            "Never" => return Ok(Self::Never),
            "CMutPtr<I32>" => return Ok(Self::CMutPtrI32),
            _ => {
                if name.starts_with("Option<") || name.starts_with("Result<") {
                    return parse_sum(name, &variables);
                }
                // Exact record revisions use the native pin spelling. Only
                // the exact 64-hex digest form is admitted; every other
                // spelling fails closed.
                if let Some(hash) = name.strip_prefix("Record_") {
                    if crate::structure::exact_digest(hash) {
                        return Ok(Self::Record(hash.into()));
                    }
                    return Err(invalid("unsupported body type"));
                }
                if let Some(callback) = parse_callable(name, &variables)? {
                    return Ok(callback);
                }
                // The canonical type-variable spellings decode to the wire
                // variable surface; every other bare name fails closed.
                if let Some(canonical) = resolve_type_variable(name, &variables)? {
                    return Ok(Self::TypeVar { name: canonical.to_owned() });
                }
                return FloatType::from_wire_name(name).map(Self::Float)
                    .ok_or_else(|| invalid("unsupported body type"));
            }
        };
        Ok(Self::Scalar(scalar))
    }

    /// Parse a source or proof type annotation. Signatures spell scalars in
    /// CamelCase and floats per the versioned format names; sum surfaces use
    /// the strict recursive parser; sequence and array surfaces collapse the
    /// historical byte-slice spellings into the canonical forms. Without a
    /// declared type-parameter list no bare name resolves as a type variable,
    /// so every variable use fails closed.
    fn from_annotation(name: &str) -> Result<Self> {
        Self::from_annotation_in(name, &[])
    }

    /// The variables-aware annotation parser: `variables` carries the
    /// enclosing function's declared type parameters in declaration order,
    /// and each declared spelling resolves to the canonical spelling of its
    /// position. An undeclared bare name fails closed.
    fn from_annotation_in(name: &str, variables: &[String]) -> Result<Self> {
        if let Some(vector) = parse_vector_annotation(name)? {
            return Ok(vector);
        }
        if let Some(owner) = parse_owner_spelling_in(name, variables)? {
            return Ok(owner);
        }
        if let Some(sequence) = parse_sequence_spelling(name, variables)? {
            return Ok(sequence);
        }
        if let Some(array) = parse_array_spelling(name, variables)? {
            return Ok(array);
        }
        if let Some(iterator) = parse_iterator_spelling(name, variables)? {
            return Ok(iterator);
        }
        let scalar = match name {
            "Bool" => ScalarType::Bool,
            "I8" => ScalarType::I8,
            "I16" => ScalarType::I16,
            "I32" => ScalarType::I32,
            "I64" => ScalarType::I64,
            "U8" => ScalarType::U8,
            "U16" => ScalarType::U16,
            "U32" => ScalarType::U32,
            "U64" => ScalarType::U64,
            "Usize" => ScalarType::Usize,
            "IWord" => ScalarType::IWord, "UWord" => ScalarType::UWord,
            "U128" => return Ok(Self::U128),
            "AbiResult" => return Ok(Self::AbiResult),
            "Never" => return Ok(Self::Never),
            "CMutPtr<I32>" => return Ok(Self::CMutPtrI32),
            _ => {
                if name.starts_with("Option<") || name.starts_with("Result<") {
                    return parse_sum(name, variables);
                }
                if let Some(callback) = parse_callable(name, variables)? {
                    return Ok(callback);
                }
                // A declared type parameter resolves to its canonical
                // spelling; the float names parse before the
                // undeclared-variable diagnostic, and every other bare name
                // fails closed — an undeclared variable with its own
                // diagnostic, anything else with the historical message.
                if let Some(canonical) = resolve_type_variable(name, variables)? {
                    return Ok(Self::TypeVar { name: canonical.to_owned() });
                }
                return FloatType::parse(name).map(Self::Float).ok_or_else(|| {
                    if !variables.is_empty() && plain_identifier(name) {
                        invalid(format!("undeclared type variable '{name}'"))
                    } else {
                        invalid("unsupported body type annotation")
                    }
                });
            }
        };
        Ok(Self::Scalar(scalar))
    }
    /// The canonical annotation-CamelCase name of this body type: scalars
    /// and floats in their annotation spellings, sums recursively. This is
    /// the exact payload spelling inside `Option<...>`/`Result<...>`; the
    /// lowercase wire names never appear inside a sum spelling.
    fn annotation_name(&self) -> String {
        match self {
            Self::Scalar(ty) => scalar_annotation_name(*ty).to_owned(),
            Self::Float(ty) => ty.canonical_annotation().to_owned(),
            Self::U128 => "U128".to_owned(),
            Self::Record(hash) => format!("Record_{hash}"),
            Self::Owner { element, kind, borrow } => format!(
                "{}{}<{}>",
                match borrow {
                    OwnerBorrow::Owned => "",
                    OwnerBorrow::Shared => "&",
                    OwnerBorrow::Exclusive => "&mut ",
                },
                if *kind == OwnerKind::Allocation { "Allocation" } else { "Vector" },
                element.annotation_name(),
            ),
            Self::Text => "Text".to_owned(),
            Self::Utf8 => "Utf8".to_owned(),
            Self::MutText => "&mut Text".to_owned(),
            Self::LaunchArgs => "LaunchArgs".to_owned(),
            Self::ScopedStatOutput => "ScopedStatOutput".to_owned(),
            Self::ScopedCString => "ScopedCString".to_owned(),
            Self::Computation(result) => format!("Computation<{}>", scalar_annotation_name(*result)),
            Self::CheckedScalarError => "CheckedScalarError".to_owned(),
            Self::Unit => "Unit".to_owned(),
            Self::AbiResult => "AbiResult".to_owned(),
            Self::Never => "Never".to_owned(),
            Self::CMutPtrI32 => "CMutPtr<I32>".to_owned(),
            Self::SharedInput => "Shared<T>".into(),
            Self::TypeVar { name } => name.clone(),
            Self::Sequence { element, role } => format!(
                "{}<{}>",
                if *role == BorrowRole::Exclusive { "MutSequence" } else { "Sequence" },
                element.annotation_name(),
            ),
            Self::DependentBytes { extent_parameter, role } => format!(
                "{}<{extent_parameter}>", if *role == BorrowRole::Shared { "ReadBuffer" } else { "WriteBuffer" },
            ),
            Self::Array { element, length } => format!("[{}; {}]", element.annotation_name(), length),
            // The SIMD vector spelling carries no spaces between its type
            // arguments, exactly like the stored signature spellings.
            Self::Vector { element, length } => format!("Vector<{},{}>", element.annotation_name(), length),
            Self::Iterator { element, role } => match role {
                None => format!("Iterator<{}>", element.annotation_name()),
                Some(BorrowRole::Shared) => format!("Iterator<Shared<{}>>", element.annotation_name()),
                Some(BorrowRole::Exclusive) => format!("Iterator<Exclusive<{}>>", element.annotation_name()),
            },
            Self::Callable { mutable, input, result } => format!(
                "{}<{}, {}>",
                if *mutable { "CallableMut" } else { "Callable" },
                input.annotation_name(),
                result.annotation_name(),
            ),
            Self::Option(_) | Self::Result(_, _) => {
                self.sum_annotation().expect("sum surfaces always annotate")
            }
        }
    }

    /// The exact annotation spelling of a sum surface, or `None` for the
    /// non-sum surfaces.
    fn sum_annotation(&self) -> Option<String> {
        match self {
            Self::Option(payload) => Some(format!("Option<{}>", payload.annotation_name())),
            Self::Result(ok, err) => {
                Some(format!("Result<{}, {}>", ok.annotation_name(), err.annotation_name()))
            }
        Self::Scalar(_) | Self::Float(_) | Self::U128 | Self::Sequence { .. } | Self::DependentBytes { .. } | Self::ScopedCString | Self::ScopedStatOutput
        | Self::Array { .. } | Self::Vector { .. } | Self::Owner { .. } | Self::Record(_)
        | Self::Callable { .. } | Self::Unit | Self::Iterator { .. }
        | Self::LaunchArgs | Self::Utf8 | Self::MutText | Self::Text | Self::Computation(_) | Self::CheckedScalarError | Self::AbiResult | Self::Never | Self::CMutPtrI32 | Self::SharedInput | Self::TypeVar { .. } => None,
    }
    }

    fn boolean() -> Self {
        Self::Scalar(ScalarType::Bool)
    }
}

/// Parse a sequence body-surface spelling. The canonical spellings are
/// `Sequence<{element}>` (shared) and `MutSequence<{element}>` (exclusive);
/// the historical byte-slice spellings collapse into the byte forms:
/// `ByteSlice` and `&[U8]` to the shared `Sequence<U8>`, `MutSequence` and
/// `BorrowedSlice` to the exclusive `MutSequence<U8>`. `&mut [U8]` spells the
/// exclusive byte form. Elements are admitted fixed-width scalars other than
/// the word-only U128, the declared type variables (the real generic
/// surfaces `Sequence<T>` and `MutSequence<T>`), and the byte owners; sums,
/// records, callables and floats fail closed through the element rule.
fn parse_sequence_spelling(name: &str, variables: &[String]) -> Result<Option<BodyType>> {
    let (rest, role) = match name.strip_prefix("MutSequence<") {
        Some(rest) => (rest, BorrowRole::Exclusive),
        None => match name.strip_prefix("Sequence<") {
            Some(rest) => (rest, BorrowRole::Shared),
            None if name == "MutSequence" || name == "BorrowedSlice" => {
                return sequence_element("U8", BorrowRole::Exclusive, variables).map(Some);
            }
            None if name == "ByteSlice" || name == "&[U8]" => {
                return sequence_element("U8", BorrowRole::Shared, variables).map(Some);
            }
            None if name == "&mut [U8]" => {
                return sequence_element("U8", BorrowRole::Exclusive, variables).map(Some);
            }
            None => return Ok(None),
        },
    };
    let Some(element) = rest.strip_suffix('>') else {
        return Err(invalid("unterminated sequence spelling"));
    };
    // The element surface decides admission: fixed-width scalars, declared
    // type variables and the byte owners (`Vector<U8>`, `Allocation<U8>`)
    // are admitted; sums, records, callables and floats fail closed through
    // the element rule below. The bracket balance is the suffix split's job.
    sequence_element(element, role, variables).map(Some)
}

fn sequence_element(spelling: &str, role: BorrowRole, variables: &[String]) -> Result<BodyType> {
    let element = BodyType::from_annotation_in(spelling, variables).map_err(|_| {
        invalid("compound sequence payloads fail closed")
    })?;
    check_sequence_element(&element)?;
    Ok(BodyType::Sequence { element: Box::new(element), role })
}

/// The admitted sequence element surface: fixed-width scalar types other
/// than the word-only U128, the declared type variables of the real generic
/// surfaces, and the byte owners. Callable markers, records, sums, floats
/// and U128 fail closed.
fn check_sequence_element(element: &BodyType) -> Result<()> {
    match element {
        BodyType::U128 => Err(invalid(
            "U128 is a word-only bit type; sequence elements fail closed",
        )),
        BodyType::Scalar(_) | BodyType::TypeVar { .. } => Ok(()),
        // The byte owners join the element surface in increment 2: a
        // sequence of `Vector<U8>` (the `ByteVec` collapse spelling) is the
        // join traversal's parameter surface. Non-byte owner elements fail
        // closed with the owner rule.
        BodyType::Owner { element: inner, .. } => {
            if **inner == BodyType::Scalar(ScalarType::U8) && matches!(element, BodyType::Owner { borrow: OwnerBorrow::Owned, .. }) {
                Ok(())
            } else {
                Err(invalid("owner sequence elements must be byte owners"))
            }
        }
        _ => Err(invalid("sequence elements must be fixed-width scalar types")),
    }
}

/// The admitted array element surface: fixed-width scalar types other than
/// the word-only U128 and the byte owners. Array literals carry concrete
/// elements — a type variable cannot state an array's runtime length or
/// element initialization, so generic array elements fail closed.
fn check_array_element(element: &BodyType) -> Result<()> {
    if direct_call::shared_bytes(element) {
        return Ok(());
    }
    match element {
        BodyType::TypeVar { .. } => Err(invalid(
            "generic array elements fail closed: an array's element list is concrete",
        )),
        other => check_sequence_element(other),
    }
}

/// A fixed array of shared byte views is an immutable local descriptor table.
fn shared_byte_table(ty: &BodyType) -> bool {
    matches!(ty, BodyType::Array { element, .. } if direct_call::shared_bytes(element))
}

fn literal_byte_window(bytes: &[u8], length: u64, start: &Expression, end: Option<&Expression>) -> Result<()> {
    let bound = |expr: &Expression| match expr {
        Expression::Integer { ty: ScalarType::Usize, value }
            if ScalarType::Usize.validate_integer(value).is_ok() => value.parse::<u64>().ok(),
        _ => None,
    };
    let start = bound(start).ok_or_else(|| invalid("shared literal view requires a constant start"))?;
    let end = match end {
        Some(end) => bound(end).ok_or_else(|| invalid("shared literal view requires a constant end"))?,
        None => length,
    };
    if length != bytes.len() as u64 || start > end || end > length {
        return Err(invalid("shared literal view lies outside its exact byte extent"));
    }
    Ok(())
}

/// Parse a fixed-length array spelling: `[{element}; {length}]` with a
/// canonical decimal length. Every other spelling fails closed.
fn parse_array_spelling(name: &str, variables: &[String]) -> Result<Option<BodyType>> {
    let Some(rest) = name.strip_prefix('[') else {
        return Ok(None);
    };
    let Some((element, length)) = rest.rsplit_once("; ") else {
        return Err(invalid("array spelling requires the exact `; ` separator"));
    };
    let Some(length) = length.strip_suffix(']') else {
        return Err(invalid("unterminated array spelling"));
    };
    if length.is_empty() || !length.bytes().all(|byte| byte.is_ascii_digit())
        || (length.len() > 1 && length.starts_with('0'))
    {
        return Err(invalid("noncanonical array length"));
    }
    let element = BodyType::from_annotation_in(element, variables)?;
    check_array_element(&element)?;
    Ok(Some(BodyType::Array {
        element: Box::new(element),
        length: length.parse::<u64>().map_err(|_| invalid("array length out of range"))?,
    }))
}

/// The annotation-surface vector parser: the source dialect may spell the
/// wire's `Vector<U8,16>` with the Rust `, ` separator, which normalizes to
/// the exact wire form; the wire parser stays strict. Every other shape
/// keeps the wire parser's closed-set rule.
fn parse_vector_annotation(name: &str) -> Result<Option<BodyType>> {
    if name.starts_with("Vector<") && name.contains(", ") {
        return parse_vector_spelling(&name.replace(", ", ","));
    }
    parse_vector_spelling(name)
}

/// Parse one SIMD vector body-surface spelling (ADR-049): `Vector<U8,16>`,
/// `Vector<I16,8>` and `Vector<I32,4>` — the closed shape set, spelled with
/// no spaces between the type arguments. Names outside the prefix return
/// `None`; a single-payload `Vector<{element}>` spelling belongs to the
/// owner parser and returns `None` here. A comma payload outside the exact
/// three shapes — wider lanes, other lengths, generic variables and spaced
/// separators — fails closed.
fn parse_vector_spelling(name: &str) -> Result<Option<BodyType>> {
    let Some(rest) = name.strip_prefix("Vector<") else {
        return Ok(None);
    };
    let Some(args) = rest.strip_suffix('>') else {
        return Err(invalid("unterminated vector spelling"));
    };
    let Some((element, length)) = args.split_once(',') else {
        return Ok(None);
    };
    let (lane, lanes) = match (element, length) {
        ("U8", "16") => (ScalarType::U8, 16),
        ("I16", "8") => (ScalarType::I16, 8),
        ("I32", "4") => (ScalarType::I32, 4),
        _ => return Err(invalid("unsupported vector shape")),
    };
    Ok(Some(BodyType::Vector {
        element: Box::new(BodyType::Scalar(lane)),
        length: lanes,
    }))
}

/// Parse one pull-iterator spelling (increment 3): `Iterator<{element}>`
/// for the owning surface, `Iterator<Shared<{element}>>` and
/// `Iterator<Exclusive<{element}>>` for the borrowed surfaces — the exact
/// lang.md spellings. Names outside the prefix return `None`; a malformed
/// spelling and every non-scalar element fail closed. Declared type
/// variables join the element surface: the real generic cursor surfaces
/// spell `Iterator<T>`, `Iterator<Shared<T>>` and `Iterator<Exclusive<T>>`.
/// The frontend's `MutIterator<T>` parameter-kind spelling stays in the
/// native layer and does not collapse here: the body surface has no
/// historical iterator spellings.
fn parse_iterator_spelling(name: &str, variables: &[String]) -> Result<Option<BodyType>> {
    let Some(rest) = name.strip_prefix("Iterator<") else {
        return Ok(None);
    };
    let Some(inner) = rest.strip_suffix('>') else {
        return Err(invalid("unterminated iterator spelling"));
    };
    let (role, element) = if let Some(payload) = inner.strip_prefix("Shared<") {
        let payload = payload.strip_suffix('>')
            .ok_or_else(|| invalid("unterminated iterator spelling"))?;
        (Some(BorrowRole::Shared), payload)
    } else if let Some(payload) = inner.strip_prefix("Exclusive<") {
        let payload = payload.strip_suffix('>')
            .ok_or_else(|| invalid("unterminated iterator spelling"))?;
        (Some(BorrowRole::Exclusive), payload)
    } else {
        (None, inner)
    };
    let element = BodyType::from_annotation_in(element, variables).map_err(|_| {
        invalid("iterator elements must be fixed-width scalar types")
    })?;
    check_iterator_element(&element)?;
    Ok(Some(BodyType::Iterator { element: Box::new(element), role }))
}

/// The admitted iterator element surface: fixed-width scalar types other
/// than the word-only U128 and the declared type variables of the real
/// generic cursor surfaces. Sums, records, callables, floats, owner surfaces
/// and U128 fail closed — the pull-iterator fragment yields owned values,
/// not borrows or compound payloads.
fn check_iterator_element(element: &BodyType) -> Result<()> {
    match element {
        BodyType::Scalar(_) | BodyType::TypeVar { .. } => Ok(()),
        _ => Err(invalid("iterator elements must be fixed-width scalar types")),
    }
}

/// Parse one body-surface type annotation for the resolved adapters:
/// CamelCase scalars, the strict float names, the word-only U128 and the
/// recursive sum spellings. Generic variables, borrows, exact record pins
/// and callable-type spellings fail closed; the callback marker is
/// constructed by the adapter from the resolved signature spelling.
pub fn parse_body_type_annotation(name: &str) -> Result<BodyType> {
    BodyType::from_annotation(name)
}

/// The variables-aware adapter parser: `variables` carries the enclosing
/// function's declared type parameters in declaration order. Each declared
/// spelling resolves to the canonical spelling of its declaration position —
/// the authored variable name never reaches the canonical body — and an
/// undeclared bare name fails closed.
pub fn parse_body_type_annotation_in(name: &str, variables: &[String]) -> Result<BodyType> {
    BodyType::from_annotation_in(name, variables)
}

/// Project an active LLMLang type into the v1 body type. Keep the
/// historical parser strict and preserve its existing wire preimages.
pub fn parse_unified_body_type_annotation_in(name: &str, variables: &[String]) -> Result<BodyType> {
    use crate::signature::size::{size_descriptor, Direction};
    BodyType::from_annotation_in(&size_descriptor(name, Direction::ActiveSource)?, variables)
}

impl BodyType {
    /// Render an annotation for active source, including nested payloads.
    pub fn unified_annotation(&self) -> Result<String> {
        use crate::signature::size::{size_descriptor, Direction};
        size_descriptor(&self.annotation_name(), Direction::HistoricalSource)
    }
}

/// The CamelCase annotation names of the scalar types, used inside sum
/// payload spellings.
fn scalar_annotation_name(ty: ScalarType) -> &'static str {
    match ty {
        ScalarType::Bool => "Bool",
        ScalarType::I8 => "I8",
        ScalarType::I16 => "I16",
        ScalarType::I32 => "I32",
        ScalarType::I64 => "I64",
        ScalarType::U8 => "U8",
        ScalarType::U16 => "U16",
        ScalarType::U32 => "U32",
        ScalarType::U64 => "U64",
        ScalarType::Usize => "Usize",
        ScalarType::IWord => "IWord", ScalarType::UWord => "UWord",
    }
}

/// The admitted sum-nesting bound: strictly deeper nesting fails closed.
/// It bounds the recursive parser's recursion for adversarial input while
/// leaving ample room for the admitted constructor forms.
pub(crate) const MAX_SUM_NESTING: usize = 8;

/// Parse the annotation-CamelCase spelling of a sum body type:
/// `Option<payload>` or `Result<ok, err>` with strictly recursive payloads,
/// canonical leaf names only, and the exact `, ` separator. Alternate
/// spellings, generic payloads and missing payloads fail closed.
fn parse_sum(name: &str, variables: &[String]) -> Result<BodyType> {
    if !(name.starts_with("Option<") || name.starts_with("Result<")) {
        return Err(invalid("not a sum body type spelling"));
    }
    parse_sum_payload(name, MAX_SUM_NESTING, variables)
}

/// Parse one sum payload spelling with the remaining nesting budget. Each
/// wrapper level spends one unit; leaves are not depth-bounded. Declared
/// type variables join the payload surface (`Option<T>`, `Result<T, E>` —
/// the real stdlib shapes).
fn parse_sum_payload(text: &str, budget: usize, variables: &[String]) -> Result<BodyType> {
    if let Some(rest) = text.strip_prefix("Option<") {
        if budget == 0 {
            return Err(invalid("sum type nesting exceeds the admitted depth"));
        }
        let inner = sum_wrapper_inner(rest)?;
        return Ok(BodyType::Option(Box::new(
            parse_sum_payload(inner, budget - 1, variables)?,
        )));
    }
    if let Some(rest) = text.strip_prefix("Result<") {
        if budget == 0 {
            return Err(invalid("sum type nesting exceeds the admitted depth"));
        }
        let inner = sum_wrapper_inner(rest)?;
        let (ok, err) = split_result_payloads(inner)?;
        if budget == MAX_SUM_NESTING {
            if let (Some(pin), "I32") = (crate::structure::source_record_pin(ok), err) {
                return Ok(BodyType::Result(Box::new(BodyType::Record(pin.into())),
                    Box::new(BodyType::Scalar(ScalarType::I32))));
            }
            if let (Some(ok), Some(err)) = (crate::structure::source_record_pin(ok), crate::structure::source_record_pin(err)) {
                return Ok(BodyType::Result(Box::new(BodyType::Record(ok.into())),
                    Box::new(BodyType::Record(err.into()))));
            }
        }
        return Ok(BodyType::Result(
            Box::new(parse_sum_payload(ok, budget - 1, variables)?),
            Box::new(parse_sum_payload(err, budget - 1, variables)?),
        ));
    }
    parse_sum_leaf(text, variables)
}

/// Parse the body-surface callback marker spelling: `Callable<input,
/// result>` for the once-callable form or `CallableMut<input, result>` for
/// the repeated-call form, byte-identical to the signature spelling. Names
/// outside the prefixes return `None`; malformed, nested-callable and
/// undeclared payloads under the prefixes fail closed. Declared type
/// variables join the payload surface: the real and_then signature spells
/// `Callable<T, Option<U>>`.
fn parse_callable(name: &str, variables: &[String]) -> Result<Option<BodyType>> {
    let (mutable, rest) = if let Some(rest) = name.strip_prefix("CallableMut<") {
        (true, rest)
    } else if let Some(rest) = name.strip_prefix("Callable<") {
        (false, rest)
    } else {
        return Ok(None);
    };
    let inner = rest.strip_suffix('>').ok_or_else(|| invalid("unterminated callback type payload"))?;
    if inner.is_empty() {
        return Err(invalid("callback type payload is missing"));
    }
    let (input, result) = split_callback_payloads(inner)?;
    let input = parse_sum_payload(input, MAX_SUM_NESTING, variables)?;
    let result = parse_sum_payload(result, MAX_SUM_NESTING, variables)?;
    if matches!(input, BodyType::Callable { .. }) {
        return Err(invalid("callback types are not admitted as callback inputs"));
    }
    Ok(Some(BodyType::Callable { mutable, input: Box::new(input), result: Box::new(result) }))
}

/// Split a callback payload pair at its single top-level `, ` separator,
/// with bracket awareness exactly like the result payload split.
fn split_callback_payloads(inner: &str) -> Result<(&str, &str)> {
    let mut depth = 0_usize;
    for (index, byte) in inner.bytes().enumerate() {
        match byte {
            b'<' => depth += 1,
            b'>' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                if !inner[index..].starts_with(", ") {
                    return Err(invalid("callback payload pair requires the exact ', ' separator"));
                }
                let result = &inner[index + 2..];
                if result.is_empty() {
                    return Err(invalid("callback payload pair is missing its result payload"));
                }
                return Ok((&inner[..index], result));
            }
            _ => {}
        }
    }
    Err(invalid("callback payload pair is missing its result payload"))
}

/// Close one `Option<`/`Result<` wrapper: the remainder must end with the
/// matching `>` and carry a nonempty payload.
fn sum_wrapper_inner(rest: &str) -> Result<&str> {
    let inner = rest.strip_suffix('>').ok_or_else(|| invalid("unterminated sum type payload"))?;
    if inner.is_empty() {
        return Err(invalid("sum type payload is missing"));
    }
    Ok(inner)
}

/// Split a Result payload pair at its single top-level `, ` separator.
/// Bracket-aware: separators inside nested payloads do not split, a second
/// top-level separator leaves a malformed error payload that fails closed.
fn split_result_payloads(inner: &str) -> Result<(&str, &str)> {
    let mut depth = 0_usize;
    for (index, byte) in inner.bytes().enumerate() {
        match byte {
            b'<' => depth += 1,
            b'>' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                if !inner[index..].starts_with(", ") {
                    return Err(invalid("result payload pair requires the exact ', ' separator"));
                }
                let err = &inner[index + 2..];
                if err.is_empty() {
                    return Err(invalid("result payload pair is missing its error payload"));
                }
                return Ok((&inner[..index], err));
            }
            _ => {}
        }
    }
    Err(invalid("result payload pair is missing its error payload"))
}

/// One canonical CamelCase leaf payload: an annotation scalar, the strict
/// canonical float names, U128, or a declared type variable of the real
/// generic payload surfaces. Legacy float shorthands and lowercase wire
/// spellings fail closed; an undeclared variable name fails closed.
fn parse_sum_leaf(text: &str, variables: &[String]) -> Result<BodyType> {
    // The byte owners join the payload surface in increment 2: the
    // try-values result is `Option<Allocation<U8>>` and the push error
    // payload returns the element.
    if let Some(owner) = parse_owner_spelling_in(text, variables)? {
        return Ok(owner);
    }
    let scalar = match text {
        "Bool" => ScalarType::Bool,
        "I8" => ScalarType::I8,
        "I16" => ScalarType::I16,
        "I32" => ScalarType::I32,
        "I64" => ScalarType::I64,
        "U8" => ScalarType::U8,
        "U16" => ScalarType::U16,
        "U32" => ScalarType::U32,
        "U64" => ScalarType::U64,
        "Usize" => ScalarType::Usize,
        "IWord" => ScalarType::IWord, "UWord" => ScalarType::UWord,
        "U128" => return Ok(BodyType::U128),
        // The no-value payload of the allocation push result. Unit stays a
        // sum payload only: it never appears as a bare body surface.
        "Unit" => return Ok(BodyType::Unit),
        // Text is checked by the affine UTF-8 transfer surface.
        "Text" => return Ok(BodyType::Text),
        _ => {
            if let Some(canonical) = resolve_type_variable(text, variables)? {
                return Ok(BodyType::TypeVar { name: canonical.to_owned() });
            }
            // The float names parse before the undeclared-variable
            // diagnostic: `F64` is a plain identifier but a declared sum
            // payload spelling, and the wire path resolves every bare name
            // against the canonical sequence.
            return FloatType::parse_canonical(text).map(BodyType::Float).ok_or_else(|| {
                if !variables.is_empty() && plain_identifier(text) {
                    invalid(format!("undeclared type variable '{text}'"))
                } else {
                    invalid(format!("unsupported sum payload spelling '{text}'"))
                }
            })
        }
    };
    Ok(BodyType::Scalar(scalar))
}

/// A bit-word type: the eight fixed-width integer words plus the word-only
/// U128. U128 participates solely in bit reinterpretation; arithmetic and
/// comparisons over it fail closed (owner decision, 2026-12-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WordType { I8, I16, I32, I64, U8, U16, U32, U64, U128 }

impl WordType {
    pub(crate) fn width(self) -> u32 {
        match self {
            Self::I8 | Self::U8 => 8,
            Self::I16 | Self::U16 => 16,
            Self::I32 | Self::U32 => 32,
            Self::I64 | Self::U64 => 64,
            Self::U128 => 128,
        }
    }

    pub(crate) fn signed(self) -> bool {
        matches!(self, Self::I8 | Self::I16 | Self::I32 | Self::I64)
    }

    fn from_scalar(ty: ScalarType) -> Option<Self> {
        match ty {
            ScalarType::Bool | ScalarType::Usize | ScalarType::IWord | ScalarType::UWord => None,
            ScalarType::I8 => Some(Self::I8),
            ScalarType::I16 => Some(Self::I16),
            ScalarType::I32 => Some(Self::I32),
            ScalarType::I64 => Some(Self::I64),
            ScalarType::U8 => Some(Self::U8),
            ScalarType::U16 => Some(Self::U16),
            ScalarType::U32 => Some(Self::U32),
            ScalarType::U64 => Some(Self::U64),
        }
    }

    /// Parse a source or proof annotation (CamelCase spellings).
    fn from_annotation(name: &str) -> Option<Self> {
        Self::from_body(BodyType::from_annotation(name).ok()?)
    }

    fn from_body(ty: BodyType) -> Option<Self> {
        ty.word()
    }

    fn body_type(self) -> BodyType {
        match self.scalar() {
            Some(ty) => BodyType::Scalar(ty),
            None => BodyType::U128,
        }
    }

    fn scalar(self) -> Option<ScalarType> {
        match self {
            Self::I8 => Some(ScalarType::I8),
            Self::I16 => Some(ScalarType::I16),
            Self::I32 => Some(ScalarType::I32),
            Self::I64 => Some(ScalarType::I64),
            Self::U8 => Some(ScalarType::U8),
            Self::U16 => Some(ScalarType::U16),
            Self::U32 => Some(ScalarType::U32),
            Self::U64 => Some(ScalarType::U64),
            Self::U128 => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_width(width: u32, signed: bool) -> Option<Self> {
        match (width, signed) {
            (8, true) => Some(Self::I8),
            (16, true) => Some(Self::I16),
            (32, true) => Some(Self::I32),
            (64, true) => Some(Self::I64),
            (8, false) => Some(Self::U8),
            (16, false) => Some(Self::U16),
            (32, false) => Some(Self::U32),
            (64, false) => Some(Self::U64),
            (128, false) => Some(Self::U128),
            _ => None,
        }
    }
}

/// The unsigned bit word of a float format for to_bits/from_bits. F80 has no
/// single unsigned word; its canonical words are the two F80 word operations.
fn bit_word(ty: FloatType) -> Option<ScalarType> {
    match ty {
        FloatType::F8E4M3FN | FloatType::F8E5M2 => Some(ScalarType::U8),
        FloatType::F16 => Some(ScalarType::U16),
        FloatType::F32 => Some(ScalarType::U32),
        FloatType::F64 => Some(ScalarType::U64),
        FloatType::F80 => None,
    }
}

/// F80-to-integer conversion policy, mirroring the integer conversion modes:
/// proof mode relies on the contract's `fits_<kind>` precondition and inserts
/// no runtime check; checked mode returns the minimal integer-option form
/// whose tag the `checked_integral_conversion` contract observes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum F80ConversionMode { Proof, Checked }

impl Serialize for BodyType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::Scalar(ty) => ty.serialize(serializer),
            Self::Float(ty) => ty.serialize(serializer),
            Self::U128 => serializer.serialize_str("u128"),
            // Exact record revisions serialize under their pin spelling;
            // the digest form is the only admitted encoding.
            Self::Record(hash) => serializer.serialize_str(&format!("Record_{hash}")),
            // The callback marker serializes under its exact spelling; the
            // once/repeated role and the projected result are the whole
            // payload. Alternate spellings fail closed on decode.
            Self::Callable { mutable, input, result } => serializer
                .serialize_str(&format!("{}<{}, {}>",
                    if *mutable { "CallableMut" } else { "Callable" },
                    input.annotation_name(), result.annotation_name())),
            // Sequence and array surfaces serialize under their canonical
            // spellings; the collapse spellings are decode-only inputs.
            Self::Sequence { element, role } => serializer.serialize_str(&format!(
                "{}<{}>",
                if *role == BorrowRole::Exclusive { "MutSequence" } else { "Sequence" },
                element.annotation_name(),
            )),
            // The owner surfaces serialize under their exact spellings: the
            // bare spelling for the owned surface and the `&mut ` prefix for
            // the exclusive owner borrow. The collapse spellings are
            // decode-only inputs.
            Self::Owner { element, kind, borrow } => serializer.serialize_str(&format!(
                "{}{}<{}>",
                match borrow {
                    OwnerBorrow::Owned => "",
                    OwnerBorrow::Shared => "&",
                    OwnerBorrow::Exclusive => "&mut ",
                },
                if *kind == OwnerKind::Allocation { "Allocation" } else { "Vector" },
                element.annotation_name(),
            )),
            // The unit payload carries no value; its spelling is exact.
            Self::Unit => serializer.serialize_str("Unit"),
            Self::DependentBytes { .. } | Self::ScopedCString | Self::ScopedStatOutput | Self::LaunchArgs | Self::Utf8 | Self::MutText | Self::Text | Self::Computation(_) | Self::CheckedScalarError | Self::AbiResult | Self::Never | Self::CMutPtrI32 => serializer.serialize_str(&self.annotation_name()),
            // The type variable serializes under its canonical spelling:
            // the canonical sequence name of its declaration position. The
            // authored spelling never reaches the wire, so the decode-side
            // canonical-name rule and the encode output agree byte for byte.
            Self::SharedInput => serializer.serialize_str("Shared<T>"),
            Self::TypeVar { name } => serializer.serialize_str(name),
            Self::Array { element, length } => serializer
                .serialize_str(&format!("[{}; {}]", element.annotation_name(), length)),
            // The SIMD vector surfaces serialize under their exact spelling
            // with no spaces between the type arguments; every other shape
            // fails closed on decode.
            Self::Vector { element, length } => serializer
                .serialize_str(&format!("Vector<{},{}>", element.annotation_name(), length)),
            // The iterator surfaces serialize under their canonical
            // spellings: the bare spelling for the owning surface and the
            // `Shared`/`Exclusive` wrapper for the borrowed surfaces.
            Self::Iterator { element, role } => serializer.serialize_str(&match role {
                None => format!("Iterator<{}>", element.annotation_name()),
                Some(BorrowRole::Shared) => format!("Iterator<Shared<{}>>", element.annotation_name()),
                Some(BorrowRole::Exclusive) => format!("Iterator<Exclusive<{}>>", element.annotation_name()),
            }),
            // The sum spellings are exact: annotation-CamelCase payloads and
            // the `, ` separator. Alternate spellings fail closed on decode.
            Self::Option(payload) => {
                serializer.serialize_str(&format!("Option<{}>", payload.annotation_name()))
            }
            Self::Result(ok, err) => serializer
                .serialize_str(&format!("Result<{}, {}>", ok.annotation_name(), err.annotation_name())),
        }
    }
}

impl<'de> Deserialize<'de> for BodyType {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        if let Some(payload) = name.strip_prefix("Computation<").and_then(|n| n.strip_suffix('>')) {
            if let Ok(Self::Scalar(result)) = parse_body_type_annotation(payload) {
                if scalar_annotation_name(result) == payload {
                    return Ok(Self::Computation(result));
                }
            }
            return Err(serde::de::Error::custom("expected a canonical scalar computation"));
        }
        if name == "Shared<T>" { return Ok(Self::SharedInput); }
        Self::from_wire_name(&name).map_err(serde::de::Error::custom)
    }
}

/// The shared loan and the independently moved sum have the same binder.
/// No result position carries the borrow, including propagation exits.
pub(crate) fn shared_sum_header(parameters: &[BodyType], result: &BodyType) -> bool {
    let [BodyType::SharedInput, owned] = parameters else { return false };
    let binder = |ty: &BodyType| matches!(ty, BodyType::TypeVar { name } if name == "T");
    owned == result && match owned {
        BodyType::Option(t) => binder(t),
        BodyType::Result(t, u) => binder(t) && binder(u),
        _ => false,
    }
}

/// Same-format IEEE floating-point arithmetic. Every operation rounds its
/// result once, to nearest with ties to even, in the operand format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FloatOperator { Add, Subtract, Multiply, Divide }

impl FloatOperator {
    fn from_symbol(operator: &str) -> Option<Self> {
        match operator {
            "+" => Some(Self::Add),
            "-" => Some(Self::Subtract),
            "*" => Some(Self::Multiply),
            "/" => Some(Self::Divide),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl Comparison {
    fn from_symbol(operator: &str) -> Result<Self> {
        match operator {
            "==" => Ok(Self::Equal),
            "!=" => Ok(Self::NotEqual),
            "<" => Ok(Self::Less),
            "<=" => Ok(Self::LessOrEqual),
            ">" => Ok(Self::Greater),
            ">=" => Ok(Self::GreaterOrEqual),
            _ => Err(invalid("unsupported scalar comparison operator")),
        }
    }

    fn from_ir(operator: &Value) -> Result<Self> {
        Self::from_symbol(operator.as_str().ok_or_else(|| invalid("unsupported scalar comparison operator"))?)
    }

    fn result_type(self, left: ScalarType, right: ScalarType) -> Result<ScalarType> {
        if left != right || (left == ScalarType::Bool && !matches!(self, Self::Equal | Self::NotEqual)) {
            return Err(invalid("invalid scalar comparison operand types"));
        }
        Ok(ScalarType::Bool)
    }
}

/// Ordinary checked fixed-width integer arithmetic. Other callable forms require separate admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckedArithmetic { Add, Subtract, Multiply, Divide, Remainder }

impl CheckedArithmetic {
    fn from_ir(operator: &Value) -> Option<Self> {
        match operator.as_str()? {
            "+" => Some(Self::Add),
            "-" => Some(Self::Subtract),
            "*" => Some(Self::Multiply),
            "/" => Some(Self::Divide),
            _ => None,
        }
    }

    fn result_type(self, left: ScalarType, right: ScalarType) -> Result<ScalarType> {
        if left != right || left == ScalarType::Bool {
            return Err(invalid("checked arithmetic requires matching integer operands"));
        }
        Ok(left)
    }
}

/// Conversion policy is semantic; source coordinates are diagnostic only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversionMode { Proof, Runtime, Disable }

impl ConversionMode {
    fn from_ir(mode: &Value) -> Result<Self> {
        match mode.as_str() {
            Some("proof") => Ok(Self::Proof),
            Some("runtime") => Ok(Self::Runtime),
            Some("disable") => Ok(Self::Disable),
            _ => Err(invalid("unsupported integer conversion mode")),
        }
    }
}

/// The byte element an allocation operation works on: the owner argument
/// must be an owned or exclusively held byte owner, and the operation's
/// fixed access decides which surfaces it accepts. Shared owner borrows do
/// not exist on the surface, and non-byte owners fail closed.
fn allocation_owner_element(
    owner: &Expression,
    active: &BTreeMap<u32, BodyType>,
    next: &mut BindingIds,
    operation: &str,
) -> Result<BodyType> {
    match expr_type(owner, active, next)? {
        BodyType::Owner { element, borrow: OwnerBorrow::Owned | OwnerBorrow::Exclusive, .. } => {
            if *element != BodyType::Scalar(ScalarType::U8) {
                return Err(invalid("owner elements must be bytes in this increment"));
            }
            Ok(*element)
        }
        _ => Err(invalid(format!("{operation} requires an owner operand"))),
    }
}

/// The Usize operand check of the allocation reservation operations,
/// shared by the bottom-up (fail-closed) and context-typed paths.
fn expr_type_checked_usize(
    capacity: &Expression,
    active: &BTreeMap<u32, BodyType>,
    next: &mut BindingIds,
) -> Result<()> {
    if expr_type(capacity, active, next)? != BodyType::Scalar(ScalarType::Usize) {
        return Err(invalid("an allocation reservation requires a Usize capacity"));
    }
    Ok(())
}

/// Build one byte owner surface of the given kind and borrow mode. The
/// test fixtures construct owner surfaces through this helper.
#[cfg(test)]
fn byte_owner(kind: OwnerKind, borrow: OwnerBorrow) -> BodyType {
    BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind,
        borrow,
    }
}

fn conversion_type(source: ScalarType, target: ScalarType) -> Result<ScalarType> {
    if source == ScalarType::Bool || target == ScalarType::Bool {
        return Err(invalid("conversion requires integer types"));
    }
    Ok(target)
}

/// Query kind over an exact record layout. The spelling of the admitted
/// frontend objects fixes the kind; additional kinds require separate admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutQueryKind { Size }

/// Exact reference to one record revision's layout. Only the semantic
/// reference and the query kind are identity: the numeric result is derived
/// from the admitted target layout during lowering and never enters BodyHash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExactLayoutQuery {
    pub kind: LayoutQueryKind,
    pub type_hash: String,
}
impl ExactLayoutQuery {
    pub fn validate(&self) -> Result<()> {
        crate::check_hash(&self.type_hash)
    }
}

/// The typed ownership role of one captured binding (owner decision,
/// 2026-12-11): a shared read, an exclusive read-write, or an owned
/// transfer. The role is a semantic fact of the resolved frontend on the
/// captured binding and part of identity; borrow-lifetime checking stays a
/// production admission obligation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureMode {
    Shared,
    Exclusive,
    Owned,
}

/// One captured binding of a closure: the normalized identifier of the
/// outer binding and its typed ownership role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capture {
    pub id: u32,
    pub mode: CaptureMode,
}

/// One typed parameter slot of a closure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClosureParameter {
    pub id: u32,
    pub ty: BodyType,
}

mod cold;
mod counted_computation;
mod guarded_float;
pub use guarded_float::GuardedFloat;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expression {
    Bool { value: bool },
    I64 { value: i64 },
    Integer { ty: ScalarType, value: String },
    /// A floating-point literal. Identity is the canonical bit pattern of
    /// the declared format, never the authored decimal spelling. Only
    /// decimal-reachable patterns are admitted: a clear sign bit, signed
    /// infinities where the format has them, and for F8E4M3FN the reserved
    /// canonical NaN `0x7f` that an overflowing literal produces. A decimal
    /// literal can never produce any other NaN payload, signed zero or a
    /// noncanonical x87 word pair, so those patterns fail closed.
    FloatLiteral { ty: FloatType, bits: FloatLiteralBits },
    Binding { id: u32 },
    /// The exact bytes of a complete shared U8 input to a comparison
    /// call. Its element type is intrinsic even for an empty literal.
    ByteString { length: u64, bytes: Vec<u8> },
    /// Closed match on a shared byte literal. Some(_) returns true and None false.
    LiteralCStrMatch { length: u64, bytes: Vec<u8> },
    /// Discriminant only, following the same shared binding's checked length guard.
    SharedCStrMatch { binding: u32 },
    DirectCall { reference: DirectCall, signature: DirectCallSignature, arguments: Vec<Expression> },
    PackageCall { reference: PackageCall, signature: PackageCallSignature, arguments: Vec<Expression> },
    LayoutQuery { reference: ExactLayoutQuery },
    /// An exact record construction: the record revision's type hash and the
    /// initialized members in the authored order. Field initializers evaluate
    /// in that order, so the order is identity: a permutation of the same
    /// member set changes BodyHash. The member names and their types come
    /// from the exact revision through the authorized resolver — a missing,
    /// unknown or duplicate member fails closed, and resource records are
    /// not constructible as literals.
    #[serde(rename = "record_literal")]
    RecordLiteral { type_hash: String, fields: Vec<RecordField> },
    /// A direct member access on an exact record value. The member name and
    /// its resolved type are identity, exactly like the literal's member
    /// data: access to a member the revision does not declare fails closed,
    /// and the base must carry an exact record type.
    FieldAccess { base: Box<Expression>, field: String, ty: BodyType },
    /// A receiver call desugared from the dot-call form: the receiver
    /// operand, its typed ownership role, the exact implementation and
    /// required contract of the resolved associated operation, the resolved
    /// explicit (non-receiver) parameter types and result, and the ordered
    /// arguments. The ownership role is identity: the same call through an
    /// owned value and through a shared borrow hash differently. The role is
    /// checked against the resolved operation's declared receiver mode and
    /// the receiver's exact record revision; a mismatch fails closed.
    #[serde(rename = "method_call")]
    MethodCall {
        receiver: Box<Expression>,
        receiver_mode: ReceiverMode,
        reference: DirectCall,
        signature: RecordCallSignature,
        arguments: Vec<Expression>,
    },
    IntegerConversion { source: ScalarType, target: ScalarType, mode: ConversionMode, operand: Box<Expression> },
    Compare { operator: Comparison, left: Box<Expression>, right: Box<Expression> },
    CheckedArithmetic { operator: CheckedArithmetic, left: Box<Expression>, right: Box<Expression> },
    /// Same-format IEEE arithmetic (`+ - * /`) with one nearest-even rounding
    /// step per operation, in the operand format. Mixed formats fail closed.
    FloatArithmetic { operator: FloatOperator, left: Box<Expression>, right: Box<Expression> },
    /// Unary negation: flips the sign bit and keeps every other bit,
    /// including for rounded zero and NaN inputs.
    FloatNegate { operand: Box<Expression> },
    /// IEEE comparisons: signed zeros compare equal, NaN compares unequal to
    /// every value (including itself) and makes every ordered comparison
    /// false. Operand order is preserved.
    FloatCompare { operator: Comparison, left: Box<Expression>, right: Box<Expression> },
    /// Short-circuit conjunction: the left operand is evaluated first and the
    /// right operand is evaluated only when the left is true.
    LogicalAnd { left: Box<Expression>, right: Box<Expression> },
    /// Short-circuit disjunction: the left operand is evaluated first and the
    /// right operand is evaluated only when the left is false.
    LogicalOr { left: Box<Expression>, right: Box<Expression> },
    /// Boolean negation of its single ordered operand.
    LogicalNot { operand: Box<Expression> },
    /// Numeric float-to-float conversion. The exact source value rounds once,
    /// directly in the target format, with nearest-even rounding, gradual
    /// underflow and the target's overflow rule (ADR-043 `rounds_to`): signed
    /// infinity for F16, F8E5M2, F32 and F64, and the positive canonical NaN
    /// for F8E4M3FN, where an exact magnitude of 464 still rounds to 448 with
    /// the input sign and larger magnitudes become NaN. Signed zeros keep
    /// their sign and every NaN input yields the target's positive canonical
    /// NaN. Same-format casts fail closed.
    #[serde(rename = "float_cast")]
    FloatCast { source: FloatType, target: FloatType, operand: Box<Expression> },
    GuardedFloat { operation: GuardedFloat, operand: Box<Expression> },
    /// Bit reinterpretation of a float value as its unsigned bit word
    /// (`to_bits`). The pattern is preserved exactly, including NaN payloads
    /// and signed zeros; F80 has no single word and fails closed.
    #[serde(rename = "float_to_bits")]
    FloatToBits { ty: FloatType, operand: Box<Expression> },
    /// Bit reinterpretation of an unsigned bit word as a float value
    /// (`from_bits`). The pattern is preserved exactly; the inverse property
    /// with `float_to_bits` holds for every word pattern.
    #[serde(rename = "float_from_bits")]
    FloatFromBits { ty: FloatType, operand: Box<Expression> },
    /// Assemble an F80 value from its canonical words (ADR-047): the `U16`
    /// sign-and-exponent word and the `U64` significand, in this order.
    /// Canonical encodings are preserved exactly, including the sign of zero
    /// and NaN payloads; a mismatched integer bit yields the positive
    /// canonical quiet NaN.
    #[serde(rename = "f80_from_words")]
    F80FromWords { sign_exponent: Box<Expression>, significand: Box<Expression> },
    /// The `U16` sign-and-exponent word of an F80 value: the high bit is the
    /// sign, the low 15 bits are the biased exponent.
    #[serde(rename = "f80_sign_exponent")]
    F80SignExponent { operand: Box<Expression> },
    /// The `U64` significand of an F80 value: the high bit is the explicit
    /// integer bit, the low 63 bits are the fraction.
    #[serde(rename = "f80_significand")]
    F80Significand { operand: Box<Expression> },
    /// Bit-level word reinterpretation: equal widths keep every bit
    /// regardless of signedness, narrowing keeps the low target bits, and
    /// widening extends by the source signedness. U128 is a word-only type
    /// and participates solely here; a width change with mismatched
    /// signedness fails closed.
    #[serde(rename = "word_cast")]
    WordCast { source: WordType, target: WordType, operand: Box<Expression> },
    /// Canonical word-only U128 literal: a decimal string validated against
    /// the exact U128 range. It is admitted only in bit contexts; arithmetic
    /// and comparisons over U128 fail closed.
    #[serde(rename = "u128")]
    U128 { value: String },
    /// Exact widening of a fixed-width integer to F80. The 64-bit significand
    /// preserves every value, including `U64`'s maximum.
    #[serde(rename = "f80_from_integer")]
    F80FromInteger { ty: ScalarType, operand: Box<Expression> },
    /// F80-to-integer conversion with its policy in identity. Proof mode
    /// relies on the contract's `fits_<kind>` precondition and inserts no
    /// runtime check; checked mode yields the minimal integer-option form
    /// (`Some(payload)` when the predicate holds, `None` otherwise,
    /// including on NaN and infinity).
    #[serde(rename = "f80_to_integer")]
    F80ToInteger { ty: ScalarType, mode: F80ConversionMode, operand: Box<Expression> },
    /// The `Some` form of the minimal integer-option result: a present tag
    /// plus the fixed-width integer payload. No other sum-type construction
    /// exists in this subset.
    #[serde(rename = "some_integer")]
    SomeInteger { payload: ScalarType, operand: Box<Expression> },
    /// The `None` form of the minimal integer-option result: the absent tag.
    #[serde(rename = "option_none")]
    OptionNone { payload: ScalarType },
    /// The general `some` constructor of a body-surface option over a
    /// non-integer payload. The payload is the operand's own body type and
    /// is never stored separately from it; integer payloads keep the
    /// dedicated `some_integer` node.
    #[serde(rename = "some")]
    Some { operand: Box<Expression> },
    /// The general `none` constructor of a body-surface option over a
    /// non-integer payload. The payload is a required field — there is no
    /// operand to derive it from — exactly like the integer `option_none`
    /// precedent.
    #[serde(rename = "none")]
    None { payload: BodyType },
    /// The `ok` constructor of a body-surface result. The full result type
    /// is underdetermined by the operand alone, so the node is typed by its
    /// return/binding context: the payload is inferred and checked there and
    /// never enters the node identity separately from that type. Nested
    /// payloads and integer payloads are admitted; `Result` has no dedicated
    /// integer form.
    #[serde(rename = "ok")]
    Ok { operand: Box<Expression> },
    /// The `err` constructor of a body-surface result, typed by its
    /// return/binding context exactly like `ok`.
    #[serde(rename = "err")]
    Err { operand: Box<Expression> },
    /// Error propagation over a closed sum operand (`?`). A `None` or `Err`
    /// operand propagates the body's own result value and the success
    /// payload flows onward, so the operand's sum type must equal the body
    /// result; that equality is checked against the body result in
    /// validate_block, not in the bottom-up typing. The discard form
    /// `expr?;` is the discard of a `try`: the failure propagates exactly
    /// like the value form and the success payload is dropped, so the node
    /// needs no mode of its own — the propagation is this node, and the
    /// discard keeps only the operand tree whose evaluation is observable.
    #[serde(rename = "try")]
    Try { operand: Box<Expression> },
    /// Awaiting a cold async computation (`await operand`). The operand is
    /// the awaited direct computation call; the awaited value's type is the
    /// call's result type and the await's own type, and the operand's
    /// position in the ordered statements is identity. Await is admitted
    /// only in async and suspending bodies and never inside a closure; the
    /// awaited callee's async kind is a resolver obligation outside the
    /// body, and diagnostic coordinates stay outside identity.
    #[serde(rename = "await")]
    Await { operand: Box<Expression> },
    /// A call of one callback parameter by name. The normalized binding
    /// identifier references the body parameter whose position and callable
    /// spelling the signature identity already commits to; the parameter
    /// binding is rename-invariant and its projected result type types the
    /// call site. The actually bound callable is a runtime binding and
    /// never enters body identity. The arity is the ordered argument list,
    /// and a once-callable parameter admits exactly one call.
    #[serde(rename = "callback_call")]
    CallbackCall { parameter: u32, arguments: Vec<Expression> },
    /// A closure with its typed captures. Every capture carries the
    /// normalized identifier of one outer binding plus its typed ownership
    /// role (Shared/Exclusive/Owned, the resolved frontend's semantic role
    /// on the captured binding): renaming the captured variable preserves
    /// BodyHash while changing the role changes it. Capture happens by use
    /// exactly as in Rust: every capture must be referenced by the closure
    /// body and every outer reference must be declared, so a capture
    /// without a use fails closed. Closure parameters are typed binding
    /// slots; the closure's statements must exit on every path and its
    /// try/sum contexts are checked against its own result.
    #[serde(rename = "closure")]
    Closure {
        captures: Vec<Capture>,
        parameters: Vec<ClosureParameter>,
        result: BodyType,
        statements: Vec<Statement>,
    },
    /// An exact direct call with a floating-point call signature, projected
    /// through an authorized catalog keyed by the exact implementation and
    /// required contract (the float counterpart of the scalar direct-call
    /// catalog). The reference pins the callee; the signature comes from the
    /// catalog, never from a spelling, and ordered arguments must match it.
    #[serde(rename = "float_direct_call")]
    FloatDirectCall { reference: DirectCall, signature: FloatCallSignature, arguments: Vec<Expression> },
    /// A call of one exact registered compiler primitive. The identity is the
    /// exact registered primitive contract reference; that reference commits
    /// the outcome and the effects of the call, so the node never duplicates
    /// them as fields. Platform premises stay in the verification context and
    /// never enter the node. Zero inputs omit both fields, the historical
    /// one-input encoding keeps `operand`, and multiple inputs use the
    /// ordered `arguments` array (PC-1..3).
    #[serde(rename = "primitive_call")]
    PrimitiveCall {
        reference: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        operand: Option<Box<Expression>>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        arguments: Vec<Expression>,
        result: BodyType,
    },
    /// Word shift by a literal count (`<<`/`>>` over a word operand): left
    /// shifts fill with zeros, right shifts fill with zeros for unsigned and
    /// with the sign bit for signed words. The literal count must be smaller
    /// than the operand width.
    #[serde(rename = "word_shift")]
    WordShift { left_shift: bool, operand: Box<Expression>, count: u32 },
    /// Word shift by a word-typed unsigned count (`<<`/`>>` over a word
    /// operand). The shift is defined only while the count is smaller than
    /// the operand width; that definedness is a verification premise, not an
    /// identity field.
    #[serde(rename = "dynamic_word_shift")]
    DynamicWordShift { left_shift: bool, operand: Box<Expression>, count: Box<Expression> },
    /// Complement exactly the fixed-width bits of the operand. Signedness
    /// and width are preserved, including the bit-only U128 surface.
    #[serde(rename = "bitwise_not")]
    BitwiseNot { operand: Box<Expression> },
    /// Bitwise conjunction over matching word operands. The word-only U128
    /// participates: bit operations are its admitted word-only context.
    #[serde(rename = "bitwise_and")]
    BitwiseAnd { left: Box<Expression>, right: Box<Expression> },
    /// Bitwise disjunction over matching word operands.
    #[serde(rename = "bitwise_or")]
    BitwiseOr { left: Box<Expression>, right: Box<Expression> },
    /// Bitwise exclusive disjunction over matching word operands.
    #[serde(rename = "bitwise_xor")]
    BitwiseXor { left: Box<Expression>, right: Box<Expression> },
    /// The element count of a sequence or an own local array, typed `Usize`.
    /// The operand is evaluated exactly once, in the statement's order.
    #[serde(rename = "slice_len")]
    SliceLen { operand: Box<Expression> },
    /// An indexed read of one sequence or array element. The index is typed
    /// `Usize`; the result is the element type. Bounds checking is a
    /// verification obligation, not admission — admission checks types only.
    #[serde(rename = "index")]
    Index { base: Box<Expression>, index: Box<Expression> },
    /// A fixed-length array construction. The ordered element list is the
    /// evaluation order and is identity: a permutation of the same elements
    /// changes BodyHash. The length equals the element count, and every
    /// element must share the (inferred) element type.
    #[serde(rename = "array_literal")]
    ArrayLiteral { length: u64, elements: Vec<Expression> },
    /// A range view read over a sequence or an own array: the result is the
    /// element sequence with the view's role, and the bounds are `Usize`.
    /// Bounds checking is a verification obligation, not admission. The end
    /// bound is optional and omitted from the wire when absent, so the
    /// `x[a..]` and `x[a..b]` spellings stay byte-distinct.
    #[serde(rename = "range_slice")]
    RangeSlice {
        base: Box<Expression>,
        start: Box<Expression>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end: Option<Box<Expression>>,
    },
    /// The closed allocation-operation family (increment 2). `values` types
    /// by its binding context exactly like the `ok`/`err` constructors — the
    /// produced owner's element and kind come from the annotation, never
    /// from the node. `push` types bottom-up through its owner argument:
    /// the result is `Result<Unit, element>`. Owner arguments follow each
    /// operation's fixed access: `len` and `capacity` read,
    /// `push` and `pop` borrow exclusively, `into_values` consumes an owned
    /// allocation and yields the owned vector.
    #[serde(rename = "allocation_values")]
    Values { capacity: Box<Expression> },
    #[serde(rename = "allocation_try_values")]
    TryValues { capacity: Box<Expression> },
    #[serde(rename = "allocation_push")]
    Push { owner: Box<Expression>, value: Box<Expression> },
    #[serde(rename = "allocation_pop")]
    Pop { owner: Box<Expression> },
    #[serde(rename = "allocation_len")]
    Len { owner: Box<Expression> },
    #[serde(rename = "allocation_capacity")]
    Capacity { owner: Box<Expression> },
    #[serde(rename = "allocation_into_values")]
    IntoValues { owner: Box<Expression> },
    #[serde(rename = "allocation_into_utf8")]
    IntoUtf8 { owner: Box<Expression> },
    /// A resolved interface call over body-surface types: the reference
    /// pins the callee's exact implementation and required contract, the
    /// signature carries the body-surface parameters and result, and the
    /// argument roles are the ordered passing roles from the
    /// role-compatible table. The roles are omitted when every argument is
    /// a plain value pass, so the historical encodings stay byte-identical.
    #[serde(rename = "interface_call")]
    InterfaceCall {
        reference: DirectCall,
        signature: RecordCallSignature,
        arguments: Vec<Expression>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        argument_roles: Vec<ArgumentRole>,
    },
    /// The `iterator::from_fn` constructor (increment 3): the pull is the
    /// zero-argument closure whose result is the iterator element as an
    /// option. The node types by its iterator binding or result context
    /// exactly like the `ok`/`err` constructors and the reservations — the
    /// element comes from the pull's option payload and is cross-checked
    /// against the context, while the borrow role is the context's surface.
    /// The pull's captured bindings carry the iterator state between steps;
    /// loops and nested `from_fn` constructors fail closed inside it.
    #[serde(rename = "from_fn")]
    FromFn { pull: Box<Expression> },
    /// The `iterator::into_iter` constructor (increment 3): consumes an
    /// owned iterable — an own local array or an owned owner — into the
    /// owning iterator over its elements. Typed bottom-up from the operand;
    /// borrowed iterables fail closed because the fragment cannot state the
    /// retained borrow.
    #[serde(rename = "into_iter")]
    IntoIter { operand: Box<Expression> },
    /// The closed SIMD block family (ADR-049). Each node carries the exact
    /// vector surface in identity, and its operands carry the borrow roles
    /// fixed by the node kind: `simd_load` reads one shared `[T; N]` block
    /// (the source `&` marker is spelling) and copies it into a vector,
    /// `simd_add_sat` adds two vectors with the lane saturation of the
    /// shape, and `simd_store` writes one whole block through its exclusive
    /// borrow and returns no data. Saturating addition is admitted only for
    /// the byte and word shapes; a `simd_load`/`simd_store` operand must be
    /// the matching array and an operand type mismatch fails closed.
    #[serde(rename = "simd_load")]
    SimdLoad { ty: BodyType, operand: Box<Expression> },
    #[serde(rename = "simd_add_sat")]
    SimdAddSat { ty: BodyType, left: Box<Expression>, right: Box<Expression> },
    #[serde(rename = "simd_store")]
    SimdStore { ty: BodyType, destination: Box<Expression>, value: Box<Expression> },
    /// The concrete vector↔array conversions over the three admitted
    /// shapes: the conversion preserves every lane value and its order.
    /// Both type bottom-up from the operand — the array shape determines
    /// the vector and vice versa, and a shape outside the closed set fails
    /// closed.
    #[serde(rename = "vector_from_array")]
    VectorFromArray { operand: Box<Expression> },
    #[serde(rename = "vector_to_array")]
    VectorToArray { operand: Box<Expression> },
    /// The CPU feature query over the case-sensitive literal names of the
    /// SIMD editions (`"sse2"`, `"sse3"`, `"ssse3"`, `"sse4.1"`,
    /// `"sse4.2"`, `"sse4a"`, `"f16c"`). The literal is identity; the
    /// runtime answer reflects the process CPUID cache and never enters the
    /// node.
    #[serde(rename = "cpu_supports")]
    CpuSupports { feature: String },
    /// The register assembly insertions of the SIMD editions (ADR-049):
    /// each node's identity is the literal Intel-syntax template from the
    /// closed per-form lists, with the ordered destination-first operands.
    /// The insert executes directly and the platform premises (the SSE2
    /// baseline, the feature guards for `EXTRQ`, `PSHUFB`, `PMULLD`,
    /// `CRC32` and `HADDPD`) stay in the verification context, never in the
    /// node.
    ///
    /// `asm_xmm_u64(template, dst, src) -> U64` places both word operands
    /// in the low XMM halves and returns the low destination half; the
    /// admitted templates are `"pxor {dst}, {src}"` and
    /// `"extrq {dst}, {src}"`.
    #[serde(rename = "asm_xmm_u64")]
    AsmXmmU64 { template: String, dst: Box<Expression>, src: Box<Expression> },
    /// `asm_xmm_v128(template, dst, src) -> Vector` executes one whole
    /// vector instruction; the template selects the vector type of both
    /// operands and the result through the closed table (`paddb`,
    /// `paddusb` and `pshufb` for `Vector<U8,16>`; `paddw` and `paddsw`
    /// for `Vector<I16,8>`; `paddd`, `pmulld`, `unpcklpd`, `unpckhpd`,
    /// `addpd` and `haddpd` for `Vector<I32,4>`).
    #[serde(rename = "asm_xmm_v128")]
    AsmXmmV128 { template: String, dst: Box<Expression>, src: Box<Expression> },
    /// `asm_reg_u32(template, dst, src) -> U32` executes one 32-bit
    /// general-purpose register insertion; the admitted template is
    /// `"crc32 {dst:e}, {src:e}"` and both operands are `U32` words.
    #[serde(rename = "asm_reg_u32")]
    AsmRegU32 { template: String, dst: Box<Expression>, src: Box<Expression> },
}

/// The passing role of one interface-call argument. `value` passes the
/// argument as the parameter's own surface (an exact type match; owners
/// move), `shared` re-borrows the argument's storage as the parameter's
/// shared view, `exclusive` re-borrows it exclusively. The role is identity
/// and rides the call node only when some argument is not a plain value
/// pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArgumentRole { Value, Shared, Exclusive }

/// The role-compatible table of the interface calls: one admitted
/// (parameter surface, argument surface, role) triple per row. Everything
/// outside the table fails closed. The adapter derives each argument's
/// passing role through this table and admission re-checks it, so a wire
/// call cannot carry a role its shapes do not commit to.
pub fn role_compatible(parameter: &BodyType, argument: &BodyType, role: ArgumentRole) -> bool {
    match (parameter, argument, role) {
        // A plain value pass requires the exact surface; owners move.
        (_, _, ArgumentRole::Value) => parameter == argument,
        // A shared sequence view over owner storage: the hosted append
        // surface (`&argument[..]`). The element must match the parameter's.
        (BodyType::Sequence { element, role: BorrowRole::Shared },
         BodyType::Owner { element: owner_element, .. }, ArgumentRole::Shared) => {
            element == owner_element
        }
        // An exclusive sequence view over owner storage.
        (BodyType::Sequence { element, role: BorrowRole::Exclusive },
         BodyType::Owner { element: owner_element, .. }, ArgumentRole::Exclusive) => {
            element == owner_element
        }
        // A shared sequence parameter over a sequence argument: the exact
        // shared slice passes, and an exclusive borrow weakens to shared.
        (BodyType::Sequence { element, role: BorrowRole::Shared },
         BodyType::Sequence { element: argument_element, role: BorrowRole::Shared },
         ArgumentRole::Shared) => element == argument_element,
        (BodyType::Sequence { element, role: BorrowRole::Shared },
         BodyType::Sequence { element: argument_element, role: BorrowRole::Exclusive },
         ArgumentRole::Shared) => element == argument_element,
        // An exclusive sequence parameter over an exclusive sequence
        // argument.
        (BodyType::Sequence { element, role: BorrowRole::Exclusive },
         BodyType::Sequence { element: argument_element, role: BorrowRole::Exclusive },
         ArgumentRole::Exclusive) => element == argument_element,
        // An exclusive owner-borrow parameter over an owned or exclusively
        // held owner: the call takes the exclusive access.
        (BodyType::Owner { element, kind, borrow: OwnerBorrow::Exclusive },
         BodyType::Owner { element: argument_element, kind: argument_kind, .. },
         ArgumentRole::Exclusive) => {
            element == argument_element && kind == argument_kind
        }
        _ => false,
    }
}

/// Closed set of explicit errors admitted by the existing scalar frontend.
/// Package ownership and contract permission are separate graph obligations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScalarError {
    ArithmeticOverflow,
    DivisionByZero,
    InvalidInput,
}

impl ScalarError {
    fn from_ir(value: &Value) -> Result<Self> {
        match value.as_str() {
            Some("ArithmeticOverflow") => Ok(Self::ArithmeticOverflow),
            Some("DivisionByZero") => Ok(Self::DivisionByZero),
            Some("InvalidInput") => Ok(Self::InvalidInput),
            _ => Err(invalid("unsupported scalar error label")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Statement {
    Let { id: u32, ty: BodyType, initializer: Expression },
    Block { statements: Vec<Statement> },
    If {
        condition: Expression,
        then_branch: Vec<Statement>,
        else_branch: Vec<Statement>,
    },
    Return { value: Expression },
    Fail { error: ScalarError },
    /// An observable discard: the expression is evaluated for its effects and
    /// observations and its result is dropped. The discarded value keeps its
    /// type check but no result type; diagnostic coordinates around a
    /// discard stay outside identity.
    #[serde(rename = "discard")]
    Discard { value: Expression },
    /// A statement match over a closed sum scrutinee (`Option` or `Result`;
    /// the scrutinee type is checked and matches over integers or booleans
    /// fail closed). Every arm's pattern constructor must match the
    /// scrutinee's sum form, and admission requires exhaustive coverage: the
    /// constructor arms cover the scrutinee variants completely, or a single
    /// top-level catch-all (wildcard or binding) arm is present. A match in
    /// a value position ends every arm with the same temporary binding (see
    /// [`Statement::TempLet`]), or exits without binding it. Arm scopes work
    /// like blocks.
    ///
    /// Match guards are lowered into this node: the match declares its
    /// scrutinee `temporary`, a guarded arm becomes the guard `if` over the
    /// arm's pattern scope whose else branch falls through to a match on the
    /// temporary repeating the remaining arms verbatim, and a guarded arm
    /// covers no variant by itself (the plain arms alone must be exhaustive,
    /// exactly like rustc). The field is absent for a match without guards,
    /// so historical encodings stay byte-identical.
    #[serde(rename = "match")]
    Match {
        scrutinee: Expression,
        arms: Vec<MatchArm>,
        /// The scrutinee temporary of a guarded match: the scrutinee is
        /// evaluated exactly once and bound to this identifier, taken from
        /// the reserved upper half of the identifier space, for the whole
        /// match. Every arm dispatches on the value and every fallthrough
        /// match of a guard reads the temporary instead of re-evaluating the
        /// scrutinee.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        temporary: Option<u32>,
    },
    /// A join-point temporary binding: the last statement of an `if` branch
    /// or a `match` arm where every branch of the owning statement ends with
    /// the same temporary. Exactly one branch runs, so the temporary is
    /// bound exactly once on every path that reaches the join, and it stays
    /// visible after the owning statement like a local declared at that
    /// position — the cross-branch scope that a plain `let` inside a branch
    /// cannot provide. This is how a value-position `if` or `match` is
    /// expressed without assignment nodes or expression-level control flow:
    /// the branches bind the temporary and the consumers read it. The type
    /// is explicit and every branch initializer must have exactly that type;
    /// a branch of an `if` that exits instead of binding the temporary fails
    /// closed. A match arm may exit instead of binding the temporary — the
    /// exiting arm never reaches the join, so the temporary is still bound
    /// on every path that does — which is how a let-else keeps its pattern
    /// binding alive after the statement while its else branch exits.
    #[serde(rename = "temp_let")]
    TempLet { id: u32, ty: BodyType, initializer: Expression },
    /// A counted `while` loop with its explicit termination measure in
    /// identity (owner decision, 2026-12-12). The measure commits to the
    /// counter binding, the bound expression and the direction
    /// (increment toward the bound); admission verifies its structural
    /// consistency with the condition and the body, not a counted-shape
    /// heuristic: the counter is incremented by exactly one `counter = counter + 1`
    /// assignment at the top level of the body, the condition contains one
    /// comparison of the counter with the bound (an operator that a growing
    /// counter eventually falsifies), the bound is never assigned in the
    /// body, and the counter is assigned nowhere else. A `while` never exits
    /// unconditionally, and every admitted loop terminates by the measure.
    /// Unlabeled `break` and `continue` bind to the nearest enclosing loop.
    #[serde(rename = "while")]
    While {
        condition: Expression,
        body: Vec<Statement>,
        measure: LoopMeasure,
    },
    /// A mutable state update. The place must exist before the statement —
    /// assignment never creates a binding — and its value must match the
    /// place's type. An element place is admitted only over an exclusive
    /// sequence or an own local array; a write through a shared borrow fails
    /// closed. Element bounds are verification, not admission.
    #[serde(rename = "assign")]
    Assign { place: Place, value: Expression },
    /// Exit the nearest enclosing loop. Unlabeled; binding through loop or
    /// closure boundaries is not expressible (a label fails closed, and
    /// loops are not admitted inside closures).
    #[serde(rename = "break")]
    Break,
    /// Advance to the next iteration of the nearest enclosing loop.
    #[serde(rename = "continue")]
    Continue,
    /// The primitive `for` traversal (node increment 2, owner decision
    /// 2026-12-12). The iterator expression is evaluated exactly once before
    /// the loop — its position inside the node is identity — and the loop
    /// then pulls one element per iteration, binds it to the pattern, runs
    /// the body and ends at exhaustion. The element role follows the
    /// iterator's surface: a shared sequence lends a shared element borrow,
    /// an exclusive sequence an exclusive element borrow, and an own array
    /// or an owned owner transfers ownership of each element (the traversal
    /// consumes them). Exhaustiveness does not apply — the traversal is not
    /// a sum — so the pattern binds the element or discards it. A `for`
    /// never exits unconditionally, unlabeled `break` and `continue` bind to
    /// the nearest enclosing loop, and loops stay fail-closed inside
    /// closures. Termination is exhaustion; element bounds stay verification
    /// obligations.
    #[serde(rename = "for")]
    For { iterator: Expression, pattern: Pattern, body: Vec<Statement> },
    /// The unconditional loop of increment 3: no condition, no measure —
    /// termination comes only from a `break` binding to it. The divergence
    /// rule follows the rustc `!` semantics structurally: the loop diverges
    /// (exits unconditionally on every path) exactly when no `break`
    /// belonging to it occurs in its body — a break inside a nested loop
    /// belongs to that nested loop, and loops fail closed inside closures,
    /// so no break can cross either boundary. A loop without such a break
    /// has the never type in rustc, so the statements after it are
    /// unreachable and fail closed; a loop with one may complete, so the
    /// statements after it always run, exactly like the `while` and the
    /// `for`. Unlabeled `break` and `continue` bind to the nearest
    /// enclosing loop, which a `loop` also is.
    #[serde(rename = "loop")]
    Loop { body: Vec<Statement> },
}

/// The assignment target. A local place writes one binding; an element place
/// writes one element of a sequence or an own local array. Places are
/// expressions in identity: the base and the index of an element place enter
/// BodyHash in their authored order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Place {
    Local { id: u32 },
    Element { base: Box<Expression>, index: Box<Expression> },
}

/// The explicit termination measure of a counted loop. All three fields are
/// identity: changing the counter, the bound or the direction changes
/// BodyHash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoopMeasure {
    pub counter: u32,
    pub bound: Expression,
    pub direction: LoopDirection,
}

/// The existing counted loop or a midpoint loop measured by upper minus
/// lower. For the latter, counter and bound identify those two endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopDirection { IncrementToBound, ShrinkMidpointInterval, ConsumeByteWindow, ComparisonPositiveStride }

/// Inclusive endpoints of one byte interval. The pattern retains its
/// alternatives in authored order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByteRange {
    pub start: u8,
    pub end: u8,
}

/// One arm pattern of a statement match. Constructor payloads are nested
/// patterns; the payload spelling is mandatory for `some`, `ok` and `err`.
/// Pattern bindings carry their normalized identifiers; wildcards and the
/// constructor tags bind nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Pattern {
    /// A plain binding of the matched value: the whole scrutinee at the top
    /// level or the payload of the enclosing constructor pattern.
    Binding { id: u32 },
    Wildcard,
    ByteRanges { ranges: Vec<ByteRange> },
    ByteString { bytes: Vec<u8>, length: u64 },
    Some { payload: Box<Pattern> },
    None,
    Ok { payload: Box<Pattern> },
    Err { payload: Box<Pattern> },
}

/// One match arm: its pattern and the statement list it runs when the
/// pattern matches. Arm statements live in their own scope, like blocks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub statements: Vec<Statement>,
}

/// Whether any `from_fn` constructor occurs in the statement tree's own
/// expressions. Nested closures are not descended: each validates itself
/// and carries the same ban.
fn statements_contain_from_fn(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::Let { initializer, .. } | Statement::TempLet { initializer, .. } => {
            expr_contains_from_fn(initializer)
        }
        Statement::Block { statements } => statements_contain_from_fn(statements),
        Statement::If { condition, then_branch, else_branch } => {
            expr_contains_from_fn(condition)
                || statements_contain_from_fn(then_branch)
                || statements_contain_from_fn(else_branch)
        }
        Statement::Return { value } | Statement::Discard { value } => {
            expr_contains_from_fn(value)
        }
        Statement::Match { scrutinee, arms, .. } => {
            expr_contains_from_fn(scrutinee)
                || arms.iter().any(|arm| statements_contain_from_fn(&arm.statements))
        }
        Statement::While { condition, body, measure } => {
            expr_contains_from_fn(condition)
                || expr_contains_from_fn(&measure.bound)
                || statements_contain_from_fn(body)
        }
        Statement::Assign { place, value } => match place {
            Place::Local { .. } => expr_contains_from_fn(value),
            Place::Element { base, index } => {
                expr_contains_from_fn(base)
                    || expr_contains_from_fn(index)
                    || expr_contains_from_fn(value)
            }
        },
        Statement::For { iterator, body, .. } => {
            expr_contains_from_fn(iterator) || statements_contain_from_fn(body)
        }
        Statement::Loop { body } => statements_contain_from_fn(body),
        Statement::Break | Statement::Continue | Statement::Fail { .. } => false,
    })
}

/// Whether one expression tree contains a `from_fn` constructor. Closures
/// are not descended: each validates itself and carries the same ban.
fn expr_contains_from_fn(expr: &Expression) -> bool {
    match expr {
        Expression::FromFn { .. } => true,
        Expression::IntoIter { operand } => expr_contains_from_fn(operand),
        Expression::SimdLoad { operand, .. } | Expression::VectorFromArray { operand }
        | Expression::VectorToArray { operand } => expr_contains_from_fn(operand),
        Expression::SimdAddSat { left, right, .. }
        | Expression::AsmXmmU64 { dst: left, src: right, .. }
        | Expression::AsmXmmV128 { dst: left, src: right, .. }
        | Expression::AsmRegU32 { dst: left, src: right, .. } => {
            expr_contains_from_fn(left) || expr_contains_from_fn(right)
        }
        Expression::SimdStore { destination, value, .. } => {
            expr_contains_from_fn(destination) || expr_contains_from_fn(value)
        }
        // The CPU feature query carries no operands.
        Expression::CpuSupports { .. } => false,
        Expression::Closure { .. } => false,
        Expression::Bool { .. } | Expression::I64 { .. } | Expression::Integer { .. }
        | Expression::FloatLiteral { .. } | Expression::Binding { .. }
        | Expression::DirectCall { .. } | Expression::PackageCall { .. }
        | Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } | Expression::LayoutQuery { .. } | Expression::U128 { .. } | Expression::ByteString { .. }
        | Expression::OptionNone { .. }
        | Expression::None { .. } => false,
        Expression::PrimitiveCall { operand, .. } => {
            operand.as_deref().is_some_and(expr_contains_from_fn)
        }
        Expression::RecordLiteral { fields, .. } => {
            fields.iter().any(|field| expr_contains_from_fn(&field.value))
        }
        Expression::FieldAccess { base, .. } => expr_contains_from_fn(base),
        Expression::MethodCall { receiver, arguments, .. } => {
            expr_contains_from_fn(receiver) || arguments.iter().any(expr_contains_from_fn)
        }
        Expression::Some { operand } | Expression::Ok { operand } | Expression::Err { operand }
        | Expression::Try { operand } | Expression::Await { operand }
        | Expression::IntegerConversion { operand, .. } | Expression::FloatNegate { operand }
        | Expression::FloatToBits { operand, .. } | Expression::FloatFromBits { operand, .. }
        | Expression::F80SignExponent { operand } | Expression::F80Significand { operand }
        | Expression::F80FromInteger { operand, .. } | Expression::F80ToInteger { operand, .. }
        | Expression::SomeInteger { operand, .. } | Expression::BitwiseNot { operand } | Expression::LogicalNot { operand }
        | Expression::WordShift { operand, .. } | Expression::GuardedFloat { operand, .. } | Expression::FloatCast { operand, .. }
        | Expression::WordCast { operand, .. } | Expression::SliceLen { operand }
        | Expression::Values { capacity: operand } | Expression::TryValues { capacity: operand }
        | Expression::Pop { owner: operand } | Expression::Len { owner: operand }
        | Expression::Capacity { owner: operand } | Expression::IntoValues { owner: operand } | Expression::IntoUtf8 { owner: operand } => {
            expr_contains_from_fn(operand)
        }
        Expression::Index { base, index } | Expression::Push { owner: base, value: index } => {
            expr_contains_from_fn(base) || expr_contains_from_fn(index)
        }
        Expression::RangeSlice { base, start, end } => {
            expr_contains_from_fn(base) || expr_contains_from_fn(start)
                || end.as_deref().is_some_and(expr_contains_from_fn)
        }
        Expression::Compare { left, right, .. } | Expression::CheckedArithmetic { left, right, .. }
        | Expression::FloatArithmetic { left, right, .. } | Expression::FloatCompare { left, right, .. }
        | Expression::LogicalAnd { left, right } | Expression::LogicalOr { left, right }
        | Expression::BitwiseAnd { left, right } | Expression::BitwiseOr { left, right }
        | Expression::BitwiseXor { left, right } => {
            expr_contains_from_fn(left) || expr_contains_from_fn(right)
        }
        Expression::DynamicWordShift { operand, count, .. } => {
            expr_contains_from_fn(operand) || expr_contains_from_fn(count)
        }
        Expression::F80FromWords { sign_exponent, significand } => {
            expr_contains_from_fn(sign_exponent) || expr_contains_from_fn(significand)
        }
        Expression::CallbackCall { arguments, .. } | Expression::ArrayLiteral { elements: arguments, .. }
        | Expression::InterfaceCall { arguments, .. } => {
            arguments.iter().any(expr_contains_from_fn)
        }
        Expression::FloatDirectCall { arguments, .. } => {
            arguments.iter().any(expr_contains_from_fn)
        }
    }
}

/// The callable boundary must survive projection to scalar proof IR.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScalarCallableForm {
    #[default]
    Ordinary,
    Total,
    OverflowOption,
    FixedIntegerOption,
}

impl ScalarCallableForm {
    fn is_ordinary(&self) -> bool { *self == Self::Ordinary }
}

/// The resolved callable kind carried in body identity, mirroring the
/// canonical signature's `CallableKind`: synchronous bodies keep the
/// omitted default exactly like the ordinary callable form, while async and
/// stackful-suspending bodies hash distinctly even when their statement
/// sets are equal. The additive field rides inside the body envelope next
/// to the callable form, so the existing `BodyType` dispatch is preserved
/// and no new top-level body kind is introduced. The signature's
/// `movable_suspending` spelling collapses to `Suspending` here; the
/// movable distinction stays committed by the signature identity alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScalarCallableKind {
    #[default]
    Synchronous,
    Async,
    Suspending,
}

impl ScalarCallableKind {
    fn is_synchronous(&self) -> bool { *self == Self::Synchronous }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalarBody {
    #[serde(default, skip_serializing_if = "ScalarCallableForm::is_ordinary")]
    pub callable_form: ScalarCallableForm,
    #[serde(default, skip_serializing_if = "ScalarCallableKind::is_synchronous")]
    pub callable_kind: ScalarCallableKind,
    pub parameters: Vec<BodyType>,
    pub result: BodyType,
    pub statements: Vec<Statement>,
}

/// The authored scalar subset is a projection input, not a second source parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoredExpression {
    Bool(bool),
    I64(i64),
    Integer { ty: ScalarType, value: String },
    /// Decimal spelling of one float literal; normalize rounds it once to the
    /// format's canonical bits.
    FloatLiteral { ty: FloatType, value: String },
    Name(String),
    ByteString(Vec<u8>),
    DirectCall { reference: DirectCall, signature: DirectCallSignature, arguments: Vec<AuthoredExpression> },
    PackageCall { reference: PackageCall, signature: PackageCallSignature, arguments: Vec<AuthoredExpression> },
    LayoutQuery { reference: ExactLayoutQuery },
    RecordLiteral { type_hash: String, fields: Vec<AuthoredRecordField> },
    FieldAccess { base: Box<AuthoredExpression>, field: String, ty: BodyType },
    MethodCall {
        receiver: Box<AuthoredExpression>,
        receiver_mode: ReceiverMode,
        reference: DirectCall,
        signature: RecordCallSignature,
        arguments: Vec<AuthoredExpression>,
    },
    IntegerConversion { source: ScalarType, target: ScalarType, mode: ConversionMode, operand: Box<AuthoredExpression> },
    CheckedArithmetic { operator: CheckedArithmetic, left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    FloatArithmetic { operator: FloatOperator, left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    FloatNegate { operand: Box<AuthoredExpression> },
    FloatCompare { operator: Comparison, left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    FloatCast { source: FloatType, target: FloatType, operand: Box<AuthoredExpression> },
    GuardedFloat { operation: GuardedFloat, operand: Box<AuthoredExpression> },
    FloatToBits { ty: FloatType, operand: Box<AuthoredExpression> },
    FloatFromBits { ty: FloatType, operand: Box<AuthoredExpression> },
    F80FromWords { sign_exponent: Box<AuthoredExpression>, significand: Box<AuthoredExpression> },
    F80SignExponent { operand: Box<AuthoredExpression> },
    F80Significand { operand: Box<AuthoredExpression> },
    WordCast { source: WordType, target: WordType, operand: Box<AuthoredExpression> },
    U128 { value: String },
    F80FromInteger { ty: ScalarType, operand: Box<AuthoredExpression> },
    F80ToInteger { ty: ScalarType, mode: F80ConversionMode, operand: Box<AuthoredExpression> },
    SomeInteger { payload: ScalarType, operand: Box<AuthoredExpression> },
    OptionNone { payload: ScalarType },
    Some { operand: Box<AuthoredExpression> },
    None { payload: BodyType },
    Ok { operand: Box<AuthoredExpression> },
    Err { operand: Box<AuthoredExpression> },
    /// Error propagation over a closed sum operand (`?`), mirrored from the
    /// canonical node.
    Try { operand: Box<AuthoredExpression> },
    /// The authored await: the operand still carries source names.
    Await { operand: Box<AuthoredExpression> },
    /// The authored callback call: the parameter is still the source name;
    /// normalization resolves it to the parameter binding identifier.
    CallbackCall { parameter: String, arguments: Vec<AuthoredExpression> },
    /// The authored closure: captures still carry source names, parameters
    /// carry their declared types, and the result type is resolved by the
    /// adapter from the closure's returns.
    Closure {
        captures: Vec<AuthoredCapture>,
        parameters: Vec<AuthoredClosureParameter>,
        result: BodyType,
        statements: Vec<AuthoredStatement>,
    },
    FloatDirectCall { reference: DirectCall, signature: FloatCallSignature, arguments: Vec<AuthoredExpression> },
    /// The authored primitive call: the operand still carries source names
    /// and stays absent for a parameterless primitive.
    PrimitiveCall { reference: String, operand: Option<Box<AuthoredExpression>>, result: BodyType },
    WordShift { left_shift: bool, operand: Box<AuthoredExpression>, count: u32 },
    DynamicWordShift { left_shift: bool, operand: Box<AuthoredExpression>, count: Box<AuthoredExpression> },
    BitwiseNot { operand: Box<AuthoredExpression> },
    BitwiseAnd { left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    BitwiseOr { left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    BitwiseXor { left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    /// An authored sequence or array length read. The operand must carry a
    /// sequence or array type.
    SliceLen { operand: Box<AuthoredExpression> },
    /// An authored indexed element read. Bounds are verification, not
    /// admission.
    Index { base: Box<AuthoredExpression>, index: Box<AuthoredExpression> },
    /// An authored fixed-length array construction. The element list is the
    /// evaluation order and is identity.
    ArrayLiteral { elements: Vec<AuthoredExpression> },
    /// An authored range view read: `x[a..b]`, `x[a..]` and their shared
    /// `&`-prefixed spellings. The end bound is optional; the view's role
    /// follows the base (an array base lends a shared view, a referenced
    /// slice view is shared, a bare slice view keeps the base's role). The
    /// bounds are admitted expressions without value-position forms; the
    /// bound arithmetic stays a verification obligation.
    RangeSlice {
        base: Box<AuthoredExpression>,
        start: Box<AuthoredExpression>,
        end: Option<Box<AuthoredExpression>>,
    },
    /// The closed allocation-operation family of increment 2 (owner
    /// decision, 2026-12-12). Every operation's shape is fixed by the
    /// hosted profile: `values` reserves a fatal-on-failure owner,
    /// `try_values` an optional one, `push` moves a byte into the next slot
    /// returning `Ok` unit or `Err(value)`, `pop` moves the last value out
    /// as an option, `len` and `capacity` read the owner, and
    /// `into_values` consumes an owned allocation into a vector.
    Values { capacity: Box<AuthoredExpression> },
    TryValues { capacity: Box<AuthoredExpression> },
    Push { owner: Box<AuthoredExpression>, value: Box<AuthoredExpression> },
    Pop { owner: Box<AuthoredExpression> },
    Len { owner: Box<AuthoredExpression> },
    Capacity { owner: Box<AuthoredExpression> },
    IntoValues { owner: Box<AuthoredExpression> },
    /// A resolved interface call projected through the resolved signature
    /// boundary: the same-package qualified call resolves to the candidate's
    /// own implementation and required contract rows, the callee signature
    /// carries the body-surface parameter and result types, and each
    /// argument carries its passing role from the role-compatible table.
    InterfaceCall {
        reference: DirectCall,
        signature: RecordCallSignature,
        arguments: Vec<AuthoredExpression>,
        argument_roles: Vec<ArgumentRole>,
    },
    /// The `iterator::from_fn` constructor (increment 3): the pull is the
    /// zero-argument closure the dialect's from_fn spelling takes, and the
    /// node types by its iterator binding or result context exactly like
    /// the `ok`/`err` constructors and the reservations. The pull's captured
    /// bindings carry the iterator state between the steps the dialect
    /// assigns to each pull call.
    FromFn { pull: Box<AuthoredExpression> },
    /// The `iterator::into_iter` constructor (increment 3): consumes an
    /// owned iterable (an own local array or an owned owner) into the
    /// owning iterator, typed bottom-up from the operand. Borrowed
    /// iterables fail closed: the fragment cannot state the retained
    /// borrow.
    IntoIter { operand: Box<AuthoredExpression> },
    /// The authored SIMD family, mirrored from the canonical nodes: the
    /// vector surface, the literal feature/template lists and the ordered
    /// operands carry source names until normalization.
    SimdLoad { ty: BodyType, operand: Box<AuthoredExpression> },
    SimdAddSat { ty: BodyType, left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    SimdStore { ty: BodyType, destination: Box<AuthoredExpression>, value: Box<AuthoredExpression> },
    VectorFromArray { operand: Box<AuthoredExpression> },
    VectorToArray { operand: Box<AuthoredExpression> },
    CpuSupports { feature: String },
    AsmXmmU64 { template: String, dst: Box<AuthoredExpression>, src: Box<AuthoredExpression> },
    AsmXmmV128 { template: String, dst: Box<AuthoredExpression>, src: Box<AuthoredExpression> },
    AsmRegU32 { template: String, dst: Box<AuthoredExpression>, src: Box<AuthoredExpression> },
    LogicalAnd { left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    LogicalOr { left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    LogicalNot { operand: Box<AuthoredExpression> },
    Compare {
        operator: Comparison,
        left: Box<AuthoredExpression>,
        right: Box<AuthoredExpression>,
    },
    /// An authored value-position `if` outside the function tail: both
    /// branches carry their statements and their value. Normalization hoists
    /// it into an if statement whose branches end with the same temporary
    /// binding, and the expression becomes a reference to that temporary.
    ValueIf {
        ty: BodyType,
        condition: Box<AuthoredExpression>,
        then_statements: Vec<AuthoredStatement>,
        then_value: Box<AuthoredExpression>,
        else_statements: Vec<AuthoredStatement>,
        else_value: Box<AuthoredExpression>,
    },
    /// An authored value-position `match`: every arm carries its statements
    /// and its value, and normalization lowers it into a statement match
    /// whose arms end with the same temporary binding.
    ValueMatch { ty: BodyType, scrutinee: Box<AuthoredExpression>, arms: Vec<AuthoredValueArm> },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoredStatement {
    Let { name: String, ty: BodyType, initializer: AuthoredExpression },
    Block(Vec<AuthoredStatement>),
    If {
        condition: AuthoredExpression,
        then_branch: Vec<AuthoredStatement>,
        else_branch: Vec<AuthoredStatement>,
    },
    Return(AuthoredExpression),
    Fail(ScalarError),
    Discard(AuthoredExpression),
    /// An authored statement match: the arm patterns still carry source
    /// names; normalization assigns their identifiers in deterministic
    /// traversal order. An arm's optional guard is authored in the arm's
    /// pattern scope and lowers into the nested guard `if` with a
    /// fallthrough to the remaining arms.
    Match {
        scrutinee: AuthoredExpression,
        arms: Vec<AuthoredMatchArm>,
    },
    /// An authored let-else: `let <pattern> = <scrutinee> else { ... };`.
    /// Normalization lowers it into a statement match whose first arm binds
    /// the pattern's binding into the join temporary and whose catch-all
    /// arm runs the else statements and must exit. `binding` is the type of
    /// that binding when the pattern declares one.
    LetElse {
        scrutinee: AuthoredExpression,
        pattern: AuthoredPattern,
        binding: Option<BodyType>,
        else_statements: Vec<AuthoredStatement>,
    },
    /// An authored counted `while`: normalization derives the termination
    /// measure structurally from the condition and the body. A value
    /// position form in the condition fails closed here — the temporary
    /// scheme hoists before the loop, which would evaluate the hoisted form
    /// once instead of on every iteration.
    While {
        condition: AuthoredExpression,
        body: Vec<AuthoredStatement>,
    },
    /// An authored assignment. A compound form (`+=` and siblings) desugars
    /// into the plain assignment whose value is the checked arithmetic of
    /// the place read and the assigned value — exactly `i = i + 1` — which
    /// is only admitted when every place operand is a plain value read, so
    /// the desugared re-evaluation of the place is unobservable. `i = 1 + i`
    /// is a different identity from `i = i + 1`.
    Assign {
        place: AuthoredPlace,
        compound: Option<CheckedArithmetic>,
        value: AuthoredExpression,
    },
    /// Unlabeled exit of the nearest enclosing loop.
    Break,
    /// Unlabeled next iteration of the nearest enclosing loop.
    Continue,
    /// An authored `for` traversal: the iterator still carries source names
    /// and the pattern is a binding name or a wildcard. Normalization
    /// numbers the pattern binding in traversal order and keeps it visible
    /// to the body only. A value-position form in the iterator hoists its
    /// statement before the loop — the iterator is computed exactly once, so
    /// the hoist preserves the evaluation order, unlike a loop condition.
    For {
        iterator: AuthoredExpression,
        pattern: AuthoredPattern,
        body: Vec<AuthoredStatement>,
    },
    /// An authored unconditional `loop`: the body carries no condition, so
    /// the value-form hoist inside the body stays per-iteration exactly like
    /// every other statement hoist, and no loop-condition rule applies.
    Loop {
        body: Vec<AuthoredStatement>,
    },
}

/// The authored assignment target: a binding name or one element of a
/// sequence or array binding. Nested element places fail closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoredPlace {
    Local(String),
    Element { base: Box<AuthoredExpression>, index: Box<AuthoredExpression> },
}

/// The authored form of one match arm pattern: constructor nesting with
/// source-level binding names, mirroring [`Pattern`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoredPattern {
    Binding(String),
    Wildcard,
    ByteRanges(Vec<ByteRange>),
    Some(Box<AuthoredPattern>),
    None,
    Ok(Box<AuthoredPattern>),
    Err(Box<AuthoredPattern>),
}

/// The authored form of one match arm: the pattern, its optional guard and
/// the statement list it runs when the pattern matches. A false guard falls
/// through to the next arm, exactly like rustc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredMatchArm {
    pub pattern: AuthoredPattern,
    pub guard: Option<AuthoredExpression>,
    pub statements: Vec<AuthoredStatement>,
}

/// The authored form of one arm of a value-position match: the pattern, its
/// optional guard, the arm statements and the value the arm produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredValueArm {
    pub pattern: AuthoredPattern,
    pub guard: Option<AuthoredExpression>,
    pub statements: Vec<AuthoredStatement>,
    pub value: AuthoredExpression,
}

/// The authored form of one closure capture: the outer binding's source
/// name and the resolved ownership role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredCapture {
    pub name: String,
    pub mode: CaptureMode,
}

/// The authored form of one typed closure parameter slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredClosureParameter {
    pub name: String,
    pub ty: BodyType,
}

/// The authored form of one initialized record member. The name and type are
/// already resolved from the exact record revision; only the initializer is
/// still authored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredRecordField {
    pub name: String,
    pub ty: BodyType,
    pub value: AuthoredExpression,
}

/// Compiler-introduced temporary bindings — the join points of value-position
/// control flow — take their identifiers from the upper half of the `u32`
/// identifier space. The two half-spaces are disjoint by construction: a
/// user binding never reaches the base (allocation stops with an error) and
/// a temporary never starts below it, so one `binding` reference always
/// resolves in exactly one space and a temporary can never merge with a
/// user binding.
pub(crate) const TEMPORARY_ID_BASE: u32 = 1 << 31;

/// The identifier allocation state of one normalization or validation pass.
/// User bindings (parameters, locals, pattern and closure bindings) are
/// numbered from zero in traversal order; temporaries have their own counter
/// in the reserved upper half, numbered at their join statement in the same
/// traversal order.
#[derive(Debug, Default, PartialEq, Eq)]
struct BindingIds {
    cold_locals: BTreeSet<u32>,
    user: u32,
    temporary: u32,
    comparison_strides: bool,
    checked_capacity_pair: bool,
    // Validation only. IDs are never reused. A vector read also needs
    // the binding to be active and typed as an owned byte vector.
    cloned_vectors: BTreeSet<u32>,
    direct_vectors: BTreeSet<u32>,
    rendered_vectors: BTreeSet<u32>,
    signed_read_results: BTreeSet<u32>,
    checked_opcode_narrowing: Option<u32>,
    guard_arrays: BTreeSet<u32>,
    guard_inputs: BTreeSet<u32>,
    exclusive_guard_arrays: BTreeSet<u32>,
    viewed_guard_arrays: BTreeSet<u32>,
    rebound_sequences: BTreeSet<u32>,
    checked_source_rewrite: bool,
    checked_authenticated_rewrite: bool,
    checked_link_join: bool,
    checked_link_validator: bool,
    checked_call_projector: bool,
    checked_owned_update: bool,
    checked_fallible_copy: bool,
}

impl BindingIds {
    fn original_vector(&self, id: &u32) -> bool {
        self.cloned_vectors.contains(id) || self.direct_vectors.contains(id)
    }
}

fn next_id(next: &mut BindingIds) -> Result<u32> {
    if next.user >= TEMPORARY_ID_BASE {
        return Err(invalid("too many AST bindings"));
    }
    let id = next.user;
    next.user += 1;
    Ok(id)
}

/// The next temporary identifier. The traversal order of normalization and
/// of validation is the same, so both passes number a join temporary
/// identically and admission can replay the sequence exactly.
fn next_temporary_id(next: &mut BindingIds) -> Result<u32> {
    let index = next.temporary;
    let id = TEMPORARY_ID_BASE
        .checked_add(index)
        .ok_or_else(|| invalid("too many AST temporaries"))?;
    next.temporary = index + 1;
    Ok(id)
}

fn normalize_expr(
    expr: &AuthoredExpression,
    scopes: &mut Vec<BTreeMap<String, u32>>,
    next: &mut BindingIds,
    hoisted: &mut Vec<Statement>,
) -> Result<Expression> {
    Ok(match expr {
        AuthoredExpression::Bool(value) => Expression::Bool { value: *value },
        AuthoredExpression::I64(value) => Expression::I64 { value: *value },
        AuthoredExpression::Integer { ty, value } => Expression::Integer { ty: *ty, value: value.clone() },
        AuthoredExpression::FloatLiteral { ty, value } => Expression::FloatLiteral {
            ty: *ty,
            bits: encode_literal(*ty, value)?,
        },
        AuthoredExpression::Name(name) => Expression::Binding {
            id: scopes.iter().rev().find_map(|scope| scope.get(name)).copied()
                .ok_or_else(|| invalid("unresolved lexical binding"))?,
        },
        AuthoredExpression::ByteString(bytes) => Expression::ByteString {
            length: bytes.len() as u64,
            bytes: bytes.clone(),
        },
        AuthoredExpression::PackageCall { reference, signature, arguments } => Expression::PackageCall {
            reference: reference.clone(),
            signature: signature.clone(),
            arguments: arguments.iter().map(|arg| normalize_expr(arg, scopes, next, hoisted)).collect::<Result<Vec<_>>>()?,
        },
        AuthoredExpression::DirectCall { reference, signature, arguments } => Expression::DirectCall {
            reference: reference.clone(),
            signature: signature.clone(),
            arguments: arguments.iter().map(|arg| normalize_expr(arg, scopes, next, hoisted)).collect::<Result<Vec<_>>>()?,
        },
        AuthoredExpression::LayoutQuery { reference } => Expression::LayoutQuery { reference: reference.clone() },
        AuthoredExpression::RecordLiteral { type_hash, fields } => Expression::RecordLiteral {
            type_hash: type_hash.clone(),
            fields: fields.iter().map(|field| {
                Ok(RecordField {
                    name: field.name.clone(),
                    ty: field.ty.clone(),
                    value: normalize_expr(&field.value, scopes, next, hoisted)?,
                })
            }).collect::<Result<Vec<_>>>()?,
        },
        AuthoredExpression::FieldAccess { base, field, ty } => Expression::FieldAccess {
            base: Box::new(normalize_expr(base, scopes, next, hoisted)?),
            field: field.clone(),
            ty: ty.clone(),
        },
        AuthoredExpression::MethodCall { receiver, receiver_mode, reference, signature, arguments } => {
            Expression::MethodCall {
                receiver: Box::new(normalize_expr(receiver, scopes, next, hoisted)?),
                receiver_mode: *receiver_mode,
                reference: reference.clone(),
                signature: signature.clone(),
                arguments: arguments.iter().map(|arg| normalize_expr(arg, scopes, next, hoisted)).collect::<Result<Vec<_>>>()?,
            }
        }
        AuthoredExpression::IntegerConversion { source, target, mode, operand } => Expression::IntegerConversion {
            source: *source, target: *target, mode: *mode,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::CheckedArithmetic { operator, left, right } => Expression::CheckedArithmetic {
            operator: *operator,
            left: Box::new(normalize_expr(left, scopes, next, hoisted)?),
            right: Box::new(normalize_expr(right, scopes, next, hoisted)?),
        },
        AuthoredExpression::FloatArithmetic { operator, left, right } => Expression::FloatArithmetic {
            operator: *operator,
            left: Box::new(normalize_expr(left, scopes, next, hoisted)?),
            right: Box::new(normalize_expr(right, scopes, next, hoisted)?),
        },
        AuthoredExpression::FloatNegate { operand } => Expression::FloatNegate {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::FloatCompare { operator, left, right } => Expression::FloatCompare {
            operator: *operator,
            left: Box::new(normalize_expr(left, scopes, next, hoisted)?),
            right: Box::new(normalize_expr(right, scopes, next, hoisted)?),
        },
        AuthoredExpression::GuardedFloat { operation, operand } => Expression::GuardedFloat {
            operation: *operation,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::FloatCast { source, target, operand } => Expression::FloatCast {
            source: *source,
            target: *target,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::FloatToBits { ty, operand } => Expression::FloatToBits {
            ty: *ty,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::FloatFromBits { ty, operand } => Expression::FloatFromBits {
            ty: *ty,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::F80FromWords { sign_exponent, significand } => Expression::F80FromWords {
            sign_exponent: Box::new(normalize_expr(sign_exponent, scopes, next, hoisted)?),
            significand: Box::new(normalize_expr(significand, scopes, next, hoisted)?),
        },
        AuthoredExpression::F80SignExponent { operand } => Expression::F80SignExponent {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::F80Significand { operand } => Expression::F80Significand {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::WordCast { source, target, operand } => Expression::WordCast {
            source: *source,
            target: *target,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::U128 { value } => Expression::U128 { value: value.clone() },
        AuthoredExpression::F80FromInteger { ty, operand } => Expression::F80FromInteger {
            ty: *ty,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::F80ToInteger { ty, mode, operand } => Expression::F80ToInteger {
            ty: *ty,
            mode: *mode,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::SomeInteger { payload, operand } => Expression::SomeInteger {
            payload: *payload,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::OptionNone { payload } => Expression::OptionNone { payload: *payload },
        AuthoredExpression::Some { operand } => Expression::Some {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::None { payload } => Expression::None { payload: payload.clone() },
        AuthoredExpression::Ok { operand } => Expression::Ok {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::Err { operand } => Expression::Err {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::Try { operand } => Expression::Try {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::Await { operand } => Expression::Await {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::CallbackCall { parameter, arguments } => {
            if parameter.is_empty() {
                return Err(invalid("empty callback parameter name"));
            }
            Expression::CallbackCall {
                parameter: scopes.iter().rev().find_map(|scope| scope.get(parameter)).copied()
                    .ok_or_else(|| invalid("unresolved callback parameter"))?,
                arguments: arguments.iter().map(|arg| normalize_expr(arg, scopes, next, hoisted)).collect::<Result<Vec<_>>>()?,
            }
        }
        AuthoredExpression::Closure { captures, parameters, result, statements } => {
            // Captures resolve against the enclosing scopes before the
            // closure's own bindings exist; parameter identifiers are
            // assigned in order, and the closure's statements normalize in
            // their own scope layered over the enclosing one, so captured
            // references keep their outer identifiers.
            let mut resolved_captures = Vec::with_capacity(captures.len());
            let mut scope = BTreeMap::new();
            for capture in captures {
                if capture.name.is_empty() {
                    return Err(invalid("empty closure capture name"));
                }
                let id = scopes.iter().rev().find_map(|scope| scope.get(&capture.name)).copied()
                    .ok_or_else(|| invalid(format!("unresolved closure capture {}", capture.name)))?;
                if scope.insert(capture.name.clone(), id).is_some() {
                    return Err(invalid(format!("duplicate closure capture {}", capture.name)));
                }
                resolved_captures.push(Capture { id, mode: capture.mode });
            }
            let mut resolved_parameters = Vec::with_capacity(parameters.len());
            for parameter in parameters {
                if parameter.name.is_empty() || scope.insert(parameter.name.clone(), next_id(next)?).is_some() {
                    return Err(invalid("empty or duplicate closure parameter name"));
                }
                resolved_parameters.push(ClosureParameter { id: *scope.get(&parameter.name).unwrap(), ty: parameter.ty.clone() });
            }
            // Loops fail closed inside closures before any measure
            // derivation runs, so the diagnostic names the rule and not an
            // incidental uncounted shape.
            if authored_statements_contain_loops(statements) {
                return Err(invalid("loops are not admitted inside closures"));
            }
            scopes.push(scope);
            let statements = normalize_block(statements, scopes, next)?;
            scopes.pop();
            Expression::Closure {
                captures: resolved_captures,
                parameters: resolved_parameters,
                result: result.clone(),
                statements,
            }
        }
        AuthoredExpression::FloatDirectCall { reference, signature, arguments } => Expression::FloatDirectCall {
            reference: reference.clone(),
            signature: signature.clone(),
            arguments: arguments.iter().map(|arg| normalize_expr(arg, scopes, next, hoisted)).collect::<Result<Vec<_>>>()?,
        },
        AuthoredExpression::PrimitiveCall { reference, operand, result } => {
            check_primitive_reference(reference)?;
            let operand = match operand {
                Some(operand) => Some(Box::new(normalize_expr(operand, scopes, next, hoisted)?)),
                None => None,
            };
            Expression::PrimitiveCall {
                reference: reference.clone(), operand, arguments: Vec::new(), result: result.clone(),
            }
        }
        AuthoredExpression::WordShift { left_shift, operand, count } => Expression::WordShift {
            left_shift: *left_shift,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
            count: *count,
        },
        AuthoredExpression::DynamicWordShift { left_shift, operand, count } => Expression::DynamicWordShift {
            left_shift: *left_shift,
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
            count: Box::new(normalize_expr(count, scopes, next, hoisted)?),
        },
        AuthoredExpression::BitwiseAnd { left, right } => Expression::BitwiseAnd {
            left: Box::new(normalize_expr(left, scopes, next, hoisted)?),
            right: Box::new(normalize_expr(right, scopes, next, hoisted)?),
        },
        AuthoredExpression::BitwiseOr { left, right } => Expression::BitwiseOr {
            left: Box::new(normalize_expr(left, scopes, next, hoisted)?),
            right: Box::new(normalize_expr(right, scopes, next, hoisted)?),
        },
        AuthoredExpression::BitwiseXor { left, right } => Expression::BitwiseXor {
            left: Box::new(normalize_expr(left, scopes, next, hoisted)?),
            right: Box::new(normalize_expr(right, scopes, next, hoisted)?),
        },
        AuthoredExpression::LogicalAnd { left, right } => Expression::LogicalAnd {
            left: Box::new(normalize_expr(left, scopes, next, hoisted)?),
            right: Box::new(normalize_expr(right, scopes, next, hoisted)?),
        },
        AuthoredExpression::LogicalOr { left, right } => Expression::LogicalOr {
            left: Box::new(normalize_expr(left, scopes, next, hoisted)?),
            right: Box::new(normalize_expr(right, scopes, next, hoisted)?),
        },
        AuthoredExpression::BitwiseNot { operand } => Expression::BitwiseNot {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::LogicalNot { operand } => Expression::LogicalNot {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::Compare { operator, left, right } => Expression::Compare {
            operator: *operator,
            left: Box::new(normalize_expr(left, scopes, next, hoisted)?),
            right: Box::new(normalize_expr(right, scopes, next, hoisted)?),
        },
        AuthoredExpression::SliceLen { operand } => Expression::SliceLen {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::Index { base, index } => Expression::Index {
            base: Box::new(normalize_expr(base, scopes, next, hoisted)?),
            index: Box::new(normalize_expr(index, scopes, next, hoisted)?),
        },
        AuthoredExpression::ArrayLiteral { elements } => Expression::ArrayLiteral {
            length: elements.len() as u64,
            elements: elements.iter()
                .map(|element| normalize_expr(element, scopes, next, hoisted))
                .collect::<Result<Vec<_>>>()?,
        },
        AuthoredExpression::RangeSlice { base, start, end } => {
            // The bounds are admitted expressions without value-position
            // forms (the increment-2 bound rule): a value form would hoist
            // its statement past the slice's own position without a once
            // guarantee the scheme cannot state here. The base normalizes
            // normally.
            if check_value_forms_expr(start)? {
                return Err(invalid("a range bound cannot contain a value-position if or match"));
            }
            if let Some(end) = end {
                if check_value_forms_expr(end)? {
                    return Err(invalid("a range bound cannot contain a value-position if or match"));
                }
            }
            Expression::RangeSlice {
                base: Box::new(normalize_expr(base, scopes, next, hoisted)?),
                start: Box::new(normalize_expr(start, scopes, next, hoisted)?),
                end: end.iter().map(|end| normalize_expr(end, scopes, next, hoisted).map(Box::new))
                    .collect::<Result<Vec<_>>>()?.into_iter().next(),
            }
        }
        AuthoredExpression::Values { capacity } => Expression::Values {
            capacity: Box::new(normalize_expr(capacity, scopes, next, hoisted)?),
        },
        AuthoredExpression::TryValues { capacity } => Expression::TryValues {
            capacity: Box::new(normalize_expr(capacity, scopes, next, hoisted)?),
        },
        AuthoredExpression::Push { owner, value } => Expression::Push {
            owner: Box::new(normalize_expr(owner, scopes, next, hoisted)?),
            value: Box::new(normalize_expr(value, scopes, next, hoisted)?),
        },
        AuthoredExpression::Pop { owner } => Expression::Pop {
            owner: Box::new(normalize_expr(owner, scopes, next, hoisted)?),
        },
        AuthoredExpression::Len { owner } => Expression::Len {
            owner: Box::new(normalize_expr(owner, scopes, next, hoisted)?),
        },
        AuthoredExpression::Capacity { owner } => Expression::Capacity {
            owner: Box::new(normalize_expr(owner, scopes, next, hoisted)?),
        },
        AuthoredExpression::IntoValues { owner } => Expression::IntoValues {
            owner: Box::new(normalize_expr(owner, scopes, next, hoisted)?),
        },
        AuthoredExpression::InterfaceCall { reference, signature, arguments, argument_roles } => {
            Expression::InterfaceCall {
                reference: reference.clone(),
                signature: signature.clone(),
                arguments: arguments.iter()
                    .map(|argument| normalize_expr(argument, scopes, next, hoisted))
                    .collect::<Result<Vec<_>>>()?,
                argument_roles: argument_roles.clone(),
            }
        }
        AuthoredExpression::FromFn { pull } => {
            // The pull must be the zero-argument closure the dialect's
            // from_fn spelling takes; its captures resolve against the
            // enclosing scopes and its statements normalize in their own
            // scope. The element check happens against the binding context
            // at admission; nested from_fn constructors fail closed there.
            let pull = normalize_expr(pull, scopes, next, hoisted)?;
            let Expression::Closure { parameters, .. } = &pull else {
                return Err(invalid("the from_fn pull must be a closure"));
            };
            if !parameters.is_empty() {
                return Err(invalid("the from_fn pull must be a zero-argument closure"));
            }
            Expression::FromFn { pull: Box::new(pull) }
        }
        AuthoredExpression::IntoIter { operand } => Expression::IntoIter {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::SimdLoad { ty, operand } => Expression::SimdLoad {
            ty: ty.clone(),
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::SimdAddSat { ty, left, right } => Expression::SimdAddSat {
            ty: ty.clone(),
            left: Box::new(normalize_expr(left, scopes, next, hoisted)?),
            right: Box::new(normalize_expr(right, scopes, next, hoisted)?),
        },
        AuthoredExpression::SimdStore { ty, destination, value } => Expression::SimdStore {
            ty: ty.clone(),
            destination: Box::new(normalize_expr(destination, scopes, next, hoisted)?),
            value: Box::new(normalize_expr(value, scopes, next, hoisted)?),
        },
        AuthoredExpression::VectorFromArray { operand } => Expression::VectorFromArray {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::VectorToArray { operand } => Expression::VectorToArray {
            operand: Box::new(normalize_expr(operand, scopes, next, hoisted)?),
        },
        AuthoredExpression::CpuSupports { feature } => Expression::CpuSupports {
            feature: feature.clone(),
        },
        AuthoredExpression::AsmXmmU64 { template, dst, src } => Expression::AsmXmmU64 {
            template: template.clone(),
            dst: Box::new(normalize_expr(dst, scopes, next, hoisted)?),
            src: Box::new(normalize_expr(src, scopes, next, hoisted)?),
        },
        AuthoredExpression::AsmXmmV128 { template, dst, src } => Expression::AsmXmmV128 {
            template: template.clone(),
            dst: Box::new(normalize_expr(dst, scopes, next, hoisted)?),
            src: Box::new(normalize_expr(src, scopes, next, hoisted)?),
        },
        AuthoredExpression::AsmRegU32 { template, dst, src } => Expression::AsmRegU32 {
            template: template.clone(),
            dst: Box::new(normalize_expr(dst, scopes, next, hoisted)?),
            src: Box::new(normalize_expr(src, scopes, next, hoisted)?),
        },
        AuthoredExpression::ValueIf { ty, condition, then_statements, then_value, else_statements, else_value } => {
            // The condition is evaluated first, so value forms inside it
            // hoist before this if. The temporary is numbered at its join
            // statement, before the branch interiors, and each branch ends
            // by binding it; the expression itself reads the temporary.
            let condition = normalize_expr(condition, scopes, next, hoisted)?;
            let id = next_temporary_id(next)?;
            let then_branch = normalize_value_branch(then_statements, then_value, scopes, next, id, ty)?;
            let else_branch = normalize_value_branch(else_statements, else_value, scopes, next, id, ty)?;
            hoisted.push(Statement::If { condition, then_branch, else_branch });
            Expression::Binding { id }
        }
        AuthoredExpression::ValueMatch { ty, scrutinee, arms } => {
            // The scrutinee normalizes first; pattern bindings then take
            // their user identifiers in arm order exactly like a statement
            // match, the temporary is numbered at the match, and every arm
            // ends by binding it. A guarded match numbers its scrutinee
            // temporary right after the join temporary.
            let scrutinee = normalize_expr(scrutinee, scopes, next, hoisted)?;
            let id = next_temporary_id(next)?;
            let temporary = match_temporary(arms.iter().any(|arm| arm.guard.is_some()), next)?;
            let mut normalized = Vec::with_capacity(arms.len());
            for arm in arms {
                let (pattern, bindings) = normalize_pattern(&arm.pattern, next)?;
                scopes.push(BTreeMap::new());
                let scope = scopes.last_mut().unwrap();
                for (name, binding) in &bindings {
                    if scope.insert(name.clone(), *binding).is_some() {
                        return Err(invalid("duplicate pattern binding name"));
                    }
                }
                let guard = normalize_guard(&arm.guard, scopes, next)?;
                let mut statements = Vec::new();
                for item in &arm.statements {
                    normalize_statement(item, scopes, next, &mut statements)?;
                }
                let rejecting_stride_arm = temporary.is_none()
                    && *ty == BodyType::Scalar(ScalarType::Usize)
                    && stride_outcome::comparison_call(&scrutinee)
                    && matches!(&pattern, Pattern::Err { payload } if **payload == Pattern::Wildcard)
                    && stride_outcome::false_return(&statements)
                    && matches!(&arm.value, AuthoredExpression::Bool(false));
                if !rejecting_stride_arm {
                    let initializer = normalize_expr(&arm.value, scopes, next, &mut statements)?;
                    statements.push(Statement::TempLet { id, ty: ty.clone(), initializer });
                }
                scopes.pop();
                normalized.push((pattern, guard, statements));
            }
            hoisted.push(Statement::Match {
                scrutinee,
                arms: lower_match_arms(normalized, temporary),
                temporary,
            });
            Expression::Binding { id }
        }
    })
}

/// The scrutinee temporary of one authored match: numbered at the match,
/// before the arms, when at least one arm carries a guard, and absent for
/// a match without guards so its encoding stays historical.
fn match_temporary(guarded: bool, next: &mut BindingIds) -> Result<Option<u32>> {
    if guarded {
        Ok(Some(next_temporary_id(next)?))
    } else {
        Ok(None)
    }
}

/// Normalize one arm guard inside the arm's pattern scope. The guard
/// evaluates before the arm statements, so it normalizes before them; a
/// value form inside it would hoist a statement in front of the guard `if`
/// and is rejected up front by [`check_value_forms`].
fn normalize_guard(
    guard: &Option<AuthoredExpression>,
    scopes: &mut Vec<BTreeMap<String, u32>>,
    next: &mut BindingIds,
) -> Result<Option<Expression>> {
    let Some(guard) = guard else { return Ok(None) };
    let mut hoisted = Vec::new();
    let guard = normalize_expr(guard, scopes, next, &mut hoisted)?;
    if !hoisted.is_empty() {
        return Err(invalid("a match guard cannot contain a value-position if or match"));
    }
    Ok(Some(guard))
}

/// Assemble the lowered arms of one authored match from its normalized arms
/// — pattern, guard and statements in authored order. Without guards every
/// arm stays plain. With guards each guarded arm becomes the guard `if` in
/// its pattern scope: the then branch is the arm body and the else branch
/// is the fallthrough match on the scrutinee temporary repeating the
/// lowered remaining arms verbatim, so a false guard dispatches the next
/// arms exactly like rustc. The arms are assembled back to front because
/// each guarded arm copies the lowering of all arms after it; the list is
/// kept in authored order so that a copy is the verbatim remaining suffix.
fn lower_match_arms(
    normalized: Vec<(Pattern, Option<Expression>, Vec<Statement>)>,
    temporary: Option<u32>,
) -> Vec<MatchArm> {
    let Some(temporary) = temporary else {
        return normalized.into_iter()
            .map(|(pattern, _, statements)| MatchArm { pattern, statements })
            .collect();
    };
    let mut lowered: Vec<MatchArm> = Vec::with_capacity(normalized.len());
    for (pattern, guard, statements) in normalized.into_iter().rev() {
        let arm = match guard {
            None => MatchArm { pattern, statements },
            Some(condition) => MatchArm {
                pattern,
                statements: vec![Statement::If {
                    condition,
                    then_branch: statements,
                    else_branch: vec![Statement::Match {
                        scrutinee: Expression::Binding { id: temporary },
                        arms: lowered.clone(),
                        temporary: None,
                    }],
                }],
            },
        };
        lowered.insert(0, arm);
    }
    lowered
}

/// Normalize the statements of one block into a fresh scope, like a block.
fn normalize_block(
    input: &[AuthoredStatement],
    scopes: &mut Vec<BTreeMap<String, u32>>,
    next: &mut BindingIds,
) -> Result<Vec<Statement>> {
    scopes.push(BTreeMap::new());
    let mut statements = Vec::new();
    for item in input {
        normalize_statement(item, scopes, next, &mut statements)?;
    }
    scopes.pop();
    Ok(statements)
}

/// Normalize one statement into the list of its block. A value-position if
/// or match inside the statement's expressions hoists its own statement into
/// the same list right before this statement — the hoisting that keeps the
/// authored tree purely structural — and the statement then reads the
/// temporary. The hoisting order rule is checked once up front by
/// [`check_value_forms`], so appending in traversal order preserves the
/// evaluation order.
fn normalize_statement(
    item: &AuthoredStatement,
    scopes: &mut Vec<BTreeMap<String, u32>>,
    next: &mut BindingIds,
    statements: &mut Vec<Statement>,
) -> Result<()> {
    let mut hoisted = Vec::new();
    let statement = match item {
        AuthoredStatement::Let { name, ty, initializer } => {
            if name.is_empty() { return Err(invalid("empty local name")); }
            let initializer = normalize_expr(initializer, scopes, next, &mut hoisted)?;
            let id = next_id(next)?;
            scopes.last_mut().unwrap().insert(name.clone(), id);
            Statement::Let { id, ty: ty.clone(), initializer }
        }
        AuthoredStatement::Block(items) => Statement::Block { statements: normalize_block(items, scopes, next)? },
        AuthoredStatement::If { condition, then_branch, else_branch } => Statement::If {
            condition: normalize_expr(condition, scopes, next, &mut hoisted)?,
            then_branch: normalize_block(then_branch, scopes, next)?,
            else_branch: normalize_block(else_branch, scopes, next)?,
        },
        AuthoredStatement::Return(value) => Statement::Return { value: normalize_expr(value, scopes, next, &mut hoisted)? },
        AuthoredStatement::Fail(error) => Statement::Fail { error: *error },
        AuthoredStatement::Discard(value) => Statement::Discard { value: normalize_expr(value, scopes, next, &mut hoisted)? },
        AuthoredStatement::Match { scrutinee, arms } => {
            // The scrutinee normalizes first; pattern bindings then take
            // their identifiers in arm order, nesting outside-in, and
            // each arm's statements normalize in their own scope, like a
            // block. Renaming a pattern binding never changes identity.
            // A guard normalizes in the arm's pattern scope before the arm
            // statements; a match with guards numbers its scrutinee
            // temporary at the match, before the arms.
            let scrutinee = normalize_expr(scrutinee, scopes, next, &mut hoisted)?;
            let temporary = match_temporary(arms.iter().any(|arm| arm.guard.is_some()), next)?;
            let mut normalized = Vec::with_capacity(arms.len());
            for arm in arms {
                let (pattern, bindings) = normalize_pattern(&arm.pattern, next)?;
                scopes.push(BTreeMap::new());
                let scope = scopes.last_mut().unwrap();
                for (name, id) in &bindings {
                    if scope.insert(name.clone(), *id).is_some() {
                        return Err(invalid("duplicate pattern binding name"));
                    }
                }
                let guard = normalize_guard(&arm.guard, scopes, next)?;
                let statements = normalize_block(&arm.statements, scopes, next)?;
                scopes.pop();
                normalized.push((pattern, guard, statements));
            }
            Statement::Match { scrutinee, arms: lower_match_arms(normalized, temporary), temporary }
        }
        AuthoredStatement::LetElse { scrutinee, pattern, binding, else_statements } => {
            // A let-else is the match of its pattern against the
            // scrutinee: the matching arm binds the pattern's binding into
            // the join temporary — the cross-branch scope that keeps it
            // alive after the statement — and the catch-all arm runs the
            // else statements, which must exit on every path. The pattern
            // is refutable: a catch-all pattern would leave the else branch
            // unreachable.
            if matches!(pattern, AuthoredPattern::Wildcard | AuthoredPattern::Binding(_)) {
                return Err(invalid("let-else requires a refutable constructor pattern"));
            }
            let scrutinee = normalize_expr(scrutinee, scopes, next, &mut hoisted)?;
            let (pattern, bindings) = normalize_pattern(pattern, next)?;
            if binding.is_some() != (bindings.len() == 1) {
                return Err(invalid("let-else binding type does not match its pattern"));
            }
            let temporary = match binding {
                Some(_) => Some(next_temporary_id(next)?),
                None => None,
            };
            // The else statements normalize before the binding exists: like
            // in rustc, the pattern binding is not in scope in the else
            // branch.
            scopes.push(BTreeMap::new());
            let mut otherwise = Vec::new();
            for item in else_statements {
                normalize_statement(item, scopes, next, &mut otherwise)?;
            }
            scopes.pop();
            if !exits_unconditionally(&otherwise) {
                return Err(invalid("let-else requires an else branch that exits on every path"));
            }
            let matched = match (temporary, bindings.first()) {
                (Some(id), Some((name, value))) => {
                    // The binding stays visible after the statement through
                    // the join temporary that holds its value.
                    scopes.last_mut().unwrap().insert(name.clone(), id);
                    vec![Statement::TempLet {
                        id,
                        ty: binding.clone().unwrap(),
                        initializer: Expression::Binding { id: *value },
                    }]
                }
                _ => Vec::new(),
            };
            Statement::Match {
                scrutinee,
                arms: vec![
                    MatchArm { pattern, statements: matched },
                    MatchArm { pattern: Pattern::Wildcard, statements: otherwise },
                ],
                temporary: None,
            }
        }
        AuthoredStatement::While { condition, body } => {
            // A value form in the loop condition would hoist its statement
            // before the loop, evaluating the hoisted form once instead of
            // on every iteration; the temporary scheme cannot lift across a
            // loop header, so it fails closed here.
            if check_value_forms_expr(condition)? {
                return Err(invalid("a loop condition cannot contain a value-position if or match"));
            }
            let condition = normalize_expr(condition, scopes, next, &mut hoisted)?;
            let body = normalize_block(body, scopes, next)?;
            let measure = loop_measure(&condition, &body).or_else(|error| {
                next.comparison_strides.then(|| comparison_stride_measure(&condition, &body))
                    .flatten().ok_or(error)
            })?;
            Statement::While {
                measure,
                condition,
                body,
            }
        }
        AuthoredStatement::For { iterator, pattern, body } => {
            // The iterator is computed exactly once before the loop; a
            // value-position form inside it hoists before the For statement,
            // which preserves the once evaluation — unlike a loop condition,
            // where the hoist would move a per-iteration computation out.
            let iterator = normalize_expr(iterator, scopes, next, &mut hoisted)?;
            // The traversal is not a sum: the pattern binds the element or
            // discards it, and constructor patterns fail closed.
            let (pattern, binding) = match pattern {
                AuthoredPattern::Wildcard => (Pattern::Wildcard, None),
                AuthoredPattern::Binding(name) => {
                    if name.is_empty() { return Err(invalid("empty local name")); }
                    let id = next_id(next)?;
                    (Pattern::Binding { id }, Some((name.clone(), id)))
                }
                _ => return Err(invalid("a for pattern binds the element or discards it")),
            };
            // The element is local to the iteration. Never overwrite an
            // outer binding when the loop reuses its spelling.
            scopes.push(binding.into_iter().collect());
            let body = normalize_block(body, scopes, next)?;
            scopes.pop();
            Statement::For { iterator, pattern, body }
        }
        AuthoredStatement::Loop { body } => {
            // The unconditional loop carries no condition, so no hoist can
            // move a per-iteration computation out: every value form inside
            // the body hoists within the body and stays per-iteration. The
            // divergence rule is structural and applies at admission.
            let body = normalize_block(body, scopes, next)?;
            Statement::Loop { body }
        }
        AuthoredStatement::Assign { place, compound, value } => {
            let (place, read) = normalize_place(place, scopes, next, &mut hoisted, compound.is_some())?;
            let mut value = normalize_expr(value, scopes, next, &mut hoisted)?;
            if let Some(operator) = compound {
                // The compound form desugars into the place read followed by
                // the assigned value: `i += 1` is exactly `i = i + 1`. The
                // place operands must be plain reads so that the desugared
                // re-evaluation of the place is unobservable.
                value = Expression::CheckedArithmetic {
                    operator: *operator,
                    left: Box::new(read),
                    right: Box::new(value),
                };
            }
            Statement::Assign { place, value }
        }
        AuthoredStatement::Break => Statement::Break,
        AuthoredStatement::Continue => Statement::Continue,
    };
    statements.extend(hoisted);
    statements.push(statement);
    Ok(())
}

/// Normalize one authored assignment place. A local place must reference an
/// existing binding — assignment never creates one. An element place
/// normalizes its base and index in authored order; a compound assignment
/// additionally requires every place operand to be a plain value read, so
/// the desugared re-evaluation of the place is unobservable. Returns the
/// normalized place together with the expression that reads it.
fn normalize_place(
    place: &AuthoredPlace,
    scopes: &mut Vec<BTreeMap<String, u32>>,
    next: &mut BindingIds,
    hoisted: &mut Vec<Statement>,
    compound: bool,
) -> Result<(Place, Expression)> {
    match place {
        AuthoredPlace::Local(name) => {
            let id = scopes.iter().rev().find_map(|scope| scope.get(name)).copied()
                .ok_or_else(|| invalid("assignment to an undeclared binding"))?;
            Ok((Place::Local { id }, Expression::Binding { id }))
        }
        AuthoredPlace::Element { base, index } => {
            if compound && (!is_value_read(base) || !is_value_read(index)) {
                return Err(invalid(
                    "compound assignment requires a place whose operands are plain value reads",
                ));
            }
            let base = normalize_expr(base, scopes, next, hoisted)?;
            let index = normalize_expr(index, scopes, next, hoisted)?;
            let read = Expression::Index {
                base: Box::new(base.clone()),
                index: Box::new(index.clone()),
            };
            Ok((Place::Element { base: Box::new(base), index: Box::new(index) }, read))
        }
    }
}

/// Whether any authored statement in the tree is a loop, at any depth.
fn authored_statements_contain_loops(statements: &[AuthoredStatement]) -> bool {
    statements.iter().any(|statement| match statement {
        AuthoredStatement::While { .. } | AuthoredStatement::For { .. }
            | AuthoredStatement::Loop { .. } => true,
        AuthoredStatement::Block(items) => authored_statements_contain_loops(items),
        AuthoredStatement::If { then_branch, else_branch, .. } => {
            authored_statements_contain_loops(then_branch)
                || authored_statements_contain_loops(else_branch)
        }
        AuthoredStatement::Match { arms, .. } => arms.iter()
            .any(|arm| authored_statements_contain_loops(&arm.statements)),
        AuthoredStatement::LetElse { else_statements, .. } => {
            authored_statements_contain_loops(else_statements)
        }
        _ => false,
    })
}

/// Derive the termination measure of a counted `while` from its canonical
/// condition and body (owner decision, 2026-12-12): the counter is the local
/// incremented by exactly one `counter = counter + 1` assignment at the top
/// level of the body, the condition contains exactly one comparison of the
/// counter with the bound under an operator a growing counter eventually
/// falsifies, the counter is assigned nowhere else, and no binding the bound
/// references is assigned anywhere in the body. The separate midpoint
/// shape carries the two endpoints of a decreasing interval.
fn loop_measure(condition: &Expression, body: &[Statement]) -> Result<LoopMeasure> {
    if let Some(measure) = midpoint_interval(condition, body) {
        return Ok(measure);
    }
    // The increment candidates: every top-level `counter = counter + 1`
    // (either operand order; the type match is the expression typing's job).
    let mut candidates = BTreeSet::new();
    for statement in body {
        if let Statement::Assign { place: Place::Local { id }, value } = statement {
            if is_increment_by_one(value, *id) {
                candidates.insert(*id);
            }
        }
    }
    if candidates.is_empty() {
        return Err(invalid(
            "a counted while requires exactly one `counter = counter + 1` assignment at the top level of its body",
        ));
    }
    // The condition comparison: exactly one comparison of a candidate
    // counter with its bound, under an operator the growing counter
    // eventually falsifies.
    let mut comparisons = Vec::new();
    collect_counter_comparisons(condition, &candidates, &mut comparisons);
    let [(operator, counter, bound)] = comparisons.as_slice() else {
        return Err(invalid(
            "a counted while condition must contain exactly one comparison of its incremented counter with the bound",
        ));
    };
    if !matches!(operator, Comparison::Less | Comparison::LessOrEqual) {
        return Err(invalid(
            "a counted while condition must compare its counter with the bound under an operator the increment eventually falsifies",
        ));
    }
    // The counter is assigned exactly once in the whole body: the top-level
    // increment itself.
    if local_assign_count(body, *counter) != 1 {
        return Err(invalid(
            "a counted while counter must be assigned only by its top-level increment",
        ));
    }
    // The bound stays fixed: no binding it references is assigned anywhere
    // in the body, at the top level or nested.
    let mut bound_bindings = BTreeSet::new();
    collect_binding_references(&bound, &mut bound_bindings);
    let mut assigned = BTreeSet::new();
    collect_assigned_locals(body, &mut assigned);
    if bound_bindings.intersection(&assigned).next().is_some() {
        return Err(invalid(
            "a counted while bound must not be assigned in its body",
        ));
    }
    Ok(LoopMeasure { counter: *counter, bound: bound.clone(), direction: LoopDirection::IncrementToBound })
}

/// Check the archived positive-stride shape without changing the unit-step rule.
fn comparison_stride_measure(condition: &Expression, body: &[Statement]) -> Option<LoopMeasure> {
    let Expression::Compare { operator: Comparison::Less, left, right } = condition else { return None; };
    let (Expression::Binding { id: counter }, Expression::Binding { id: bound }) = (left.as_ref(), right.as_ref())
    else { return None; };
    if counter == bound || local_assign_count(body, *counter) != 1 || local_assign_count(body, *bound) != 0
        || loop_body_reaches(body, |statement| matches!(statement, Statement::Continue))
    {
        return None;
    }
    let advances = body.iter().any(|statement| {
        let Statement::Assign { place: Place::Local { id }, value: Expression::CheckedArithmetic {
            operator: CheckedArithmetic::Add, left, right,
        } } = statement else { return false; };
        id == counter && matches!(left.as_ref(), Expression::Binding { id } if id == counter)
            && matches!(right.as_ref(), Expression::Integer { ty: ScalarType::Usize, value }
                if value.parse::<u64>().is_ok_and(|stride| stride > 1))
    });
    advances.then(|| LoopMeasure {
        counter: *counter, bound: *right.clone(), direction: LoopDirection::ComparisonPositiveStride,
    })
}

fn midpoint_interval(condition: &Expression, body: &[Statement]) -> Option<LoopMeasure> {
    let Expression::Compare { operator: Comparison::Less, left, right } = condition else {
        return None;
    };
    let (Expression::Binding { id: low }, Expression::Binding { id: high }) =
        (left.as_ref(), right.as_ref())
    else {
        return None;
    };
    let [
        Statement::Let { id: midpoint, ty: BodyType::Scalar(ScalarType::Usize), initializer },
        prelude @ ..,
        Statement::If { then_branch: increase, else_branch, .. },
    ] = body
    else {
        return None;
    };
    let [Statement::If { then_branch: decrease, else_branch: found, .. }] = else_branch.as_slice()
    else {
        return None;
    };
    let binding = |id| Box::new(Expression::Binding { id });
    let integer = |value: &str| Box::new(Expression::Integer {
        ty: ScalarType::Usize,
        value: value.into(),
    });
    let arithmetic = |operator, left, right| {
        Box::new(Expression::CheckedArithmetic { operator, left, right })
    };
    let width = arithmetic(CheckedArithmetic::Subtract, binding(*high), binding(*low));
    let half = arithmetic(CheckedArithmetic::Divide, width, integer("2"));
    let middle = arithmetic(CheckedArithmetic::Add, binding(*low), half);
    let update = |id, value| Statement::Assign { place: Place::Local { id }, value };
    let advance = arithmetic(CheckedArithmetic::Add, binding(*midpoint), integer("1"));
    if low == high
        || initializer != middle.as_ref()
        || !prelude.iter().all(|item| matches!(item, Statement::Let { .. }))
        || increase.as_slice() != &[update(*low, *advance)]
        || decrease.as_slice() != &[update(*high, *binding(*midpoint))]
        || !matches!(found.last(), Some(Statement::Return { .. } | Statement::Fail { .. }))
        || loop_body_reaches(found, |item| matches!(item, Statement::Continue))
        || local_assign_count(body, *low) != 1
        || local_assign_count(body, *high) != 1
        || local_assign_count(body, *midpoint) != 0
    {
        return None;
    }
    // At low < high, low <= midpoint < high. Each continuing edge
    // therefore preserves endpoint order and strictly decreases high-low.
    Some(LoopMeasure {
        counter: *low,
        bound: right.as_ref().clone(),
        direction: LoopDirection::ShrinkMidpointInterval,
    })
}

/// Whether one expression is the increment-by-one form of the counter: the
/// checked addition of the counter binding and the literal one, in either
/// operand order.
fn is_increment_by_one(value: &Expression, counter: u32) -> bool {
    fn literal_one(expr: &Expression) -> bool {
        matches!(expr, Expression::Integer { value, .. } if value.as_str() == "1")
    }
    fn binding(expr: &Expression, counter: u32) -> bool {
        matches!(expr, Expression::Binding { id } if *id == counter)
    }
    match value {
        Expression::CheckedArithmetic {
            operator: CheckedArithmetic::Add,
            left, right,
        } => (binding(left, counter) && literal_one(right))
            || (literal_one(left) && binding(right, counter)),
        _ => false,
    }
}

/// Collect the comparisons of the condition that reference one of the
/// increment candidates, with the non-counter operand as the bound.
fn collect_counter_comparisons(
    expr: &Expression,
    candidates: &BTreeSet<u32>,
    comparisons: &mut Vec<(Comparison, u32, Expression)>,
) {
    match expr {
        Expression::Compare { operator, left, right } => {
            for (first, second) in [(left, right), (right, left)] {
                if let Expression::Binding { id } = first.as_ref() {
                    if candidates.contains(id) {
                        comparisons.push((*operator, *id, (**second).clone()));
                    }
                }
            }
        }
        Expression::LogicalAnd { left, right }
        | Expression::LogicalOr { left, right } => {
            collect_counter_comparisons(left, candidates, comparisons);
            collect_counter_comparisons(right, candidates, comparisons);
        }
        Expression::LogicalNot { operand } => {
            collect_counter_comparisons(operand, candidates, comparisons);
        }
        _ => {}
    }
}

/// Count the assignments to one local at any depth of the statement tree.
fn local_assign_count(statements: &[Statement], id: u32) -> usize {
    let mut count = 0;
    for statement in statements {
        match statement {
            Statement::Assign { place: Place::Local { id: assigned }, .. } if *assigned == id => {
                count += 1;
            }
            Statement::Block { statements } => count += local_assign_count(statements, id),
            Statement::If { then_branch, else_branch, .. } => {
                count += local_assign_count(then_branch, id)
                    + local_assign_count(else_branch, id);
            }
            Statement::Match { arms, .. } => {
                for arm in arms {
                    count += local_assign_count(&arm.statements, id);
                }
            }
            Statement::While { body, .. } | Statement::For { body, .. }
            | Statement::Loop { body } => count += local_assign_count(body, id),
            _ => {}
        }
    }
    count
}

/// Collect every local assigned at any depth of the statement tree.
fn collect_assigned_locals(statements: &[Statement], assigned: &mut BTreeSet<u32>) {
    for statement in statements {
        match statement {
            Statement::Assign { place: Place::Local { id }, .. } => {
                assigned.insert(*id);
            }
            Statement::Block { statements } => collect_assigned_locals(statements, assigned),
            Statement::If { then_branch, else_branch, .. } => {
                collect_assigned_locals(then_branch, assigned);
                collect_assigned_locals(else_branch, assigned);
            }
            Statement::Match { arms, .. } => {
                for arm in arms {
                    collect_assigned_locals(&arm.statements, assigned);
                }
            }
            Statement::While { body, .. } | Statement::For { body, .. }
            | Statement::Loop { body } => collect_assigned_locals(body, assigned),
            _ => {}
        }
    }
}

/// Collect every binding identifier one expression references. This is a
/// surface walk for the loop-bound rule, not a scope resolution.
fn collect_binding_references(expr: &Expression, bindings: &mut BTreeSet<u32>) {
    match expr {
        Expression::Binding { id } => {
            bindings.insert(*id);
        }
        Expression::SliceLen { operand } => collect_binding_references(operand, bindings),
        Expression::Index { base, index } => {
            collect_binding_references(base, bindings);
            collect_binding_references(index, bindings);
        }
        Expression::ArrayLiteral { elements, .. } => {
            for element in elements {
                collect_binding_references(element, bindings);
            }
        }
        Expression::CheckedArithmetic { left, right, .. }
        | Expression::Compare { left, right, .. } => {
            collect_binding_references(left, bindings);
            collect_binding_references(right, bindings);
        }
        // The loop-family operands carry bindings a while bound could
        // reference: the bound-assignment rule must see them.
        Expression::RangeSlice { base, start, end } => {
            collect_binding_references(base, bindings);
            collect_binding_references(start, bindings);
            if let Some(end) = end {
                collect_binding_references(end, bindings);
            }
        }
        Expression::Values { capacity } | Expression::TryValues { capacity } => {
            collect_binding_references(capacity, bindings);
        }
        Expression::Push { owner, value } => {
            collect_binding_references(owner, bindings);
            collect_binding_references(value, bindings);
        }
        Expression::Pop { owner }
        | Expression::Len { owner }
        | Expression::Capacity { owner }
        | Expression::IntoValues { owner } | Expression::IntoUtf8 { owner } => collect_binding_references(owner, bindings),
        Expression::InterfaceCall { arguments, .. } => {
            for argument in arguments {
                collect_binding_references(argument, bindings);
            }
        }
        _ => {}
    }
}

/// Whether a statement list exits unconditionally on every path without
/// binding a join temporary: its last statement returns, fails, is a break
/// or a continue, is a `loop` whose body carries no break belonging to it
/// (the rustc `!` divergence rule), or is a block, `if` or match whose every
/// branch exits. The exit rules are those of validate_block; the authored
/// lowering of a let-else uses them to require a diverging else branch.
fn exits_unconditionally(items: &[Statement]) -> bool {
    match items.last() {
        // A loop never exits unconditionally; break and continue leave the
        // enclosing block on every path.
        Some(Statement::Return { .. } | Statement::Fail { .. }
            | Statement::Break | Statement::Continue) => true,
        // An unconditional `loop` diverges exactly when no break belongs to
        // it: rustc gives that shape the never type, so the block never
        // completes.
        Some(Statement::Loop { body }) => !loop_body_reaches_break(body),
        Some(Statement::Block { statements }) => exits_unconditionally(statements),
        Some(Statement::If { then_branch, else_branch, .. }) => {
            exits_unconditionally(then_branch) && exits_unconditionally(else_branch)
        }
        Some(Statement::Match { arms, temporary, .. }) => {
            let mut exits = vec![false; arms.len()];
            for index in (0..arms.len()).rev() {
                exits[index] = match guarded_arm(&arms[index], *temporary) {
                    Some((_, then_branch, _)) => {
                        exits_unconditionally(then_branch) && exits[index + 1..].iter().all(|exits| *exits)
                    }
                    None => exits_unconditionally(&arms[index].statements),
                };
            }
            exits.into_iter().all(|exits| exits)
        }
        _ => false,
    }
}

/// Whether a `loop` body contains a `break` that binds to this loop, not to
/// a nested one: the structural divergence rule of the unconditional loop
/// (increment 3). A `break` belongs to the innermost enclosing loop, so the
/// scan skips every nested loop's interior — a `break` there binds to the
/// nested loop — and descends through blocks, `if` branches and match arms,
/// which absorb no break. Closures cannot contain an admitted loop, and a
/// `break` outside a loop fails closed, so no break can cross a closure
/// boundary either.
fn loop_body_reaches_break(statements: &[Statement]) -> bool {
    loop_body_reaches(statements, |statement| matches!(statement, Statement::Break))
}

fn loop_body_reaches(statements: &[Statement], is_control: fn(&Statement) -> bool) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::Block { statements } => loop_body_reaches(statements, is_control),
        Statement::If { then_branch, else_branch, .. } => {
            loop_body_reaches(then_branch, is_control) || loop_body_reaches(else_branch, is_control)
        }
        Statement::Match { arms, .. } => arms.iter()
            .any(|arm| loop_body_reaches(&arm.statements, is_control)),
        // Control flow inside a nested loop binds to that loop.
        Statement::While { .. } | Statement::For { .. } | Statement::Loop { .. } => false,
        _ => is_control(statement),
    })
}

/// Normalize one value branch of a value-position if: the branch statements
/// and the branch value share one branch scope like a block, value forms in
/// the value hoist into the branch before the binding, and the branch ends
/// by binding the join temporary.
fn normalize_value_branch(
    statements: &[AuthoredStatement],
    value: &AuthoredExpression,
    scopes: &mut Vec<BTreeMap<String, u32>>,
    next: &mut BindingIds,
    id: u32,
    ty: &BodyType,
) -> Result<Vec<Statement>> {
    scopes.push(BTreeMap::new());
    let mut branch = Vec::new();
    for item in statements {
        normalize_statement(item, scopes, next, &mut branch)?;
    }
    let initializer = normalize_expr(value, scopes, next, &mut branch)?;
    scopes.pop();
    branch.push(Statement::TempLet { id, ty: ty.clone(), initializer });
    Ok(branch)
}

/// Whether one authored expression is a plain value read: a literal or a
/// name. Reading an immutable binding or a literal has no effect, so a
/// value read may be moved past a hoisted value form unobservably.
fn is_value_read(expr: &AuthoredExpression) -> bool {
    matches!(
        expr,
        AuthoredExpression::Bool(_)
            | AuthoredExpression::I64(_)
            | AuthoredExpression::Integer { .. }
            | AuthoredExpression::FloatLiteral { .. }
            | AuthoredExpression::U128 { .. } | AuthoredExpression::ByteString(_)
            | AuthoredExpression::Name(_)
    )
}

/// The operands of one authored expression in evaluation order. Value forms,
/// closures and the from_fn pull carry statements and are visited by
/// [`check_value_forms`] itself; they have no operand list here.
fn authored_operands(expr: &AuthoredExpression) -> Vec<&AuthoredExpression> {
    match expr {
        AuthoredExpression::ValueIf { .. } | AuthoredExpression::ValueMatch { .. }
            | AuthoredExpression::Closure { .. } | AuthoredExpression::FromFn { .. } => Vec::new(),
        AuthoredExpression::Name(_)
        | AuthoredExpression::Bool(_)
        | AuthoredExpression::I64(_)
        | AuthoredExpression::Integer { .. }
        | AuthoredExpression::FloatLiteral { .. }
        | AuthoredExpression::U128 { .. } | AuthoredExpression::ByteString(_)
        | AuthoredExpression::LayoutQuery { .. }
        | AuthoredExpression::OptionNone { .. }
        | AuthoredExpression::None { .. } => Vec::new(),
        AuthoredExpression::PrimitiveCall { operand, .. } => {
            operand.as_deref().into_iter().collect()
        }
        AuthoredExpression::IntegerConversion { operand, .. }
        | AuthoredExpression::FloatNegate { operand }
        | AuthoredExpression::FloatToBits { operand, .. }
        | AuthoredExpression::FloatFromBits { operand, .. }
        | AuthoredExpression::F80SignExponent { operand }
        | AuthoredExpression::F80Significand { operand }
        | AuthoredExpression::WordCast { operand, .. }
        | AuthoredExpression::GuardedFloat { operand, .. } | AuthoredExpression::FloatCast { operand, .. }
        | AuthoredExpression::F80FromInteger { operand, .. }
        | AuthoredExpression::F80ToInteger { operand, .. }
        | AuthoredExpression::SomeInteger { operand, .. }
        | AuthoredExpression::Some { operand }
        | AuthoredExpression::Ok { operand }
        | AuthoredExpression::Err { operand }
        | AuthoredExpression::Try { operand }
        | AuthoredExpression::Await { operand }
        | AuthoredExpression::WordShift { operand, .. }
        | AuthoredExpression::BitwiseNot { operand }
        | AuthoredExpression::LogicalNot { operand } => vec![operand],
        AuthoredExpression::CheckedArithmetic { left, right, .. }
        | AuthoredExpression::FloatArithmetic { left, right, .. }
        | AuthoredExpression::FloatCompare { left, right, .. }
        | AuthoredExpression::LogicalAnd { left, right }
        | AuthoredExpression::LogicalOr { left, right }
        | AuthoredExpression::BitwiseAnd { left, right }
        | AuthoredExpression::BitwiseOr { left, right }
        | AuthoredExpression::BitwiseXor { left, right }
        | AuthoredExpression::Compare { left, right, .. } => vec![left, right],
        AuthoredExpression::DynamicWordShift { operand, count, .. } => vec![operand, count],
        AuthoredExpression::F80FromWords { sign_exponent, significand } => vec![sign_exponent, significand],
        AuthoredExpression::SliceLen { operand } => vec![operand],
        AuthoredExpression::Index { base, index } => vec![base, index],
        AuthoredExpression::RangeSlice { base, start, end } => {
            let mut operands: Vec<&AuthoredExpression> = vec![base, start];
            operands.extend(end.iter().map(|end| end.as_ref()));
            operands
        }
        AuthoredExpression::Values { capacity } | AuthoredExpression::TryValues { capacity } => vec![capacity],
        AuthoredExpression::Push { owner, value } => vec![owner, value],
        AuthoredExpression::Pop { owner }
        | AuthoredExpression::Len { owner }
        | AuthoredExpression::Capacity { owner }
        | AuthoredExpression::IntoValues { owner } => vec![owner],
        AuthoredExpression::InterfaceCall { arguments, .. } => arguments.iter().collect(),
        AuthoredExpression::IntoIter { operand } => vec![operand],
        AuthoredExpression::SimdLoad { operand, .. } | AuthoredExpression::VectorFromArray { operand }
        | AuthoredExpression::VectorToArray { operand } => vec![operand],
        AuthoredExpression::SimdAddSat { left, right, .. }
        | AuthoredExpression::AsmXmmU64 { dst: left, src: right, .. }
        | AuthoredExpression::AsmXmmV128 { dst: left, src: right, .. }
        | AuthoredExpression::AsmRegU32 { dst: left, src: right, .. } => vec![left, right],
        AuthoredExpression::SimdStore { destination, value, .. } => vec![destination, value],
        AuthoredExpression::CpuSupports { .. } => vec![],
        AuthoredExpression::ArrayLiteral { elements } => elements.iter().collect(),
        AuthoredExpression::RecordLiteral { fields, .. } => fields.iter().map(|field| &field.value).collect(),
        AuthoredExpression::FieldAccess { base, .. } => vec![base],
        AuthoredExpression::MethodCall { receiver, arguments, .. } => {
            let mut operands = Vec::with_capacity(1 + arguments.len());
            operands.push(receiver.as_ref());
            operands.extend(arguments.iter());
            operands
        }
        AuthoredExpression::DirectCall { arguments, .. }
        | AuthoredExpression::PackageCall { arguments, .. }
        | AuthoredExpression::FloatDirectCall { arguments, .. }
        | AuthoredExpression::CallbackCall { arguments, .. } => arguments.iter().collect(),
    }
}

/// A value-position if or match hoists before its enclosing statement.
/// Check each operand against everything left to evaluate after earlier
/// hoists, including reads of bindings a later branch might modify.
fn check_value_forms(statements: &[AuthoredStatement]) -> Result<()> {
    for statement in statements {
        match statement {
            AuthoredStatement::Let { initializer, .. } => {
                check_value_forms_expr(initializer)?;
            }
            AuthoredStatement::Block(items) => check_value_forms(items)?,
            AuthoredStatement::If { condition, then_branch, else_branch } => {
                check_value_forms_expr(condition)?;
                check_value_forms(then_branch)?;
                check_value_forms(else_branch)?;
            }
            AuthoredStatement::Return(value) | AuthoredStatement::Discard(value) => {
                check_value_forms_expr(value)?;
            }
            AuthoredStatement::Match { scrutinee, arms } => {
                check_value_forms_expr(scrutinee)?;
                for arm in arms {
                    check_guard_value_form(&arm.guard)?;
                    check_value_forms(&arm.statements)?;
                }
            }
            AuthoredStatement::LetElse { scrutinee, else_statements, .. } => {
                check_value_forms_expr(scrutinee)?;
                check_value_forms(else_statements)?;
            }
            AuthoredStatement::While { condition, body } => {
                // A value form in the loop condition would hoist before the
                // loop and evaluate once instead of on every iteration.
                if check_value_forms_expr(condition)? {
                    return Err(invalid("a loop condition cannot contain a value-position if or match"));
                }
                check_value_forms(body)?;
            }
                        AuthoredStatement::Loop { body } => {
                // The unconditional loop carries no condition; the body's
                // value forms hoist within the body and stay
                // per-iteration.
                check_value_forms(body)?;
            }
            AuthoredStatement::Assign { place, compound, value } => {
                // Place and value share one prefix of hoisted statements.
                // Reading a compound local or checking an element remains
                // in the assignment, after that prefix.
                let rhs = value_form_order(value)?;
                match place {
                    AuthoredPlace::Local(_) if compound.is_some() && rhs.hoists && !rhs.total => {
                        return Err(invalid("cannot hoist effects before a compound assignment read"));
                    }
                    AuthoredPlace::Element { base, index } => {
                        check_value_forms_expr(base)?;
                        let offset = value_form_order(index)?;
                        if offset.hoists && !(is_value_read(base) && offset.total) {
                            return Err(invalid("cannot hoist an index across the assignment base"));
                        }
                        if rhs.hoists {
                            return Err(invalid("cannot hoist a value across an element assignment"));
                        }
                    }
                    AuthoredPlace::Local(_) => {}
                }
            }
            AuthoredStatement::For { iterator, body, .. } => {
                // The iterator is computed exactly once before the loop, so
                // a value form inside it hoists before the For statement and
                // keeps the once evaluation; only the bounds of a range
                // view stay value-form-free (their own rule).
                check_value_forms_expr(iterator)?;
                check_value_forms(body)?;
            }
            AuthoredStatement::Break | AuthoredStatement::Continue => {}
            AuthoredStatement::Fail(_) => {}
        }
    }
    Ok(())
}

/// A guard evaluates inside the arm, right before the guard `if`; a value
/// form in it would hoist a statement ahead of that `if` and break the
/// guarded-arm shape, so it fails closed.
fn check_guard_value_form(guard: &Option<AuthoredExpression>) -> Result<()> {
    if let Some(guard) = guard {
        if check_value_forms_expr(guard)? {
            return Err(invalid("a match guard cannot contain a value-position if or match"));
        }
    }
    Ok(())
}

/// Facts computed in one traversal. A total expression here only reads
/// values and performs operations that cannot write, trap or exit. The
/// ordinary validator still checks types and fixed shift counts.
struct ValueFormOrder {
    hoists: bool,
    total: bool,
}

fn check_value_forms_expr(expr: &AuthoredExpression) -> Result<bool> {
    Ok(value_form_order(expr)?.hoists)
}

fn value_form_order(expr: &AuthoredExpression) -> Result<ValueFormOrder> {
    use AuthoredExpression as E;
    match expr {
        E::ValueIf { condition, then_statements, then_value, else_statements, else_value, .. } => {
            let condition = value_form_order(condition)?;
            check_value_forms(then_statements)?;
            let yes = value_form_order(then_value)?;
            check_value_forms(else_statements)?;
            let no = value_form_order(else_value)?;
            Ok(ValueFormOrder {
                hoists: true,
                total: then_statements.is_empty() && else_statements.is_empty()
                    && condition.total && yes.total && no.total,
            })
        }
        E::ValueMatch { scrutinee, arms, .. } => {
            let mut total = value_form_order(scrutinee)?.total;
            for arm in arms {
                check_guard_value_form(&arm.guard)?;
                check_value_forms(&arm.statements)?;
                let value = value_form_order(&arm.value)?;
                total &= arm.guard.is_none() && arm.statements.is_empty() && value.total;
            }
            Ok(ValueFormOrder { hoists: true, total })
        }
        E::Closure { statements, .. } => {
            check_value_forms(statements)?;
            Ok(ValueFormOrder { hoists: false, total: false })
        }
        E::FromFn { pull } => {
            // The pull is a closure. Its value forms stay in its body.
            let E::Closure { statements, .. } = pull.as_ref() else {
                return Err(invalid("the from_fn pull must be a closure"));
            };
            check_value_forms(statements)?;
            Ok(ValueFormOrder { hoists: false, total: false })
        }
        _ => {
            let bitwise = matches!(expr,
                E::BitwiseAnd { .. } | E::BitwiseOr { .. } | E::BitwiseXor { .. });
            let mut total = is_value_read(expr) || bitwise || matches!(expr,
                E::WordShift { .. } | E::BitwiseNot { .. } | E::Compare { .. }
                | E::LogicalNot { .. } | E::FloatCompare { .. });
            let mut hoists = false;
            let mut pending_name = false;
            let mut pending_expression = false;
            for (position, operand) in authored_operands(expr).into_iter().enumerate() {
                let child = value_form_order(operand)?;
                if child.hoists {
                    if position > 0 && matches!(expr, E::LogicalAnd { .. } | E::LogicalOr { .. }) {
                        return Err(invalid("cannot hoist a value form out of a short-circuit operand"));
                    }
                    // A chain of bit masks may have many joins. Cross only
                    // total word computations with a statement-free pure if.
                    let word_join = bitwise && total && child.total
                        && matches!(operand, E::ValueIf { ty, .. } if ty.clone().word().is_some());
                    if (pending_expression && !word_join) || (pending_name && !child.total) {
                        return Err(invalid(
                            "a value-position if or match cannot follow an operand with effects; bind that operand to a local first",
                        ));
                    }
                    hoists = true;
                }
                total &= child.total;
                match operand {
                    // The hoisted statements run in source order. The
                    // remaining read of their unique temporary is stable.
                    E::ValueIf { .. } | E::ValueMatch { .. } => {}
                    E::Name(_) => pending_name = true,
                    _ if !is_value_read(operand) => pending_expression = true,
                    _ => {}
                }
            }
            Ok(ValueFormOrder { hoists, total })
        }
    }
}

/// Assign identifiers to one arm pattern's bindings in deterministic
/// traversal order: the constructor tag comes first, then its payload
/// outside-in. Unnamed constructor tags and wildcards consume no identifier.
fn normalize_pattern(pattern: &AuthoredPattern, next: &mut BindingIds) -> Result<(Pattern, Vec<(String, u32)>)> {
    let recurse = |payload: &AuthoredPattern, next: &mut BindingIds| normalize_pattern(payload, next);
    Ok(match pattern {
        AuthoredPattern::Wildcard => (Pattern::Wildcard, Vec::new()),
        AuthoredPattern::ByteRanges(ranges) => (Pattern::ByteRanges { ranges: ranges.clone() }, Vec::new()),
        AuthoredPattern::None => (Pattern::None, Vec::new()),
        AuthoredPattern::Some(payload) => {
            let (payload, bindings) = recurse(payload, next)?;
            (Pattern::Some { payload: Box::new(payload) }, bindings)
        }
        AuthoredPattern::Ok(payload) => {
            let (payload, bindings) = recurse(payload, next)?;
            (Pattern::Ok { payload: Box::new(payload) }, bindings)
        }
        AuthoredPattern::Err(payload) => {
            let (payload, bindings) = recurse(payload, next)?;
            (Pattern::Err { payload: Box::new(payload) }, bindings)
        }
        AuthoredPattern::Binding(name) => {
            if name.is_empty() {
                return Err(invalid("empty pattern binding name"));
            }
            let id = next_id(next)?;
            (Pattern::Binding { id }, vec![(name.clone(), id)])
        }
    })
}

// A temporary shared range over the exact archive renderer's owned output.
// Only comparison and append operands may use this view.
fn comparison_byte_range_type(
    expr: &Expression, active: &BTreeMap<u32, BodyType>, next: &mut BindingIds,
) -> Result<BodyType> {
    if let Expression::RangeSlice { base, start, end } = expr {
        if matches!(base.as_ref(), Expression::Binding { id } if next.rendered_vectors.contains(id)) {
            let bound = BodyType::Scalar(ScalarType::Usize);
            if expr_type(start, active, next)? != bound
                || end.as_ref().map(|end| expr_type(end, active, next)).transpose()?.is_some_and(|ty| ty != bound)
            {
                return Err(invalid("a rendered byte range requires Usize bounds"));
            }
            let BodyType::Owner { element, .. } = expr_type(base, active, next)? else {
                return Err(invalid("missing owned renderer output"));
            };
            return Ok(BodyType::Sequence { element, role: BorrowRole::Shared });
        }
    }
    expr_type(expr, active, next)
}

fn expr_type(expr: &Expression, active: &BTreeMap<u32, BodyType>, next: &mut BindingIds) -> Result<BodyType> {
    let scalar = |ty| Ok(BodyType::Scalar(ty));
    let float_operand = |ty: BodyType, what: &str| match ty {
        BodyType::Float(ty) => Ok(ty),
        _ => Err(invalid(what)),
    };
    match expr {
        Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } => Err(invalid("nested C-string literal match")),
        Expression::Bool { .. } => scalar(ScalarType::Bool),
        Expression::I64 { .. } => scalar(ScalarType::I64),
        Expression::Integer { ty, value } => { ty.validate_integer(value)?; scalar(*ty) }
        Expression::FloatLiteral { ty, bits } => {
            validate_literal_bits(*ty, bits)?;
            Ok(BodyType::Float(*ty))
        }
        Expression::Binding { id } if matches!(active.get(id), Some(BodyType::Computation(_))) =>
            Err(invalid("a cold computation must be consumed by await")),
        Expression::Binding { id } => active.get(id).cloned().ok_or_else(|| invalid("binding outside lexical scope")),
        Expression::ByteString { .. } => Err(invalid("a byte string requires a shared byte vector argument")),
        Expression::PackageCall { reference, signature, arguments } => {
            reference.validate()?;
            let bounded = matches!(signature, PackageCallSignature::BoundedAppend { .. });
            let PackageCallSignature::Scalar(signature) = signature else {
                // Only these calls adapt a byte string to a full shared view.
                // check_instance checks each role, including the receiver.
                let actual = arguments.iter().map(|arg| match arg {
                    Expression::Binding { .. } => expr_type(arg, active, next),
                    Expression::Integer { ty: ScalarType::U8, .. } | Expression::Index { .. }
                        if reference.qualified_interface == "stdlib.push_value" => expr_type(arg, active, next),
                    Expression::RangeSlice { base, start, end }
                        if (bounded || reference.qualified_interface == "stdlib.extend_from_slice")
                        && matches!(base.as_ref(), Expression::Binding { .. })
                        && (end.is_some() || matches!(start.as_ref(), Expression::Binding { .. })) =>
                    {
                        let ty = comparison_byte_range_type(arg, active, next)?;
                        if !direct_call::shared_bytes(&ty) {
                            return Err(invalid("expected a shared byte range"));
                        }
                        Ok(ty)
                    }
                    Expression::ByteString { length, bytes } if *length == bytes.len() as u64 =>
                        Ok(BodyType::Sequence {
                            element: Box::new(BodyType::Scalar(ScalarType::U8)),
                            role: BorrowRole::Shared,
                        }),
                    Expression::ArrayLiteral { length: 5, elements }
                        if (bounded || reference.qualified_interface == "stdlib.extend_from_slice")
                            && (next.checked_call_projector || elements.iter().all(|element| match element {
                                Expression::Integer { ty: ScalarType::U8, .. } => true,
                                Expression::Index { base, index } => {
                                    matches!(base.as_ref(), Expression::Binding { id }
                                        if next.guard_arrays.contains(id))
                                        && matches!(index.as_ref(), Expression::Integer {
                                            ty: ScalarType::Usize, value,
                                        } if matches!(value.as_str(), "0" | "1" | "2" | "3"))
                                }
                                _ => false,
                            })) =>
                    {
                        expr_type(arg, active, next)?;
                        Ok(BodyType::Sequence {
                            element: Box::new(BodyType::Scalar(ScalarType::U8)),
                            role: BorrowRole::Shared,
                        })
                    }
                    Expression::RangeSlice { .. } | Expression::Index { .. }
                        if next.checked_source_rewrite || next.checked_link_join || next.checked_link_validator => expr_type(arg, active, next),
                    Expression::ByteString { .. } => Err(invalid("byte string length mismatch")),
                    _ => Err(invalid("expected a binding or a complete byte string")),
                }).collect::<Result<Vec<_>>>()?;
                return signature.check_instance(reference, &actual);
            };
            if reference.qualified_interface == "stdlib.append_bytes" {
                return Err(invalid("bounded byte append cannot carry a scalar signature"));
            }
            if matches!(reference.qualified_interface.as_str(), "stdlib.to_vec" | "stdlib.extend_from_slice" | "stdlib.push_value")
                && PackageCallSignature::byte_vector(reference).is_ok()
            {
                return Err(invalid("a generic byte vector requirement cannot carry a scalar signature"));
            }
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("package call argument count mismatch"));
            }
            for (argument, expected) in arguments.iter().zip(&signature.parameters) {
                if expr_type(argument, active, next)? != BodyType::Scalar(*expected) {
                    return Err(invalid("package call argument type mismatch"));
                }
            }
            scalar(signature.result)
        }
        Expression::DirectCall { reference, signature, arguments } => {
            reference.validate()?;
            let DirectCallSignature::Scalar(signature) = signature else {
                if matches!(signature, DirectCallSignature::Checked { .. }) {
                    return Err(invalid("a checked call outcome must be matched explicitly"));
                }
                return signature.check_borrows(reference, arguments, active, next);
            };
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("direct call argument count mismatch"));
            }
            for (argument, expected) in arguments.iter().zip(&signature.parameters) {
                if expr_type(argument, active, next)? != BodyType::Scalar(*expected) {
                    return Err(invalid("direct call argument type mismatch"));
                }
            }
            scalar(signature.result)
        }
        Expression::LayoutQuery { reference } => {
            reference.validate()?;
            // The admitted target layout is a lowering premise; the query
            // result is an exact unsigned size today.
            scalar(ScalarType::U64)
        }
        Expression::RecordLiteral { type_hash, fields } => {
            crate::check_hash(type_hash)?;
            let mut names = BTreeSet::new();
            for field in fields {
                if !crate::structure::identifier(&field.name) || !names.insert(field.name.as_str()) {
                    return Err(invalid("invalid or duplicate record literal member"));
                }
                if expr_type(&field.value, active, next)? != field.ty {
                    return Err(invalid("record literal member type mismatch"));
                }
            }
            Ok(BodyType::Record(type_hash.clone()))
        }
        Expression::FieldAccess { base, field, ty } => {
            if !crate::structure::identifier(field) {
                return Err(invalid("invalid record member name"));
            }
            if !matches!(expr_type(base, active, next)?, BodyType::Record(_)) {
                return Err(invalid("field access requires an exact record base"));
            }
            // The member type is resolved from the exact revision through
            // the authorized resolver; membership against that revision is
            // the resolver's admission obligation.
            Ok(ty.clone())
        }
        Expression::MethodCall { receiver, receiver_mode: _, reference, signature, arguments } => {
            reference.validate()?;
            signature.validate()?;
            if !matches!(expr_type(receiver, active, next)?, BodyType::Record(_)) {
                return Err(invalid("a receiver call requires an exact record receiver"));
            }
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("receiver call argument count mismatch"));
            }
            for (argument, expected) in arguments.iter().zip(&signature.parameters) {
                if expr_type(argument, active, next)? != *expected {
                    return Err(invalid("receiver call argument type mismatch"));
                }
            }
            // The receiver's revision and ownership role against the pinned
            // operation's declaration are resolver admission obligations.
            Ok(signature.result.clone())
        }
        Expression::IntegerConversion { source, target, mode, operand } => {
            if expr_type(operand, active, next)?.scalar() != Some(*source) {
                return Err(invalid("integer conversion source type mismatch"));
            }
            if (*source, *target, *mode) == (ScalarType::I32, ScalarType::U8, ConversionMode::Proof)
                && (signed_opcode::tracked_read(operand) || matches!(operand.as_ref(), Expression::Binding { id }
                    if next.signed_read_results.contains(id) && next.checked_opcode_narrowing != Some(*id)))
            {
                return Err(invalid("signed byte opcode narrowing requires its exact guarded read sequence"));
            }
            scalar(conversion_type(*source, *target)?)
        }
        Expression::CheckedArithmetic { operator, left, right } => {
            if *operator == CheckedArithmetic::Remainder
                && !matches!(right.as_ref(), Expression::Integer {
                    ty: ScalarType::U8 | ScalarType::U64 | ScalarType::Usize, value,
                } if value != "0")
            {
                return Err(invalid("remainder requires a positive U8, U64 or USize literal divisor"));
            }
            let left = expr_type(left, active, next)?;
            let right = expr_type(right, active, next)?;
            // U128 is a word-only type: arithmetic over it fails closed.
            if left == BodyType::U128 || right == BodyType::U128 {
                return Err(invalid(
                    "U128 is a word-only bit type; arithmetic over U128 is not admitted",
                ));
            }
            scalar(operator.result_type(
                left.scalar().ok_or_else(|| invalid("checked arithmetic requires integer operands"))?,
                right.scalar().ok_or_else(|| invalid("checked arithmetic requires integer operands"))?,
            )?)
        }
        Expression::Compare { operator, left, right } => {
            if matches!(operator, Comparison::Equal | Comparison::NotEqual)
                && matches!(left.as_ref(), Expression::Binding { .. } | Expression::RangeSlice { end: Some(_), .. })
            {
                if let Expression::ByteString { length, bytes } = right.as_ref() {
                    let slice = comparison_byte_range_type(left, active, next)?;
                    if direct_call::shared_bytes(&slice) && *length == bytes.len() as u64 {
                        return scalar(ScalarType::Bool);
                    }
                    return Err(invalid("byte sequence comparison requires a shared byte slice and exact literal length"));
                }
            }
            let range_equality = matches!(operator, Comparison::Equal | Comparison::NotEqual)
                && matches!((left.as_ref(), right.as_ref()),
                    (Expression::RangeSlice { .. }, Expression::Binding { .. })
                    | (Expression::Binding { .. }, Expression::RangeSlice { .. }));
            let range_equality = range_equality || (next.checked_link_join
                && matches!(operator, Comparison::Equal | Comparison::NotEqual)
                && matches!((left.as_ref(), right.as_ref()), (Expression::RangeSlice { .. }, Expression::RangeSlice { .. })));
            let resolve = if range_equality { comparison_byte_range_type } else { expr_type };
            let left = resolve(left, active, next)?;
            let right = resolve(right, active, next)?;
            if range_equality && left == right && direct_call::shared_bytes(&left) {
                return scalar(ScalarType::Bool);
            }
            if matches!(operator, Comparison::Equal | Comparison::NotEqual)
                && left == right
                && matches!(&left, BodyType::Array { element, length: 4 } if **element == BodyType::Scalar(ScalarType::U8))
            {
                return scalar(ScalarType::Bool);
            }
            // U128 is a word-only type: comparisons over it fail closed.
            if left == BodyType::U128 || right == BodyType::U128 {
                return Err(invalid(
                    "U128 is a word-only bit type; comparisons over U128 are not admitted",
                ));
            }
            scalar(operator.result_type(
                left.scalar().ok_or_else(|| invalid("invalid scalar comparison operand types"))?,
                right.scalar().ok_or_else(|| invalid("invalid scalar comparison operand types"))?,
            )?)
        }
        Expression::FloatArithmetic { operator: _, left, right } => {
            let left = float_operand(expr_type(left, active, next)?,
                "float arithmetic requires float operands")?;
            let right = float_operand(expr_type(right, active, next)?,
                "float arithmetic requires float operands")?;
            if left != right {
                return Err(invalid("float arithmetic requires matching formats"));
            }
            Ok(BodyType::Float(left))
        }
        Expression::FloatNegate { operand } => Ok(BodyType::Float(float_operand(
            expr_type(operand, active, next)?,
            "float negation requires a float operand",
        )?)),
        Expression::FloatCompare { operator: _, left, right } => {
            let left = float_operand(expr_type(left, active, next)?,
                "float comparison requires float operands")?;
            let right = float_operand(expr_type(right, active, next)?,
                "float comparison requires float operands")?;
            if left != right {
                return Err(invalid("float comparison requires matching formats"));
            }
            scalar(ScalarType::Bool)
        }
        Expression::LogicalAnd { left, right }
        | Expression::LogicalOr { left, right } => {
            if expr_type(left, active, next)? != BodyType::boolean()
                || expr_type(right, active, next)? != BodyType::boolean()
            {
                return Err(invalid("logical operators require boolean operands"));
            }
            scalar(ScalarType::Bool)
        }
        Expression::BitwiseNot { operand } => {
            let word = expr_type(operand, active, next)?.word()
                .ok_or_else(|| invalid("bitwise not requires a fixed-width word operand"))?;
            Ok(word.body_type())
        }
        Expression::LogicalNot { operand } => {
            if expr_type(operand, active, next)? != BodyType::boolean() {
                return Err(invalid("logical not requires a boolean operand"));
            }
            scalar(ScalarType::Bool)
        }
        Expression::GuardedFloat { operation, operand } => {
            let (input, output) = operation.signature();
            if expr_type(operand, active, next)?.float() != Some(input) {
                return Err(invalid("guarded float operand mismatch"));
            }
            Ok(output)
        }
        Expression::FloatCast { source, target, operand } => {
            if expr_type(operand, active, next)?.float() != Some(*source) {
                return Err(invalid("float cast source type mismatch"));
            }
            if source == target {
                return Err(invalid("float cast requires distinct source and target formats"));
            }
            Ok(BodyType::Float(*target))
        }
        Expression::FloatToBits { ty, operand } => {
            if expr_type(operand, active, next)?.float() != Some(*ty) {
                return Err(invalid("float to_bits operand type mismatch"));
            }
            let word = bit_word(*ty)
                .ok_or_else(|| invalid("F80 has no single-word bit form; use the F80 word operations"))?;
            scalar(word)
        }
        Expression::FloatFromBits { ty, operand } => {
            let word = bit_word(*ty)
                .ok_or_else(|| invalid("F80 has no single-word bit form; use the F80 word operations"))?;
            if expr_type(operand, active, next)? != BodyType::Scalar(word) {
                return Err(invalid("float from_bits operand type mismatch"));
            }
            Ok(BodyType::Float(*ty))
        }
        Expression::F80FromWords { sign_exponent, significand } => {
            if expr_type(sign_exponent, active, next)? != BodyType::Scalar(ScalarType::U16) {
                return Err(invalid("f80::from_words requires a U16 sign-and-exponent word"));
            }
            if expr_type(significand, active, next)? != BodyType::Scalar(ScalarType::U64) {
                return Err(invalid("f80::from_words requires a U64 significand"));
            }
            Ok(BodyType::Float(FloatType::F80))
        }
        Expression::F80SignExponent { operand } => {
            if expr_type(operand, active, next)?.float() != Some(FloatType::F80) {
                return Err(invalid("f80::sign_exponent requires an F80 operand"));
            }
            scalar(ScalarType::U16)
        }
        Expression::F80Significand { operand } => {
            if expr_type(operand, active, next)?.float() != Some(FloatType::F80) {
                return Err(invalid("f80::significand requires an F80 operand"));
            }
            scalar(ScalarType::U64)
        }
        Expression::WordCast { source, target, operand } => {
            let actual = expr_type(operand, active, next)?
                .word()
                .ok_or_else(|| invalid("word cast requires an integer word operand"))?;
            if actual != *source {
                return Err(invalid("word cast source type mismatch"));
            }
            check_word_cast(*source, *target)?;
            Ok(target.body_type())
        }
        Expression::U128 { value } => {
            validate_u128_literal(value)?;
            Ok(BodyType::U128)
        }
        Expression::F80FromInteger { ty, operand } => {
            if expr_type(operand, active, next)?.scalar() != Some(*ty) {
                return Err(invalid("F80 integer widening source type mismatch"));
            }
            if ty.integer_bounds().is_none() {
                return Err(invalid("F80 integer widening requires a fixed-width integer source"));
            }
            Ok(BodyType::Float(FloatType::F80))
        }
        Expression::F80ToInteger { ty, mode, operand } => {
            if expr_type(operand, active, next)?.float() != Some(FloatType::F80) {
                return Err(invalid("F80 integer conversion requires an F80 operand"));
            }
            if ty.integer_bounds().is_none() {
                return Err(invalid("F80 integer conversion requires a fixed-width integer target"));
            }
            match mode {
                F80ConversionMode::Proof => scalar(*ty),
                F80ConversionMode::Checked => Ok(BodyType::Option(Box::new(BodyType::Scalar(*ty)))),
            }
        }
        Expression::SomeInteger { payload, operand } => {
            if expr_type(operand, active, next)?.scalar() != Some(*payload) {
                return Err(invalid("Some requires a fixed-width integer operand"));
            }
            if payload.integer_bounds().is_none() {
                return Err(invalid("Some requires a fixed-width integer payload"));
            }
            Ok(BodyType::Option(Box::new(BodyType::Scalar(*payload))))
        }
        Expression::OptionNone { payload } => {
            if payload.integer_bounds().is_none() {
                return Err(invalid("None requires a fixed-width integer payload"));
            }
            Ok(BodyType::Option(Box::new(BodyType::Scalar(*payload))))
        }
        Expression::Some { operand } => {
            // The general some constructor: the payload is the operand's own
            // body type and is never stored separately from it.
            let payload = expr_type(operand, active, next)?;
            check_option_payload(&payload)?;
            Ok(BodyType::Option(Box::new(payload)))
        }
        Expression::None { payload } => {
            check_option_payload(payload)?;
            Ok(BodyType::Option(Box::new(payload.clone())))
        }
        Expression::Ok { .. } | Expression::Err { .. } => Err(invalid(
            "ok/err constructors are typed by their result context and cannot nest",
        )),
        Expression::Try { operand } => match expr_type(operand, active, next)? {
            // The success payload flows onward; the propagated sum type is
            // checked against the body result in validate_block.
            BodyType::Option(payload) => Ok(*payload),
            BodyType::Result(ok, _) => Ok(*ok),
            _ => Err(invalid("try requires an option or result operand")),
        },
        Expression::Await { operand } => {
            if let Expression::Binding { id } = operand.as_ref() {
                let Some(BodyType::Computation(result)) = active.get(id) else {
                    return Err(invalid("await requires a live computation binding"));
                };
                return scalar(*result);
            }
            // The awaited operand is the direct computation call the source
            // dialect admits; its result type is the awaited value's type.
            // The awaited callee's async kind is a resolver obligation.
            let Expression::DirectCall { reference, signature: DirectCallSignature::Scalar(signature), arguments } = operand.as_ref() else {
                return Err(invalid("await requires a direct computation call operand"));
            };
            reference.validate()?;
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("direct call argument count mismatch"));
            }
            for (argument, expected) in arguments.iter().zip(&signature.parameters) {
                if expr_type(argument, active, next)? != BodyType::Scalar(*expected) {
                    return Err(invalid("direct call argument type mismatch"));
                }
            }
            scalar(signature.result)
        }
        Expression::CallbackCall { parameter, arguments } => {
            // The dialect's callback types carry exactly one input: the
            // ordered argument list is the arity in identity, and each
            // call's single argument must match the marker's input type.
            let Some(BodyType::Callable { input, result, .. }) = active.get(parameter) else {
                return Err(invalid("callback call requires a callable parameter binding"));
            };
            let [argument] = arguments.as_slice() else {
                return Err(invalid("callback call requires exactly one argument"));
            };
            if expr_type(argument, active, next)? != **input {
                return Err(invalid("callback call argument type mismatch"));
            }
            Ok((**result).clone())
        }
        Expression::Closure { captures, parameters, result, statements } => {
            validate_closure(captures, parameters, result, statements, active, next)?;
            Ok(result.clone())
        }
        Expression::FloatDirectCall { reference, signature, arguments } => {
            reference.validate()?;
            signature.validate()?;
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("float direct call argument count mismatch"));
            }
            for (argument, expected) in arguments.iter().zip(&signature.parameters) {
                if expr_type(argument, active, next)? != *expected {
                    return Err(invalid("float direct call argument type mismatch"));
                }
            }
            Ok(signature.result.clone())
        }
        Expression::PrimitiveCall { reference, operand, arguments, result } => {
            check_primitive_reference(reference)?;
            if !arguments.is_empty() {
                return Err(invalid("primitive arguments require a registered multi-input wrapper"));
            }
            // Every parameterized registered primitive carries one float
            // operand (the square-root provider model and the floating
            // source operations); a carried operand therefore types as a
            // float, and its exact name/type correspondence with the
            // registry parameter is checked where the registry model is in
            // hand — the projections that build the node.
            if let Some(operand) = operand {
                if expr_type(operand, active, next)?.float().is_none() {
                    return Err(invalid("primitive call operands are float-typed"));
                }
            }
            // The registered primitive models cover floating-point results,
            // their Boolean predicates and the trap boundary, which produces
            // no value; anything else is unmodeled.
            if !matches!(result, BodyType::Float(_) | BodyType::Scalar(ScalarType::Bool) | BodyType::Unit) {
                return Err(invalid("primitive calls return float, Boolean or unit results"));
            }
            Ok(result.clone())
        }
        Expression::WordShift { left_shift: _, operand, count } => {
            let operand_type = expr_type(operand, active, next)?;
            let width = if operand_type == BodyType::Scalar(ScalarType::Usize) {
                64
            } else {
                operand_type.clone().word()
                    .ok_or_else(|| invalid("word shift requires an integer word operand"))?.width()
            };
            if *count >= width {
                return Err(invalid("literal shift count must be smaller than the word width"));
            }
            Ok(operand_type)
        }
        Expression::DynamicWordShift { left_shift: _, operand, count } => {
            let word = expr_type(operand, active, next)?
                .word()
                .ok_or_else(|| invalid("word shift requires an integer word operand"))?;
            let count_word = expr_type(count, active, next)?
                .word()
                .ok_or_else(|| invalid("a variable word shift requires an unsigned word count"))?;
            if count_word.signed() {
                return Err(invalid("a variable word shift requires an unsigned count"));
            }
            Ok(word.body_type())
        }
        Expression::BitwiseAnd { left, right }
        | Expression::BitwiseOr { left, right }
        | Expression::BitwiseXor { left, right } => {
            let left_word = expr_type(left, active, next)?
                .word()
                .ok_or_else(|| invalid("bitwise operations require word operands"))?;
            let right_word = expr_type(right, active, next)?
                .word()
                .ok_or_else(|| invalid("bitwise operations require word operands"))?;
            if left_word != right_word {
                return Err(invalid("bitwise operations require matching word operands"));
            }
            Ok(left_word.body_type())
        }
        Expression::SliceLen { operand } => {
            let operand_type = expr_type(operand, active, next)?;
            if !matches!(operand_type, BodyType::Sequence { .. } | BodyType::Array { .. } | BodyType::Owner { .. }) {
                return Err(invalid("slice_len requires a sequence, array or owner operand"));
            }
            scalar(ScalarType::Usize)
        }
        Expression::Index { base, index } => {
            let base_type = expr_type(base, active, next)?;
            if expr_type(index, active, next)? != BodyType::Scalar(ScalarType::Usize) {
                return Err(invalid("an indexed read requires a Usize index"));
            }
            match base_type {
                BodyType::Sequence { element, .. } | BodyType::Array { element, .. } => Ok(*element),
                BodyType::Owner { element, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned }
                    if *element == BodyType::Scalar(ScalarType::U8)
                        && matches!(base.as_ref(), Expression::Binding { id } if next.cloned_vectors.contains(id)) =>
                    Ok(*element),
                _ => Err(invalid("an indexed read requires a sequence or array base")),
            }
        }
        Expression::RangeSlice { base, start, end } => {
            if let Expression::ByteString { bytes, length } = base.as_ref() {
                literal_byte_window(bytes, *length, start, end.as_deref())?;
                return Ok(BodyType::Sequence { element: Box::new(BodyType::Scalar(ScalarType::U8)), role: BorrowRole::Shared });
            }
            if expr_type(start, active, next)? != BodyType::Scalar(ScalarType::Usize) {
                return Err(invalid("a range view start requires a Usize bound"));
            }
            if let Some(end) = end {
                if expr_type(end, active, next)? != BodyType::Scalar(ScalarType::Usize) {
                    return Err(invalid("a range view end requires a Usize bound"));
                }
            }
            match expr_type(base, active, next)? {
                // The view keeps the base's role; an own array lends a
                // shared view.
                BodyType::Sequence { element, role } => {
                    Ok(BodyType::Sequence { element, role })
                }
                array if shared_byte_table(&array) && !next.checked_link_join => {
                    Err(invalid("a shared byte table cannot be reborrowed as a sequence"))
                }
                BodyType::Owner { element, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned }
                    if next.checked_link_join
                        && matches!(base.as_ref(), Expression::Binding { id } if next.original_vector(id)) =>
                {
                    Ok(BodyType::Sequence { element, role: BorrowRole::Shared })
                }
                BodyType::Array { element, .. } => {
                    if let Expression::Binding { id } = base.as_ref() {
                        if next.exclusive_guard_arrays.contains(id) {
                            return Err(invalid("a shared view conflicts with the bootstrap guard array"));
                        }
                        if next.guard_arrays.contains(id) {
                            next.viewed_guard_arrays.insert(*id);
                        }
                    }
                    Ok(BodyType::Sequence { element, role: BorrowRole::Shared })
                }
                _ => Err(invalid("a range view requires a sequence or array base")),
            }
        }
        Expression::Values { capacity } | Expression::TryValues { capacity } => {
            expr_type_checked_usize(capacity, active, next)?;
            Err(invalid(
                "values and try_values type by their owner binding context and cannot nest",
            ))
        }
        Expression::Push { owner, value } => {
            let element = allocation_owner_element(owner, active, next, "push")?;
            if expr_type(value, active, next)? != element {
                return Err(invalid("push value type mismatch"));
            }
            Ok(BodyType::Result(
                Box::new(BodyType::Unit),
                Box::new(element),
            ))
        }
        Expression::Pop { owner } => {
            let element = allocation_owner_element(owner, active, next, "pop")?;
            Ok(BodyType::Option(Box::new(element)))
        }
        Expression::Len { owner } | Expression::Capacity { owner } => {
            allocation_owner_element(owner, active, next, "len and capacity")?;
            scalar(ScalarType::Usize)
        }
        Expression::IntoUtf8 { .. } => Err(invalid("allocation_into_utf8 requires checked affine transfer")),
        Expression::IntoValues { owner } => {
            match expr_type(owner, active, next)? {
                // The consumption moves an owned allocation into the owned
                // vector; borrowed owners cannot be consumed.
                BodyType::Owner { element, kind: OwnerKind::Allocation, borrow: OwnerBorrow::Owned } => {
                    Ok(BodyType::Owner {
                        element,
                        kind: OwnerKind::Vector,
                        borrow: OwnerBorrow::Owned,
                    })
                }
                _ => Err(invalid("into_values consumes an owned allocation owner")),
            }
        }
        Expression::InterfaceCall { signature, arguments, argument_roles, .. } => {
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("interface call argument count mismatch"));
            }
            if !argument_roles.is_empty() && argument_roles.len() != arguments.len() {
                return Err(invalid("interface call argument roles must be empty or one per argument"));
            }
            for (index, (argument, parameter)) in arguments.iter().zip(&signature.parameters).enumerate() {
                let argument_type = expr_type(argument, active, next)?;
                let role = argument_roles.get(index).copied().unwrap_or(ArgumentRole::Value);
                if !role_compatible(parameter, &argument_type, role) {
                    return Err(invalid("interface call argument role is incompatible with its parameter"));
                }
            }
            Ok(signature.result.clone())
        }
        Expression::FromFn { .. } => Err(invalid(
            "from_fn types by its iterator binding or result context and cannot nest",
        )),
        Expression::IntoIter { operand } => {
            // The consumption of an owned iterable into the owning iterator:
            // an own local array or an owned owner moves its elements out.
            // Borrowed iterables fail closed — the fragment cannot state
            // the borrow the cursor would retain.
            match expr_type(operand, active, next)? {
                BodyType::Array { element, .. } => {
                    check_iterator_element(&element)?;
                    Ok(BodyType::Iterator { element, role: None })
                }
                BodyType::Owner { element, borrow: OwnerBorrow::Owned, .. } => {
                    check_iterator_element(&element)?;
                    Ok(BodyType::Iterator { element, role: None })
                }
                _ => Err(invalid(
                    "into_iter consumes an owned iterable; a borrowed sequence is outside this projection",
                )),
            }
        }
        Expression::ArrayLiteral { length, elements } => {
            if elements.is_empty() || *length != elements.len() as u64 {
                return Err(invalid(
                    "an array literal requires at least one element and its exact length",
                ));
            }
            let element = expr_type(&elements[0], active, next)?;
            for element_expr in &elements[1..] {
                if expr_type(element_expr, active, next)? != element {
                    return Err(invalid("array literal elements must share one type"));
                }
            }
            check_array_element(&element)?;
            if direct_call::shared_bytes(&element) && elements.iter().any(|window| {
                !matches!(window, Expression::RangeSlice { base, .. } if matches!(base.as_ref(), Expression::ByteString { .. }))
            }) {
                return Err(invalid("a shared byte table requires checked windows into immutable literals"));
            }
            Ok(BodyType::Array { element: Box::new(element), length: *length })
        }
        Expression::SimdLoad { ty, operand } => {
            let (lane, lanes) = simd_vector_type(ty)?;
            // The shared block borrow rides the node kind: the operand is
            // the matching array and the load copies it in lane order.
            let expected = BodyType::Array {
                element: Box::new(BodyType::Scalar(lane)),
                length: lanes,
            };
            if expr_type(operand, active, next)? != expected {
                return Err(invalid("simd_load requires the matching array block"));
            }
            Ok(ty.clone())
        }
        Expression::SimdAddSat { ty, left, right } => {
            let (lane, lanes) = simd_vector_type(ty)?;
            // Saturating addition is defined only for the unsigned byte and
            // signed word shapes (ADR-049); the dword shape fails closed.
            if !matches!(ty.simd_vector(), Some((ScalarType::U8, 16) | (ScalarType::I16, 8))) {
                return Err(invalid(
                    "saturating vector addition is admitted for the byte and word shapes",
                ));
            }
            let expected = BodyType::Vector {
                element: Box::new(BodyType::Scalar(lane)),
                length: lanes,
            };
            if expr_type(left, active, next)? != expected || expr_type(right, active, next)? != expected {
                return Err(invalid("simd_add_sat requires matching vector operands"));
            }
            Ok(expected)
        }
        Expression::SimdStore { ty, destination, value } => {
            let (lane, lanes) = simd_vector_type(ty)?;
            // The exclusive block borrow rides the node kind: the
            // destination is the matching array and the store writes one
            // whole block, returning no data. Destination exclusivity
            // against the binding's declared surface is the owning layer's
            // admission obligation, like every element write.
            let expected_array = BodyType::Array {
                element: Box::new(BodyType::Scalar(lane)),
                length: lanes,
            };
            let expected_vector = BodyType::Vector {
                element: Box::new(BodyType::Scalar(lane)),
                length: lanes,
            };
            if expr_type(destination, active, next)? != expected_array {
                return Err(invalid("simd_store requires the matching array destination"));
            }
            if expr_type(value, active, next)? != expected_vector {
                return Err(invalid("simd_store requires the matching vector value"));
            }
            Ok(BodyType::Unit)
        }
        Expression::VectorFromArray { operand } => {
            // The conversion preserves every lane value and its order; the
            // array shape must be one of the admitted concrete shapes.
            let (lane, lanes) = match expr_type(operand, active, next)? {
                BodyType::Array { element, length } => match (*element, length) {
                    (BodyType::Scalar(lane), lanes) if matches!(
                        (lane, lanes),
                        (ScalarType::U8, 16) | (ScalarType::I16, 8) | (ScalarType::I32, 4)
                    ) => (lane, lanes),
                    _ => return Err(invalid("vector_from_array requires an admitted array shape")),
                },
                _ => return Err(invalid("vector_from_array requires a fixed-length array")),
            };
            Ok(BodyType::Vector {
                element: Box::new(BodyType::Scalar(lane)),
                length: lanes,
            })
        }
        Expression::VectorToArray { operand } => {
            let (element, length) = simd_vector_type(&expr_type(operand, active, next)?)?;
            Ok(BodyType::Array {
                element: Box::new(BodyType::Scalar(element)),
                length,
            })
        }
        Expression::CpuSupports { feature } => {
            cpu_feature_literal(feature)?;
            Ok(BodyType::boolean())
        }
        Expression::AsmXmmU64 { template, dst, src } => {
            asm_xmm_u64_template(template)?;
            // Both operands are words in the low XMM halves; the upper
            // halves are zero and the platform premises stay outside the
            // node, in the verification context.
            let word = BodyType::Scalar(ScalarType::U64);
            if expr_type(dst, active, next)? != word || expr_type(src, active, next)? != word {
                return Err(invalid("asm_xmm_u64 requires U64 operands"));
            }
            Ok(word)
        }
        Expression::AsmXmmV128 { template, dst, src } => {
            let (lane, lanes) = asm_v128_shape(template)?;
            let expected = BodyType::Vector {
                element: Box::new(BodyType::Scalar(lane)),
                length: lanes,
            };
            if expr_type(dst, active, next)? != expected || expr_type(src, active, next)? != expected {
                return Err(invalid("asm_xmm_v128 requires the operands of the template's vector shape"));
            }
            Ok(expected)
        }
        Expression::AsmRegU32 { template, dst, src } => {
            asm_reg_u32_template(template)?;
            let word = BodyType::Scalar(ScalarType::U32);
            if expr_type(dst, active, next)? != word || expr_type(src, active, next)? != word {
                return Err(invalid("asm_reg_u32 requires U32 operands"));
            }
            Ok(word)
        }
    }
}

/// The word-cast width rule: equal-width casts keep their bits regardless of
/// signedness; a width change requires matching signedness.
fn check_word_cast(source: WordType, target: WordType) -> Result<()> {
    if source.width() != target.width() && source.signed() != target.signed() {
        return Err(invalid("width-changing word casts require matching signedness"));
    }
    Ok(())
}

/// The closed vector surface rule: the surface must be one of the three
/// ADR-049 shapes. Generic vectors, other lane types and other lengths fail
/// closed.
fn simd_vector_type(ty: &BodyType) -> Result<(ScalarType, u64)> {
    ty.simd_vector()
        .ok_or_else(|| invalid("vector operations require a fixed-width vector shape of the closed set"))
}

/// The closed literal feature list of `cpu_supports` (ADR-049): the
/// case-sensitive names the SIMD editions admit, `"sse2"` through
/// `"f16c"`. Every other spelling fails closed.
pub fn cpu_feature_literal(feature: &str) -> Result<()> {
    match feature {
        "sse2" | "sse3" | "ssse3" | "sse4.1" | "sse4.2" | "sse4a" | "f16c" => Ok(()),
        _ => Err(invalid("unknown CPU feature literal")),
    }
}

/// The closed template table of `asm_xmm_u64`: the literal Intel-syntax
/// forms place both word operands in the low XMM halves and return the low
/// destination half.
pub fn asm_xmm_u64_template(template: &str) -> Result<()> {
    match template {
        "pxor {dst}, {src}" | "extrq {dst}, {src}" => Ok(()),
        _ => Err(invalid("unsupported asm_xmm_u64 template")),
    }
}

/// The closed template table of `asm_xmm_v128`: the template selects the
/// vector shape of both operands and the result (ADR-049 SSE intrinsic
/// coverage). `paddb`, `paddusb` and `pshufb` operate on
/// `Vector<U8,16>`; `paddw` and `paddsw` on `Vector<I16,8>`; `paddd`,
/// `pmulld`, `unpcklpd`, `unpckhpd`, `addpd` and `haddpd` on
/// `Vector<I32,4>`.
pub fn asm_v128_shape(template: &str) -> Result<(ScalarType, u64)> {
    match template {
        "paddb {dst}, {src}" | "paddusb {dst}, {src}" | "pshufb {dst}, {src}" => {
            Ok((ScalarType::U8, 16))
        }
        "paddw {dst}, {src}" | "paddsw {dst}, {src}" => Ok((ScalarType::I16, 8)),
        "paddd {dst}, {src}"
        | "pmulld {dst}, {src}"
        | "unpcklpd {dst}, {src}"
        | "unpckhpd {dst}, {src}"
        | "addpd {dst}, {src}"
        | "haddpd {dst}, {src}" => Ok((ScalarType::I32, 4)),
        _ => Err(invalid("unsupported asm_xmm_v128 template")),
    }
}

/// The closed template of `asm_reg_u32`: the 32-bit CRC-32C update over two
/// general-purpose registers.
pub fn asm_reg_u32_template(template: &str) -> Result<()> {
    match template {
        "crc32 {dst:e}, {src:e}" => Ok(()),
        _ => Err(invalid("unsupported asm_reg_u32 template")),
    }
}

/// The word-only U128 never appears as a sum payload: it has no sum
/// constructor and no value semantics beyond bit operations. Exact record
/// revisions are not sum payloads either in this increment; their sum
/// surfaces are a later admission. Callback markers are parameter-surface
/// only and never payload values.
fn check_sum_payload(payload: &BodyType) -> Result<()> {
    if *payload == BodyType::U128 {
        return Err(invalid(
            "U128 is a word-only bit type; it is not admitted as a sum payload",
        ));
    }
    if matches!(payload, BodyType::Record(_) | BodyType::Callable { .. }) {
        return Err(invalid(
            "record and callback types are not admitted as sum payloads",
        ));
    }
    Ok(())
}

/// The payload kinds of the general `some`/`none` constructors: booleans,
/// floats and nested sums. Fixed-width integer payloads keep their dedicated
/// `some_integer`/`option_none` nodes — the two constructor families stay
/// mutually exclusive — and U128 is never a sum payload.
fn check_option_payload(payload: &BodyType) -> Result<()> {
    if let BodyType::Scalar(ty) = payload {
        if ty.integer_bounds().is_some() {
            return Err(invalid(
                "some/none over an integer payload are not admitted; use some_integer/option_none",
            ));
        }
    }
    check_sum_payload(payload)
}

/// Parse an owner body-surface spelling: `Allocation<{element}>` or
/// `Vector<{element}>` for the owned surface, `&mut {spelling}` for the
/// exclusive owner borrow. The `ByteVec` collapse spelling decodes to the
/// owned `Vector<U8>`, exactly like the byte-slice spellings. Elements must
/// be bytes in this increment; a shared owner borrow fails closed.
fn parse_owner_spelling_in(name: &str, variables: &[String]) -> Result<Option<BodyType>> {
    let (spelling, borrow) = match name.strip_prefix("&mut ") {
        Some(rest) => (rest, OwnerBorrow::Exclusive),
        None => (name, OwnerBorrow::Owned),
    };
    let (kind, element) = match spelling.strip_prefix("Allocation<") {
        Some(rest) => (OwnerKind::Allocation, rest),
        None => match spelling.strip_prefix("Vector<") {
            Some(rest) => (OwnerKind::Vector, rest),
            None if spelling == "ByteVec" => {
                return owner_surface(OwnerKind::Vector, "U8", borrow, variables).map(Some);
            }
            None => return Ok(None),
        },
    };
    let Some(element) = element.strip_suffix('>') else {
        return Err(invalid("unterminated owner spelling"));
    };
    owner_surface(kind, element, borrow, variables).map(Some)
}

/// Build one owner surface with its element rule: owner elements must be
/// bytes in this increment, and a shared owner borrow fails closed (the
/// parser only produces the owned and exclusive modes). The declared type
/// variables resolve so a generic owner element fails closed with the
/// element rule's own diagnostic.
fn owner_surface(
    kind: OwnerKind, element: &str, borrow: OwnerBorrow, variables: &[String],
) -> Result<BodyType> {
    let parsed = BodyType::from_annotation_in(element, variables)
        .map_err(|_| invalid("unsupported body type"))?;
    if parsed != BodyType::Scalar(ScalarType::U8) {
        return Err(invalid("owner elements must be bytes in this increment"));
    }
    Ok(BodyType::Owner { element: Box::new(parsed), kind, borrow })
}

/// Type one expression in its expected let-binding or return context. The
/// `ok`/`err` constructors have underdetermined result types outside a
/// result context and resolve only here — the payload is inferred and
/// checked against the annotation or result, never carried as a separate
/// node field. Every other node types bottom-up.
fn expr_type_checked(
    expr: &Expression,
    active: &BTreeMap<u32, BodyType>,
    next: &mut BindingIds,
    expected: &BodyType,
) -> Result<BodyType> {
    match expr {
        Expression::Ok { operand } => {
            let BodyType::Result(ok_payload, _) = expected else {
                return Err(invalid("ok requires a result-typed binding or return"));
            };
            if **ok_payload == BodyType::Unit {
                return Err(invalid("ok cannot construct a unit payload; only push produces one"));
            }
            check_sum_payload(ok_payload)?;
            if expr_type(operand, active, next)? != **ok_payload {
                return Err(invalid("ok operand type mismatch"));
            }
            Ok(expected.clone())
        }
        Expression::Err { operand } => {
            let BodyType::Result(_, err_payload) = expected else {
                return Err(invalid("err requires a result-typed binding or return"));
            };
            if **err_payload == BodyType::Unit {
                return Err(invalid("err cannot construct a unit payload"));
            }
            check_sum_payload(err_payload)?;
            if expr_type(operand, active, next)? != **err_payload {
                return Err(invalid("err operand type mismatch"));
            }
            Ok(expected.clone())
        }
        // The reservation operations type by their binding context exactly
        // like the ok/err constructors: the produced owner's element and
        // kind come from the annotation, never from the node. `values`
        // yields an owned owner; `try_values` an optional one.
        Expression::Values { capacity } => {
            expr_type_checked_usize(capacity, active, next)?;
            let BodyType::Owner { element, borrow: OwnerBorrow::Owned, .. } = expected else {
                return Err(invalid("values requires an owned owner binding or return"));
            };
            if **element != BodyType::Scalar(ScalarType::U8) {
                return Err(invalid("owner elements must be bytes in this increment"));
            }
            Ok(expected.clone())
        }
        Expression::TryValues { capacity } => {
            expr_type_checked_usize(capacity, active, next)?;
            let BodyType::Option(payload) = expected else {
                return Err(invalid("try_values requires an optional owner binding or return"));
            };
            let BodyType::Owner { element, borrow: OwnerBorrow::Owned, .. } = &**payload else {
                return Err(invalid("try_values requires an optional owned owner payload"));
            };
            if **element != BodyType::Scalar(ScalarType::U8) {
                return Err(invalid("owner elements must be bytes in this increment"));
            }
            Ok(expected.clone())
        }
        // The from_fn constructor types by its iterator binding or result
        // context exactly like the reservations: the element comes from the
        // pull's option payload and is cross-checked against the context's
        // surface, while the borrow role is the context's surface — the
        // pull alone cannot state which borrowed surface the cursor
        // retains. The pull validates as a closure of its own, which
        // carries the nested-from_fn ban.
        Expression::FromFn { pull } => {
            let BodyType::Iterator { element, role: _ } = expected else {
                return Err(invalid("from_fn requires an iterator binding or result"));
            };
            check_iterator_element(element)?;
            let Expression::Closure { captures, parameters, result, statements } = pull.as_ref() else {
                return Err(invalid("the from_fn pull must be a closure"));
            };
            if !parameters.is_empty() {
                return Err(invalid("the from_fn pull must be a zero-argument closure"));
            }
            let BodyType::Option(payload) = result else {
                return Err(invalid("the from_fn pull must return the element as an option"));
            };
            if **payload != **element {
                return Err(invalid("the from_fn pull payload does not match the iterator element"));
            }
            validate_closure(captures, parameters, result, statements, active, next)?;
            Ok(expected.clone())
        }
        _ => expr_type(expr, active, next),
    }
}

/// Canonical decimal form of a U128 literal: the exact u128 value with no
/// leading zeros or sign.
fn validate_u128_literal(value: &str) -> Result<()> {
    let number = value
        .parse::<u128>()
        .map_err(|_| invalid("invalid u128 literal"))?;
    if number.to_string() != value {
        return Err(invalid("noncanonical u128 literal"));
    }
    Ok(())
}

/// Whether any sum-form node (a `some`/`none`/`ok`/`err` constructor, a
/// `try` propagation or a `match` statement) occurs in the statement tree.
/// Total and overflow-option forms admit none of them: sum values carry no
/// callable-boundary semantics there.
fn statements_contain_sum_forms(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::Let { initializer, .. } => expr_contains_sum_form(initializer),
        Statement::Block { statements } => statements_contain_sum_forms(statements),
        Statement::If { condition, then_branch, else_branch } =>
            expr_contains_sum_form(condition)
                || statements_contain_sum_forms(then_branch)
                || statements_contain_sum_forms(else_branch),
        Statement::Return { value } | Statement::Discard { value } =>
            expr_contains_sum_form(value),
        // A match statement is itself a sum form regardless of its arms'
        // contents.
        Statement::Match { .. } => true,
        // A temporary binding is not a sum form by itself; its initializer
        // decides.
        Statement::TempLet { initializer, .. } => expr_contains_sum_form(initializer),
        Statement::While { condition, body, measure } => {
            expr_contains_sum_form(condition)
                || expr_contains_sum_form(&measure.bound)
                || statements_contain_sum_forms(body)
        }
        Statement::Assign { place, value } => match place {
            Place::Local { .. } => expr_contains_sum_form(value),
            Place::Element { base, index } => {
                expr_contains_sum_form(base)
                    || expr_contains_sum_form(index)
                    || expr_contains_sum_form(value)
            }
        },
        Statement::For { iterator, body, .. } => {
            expr_contains_sum_form(iterator) || statements_contain_sum_forms(body)
        }
        Statement::Loop { body } => statements_contain_sum_forms(body),
        Statement::Break | Statement::Continue => false,
        Statement::Fail { .. } => false,
    })
}

/// Whether any record form (a record literal, a field access or a receiver
/// call) occurs in the statement tree, and whether any body surface carries
/// an exact record type. Non-ordinary callable forms have defined scalar
/// boundary semantics only in this increment, so record values and record
/// constructions fail closed there exactly like the sum forms.
fn statements_contain_record_forms(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::Let { initializer, .. } => expr_contains_record_form(initializer),
        Statement::Block { statements } => statements_contain_record_forms(statements),
        Statement::If { condition, then_branch, else_branch } =>
            expr_contains_record_form(condition)
                || statements_contain_record_forms(then_branch)
                || statements_contain_record_forms(else_branch),
        Statement::Return { value } | Statement::Discard { value } =>
            expr_contains_record_form(value),
        Statement::Match { scrutinee, arms, .. } =>
            expr_contains_record_form(scrutinee)
                || arms.iter().any(|arm| statements_contain_record_forms(&arm.statements)),
        Statement::TempLet { initializer, .. } => expr_contains_record_form(initializer),
        Statement::While { condition, body, measure } => {
            expr_contains_record_form(condition)
                || expr_contains_record_form(&measure.bound)
                || statements_contain_record_forms(body)
        }
        Statement::Assign { place, value } => match place {
            Place::Local { .. } => expr_contains_record_form(value),
            Place::Element { base, index } => {
                expr_contains_record_form(base)
                    || expr_contains_record_form(index)
                    || expr_contains_record_form(value)
            }
        },
        Statement::For { iterator, body, .. } => {
            expr_contains_record_form(iterator) || statements_contain_record_forms(body)
        }
        Statement::Loop { body } => statements_contain_record_forms(body),
        Statement::Break | Statement::Continue => false,
        Statement::Fail { .. } => false,
    })
}

fn expr_contains_record_form(expr: &Expression) -> bool {
    match expr {
        Expression::RecordLiteral { .. } | Expression::FieldAccess { .. }
        | Expression::MethodCall { .. } => true,
        Expression::Some { operand }
        | Expression::Ok { operand }
        | Expression::Err { operand } => expr_contains_record_form(operand),
        Expression::Await { operand } => expr_contains_record_form(operand),
        Expression::CallbackCall { arguments, .. } =>
            arguments.iter().any(expr_contains_record_form),
        Expression::Closure { statements, .. } => statements_contain_record_forms(statements),
        Expression::FromFn { pull } => {
            let Expression::Closure { statements, .. } = pull.as_ref() else {
                return false;
            };
            statements_contain_record_forms(statements)
        }
        Expression::IntoIter { operand } => expr_contains_record_form(operand),
        Expression::SimdLoad { operand, .. } | Expression::VectorFromArray { operand }
        | Expression::VectorToArray { operand } => expr_contains_record_form(operand),
        Expression::SimdAddSat { left, right, .. }
        | Expression::AsmXmmU64 { dst: left, src: right, .. }
        | Expression::AsmXmmV128 { dst: left, src: right, .. }
        | Expression::AsmRegU32 { dst: left, src: right, .. } => {
            expr_contains_record_form(left) || expr_contains_record_form(right)
        }
        Expression::SimdStore { destination, value, .. } => {
            expr_contains_record_form(destination) || expr_contains_record_form(value)
        }
        Expression::CpuSupports { .. } => false,
        Expression::IntegerConversion { operand, .. }
        | Expression::FloatNegate { operand }
        | Expression::FloatToBits { operand, .. }
        | Expression::FloatFromBits { operand, .. }
        | Expression::F80SignExponent { operand }
        | Expression::F80Significand { operand }
        | Expression::F80FromInteger { operand, .. }
        | Expression::F80ToInteger { operand, .. }
        | Expression::SomeInteger { operand, .. }
        | Expression::BitwiseNot { operand } | Expression::LogicalNot { operand }
        | Expression::WordShift { operand, .. }
        | Expression::DynamicWordShift { operand, .. } => expr_contains_record_form(operand),
        Expression::Compare { operator: _, left, right }
        | Expression::CheckedArithmetic { operator: _, left, right }
        | Expression::FloatArithmetic { operator: _, left, right }
        | Expression::FloatCompare { operator: _, left, right }
        | Expression::LogicalAnd { left, right }
        | Expression::LogicalOr { left, right }
        | Expression::BitwiseAnd { left, right }
        | Expression::BitwiseOr { left, right }
        | Expression::BitwiseXor { left, right } =>
            expr_contains_record_form(left) || expr_contains_record_form(right),
        Expression::GuardedFloat { operand, .. } | Expression::FloatCast { operand, .. }
        | Expression::WordCast { operand, .. }
        | Expression::SliceLen { operand } => expr_contains_record_form(operand),
        Expression::Index { base, index } => {
            expr_contains_record_form(base) || expr_contains_record_form(index)
        }
        Expression::RangeSlice { base, start, end } => {
            expr_contains_record_form(base)
                || expr_contains_record_form(start)
                || end.as_ref().is_some_and(|end| expr_contains_record_form(end))
        }
        Expression::Values { capacity } | Expression::TryValues { capacity } =>
            expr_contains_record_form(capacity),
        Expression::Push { owner, value } =>
            expr_contains_record_form(owner) || expr_contains_record_form(value),
        Expression::Pop { owner }
        | Expression::Len { owner }
        | Expression::Capacity { owner }
        | Expression::IntoValues { owner } | Expression::IntoUtf8 { owner } => expr_contains_record_form(owner),
        Expression::InterfaceCall { arguments, .. } =>
            arguments.iter().any(expr_contains_record_form),
        Expression::ArrayLiteral { elements, .. } => {
            elements.iter().any(expr_contains_record_form)
        }
        Expression::F80FromWords { sign_exponent, significand } =>
            expr_contains_record_form(sign_exponent)
                || expr_contains_record_form(significand),
        Expression::DirectCall { arguments, .. }
        | Expression::PackageCall { arguments, .. }
        | Expression::FloatDirectCall { arguments, .. } =>
            arguments.iter().any(expr_contains_record_form),
        Expression::Try { operand } => expr_contains_record_form(operand),
        Expression::None { .. } | Expression::OptionNone { .. } => false,
        Expression::Bool { .. }
        | Expression::I64 { .. }
        | Expression::Integer { .. }
        | Expression::FloatLiteral { .. }
        | Expression::Binding { .. }
        | Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } | Expression::LayoutQuery { .. }
        | Expression::U128 { .. } | Expression::ByteString { .. } => false,
        Expression::PrimitiveCall { operand, .. } => {
            operand.as_deref().is_some_and(expr_contains_record_form)
        }
    }
}

fn expr_contains_sum_form(expr: &Expression) -> bool {
    match expr {
        // The try node itself is a sum form; its operand is checked by the
        // body-result context rule, so no deeper walk is needed here.
        Expression::Try { .. } => true,
        Expression::Some { operand }
        | Expression::Ok { operand }
        | Expression::Err { operand } => expr_contains_sum_form(operand),
        Expression::None { .. } => true,
        Expression::Await { operand } => expr_contains_sum_form(operand),
        Expression::CallbackCall { arguments, .. } =>
            arguments.iter().any(expr_contains_sum_form),
        Expression::Closure { statements, .. } => statements_contain_sum_forms(statements),
        Expression::FromFn { pull } => {
            let Expression::Closure { statements, .. } = pull.as_ref() else {
                return false;
            };
            statements_contain_sum_forms(statements)
        }
        Expression::IntoIter { operand } => expr_contains_sum_form(operand),
        Expression::SimdLoad { operand, .. } | Expression::VectorFromArray { operand }
        | Expression::VectorToArray { operand } => expr_contains_sum_form(operand),
        Expression::SimdAddSat { left, right, .. }
        | Expression::AsmXmmU64 { dst: left, src: right, .. }
        | Expression::AsmXmmV128 { dst: left, src: right, .. }
        | Expression::AsmRegU32 { dst: left, src: right, .. } => {
            expr_contains_sum_form(left) || expr_contains_sum_form(right)
        }
        Expression::SimdStore { destination, value, .. } => {
            expr_contains_sum_form(destination) || expr_contains_sum_form(value)
        }
        Expression::CpuSupports { .. } => false,
        Expression::IntegerConversion { operand, .. }
        | Expression::FloatNegate { operand }
        | Expression::FloatToBits { operand, .. }
        | Expression::FloatFromBits { operand, .. }
        | Expression::F80SignExponent { operand }
        | Expression::F80Significand { operand }
        | Expression::F80FromInteger { operand, .. }
        | Expression::F80ToInteger { operand, .. }
        | Expression::SomeInteger { operand, .. }
        | Expression::BitwiseNot { operand } | Expression::LogicalNot { operand }
        | Expression::WordShift { operand, .. }
        | Expression::DynamicWordShift { operand, .. } => expr_contains_sum_form(operand),
        Expression::Compare { operator: _, left, right }
        | Expression::CheckedArithmetic { operator: _, left, right }
        | Expression::FloatArithmetic { operator: _, left, right }
        | Expression::FloatCompare { operator: _, left, right }
        | Expression::LogicalAnd { left, right }
        | Expression::LogicalOr { left, right }
        | Expression::BitwiseAnd { left, right }
        | Expression::BitwiseOr { left, right }
        | Expression::BitwiseXor { left, right } =>
            expr_contains_sum_form(left) || expr_contains_sum_form(right),
        Expression::GuardedFloat { operand, .. } | Expression::FloatCast { operand, .. }
        | Expression::WordCast { operand, .. }
        | Expression::SliceLen { operand } => expr_contains_sum_form(operand),
        Expression::Index { base, index } => {
            expr_contains_sum_form(base) || expr_contains_sum_form(index)
        }
        Expression::RangeSlice { base, start, end } => {
            expr_contains_sum_form(base)
                || expr_contains_sum_form(start)
                || end.as_ref().is_some_and(|end| expr_contains_sum_form(end))
        }
        Expression::Values { capacity } | Expression::TryValues { capacity } =>
            expr_contains_sum_form(capacity),
        Expression::Push { owner, value } =>
            expr_contains_sum_form(owner) || expr_contains_sum_form(value),
        Expression::Pop { owner }
        | Expression::Len { owner }
        | Expression::Capacity { owner }
        | Expression::IntoValues { owner } | Expression::IntoUtf8 { owner } => expr_contains_sum_form(owner),
        Expression::InterfaceCall { arguments, .. } =>
            arguments.iter().any(expr_contains_sum_form),
        Expression::ArrayLiteral { elements, .. } => {
            elements.iter().any(expr_contains_sum_form)
        }
        Expression::F80FromWords { sign_exponent, significand } =>
            expr_contains_sum_form(sign_exponent)
                || expr_contains_sum_form(significand),
        Expression::DirectCall { arguments, .. }
        | Expression::PackageCall { arguments, .. }
        | Expression::FloatDirectCall { arguments, .. } =>
            arguments.iter().any(expr_contains_sum_form),
        Expression::RecordLiteral { fields, .. } =>
            fields.iter().any(|field| expr_contains_sum_form(&field.value)),
        Expression::FieldAccess { base, .. } => expr_contains_sum_form(base),
        Expression::MethodCall { receiver, arguments, .. } =>
            expr_contains_sum_form(receiver) || arguments.iter().any(expr_contains_sum_form),
        Expression::OptionNone { .. } => false,
        Expression::Bool { .. }
        | Expression::I64 { .. }
        | Expression::Integer { .. }
        | Expression::FloatLiteral { .. }
        | Expression::Binding { .. }
        | Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } | Expression::LayoutQuery { .. }
        | Expression::U128 { .. } | Expression::ByteString { .. } => false,
        Expression::PrimitiveCall { operand, .. } => {
            operand.as_deref().is_some_and(expr_contains_sum_form)
        }
    }
}

/// One traversal of a statement tree collecting its callable-boundary
/// facts: whether any `await` occurs (including inside closures), the
/// callback-parameter references with their call counts, and whether any
/// await, callback call or closure occurs at all — the callable-boundary
/// runtime forms that total and overflow-option bodies reject.
#[derive(Default)]
struct BoundaryFacts {
    awaits: usize,
    callback_calls: BTreeMap<u32, usize>,
    boundary_forms: bool,
}

impl BoundaryFacts {
    fn scan(statements: &[Statement]) -> Self {
        let mut facts = Self::default();
        facts.statements(statements);
        facts
    }

    fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            match statement {
                Statement::Let { initializer, .. } => self.expr(initializer),
                Statement::Block { statements } => self.statements(statements),
                Statement::If { condition, then_branch, else_branch } => {
                    self.expr(condition);
                    self.statements(then_branch);
                    self.statements(else_branch);
                }
                Statement::Return { value } | Statement::Discard { value } => self.expr(value),
                Statement::Match { scrutinee, arms, .. } => {
                    self.expr(scrutinee);
                    for arm in arms {
                        self.statements(&arm.statements);
                    }
                }
                Statement::TempLet { initializer, .. } => self.expr(initializer),
                Statement::While { condition, body, measure } => {
                    self.expr(condition);
                    self.expr(&measure.bound);
                    self.statements(body);
                }
                Statement::Assign { place, value } => {
                    if let Place::Element { base, index } = place {
                        self.expr(base);
                        self.expr(index);
                    }
                    self.expr(value);
                }
                Statement::For { iterator, body, .. } => {
                    self.expr(iterator);
                    self.statements(body);
                }
                Statement::Loop { body } => self.statements(body),
                Statement::Break | Statement::Continue | Statement::Fail { .. } => {}
            }
        }
    }

    fn expr(&mut self, expr: &Expression) {
        match expr {
            Expression::Await { operand } => {
                self.awaits += 1;
                self.boundary_forms = true;
                self.expr(operand);
            }
            Expression::RangeSlice { base, start, end } => {
                self.expr(base);
                self.expr(start);
                if let Some(end) = end {
                    self.expr(end);
                }
            }
            // The allocation operations carry runtime mutation effects and
            // the interface calls cross a body-typed call boundary; total
            // and overflow-option proof forms reject them exactly like the
            // other callable-boundary runtime forms.
            Expression::Values { capacity } | Expression::TryValues { capacity } => {
                self.boundary_forms = true;
                self.expr(capacity);
            }
            Expression::Push { owner, value } => {
                self.boundary_forms = true;
                self.expr(owner);
                self.expr(value);
            }
            Expression::Pop { owner }
            | Expression::Len { owner }
            | Expression::Capacity { owner }
            | Expression::IntoValues { owner } | Expression::IntoUtf8 { owner } => {
                self.boundary_forms = true;
                self.expr(owner);
            }
            Expression::InterfaceCall { arguments, .. } => {
                self.boundary_forms = true;
                for argument in arguments {
                    self.expr(argument);
                }
            }
            Expression::CallbackCall { parameter, arguments } => {
                *self.callback_calls.entry(*parameter).or_default() += 1;
                self.boundary_forms = true;
                for argument in arguments {
                    self.expr(argument);
                }
            }
            Expression::Closure { statements, .. } => {
                self.boundary_forms = true;
                self.statements(statements);
            }
            // The from_fn pull is a closure and carries the boundary form;
            // the into_iter consumption moves an owned value like the
            // allocation operations.
            Expression::FromFn { pull } => {
                self.boundary_forms = true;
                let Expression::Closure { statements, .. } = pull.as_ref() else {
                    return;
                };
                self.statements(statements);
            }
            Expression::IntoIter { operand } => {
                self.boundary_forms = true;
                self.expr(operand);
            }
            // The SIMD family is a value computation: its nodes are not
            // callable-boundary forms, and only their operands recurse.
            Expression::SimdLoad { operand, .. } | Expression::VectorFromArray { operand }
            | Expression::VectorToArray { operand } => self.expr(operand),
            Expression::SimdAddSat { left, right, .. }
            | Expression::AsmXmmU64 { dst: left, src: right, .. }
            | Expression::AsmXmmV128 { dst: left, src: right, .. }
            | Expression::AsmRegU32 { dst: left, src: right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            Expression::SimdStore { destination, value, .. } => {
                self.expr(destination);
                self.expr(value);
            }
            Expression::CpuSupports { .. } => {}
            Expression::Try { operand }
            | Expression::Some { operand }
            | Expression::Ok { operand }
            | Expression::Err { operand }
            | Expression::IntegerConversion { operand, .. }
            | Expression::FloatNegate { operand }
            | Expression::FloatToBits { operand, .. }
            | Expression::FloatFromBits { operand, .. }
            | Expression::F80SignExponent { operand }
            | Expression::F80Significand { operand }
            | Expression::F80FromInteger { operand, .. }
            | Expression::F80ToInteger { operand, .. }
            | Expression::SomeInteger { operand, .. }
            | Expression::BitwiseNot { operand } | Expression::LogicalNot { operand }
            | Expression::WordShift { operand, .. }
            | Expression::DynamicWordShift { operand, .. }
            | Expression::GuardedFloat { operand, .. } | Expression::FloatCast { operand, .. }
            | Expression::WordCast { operand, .. }
            | Expression::SliceLen { operand } => self.expr(operand),
            Expression::Index { base, index } => {
                self.expr(base);
                self.expr(index);
            }
            Expression::ArrayLiteral { elements, .. } => {
                for element in elements {
                    self.expr(element);
                }
            }
            Expression::Compare { operator: _, left, right }
            | Expression::CheckedArithmetic { operator: _, left, right }
            | Expression::FloatArithmetic { operator: _, left, right }
            | Expression::FloatCompare { operator: _, left, right }
            | Expression::LogicalAnd { left, right }
            | Expression::LogicalOr { left, right }
            | Expression::BitwiseAnd { left, right }
            | Expression::BitwiseOr { left, right }
            | Expression::BitwiseXor { left, right } => {
                self.expr(left);
                self.expr(right);
            }
            Expression::F80FromWords { sign_exponent, significand } => {
                self.expr(sign_exponent);
                self.expr(significand);
            }
            Expression::DirectCall { arguments, .. }
            | Expression::PackageCall { arguments, .. }
            | Expression::FloatDirectCall { arguments, .. } => {
                for argument in arguments {
                    self.expr(argument);
                }
            }
            Expression::RecordLiteral { fields, .. } => {
                for field in fields {
                    self.expr(&field.value);
                }
            }
            Expression::FieldAccess { base, .. } => self.expr(base),
            Expression::MethodCall { receiver, arguments, .. } => {
                self.expr(receiver);
                for argument in arguments {
                    self.expr(argument);
                }
            }
            Expression::Bool { .. }
            | Expression::I64 { .. }
            | Expression::Integer { .. }
            | Expression::FloatLiteral { .. }
            | Expression::Binding { .. }
            | Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } | Expression::LayoutQuery { .. }
            | Expression::U128 { .. } | Expression::ByteString { .. }
            | Expression::None { .. }
            | Expression::OptionNone { .. } => {}
            Expression::PrimitiveCall { operand, .. } => {
                if let Some(operand) = operand {
                    self.expr(operand);
                }
            }
        }
    }
}

/// Fail closed on any type-variable spelling the canonical sequence does not
/// carry. The wire decode already restricts the variable spellings, so this
/// walk is the admission backstop over constructed bodies: a type variable
/// outside the canonical sequence could never round-trip, and computing a
/// BodyHash for it would be a hash over an unrepresentable body.
fn check_type_variable_tree(ty: &BodyType) -> Result<()> {
    match ty {
        BodyType::Utf8 | BodyType::MutText | BodyType::Text => Err(invalid("text types require a checked text body")),
        BodyType::LaunchArgs => Err(invalid("LaunchArgs is restricted to ordinary startup dispatch")),
        BodyType::DependentBytes { .. } => Err(invalid("dependent buffers are restricted to returning package calls")),
        BodyType::ScopedStatOutput => Err(invalid("stat output requires an exact returning ABI call")),
        BodyType::ScopedCString => Err(invalid("scoped CString requires an exact returning ABI call")),
        BodyType::Computation(_) => Err(invalid("a cold computation may only be inferred at a local binding")),
        BodyType::CheckedScalarError => Err(invalid("checked error payloads are inferred only at an outcome match")),
        BodyType::AbiResult | BodyType::Never | BodyType::CMutPtrI32 => {
            Err(invalid("primitive result types are restricted to their registered wrapper"))
        }
        BodyType::SharedInput => Err(invalid("shared input requires a checked generic call header")),
        BodyType::TypeVar { name } => {
            if !CANONICAL_TYPE_VARIABLES.contains(&name.as_str()) {
                return Err(invalid(format!(
                    "the type variable spelling '{name}' is not a canonical variable spelling"
                )));
            }
            Ok(())
        }
        BodyType::Option(payload) => check_type_variable_tree(payload),
        BodyType::Result(ok, err)
            if matches!(ok.as_ref(), BodyType::Record(_)) || matches!(err.as_ref(), BodyType::Record(_)) =>
        {
            Err(invalid("record Results require top-level checked record moves"))
        }
        BodyType::Result(ok, err) => {
            check_type_variable_tree(ok)?;
            check_type_variable_tree(err)
        }
        BodyType::Sequence { element, .. } | BodyType::Array { element, .. }
        | BodyType::Vector { element, .. } | BodyType::Iterator { element, .. }
        | BodyType::Owner { element, .. } => check_type_variable_tree(element),
        BodyType::Callable { mutable: _, input, result } => {
            check_type_variable_tree(input)?;
            check_type_variable_tree(result)
        }
        BodyType::Scalar(_) | BodyType::Float(_) | BodyType::U128 | BodyType::Unit
        | BodyType::Record(_) => Ok(()),
    }
}

/// Walk one body's whole type surface — the parameters, the result and every
/// type-carrying node in the statement tree — and fail closed on a
/// noncanonical type-variable spelling. The recursion mirrors the boundary
/// scan: closures validate through their own statement walk.
fn check_body_type_variables(
    parameters: &[BodyType],
    result: &BodyType,
    statements: &[Statement],
) -> Result<()> {
    let parameters = if shared_sum_header(parameters, result) {
        &parameters[1..]
    } else { parameters };
    for parameter in parameters {
        check_type_variable_tree(parameter)?;
    }
    check_type_variable_tree(result)?;
    check_statement_type_variables(statements)
}

fn check_statement_type_variables(statements: &[Statement]) -> Result<()> {
    for statement in statements {
        match statement {
            Statement::Let { ty: BodyType::Computation(_), initializer, .. } => {
                check_expression_type_variables(initializer)?;
            }
            Statement::Let { ty, initializer, .. } | Statement::TempLet { ty, initializer, .. } => {
                check_type_variable_tree(ty)?;
                check_expression_type_variables(initializer)?;
            }
            Statement::Block { statements } => check_statement_type_variables(statements)?,
            Statement::If { condition, then_branch, else_branch } => {
                check_expression_type_variables(condition)?;
                check_statement_type_variables(then_branch)?;
                check_statement_type_variables(else_branch)?;
            }
            Statement::Return { value } | Statement::Discard { value } => {
                check_expression_type_variables(value)?;
            }
            Statement::Match { scrutinee, arms, .. } => {
                check_expression_type_variables(scrutinee)?;
                for arm in arms {
                    check_statement_type_variables(&arm.statements)?;
                }
            }
            Statement::While { condition, body, measure } => {
                check_expression_type_variables(condition)?;
                check_expression_type_variables(&measure.bound)?;
                check_statement_type_variables(body)?;
            }
            Statement::Assign { place, value } => {
                if let Place::Element { base, index } = place {
                    check_expression_type_variables(base)?;
                    check_expression_type_variables(index)?;
                }
                check_expression_type_variables(value)?;
            }
            Statement::For { iterator, body, .. } => {
                check_expression_type_variables(iterator)?;
                check_statement_type_variables(body)?;
            }
            Statement::Loop { body } => check_statement_type_variables(body)?,
            Statement::Break | Statement::Continue | Statement::Fail { .. } => {}
        }
    }
    Ok(())
}

fn check_expression_type_variables(expr: &Expression) -> Result<()> {
    match expr {
        Expression::FieldAccess { base, ty, .. } => {
            check_type_variable_tree(ty)?;
            check_expression_type_variables(base)
        }
        // The resolved call signatures cross an authorized concrete-callee
        // boundary: a type variable there would type a call the callee's
        // concrete signature never declared, so the signatures are checked
        // whole (the scalar signatures cannot carry one at all).
        Expression::MethodCall { receiver, signature, arguments, .. } => {
            check_resolved_signature_type_variables(signature)?;
            check_expression_type_variables(receiver)?;
            for argument in arguments {
                check_expression_type_variables(argument)?;
            }
            Ok(())
        }
        Expression::InterfaceCall { signature, arguments, .. } => {
            check_resolved_signature_type_variables(signature)?;
            for argument in arguments {
                check_expression_type_variables(argument)?;
            }
            Ok(())
        }
        Expression::None { payload } => check_type_variable_tree(payload),
        Expression::Closure { parameters, result, statements, .. } => {
            for parameter in parameters {
                check_type_variable_tree(&parameter.ty)?;
            }
            check_type_variable_tree(result)?;
            check_statement_type_variables(statements)
        }
        Expression::FloatDirectCall { signature, arguments, .. } => {
            for parameter in &signature.parameters {
                check_type_variable_tree(parameter)?;
            }
            check_type_variable_tree(&signature.result)?;
            for argument in arguments {
                check_expression_type_variables(argument)?;
            }
            Ok(())
        }
        Expression::PrimitiveCall { operand, arguments, result, .. } => {
            if !arguments.is_empty() {
                return Err(invalid("primitive arguments require a registered multi-input wrapper"));
            }
            check_type_variable_tree(result)?;
            if let Some(operand) = operand {
                check_expression_type_variables(operand)?;
            }
            Ok(())
        }
        Expression::SimdLoad { ty, operand, .. } => {
            check_type_variable_tree(ty)?;
            check_expression_type_variables(operand)
        }
        Expression::SimdAddSat { ty, left, right, .. } => {
            check_type_variable_tree(ty)?;
            check_expression_type_variables(left)?;
            check_expression_type_variables(right)
        }
        Expression::SimdStore { ty, destination, value, .. } => {
            check_type_variable_tree(ty)?;
            check_expression_type_variables(destination)?;
            check_expression_type_variables(value)
        }
        Expression::FromFn { pull } => check_expression_type_variables(pull),
        Expression::RecordLiteral { fields, .. } => {
            for field in fields {
                check_type_variable_tree(&field.ty)?;
                check_expression_type_variables(&field.value)?;
            }
            Ok(())
        }
        Expression::RangeSlice { base, start, end } => {
            check_expression_type_variables(base)?;
            check_expression_type_variables(start)?;
            if let Some(end) = end {
                check_expression_type_variables(end)?;
            }
            Ok(())
        }
        Expression::Await { operand } | Expression::Try { operand }
        | Expression::Some { operand } | Expression::Ok { operand }
        | Expression::Err { operand } | Expression::IntoIter { operand }
        | Expression::VectorFromArray { operand } | Expression::VectorToArray { operand }
        | Expression::IntegerConversion { operand, .. } | Expression::FloatNegate { operand }
        | Expression::FloatToBits { operand, .. } | Expression::FloatFromBits { operand, .. }
        | Expression::F80SignExponent { operand } | Expression::F80Significand { operand }
        | Expression::F80FromInteger { operand, .. } | Expression::F80ToInteger { operand, .. }
        | Expression::SomeInteger { operand, .. } | Expression::BitwiseNot { operand } | Expression::LogicalNot { operand }
        | Expression::WordShift { operand, .. } | Expression::GuardedFloat { operand, .. } | Expression::FloatCast { operand, .. }
        | Expression::WordCast { operand, .. } | Expression::SliceLen { operand } => {
            check_expression_type_variables(operand)
        }
        Expression::DynamicWordShift { operand, count, .. } => {
            check_expression_type_variables(operand)?;
            check_expression_type_variables(count)
        }
        Expression::Index { base, index } => {
            check_expression_type_variables(base)?;
            check_expression_type_variables(index)
        }
        Expression::ArrayLiteral { elements, .. } => {
            for element in elements {
                check_expression_type_variables(element)?;
            }
            Ok(())
        }
        Expression::Compare { left, right, .. } | Expression::CheckedArithmetic { left, right, .. }
        | Expression::FloatArithmetic { left, right, .. } | Expression::FloatCompare { left, right, .. }
        | Expression::LogicalAnd { left, right } | Expression::LogicalOr { left, right }
        | Expression::BitwiseAnd { left, right } | Expression::BitwiseOr { left, right }
        | Expression::BitwiseXor { left, right } => {
            check_expression_type_variables(left)?;
            check_expression_type_variables(right)
        }
        Expression::F80FromWords { sign_exponent, significand } => {
            check_expression_type_variables(sign_exponent)?;
            check_expression_type_variables(significand)
        }
        Expression::DirectCall { arguments, .. } | Expression::PackageCall { arguments, .. } => {
            for argument in arguments {
                check_expression_type_variables(argument)?;
            }
            Ok(())
        }
        Expression::AsmXmmU64 { dst, src, .. } | Expression::AsmXmmV128 { dst, src, .. }
        | Expression::AsmRegU32 { dst, src, .. } => {
            check_expression_type_variables(dst)?;
            check_expression_type_variables(src)
        }
        Expression::Values { capacity } | Expression::TryValues { capacity } => {
            check_expression_type_variables(capacity)
        }
        Expression::Push { owner, value } => {
            check_expression_type_variables(owner)?;
            check_expression_type_variables(value)
        }
        Expression::Pop { owner } | Expression::Len { owner }
        | Expression::Capacity { owner } | Expression::IntoValues { owner } | Expression::IntoUtf8 { owner } => {
            check_expression_type_variables(owner)
        }
        Expression::CallbackCall { parameter: _, arguments } => {
            for argument in arguments {
                check_expression_type_variables(argument)?;
            }
            Ok(())
        }
        Expression::Bool { .. } | Expression::I64 { .. } | Expression::Integer { .. }
        | Expression::FloatLiteral { .. } | Expression::Binding { .. }
        | Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } | Expression::LayoutQuery { .. } | Expression::U128 { .. } | Expression::ByteString { .. }
        | Expression::OptionNone { .. } | Expression::CpuSupports { .. } => Ok(()),
    }
}

/// The resolved-boundary call signatures carry body-surface types: fail
/// closed on a type variable, because the callee's exact signature is
/// concrete (generic callees fail closed at the catalog boundary) and a
/// variable here would type a call the callee never declared.
fn check_resolved_signature_type_variables(signature: &RecordCallSignature) -> Result<()> {
    for parameter in &signature.parameters {
        check_type_variable_tree(parameter)?;
    }
    check_type_variable_tree(&signature.result)
}
/// propagated `None`/`Err` value becomes the body's return value, so the
/// operand's sum type must equal it exactly. A payload mismatch fails
/// closed. Nested operands recurse.
fn check_try_context(
    expr: &Expression,
    active: &BTreeMap<u32, BodyType>,
    next: &mut BindingIds,
    result: &BodyType,
) -> Result<()> {
    let recurse = |expr: &Expression, next: &mut BindingIds| check_try_context(expr, active, next, result);
    match expr {
        Expression::Try { operand } => {
            let operand_type = expr_type(operand, active, next)?;
            if &operand_type != result {
                return Err(invalid(
                    "try must propagate the body result sum type (payload mismatch)",
                ));
            }
            recurse(operand, next)
        }
        Expression::Some { operand }
        | Expression::Ok { operand }
        | Expression::Err { operand }
        | Expression::IntegerConversion { operand, .. }
        | Expression::FloatNegate { operand }
        | Expression::FloatToBits { operand, .. }
        | Expression::FloatFromBits { operand, .. }
        | Expression::F80SignExponent { operand }
        | Expression::F80Significand { operand }
        | Expression::F80FromInteger { operand, .. }
        | Expression::F80ToInteger { operand, .. }
        | Expression::SomeInteger { operand, .. }
        | Expression::BitwiseNot { operand } | Expression::LogicalNot { operand }
        | Expression::WordShift { operand, .. }
        | Expression::DynamicWordShift { operand, .. }
        | Expression::SliceLen { operand }
        | Expression::Await { operand } => recurse(operand, next),
        Expression::Index { base, index } => {
            recurse(base, next)?;
            recurse(index, next)
        }
        Expression::RangeSlice { base, start, end } => {
            recurse(base, next)?;
            recurse(start, next)?;
            if let Some(end) = end {
                recurse(end, next)?;
            }
            Ok(())
        }
        Expression::Values { capacity } | Expression::TryValues { capacity } => {
            recurse(capacity, next)
        }
        Expression::Push { owner, value } => {
            recurse(owner, next)?;
            recurse(value, next)
        }
        Expression::Pop { owner }
        | Expression::Len { owner }
        | Expression::Capacity { owner }
        | Expression::IntoValues { owner } | Expression::IntoUtf8 { owner } => recurse(owner, next),
        Expression::InterfaceCall { arguments, .. } => {
            for argument in arguments {
                recurse(argument, next)?;
            }
            Ok(())
        }
        Expression::ArrayLiteral { elements, .. } => {
            for element in elements {
                recurse(element, next)?;
            }
            Ok(())
        }
        Expression::CallbackCall { arguments, .. } => {
            for argument in arguments {
                recurse(argument, next)?;
            }
            Ok(())
        }
        // A closure body's try contexts were checked against the closure's
        // own result during its validation; the outer result never applies.
        // The from_fn pull is a closure and carries its own contexts the
        // same way.
        Expression::Closure { .. } | Expression::FromFn { .. } => Ok(()),
        Expression::IntoIter { operand } => recurse(operand, next),
        Expression::SimdLoad { operand, .. } | Expression::VectorFromArray { operand }
        | Expression::VectorToArray { operand } => recurse(operand, next),
        Expression::SimdAddSat { left, right, .. }
        | Expression::AsmXmmU64 { dst: left, src: right, .. }
        | Expression::AsmXmmV128 { dst: left, src: right, .. }
        | Expression::AsmRegU32 { dst: left, src: right, .. } => {
            recurse(left, next)?;
            recurse(right, next)
        }
        Expression::SimdStore { destination, value, .. } => {
            recurse(destination, next)?;
            recurse(value, next)
        }
        Expression::CpuSupports { .. } => Ok(()),
        Expression::Compare { operator: _, left, right }
        | Expression::CheckedArithmetic { operator: _, left, right }
        | Expression::FloatArithmetic { operator: _, left, right }
        | Expression::FloatCompare { operator: _, left, right }
        | Expression::LogicalAnd { left, right }
        | Expression::LogicalOr { left, right }
        | Expression::BitwiseAnd { left, right }
        | Expression::BitwiseOr { left, right }
        | Expression::BitwiseXor { left, right } => {
            recurse(left, next)?;
            recurse(right, next)
        }
        Expression::GuardedFloat { operand, .. } | Expression::FloatCast { operand, .. }
        | Expression::WordCast { operand, .. } => recurse(operand, next),
        Expression::F80FromWords { sign_exponent, significand } => {
            recurse(sign_exponent, next)?;
            recurse(significand, next)
        }
        Expression::DirectCall { arguments, .. }
        | Expression::PackageCall { arguments, .. }
        | Expression::FloatDirectCall { arguments, .. } => {
            for argument in arguments {
                recurse(argument, next)?;
            }
            Ok(())
        }
        Expression::RecordLiteral { fields, .. } => {
            for field in fields {
                recurse(&field.value, next)?;
            }
            Ok(())
        }
        Expression::FieldAccess { base, .. } => recurse(base, next),
        Expression::MethodCall { receiver, arguments, .. } => {
            recurse(receiver, next)?;
            for argument in arguments {
                recurse(argument, next)?;
            }
            Ok(())
        }
        Expression::Bool { .. }
        | Expression::I64 { .. }
        | Expression::Integer { .. }
        | Expression::FloatLiteral { .. }
        | Expression::Binding { .. }
        | Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } | Expression::LayoutQuery { .. }
        | Expression::U128 { .. } | Expression::ByteString { .. }
        | Expression::None { .. }
        | Expression::OptionNone { .. } => Ok(()),
        Expression::PrimitiveCall { operand, .. } => match operand {
            Some(operand) => check_try_context(operand, active, next, result),
            None => Ok(()),
        },
    }
}

/// Validate one closure against its enclosing scope. Captures reference
/// active outer bindings, the parameter identifiers continue the body's
/// canonical sequence, the statements must exit on every path with try and
/// sum contexts checked against the closure's own result, and the capture
/// set must match the used outer bindings exactly: capture happens by use
/// exactly as in Rust, so an unused capture and an undeclared outer
/// reference both fail closed. Awaits inside closures fail closed
/// regardless of the enclosing body's callable kind.
fn validate_closure(
    captures: &[Capture],
    parameters: &[ClosureParameter],
    result: &BodyType,
    statements: &[Statement],
    active: &BTreeMap<u32, BodyType>,
    next: &mut BindingIds,
) -> Result<()> {
    let mut declared = BTreeSet::new();
    for capture in captures {
        if !declared.insert(capture.id) {
            return Err(invalid("duplicate closure capture"));
        }
        if !active.contains_key(&capture.id) {
            return Err(invalid("closure capture outside the lexical scope"));
        }
    }
    if matches!(result, BodyType::Callable { .. }) {
        return Err(invalid("callback types are not admitted as closure results"));
    }
    let mut inner = active.clone();
    for parameter in parameters {
        if matches!(parameter.ty, BodyType::Callable { .. }) {
            return Err(invalid("callback types are not admitted as closure parameters"));
        }
        if parameter.id != next_id(next)? {
            return Err(invalid("noncanonical closure parameter identifier"));
        }
        inner.insert(parameter.id, parameter.ty.clone());
    }
    if BoundaryFacts::scan(statements).awaits > 0 {
        return Err(invalid("await requires an async function body outside closures"));
    }
    // The from_fn constructor stays outside closures (increment 3): a
    // closure-nested iterator is a constructor shape whose consumption
    // semantics — what pulling an enclosing pull does to the nested
    // iterator's retained state — have no defined story in this fragment,
    // and no admitted node consumes an iterator yet. Every nested closure
    // validates itself, so the scan covers the closure's own statements
    // only.
    if statements_contain_from_fn(statements) {
        return Err(invalid("a from_fn constructor is not admitted inside a closure"));
    }
    if !validate_block(statements, &mut inner, next, result, None, &mut 0, true)? {
        return Err(invalid("closure must exit on every path"));
    }
    let (used, owned) = closure_binding_scan(statements);
    let owned: BTreeSet<u32> = owned.into_iter()
        .chain(parameters.iter().map(|parameter| parameter.id))
        .collect();
    for id in &used {
        if !owned.contains(id) && !declared.contains(id) {
            return Err(invalid(
                "closure references an outer binding without a declared capture",
            ));
        }
    }
    for id in &declared {
        if !used.contains(id) {
            return Err(invalid("closure captures a binding it never uses"));
        }
    }
    Ok(())
}

/// Collect the bindings one closure body uses and owns. `used` gathers the
/// binding identifiers referenced outside nested closures plus the capture
/// declarations of nested closures — a nested capture keeps the enclosing
/// binding live — and `owned` gathers this closure's own parameter and
/// local identifiers. Nested closure interiors contribute no uses or owners
/// of their own; they are validated recursively against their own scope.
fn closure_binding_scan(statements: &[Statement]) -> (BTreeSet<u32>, BTreeSet<u32>) {
    let mut scan = ClosureBindingScan::default();
    scan.statements(statements);
    (scan.used, scan.owned)
}

#[derive(Default)]
struct ClosureBindingScan {
    used: BTreeSet<u32>,
    owned: BTreeSet<u32>,
}

impl ClosureBindingScan {
    fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            match statement {
                Statement::Let { id, initializer, .. } => {
                    self.owned.insert(*id);
                    self.expr(initializer);
                }
                Statement::Block { statements } => self.statements(statements),
                Statement::If { condition, then_branch, else_branch } => {
                    self.expr(condition);
                    self.statements(then_branch);
                    self.statements(else_branch);
                }
                Statement::Return { value } | Statement::Discard { value } => self.expr(value),
                Statement::Match { scrutinee, arms, .. } => {
                    self.expr(scrutinee);
                    for arm in arms {
                        self.pattern(&arm.pattern);
                        self.statements(&arm.statements);
                    }
                }
                Statement::TempLet { id, initializer, .. } => {
                    self.owned.insert(*id);
                    self.expr(initializer);
                }
                Statement::While { condition, body, measure } => {
                    self.expr(condition);
                    self.expr(&measure.bound);
                    self.statements(body);
                }
                Statement::Assign { place, value } => {
                    // An assigned binding is a use: an own local keeps its
                    // owner, an outer binding requires its declared capture.
                    if let Place::Local { id } = place {
                        self.used.insert(*id);
                    }
                    if let Place::Element { base, index } = place {
                        self.expr(base);
                        self.expr(index);
                    }
                    self.expr(value);
                }
                Statement::For { iterator, pattern, body } => {
                    self.expr(iterator);
                    self.pattern(pattern);
                    self.statements(body);
                }
                Statement::Loop { body } => self.statements(body),
                Statement::Break | Statement::Continue | Statement::Fail { .. } => {}
            }
        }
    }

    fn pattern(&mut self, pattern: &Pattern) {
        match pattern {
            Pattern::Binding { id } => {
                self.owned.insert(*id);
            }
            Pattern::Some { payload }
            | Pattern::Ok { payload }
            | Pattern::Err { payload } => self.pattern(payload),
            Pattern::Wildcard | Pattern::None | Pattern::ByteRanges { .. } | Pattern::ByteString { .. } => {}
        }
    }

    fn expr(&mut self, expr: &Expression) {
        match expr {
            Expression::Binding { id } => {
                self.used.insert(*id);
            }
            Expression::CallbackCall { parameter, arguments } => {
                self.used.insert(*parameter);
                for argument in arguments {
                    self.expr(argument);
                }
            }
            Expression::Closure { captures, .. } => {
                for capture in captures {
                    self.used.insert(capture.id);
                }
            }
            // The from_fn pull is a closure of its own: its captures keep
            // the enclosing bindings live exactly like a nested closure's.
            Expression::FromFn { pull } => {
                let Expression::Closure { captures, .. } = pull.as_ref() else {
                    return;
                };
                for capture in captures {
                    self.used.insert(capture.id);
                }
            }
            Expression::IntoIter { operand } => self.expr(operand),
            Expression::SimdLoad { operand, .. } | Expression::VectorFromArray { operand }
            | Expression::VectorToArray { operand } => self.expr(operand),
            Expression::SimdAddSat { left, right, .. }
            | Expression::AsmXmmU64 { dst: left, src: right, .. }
            | Expression::AsmXmmV128 { dst: left, src: right, .. }
            | Expression::AsmRegU32 { dst: left, src: right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            Expression::SimdStore { destination, value, .. } => {
                self.expr(destination);
                self.expr(value);
            }
            Expression::CpuSupports { .. } => {}
            Expression::Await { operand }
            | Expression::Try { operand }
            | Expression::Some { operand }
            | Expression::Ok { operand }
            | Expression::Err { operand }
            | Expression::IntegerConversion { operand, .. }
            | Expression::FloatNegate { operand }
            | Expression::FloatToBits { operand, .. }
            | Expression::FloatFromBits { operand, .. }
            | Expression::F80SignExponent { operand }
            | Expression::F80Significand { operand }
            | Expression::F80FromInteger { operand, .. }
            | Expression::F80ToInteger { operand, .. }
            | Expression::SomeInteger { operand, .. }
            | Expression::BitwiseNot { operand } | Expression::LogicalNot { operand }
            | Expression::WordShift { operand, .. }
            | Expression::DynamicWordShift { operand, .. }
            | Expression::GuardedFloat { operand, .. } | Expression::FloatCast { operand, .. }
            | Expression::WordCast { operand, .. }
            | Expression::SliceLen { operand } => self.expr(operand),
            Expression::Index { base, index } => {
                self.expr(base);
                self.expr(index);
            }
            Expression::RangeSlice { base, start, end } => {
                self.expr(base);
                self.expr(start);
                if let Some(end) = end {
                    self.expr(end);
                }
            }
            Expression::Values { capacity } | Expression::TryValues { capacity } => {
                self.expr(capacity);
            }
            Expression::Push { owner, value } => {
                self.expr(owner);
                self.expr(value);
            }
            Expression::Pop { owner }
            | Expression::Len { owner }
            | Expression::Capacity { owner }
            | Expression::IntoValues { owner } | Expression::IntoUtf8 { owner } => self.expr(owner),
            Expression::InterfaceCall { arguments, .. } => {
                for argument in arguments {
                    self.expr(argument);
                }
            }
            Expression::ArrayLiteral { elements, .. } => {
                for element in elements {
                    self.expr(element);
                }
            }
            Expression::Compare { operator: _, left, right }
            | Expression::CheckedArithmetic { operator: _, left, right }
            | Expression::FloatArithmetic { operator: _, left, right }
            | Expression::FloatCompare { operator: _, left, right }
            | Expression::LogicalAnd { left, right }
            | Expression::LogicalOr { left, right }
            | Expression::BitwiseAnd { left, right }
            | Expression::BitwiseOr { left, right }
            | Expression::BitwiseXor { left, right } => {
                self.expr(left);
                self.expr(right);
            }
            Expression::F80FromWords { sign_exponent, significand } => {
                self.expr(sign_exponent);
                self.expr(significand);
            }
            Expression::DirectCall { arguments, .. }
            | Expression::PackageCall { arguments, .. }
            | Expression::FloatDirectCall { arguments, .. } => {
                for argument in arguments {
                    self.expr(argument);
                }
            }
            Expression::RecordLiteral { fields, .. } => {
                for field in fields {
                    self.expr(&field.value);
                }
            }
            Expression::FieldAccess { base, .. } => self.expr(base),
            Expression::MethodCall { receiver, arguments, .. } => {
                self.expr(receiver);
                for argument in arguments {
                    self.expr(argument);
                }
            }
            Expression::Bool { .. }
            | Expression::I64 { .. }
            | Expression::Integer { .. }
            | Expression::FloatLiteral { .. }
            | Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } | Expression::LayoutQuery { .. }
            | Expression::U128 { .. } | Expression::ByteString { .. }
            | Expression::None { .. }
            | Expression::OptionNone { .. } => {}
            Expression::PrimitiveCall { operand, .. } => {
                if let Some(operand) = operand {
                    self.expr(operand);
                }
            }
        }
    }
}

/// A closure value carries no body-surface type of its own, so every
/// position that would type it — bindings, returns, call and await
/// operands, closure parameters — conflates the closure with its result
/// type and fails closed. The admitted position is the discarded
/// statement's own value, recursively including closure bodies.
fn check_closure_positions(statements: &[Statement]) -> Result<()> {
    for statement in statements {
        match statement {
            Statement::Let { initializer, .. } => {
                closure_position(initializer, false)?;
            }
            Statement::Discard { value } => closure_position(value, true)?,
            Statement::Return { value } => closure_position(value, false)?,
            Statement::If { condition, then_branch, else_branch } => {
                closure_position(condition, false)?;
                check_closure_positions(then_branch)?;
                check_closure_positions(else_branch)?;
            }
            Statement::Match { scrutinee, arms, .. } => {
                closure_position(scrutinee, false)?;
                for arm in arms {
                    check_closure_positions(&arm.statements)?;
                }
            }
            Statement::TempLet { initializer, .. } => closure_position(initializer, false)?,
            Statement::Block { statements } => check_closure_positions(statements)?,
            Statement::While { condition, body, measure } => {
                closure_position(condition, false)?;
                closure_position(&measure.bound, false)?;
                check_closure_positions(body)?;
            }
            Statement::Assign { place, value } => {
                if let Place::Element { base, index } = place {
                    closure_position(base, false)?;
                    closure_position(index, false)?;
                }
                closure_position(value, false)?;
            }
            Statement::For { iterator, body, .. } => {
                closure_position(iterator, false)?;
                check_closure_positions(body)?;
            }
            Statement::Loop { body } => check_closure_positions(body)?,
            Statement::Break | Statement::Continue | Statement::Fail { .. } => {}
        }
    }
    Ok(())
}

fn closure_position(expr: &Expression, discarded: bool) -> Result<()> {
    match expr {
        Expression::Closure { statements, .. } => {
            if !discarded {
                return Err(invalid(
                    "closures are admitted only as discarded statements in this increment",
                ));
            }
            check_closure_positions(statements)
        }
        // The from_fn pull is the one admitted typed closure position
        // (increment 3): the pull closure's captures are the iterator
        // state, and the node types it through its iterator context. The
        // pull's own body keeps the discard-only rule for further closures.
        Expression::FromFn { pull } => {
            let Expression::Closure { statements, .. } = pull.as_ref() else {
                return Err(invalid("the from_fn pull must be a closure"));
            };
            check_closure_positions(statements)
        }
        Expression::IntoIter { operand } => closure_position(operand, false),
        Expression::SimdLoad { operand, .. } | Expression::VectorFromArray { operand }
        | Expression::VectorToArray { operand } => closure_position(operand, false),
        Expression::SimdAddSat { left, right, .. }
        | Expression::AsmXmmU64 { dst: left, src: right, .. }
        | Expression::AsmXmmV128 { dst: left, src: right, .. }
        | Expression::AsmRegU32 { dst: left, src: right, .. } => {
            closure_position(left, false)?;
            closure_position(right, false)
        }
        Expression::SimdStore { destination, value, .. } => {
            closure_position(destination, false)?;
            closure_position(value, false)
        }
        Expression::CpuSupports { .. } => Ok(()),
        Expression::Await { operand } => closure_position(operand, false),
        Expression::CallbackCall { arguments, .. } => {
            for argument in arguments {
                closure_position(argument, false)?;
            }
            Ok(())
        }
        Expression::Some { operand }
        | Expression::Ok { operand }
        | Expression::Err { operand }
        | Expression::Try { operand }
        | Expression::IntegerConversion { operand, .. }
        | Expression::FloatNegate { operand }
        | Expression::FloatToBits { operand, .. }
        | Expression::FloatFromBits { operand, .. }
        | Expression::F80SignExponent { operand }
        | Expression::F80Significand { operand }
        | Expression::F80FromInteger { operand, .. }
        | Expression::F80ToInteger { operand, .. }
        | Expression::SomeInteger { operand, .. }
        | Expression::BitwiseNot { operand } | Expression::LogicalNot { operand }
        | Expression::WordShift { operand, .. }
        | Expression::DynamicWordShift { operand, .. }
        | Expression::GuardedFloat { operand, .. } | Expression::FloatCast { operand, .. }
        | Expression::WordCast { operand, .. }
        | Expression::SliceLen { operand } => closure_position(operand, false),
        Expression::Index { base, index } => {
            closure_position(base, false)?;
            closure_position(index, false)
        }
        Expression::RangeSlice { base, start, end } => {
            closure_position(base, false)?;
            closure_position(start, false)?;
            if let Some(end) = end {
                closure_position(end, false)?;
            }
            Ok(())
        }
        Expression::Values { capacity } | Expression::TryValues { capacity } => {
            closure_position(capacity, false)
        }
        Expression::Push { owner, value } => {
            closure_position(owner, false)?;
            closure_position(value, false)
        }
        Expression::Pop { owner }
        | Expression::Len { owner }
        | Expression::Capacity { owner }
        | Expression::IntoValues { owner } | Expression::IntoUtf8 { owner } => closure_position(owner, false),
        Expression::InterfaceCall { arguments, .. } => {
            for argument in arguments {
                closure_position(argument, false)?;
            }
            Ok(())
        }
        Expression::ArrayLiteral { elements, .. } => {
            for element in elements {
                closure_position(element, false)?;
            }
            Ok(())
        }
        Expression::Compare { operator: _, left, right }
        | Expression::CheckedArithmetic { operator: _, left, right }
        | Expression::FloatArithmetic { operator: _, left, right }
        | Expression::FloatCompare { operator: _, left, right }
        | Expression::LogicalAnd { left, right }
        | Expression::LogicalOr { left, right }
        | Expression::BitwiseAnd { left, right }
        | Expression::BitwiseOr { left, right }
        | Expression::BitwiseXor { left, right } => {
            closure_position(left, false)?;
            closure_position(right, false)
        }
        Expression::F80FromWords { sign_exponent, significand } => {
            closure_position(sign_exponent, false)?;
            closure_position(significand, false)
        }
        Expression::DirectCall { arguments, .. }
        | Expression::PackageCall { arguments, .. }
        | Expression::FloatDirectCall { arguments, .. } => {
            for argument in arguments {
                closure_position(argument, false)?;
            }
            Ok(())
        }
        Expression::RecordLiteral { fields, .. } => {
            for field in fields {
                closure_position(&field.value, false)?;
            }
            Ok(())
        }
        Expression::FieldAccess { base, .. } => closure_position(base, false),
        Expression::MethodCall { receiver, arguments, .. } => {
            closure_position(receiver, false)?;
            for argument in arguments {
                closure_position(argument, false)?;
            }
            Ok(())
        }
        Expression::Bool { .. }
        | Expression::I64 { .. }
        | Expression::Integer { .. }
        | Expression::FloatLiteral { .. }
        | Expression::Binding { .. }
        | Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } | Expression::LayoutQuery { .. }
        | Expression::U128 { .. } | Expression::ByteString { .. }
        | Expression::None { .. }
        | Expression::OptionNone { .. } => Ok(()),
        Expression::PrimitiveCall { operand, .. } => match operand {
            Some(operand) => closure_position(operand, false),
            None => Ok(()),
        },
    }
}

/// Check one arm pattern against its expected value type. Constructor
/// patterns must match the sum form of the expected type; nested payloads
/// recurse. Pattern binding identifiers must match the deterministic
/// normalization order and bind their expected type; the inserted binding
/// identifiers are returned for scoped removal.
fn check_pattern(
    pattern: &Pattern,
    expected: &BodyType,
    active: &mut BTreeMap<u32, BodyType>,
    next: &mut BindingIds,
    byte_match: bool,
) -> Result<Vec<u32>> {
    match pattern {
        Pattern::Wildcard => Ok(Vec::new()),
        Pattern::ByteRanges { ranges } => {
            if !byte_match || *expected != BodyType::Scalar(ScalarType::U8) || ranges.is_empty()
                || ranges.iter().any(|range| range.start > range.end)
            {
                return Err(invalid("byte interval patterns require U8 and ordered inclusive endpoints"));
            }
            Ok(Vec::new())
        }
        Pattern::ByteString { bytes, length } => {
            if !next.checked_link_validator || !direct_call::shared_bytes(expected)
                || bytes.len() as u64 != *length
            {
                return Err(invalid("byte string patterns require exact lengths in the closed validator"));
            }
            Ok(Vec::new())
        }
        Pattern::Binding { id } => {
            if *id != next_id(next)? {
                return Err(invalid("noncanonical pattern binding identifier"));
            }
            active.insert(*id, expected.clone());
            Ok(vec![*id])
        }
        Pattern::None => {
            if !matches!(expected, BodyType::Option(_)) {
                return Err(invalid("a none pattern requires an option scrutinee"));
            }
            Ok(Vec::new())
        }
        Pattern::Some { payload } => {
            let BodyType::Option(payload_type) = expected else {
                return Err(invalid("a some pattern requires an option scrutinee"));
            };
            check_sum_payload(payload_type)?;
            check_pattern(payload, payload_type, active, next, false)
        }
        Pattern::Ok { payload } => {
            let BodyType::Result(ok_payload, _) = expected else {
                return Err(invalid("an ok pattern requires a result scrutinee"));
            };
            check_sum_payload(ok_payload)?;
            check_pattern(payload, ok_payload, active, next, false)
        }
        Pattern::Err { payload } => {
            let BodyType::Result(_, err_payload) = expected else {
                return Err(invalid("an err pattern requires a result scrutinee"));
            };
            check_sum_payload(err_payload)?;
            check_pattern(payload, err_payload, active, next, false)
        }
    }
}

/// The top-level arm kind: a constructor tag or a catch-all pattern.
fn pattern_arm_kind(pattern: &Pattern) -> Option<&'static str> {
    match pattern {
        Pattern::Some { .. } => Some("some"),
        Pattern::None => Some("none"),
        Pattern::Ok { .. } => Some("ok"),
        Pattern::Err { .. } => Some("err"),
        Pattern::Wildcard | Pattern::Binding { .. } | Pattern::ByteRanges { .. } | Pattern::ByteString { .. } => None,
    }
}

/// Whether the candidate patterns cover the expected closed-sum type
/// completely. A wildcard or binding pattern covers any type; constructor
/// patterns refine one variant and recurse into their payloads. Coverage is
/// the admission-level exhaustiveness obligation for matches without a
/// catch-all arm.
fn patterns_cover(candidates: &[&Pattern], expected: &BodyType) -> bool {
    if candidates.iter().any(|pattern| {
        matches!(pattern, Pattern::Wildcard | Pattern::Binding { .. })
    }) {
        return true;
    }
    match expected {
        BodyType::Option(payload) => {
            let some: Vec<&Pattern> = candidates.iter().filter_map(|pattern| {
                match pattern {
                    Pattern::Some { payload } => Some(payload.as_ref()),
                    _ => None,
                }
            }).collect();
            candidates.iter().any(|pattern| matches!(pattern, Pattern::None))
                && patterns_cover(&some, payload)
        }
        BodyType::Result(ok, err) => {
            let oks: Vec<&Pattern> = candidates.iter().filter_map(|pattern| {
                match pattern {
                    Pattern::Ok { payload } => Some(payload.as_ref()),
                    _ => None,
                }
            }).collect();
            let errs: Vec<&Pattern> = candidates.iter().filter_map(|pattern| {
                match pattern {
                    Pattern::Err { payload } => Some(payload.as_ref()),
                    _ => None,
                }
            }).collect();
            patterns_cover(&oks, ok) && patterns_cover(&errs, err)
        }
        // A non-sum value is covered only by a catch-all pattern.
        _ => false,
    }
}

/// The admission-level exhaustiveness rule: at most one top-level catch-all
/// (wildcard or binding) arm, and without one the constructor arms must
/// cover the scrutinee variants completely. A single catch-all arm alone is
/// exhaustive; constructor arms plus one catch-all stay admitted because the
/// catch-all guarantees totality.
fn check_match_exhaustiveness(arms: &[MatchArm], scrutinee: &BodyType) -> Result<()> {
    let catch_alls = arms.iter().filter(|arm| {
        matches!(arm.pattern, Pattern::Wildcard | Pattern::Binding { .. })
    }).count();
    if catch_alls > 1 {
        return Err(invalid("match admits at most one top-level catch-all pattern"));
    }
    if catch_alls == 1 {
        return Ok(());
    }
    if *scrutinee == BodyType::Scalar(ScalarType::U8) && arms.iter().all(|arm| {
        matches!(arm.pattern, Pattern::ByteRanges { .. })
    }) {
        let mut covered = [false; 256];
        for arm in arms {
            if let Pattern::ByteRanges { ranges } = &arm.pattern {
                for range in ranges {
                    for value in range.start..=range.end {
                        covered[usize::from(value)] = true;
                    }
                }
            }
        }
        if covered.into_iter().all(|seen| seen) {
            return Ok(());
        }
        return Err(invalid("non-exhaustive byte range match"));
    }
    let constructors: Vec<&Pattern> = arms.iter().map(|arm| &arm.pattern).collect();
    for arm in arms {
        let Some(kind) = pattern_arm_kind(&arm.pattern) else {
            return Err(invalid(
                "non-exhaustive match arms: a catch-all or complete constructor coverage is required",
            ));
        };
        let expected_form = match (kind, scrutinee) {
            ("some", BodyType::Option(_)) | ("none", BodyType::Option(_)) => true,
            ("ok", BodyType::Result(_, _)) | ("err", BodyType::Result(_, _)) => true,
            _ => false,
        };
        if !expected_form {
            return Err(invalid(
                "match pattern constructor does not match the scrutinee sum form",
            ));
        }
    }
    if !patterns_cover(&constructors, scrutinee) {
        return Err(invalid(
            "non-exhaustive match arms: the constructor patterns do not cover the scrutinee variants",
        ));
    }
    Ok(())
}

/// The temporary joined by an if statement: both branches end with the same
/// temporary binding, or neither ends with one. A temporary on one side
/// only, or two different temporaries, would let a path reach the join
/// without a binding and fail closed.
fn branch_join(then_branch: &[Statement], else_branch: &[Statement], checked_early_return: bool) -> Result<Option<(u32, BodyType)>> {
    match (branch_temporary(then_branch), branch_temporary(else_branch)) {
        (None, None) => Ok(None),
        (Some(then), Some(otherwise)) if then == otherwise => Ok(Some(then)),
        (Some(then), None) if checked_early_return && matches!(else_branch, [Statement::Return { .. }]) => Ok(Some(then)),
        _ => Err(invalid(
            "both branches of an if that binds a temporary must end with the same temporary binding",
        )),
    }
}

/// The guard of one arm of a match that declares the scrutinee temporary
/// `temporary`, or `None` for a plain arm. A guarded arm is exactly the
/// guard `if` in its pattern scope — the guard condition and the arm body
/// in the then branch — whose else branch is exactly the fallthrough match
/// reading that same temporary. Only a guarded match owns the temporary, so
/// a plain match never classifies an arm this way and keeps its rules.
fn guarded_arm<'a>(
    arm: &'a MatchArm,
    temporary: Option<u32>,
) -> Option<(&'a Expression, &'a [Statement], &'a [MatchArm])> {
    let temporary = temporary?;
    let [Statement::If { condition, then_branch, else_branch }] = arm.statements.as_slice() else {
        return None;
    };
    let [Statement::Match { scrutinee: Expression::Binding { id }, arms, temporary: None }] =
        else_branch.as_slice()
    else {
        return None;
    };
    (*id == temporary).then_some((condition, then_branch, arms.as_slice()))
}

/// The temporary joined by a match statement from the temporary each arm
/// ends with (a guarded arm through its guard's then branch): every arm
/// that binds one ends with the same temporary binding, and the match joins
/// one exactly when some arm binds it. An arm without a temporary is
/// neutral here — it may exit instead of binding the joined temporary —
/// and must exit when the match joins; validate_block checks that.
fn arms_join(temporaries: &[Option<(u32, BodyType)>]) -> Result<Option<(u32, BodyType)>> {
    let mut join: Option<(u32, BodyType)> = None;
    for temporary in temporaries {
        match (&join, temporary) {
            (_, None) => {}
            (None, Some(actual)) => join = Some(actual.clone()),
            (Some(expected), Some(actual)) if expected == actual => {}
            _ => {
                return Err(invalid(
                    "every arm of a match that binds a temporary must end with the same temporary binding",
                ))
            }
        }
    }
    Ok(join)
}

/// The temporary a statement list ends with, if its last statement is a
/// temporary binding.
fn branch_temporary(statements: &[Statement]) -> Option<(u32, BodyType)> {
    match statements.last()? {
        Statement::TempLet { id, ty, .. } => Some((*id, ty.clone())),
        _ => None,
    }
}

/// Validate one statement list. `tail` is the temporary the list must end
/// with when it is a branch of an if or a match arm that joins a temporary,
/// and `None` everywhere else — a block, a closure body or the body itself,
/// where a temporary binding is a structural error. Returns whether the list
/// exits unconditionally.
/// The element surface a `for` pattern binds, derived from the iterator's
/// own surface (the increment-2 role rule): a shared sequence lends a
/// shared element borrow, an exclusive sequence an exclusive element
/// borrow, and an own array or an owned owner transfers ownership of each
/// element. Every other iterator surface fails closed.
fn for_element_type(iterator: &BodyType) -> Result<BodyType> {
    match iterator {
        BodyType::Sequence { element, role } => match &**element {
            BodyType::Owner { element: inner, kind, .. } => Ok(BodyType::Owner {
                element: inner.clone(),
                kind: *kind,
                // The element role follows the iteration: a shared
                // sequence lends shared element borrows, an exclusive
                // sequence exclusive ones.
                borrow: match role {
                    BorrowRole::Shared => OwnerBorrow::Shared,
                    BorrowRole::Exclusive => OwnerBorrow::Exclusive,
                },
            }),
            element => Ok(element.clone()),
        },
        BodyType::Array { element, .. } => match &**element {
            BodyType::Owner { element: inner, kind, .. } => Ok(BodyType::Owner {
                element: inner.clone(),
                kind: *kind,
                borrow: OwnerBorrow::Owned,
            }),
            element => Ok(element.clone()),
        },
        // The traversal of an owned owner consumes it and yields each
        // initialized element as an owned value; iterating a borrowed owner
        // fails closed with its own reason.
        BodyType::Owner { element, borrow: OwnerBorrow::Owned, .. } => Ok((**element).clone()),
        BodyType::Owner { .. } => {
            Err(invalid("iterating a borrowed owner is outside this projection"))
        }
        _ => Err(invalid(
            "a for iterator must be a sequence, an own array or an owned owner",
        )),
    }
}

fn validate_block(
    items: &[Statement],
    active: &mut BTreeMap<u32, BodyType>,
    next: &mut BindingIds,
    result: &BodyType,
    tail: Option<(u32, BodyType)>,
    loops: &mut usize,
    in_closure: bool,
) -> Result<bool> {
    let mut local = Vec::new();
    let mut returned = false;
    for (index, item) in items.iter().enumerate() {
        if returned { return Err(invalid("statement after unconditional exit in scalar subset")); }
        let last = index + 1 == items.len();
        match item {
            Statement::Let { id, ty, initializer } => {
                if shared_byte_table(ty) && (!matches!(initializer, Expression::ArrayLiteral { .. })
                    || !matches!(result, BodyType::Scalar(_) | BodyType::Owner {
                        borrow: OwnerBorrow::Owned, ..
                    }))
                {
                    return Err(invalid("a shared byte table must stay local in a body with a non-borrowed result"));
                }
                if matches!(ty, BodyType::Callable { .. }) {
                    return Err(invalid("callback types are not admitted as binding types"));
                }
                if *ty == BodyType::Unit {
                    return Err(invalid("the unit surface carries no value and is not admitted as a binding type"));
                }
                if let Expression::IntegerConversion {
                    source: ScalarType::I32, target: ScalarType::U8, mode: ConversionMode::Proof, operand,
                } = initializer {
                    if let Expression::Binding { id: signed } = operand.as_ref() {
                        if next.signed_read_results.contains(signed) && *result == BodyType::boolean()
                            && (index.checked_sub(4).is_some_and(|start| signed_opcode::check_prefix(&items[start..index], *signed))
                                || index.checked_sub(8).is_some_and(|start| signed_opcode::check_ordinary_prefix(&items[start..index], *signed)))
                        {
                            next.checked_opcode_narrowing = Some(*signed);
                        }
                    }
                }
                let initializer_type = match initializer {
                    Expression::Binding { id: source } if matches!(ty, BodyType::Computation(_)) => {
                        if in_closure || !next.cold_locals.remove(id) || active.get(source) != Some(ty) {
                            return Err(invalid("invalid cold move"));
                        }
                        ty.clone()
                    }
                    Expression::DirectCall { signature: DirectCallSignature::Scalar(_), .. }
                        if matches!(ty, BodyType::Computation(_)) => {
                        let BodyType::Scalar(result) = expr_type(initializer, active, next)? else {
                            return Err(invalid("cold binding requires a scalar result"));
                        };
                        if in_closure || !next.cold_locals.remove(id) {
                            return Err(invalid("cold binding outside a checked async block"));
                        }
                        BodyType::Computation(result)
                    }
                    Expression::ByteString { length, bytes }
                        if direct_call::shared_bytes(ty) && *length == bytes.len() as u64 => ty.clone(),
                    _ => expr_type_checked(initializer, active, next, ty)?,
                };
                next.checked_opcode_narrowing = None;
                if initializer_type != *ty || *id != next_id(next)? {
                    return Err(invalid("noncanonical or mistyped local binding"));
                }
                check_try_context(initializer, active, next, result)?;
                if signed_opcode::tracked_read(initializer) || matches!(initializer, Expression::Binding { id }
                    if next.signed_read_results.contains(id))
                {
                    next.signed_read_results.insert(*id);
                }
                // A validated specialized package call with a non-unit
                // result is the U8 clone. Keep parameter and allocation
                // reads outside this comparison.
                if matches!(initializer, Expression::PackageCall {
                    reference, signature: PackageCallSignature::Specialized { .. }, ..
                } if reference.qualified_interface == "stdlib.to_vec") {
                    next.cloned_vectors.insert(*id);
                }
                if matches!(initializer, Expression::DirectCall {
                    signature: DirectCallSignature::Borrowed { result: BodyType::Owner { .. }, .. }, ..
                }) {
                    next.direct_vectors.insert(*id);
                }
                if matches!(initializer, Expression::DirectCall { reference, .. }
                    if reference.impl_hash == BOOTSTRAP_SCALAR_FRAME_RENDERER
                        && reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT)
                    && next.direct_vectors.contains(id)
                {
                    next.rendered_vectors.insert(*id);
                }
                if matches!(ty, BodyType::Array { element, length: 4 }
                    if **element == BodyType::Scalar(ScalarType::U8))
                    && matches!(initializer, Expression::ArrayLiteral { .. })
                {
                    next.guard_arrays.insert(*id);
                }
                active.insert(*id, ty.clone());
                local.push(*id);
            }
            Statement::TempLet { id, ty, initializer } => {
                if shared_byte_table(ty) {
                    return Err(invalid("a shared byte table must be an initialized local"));
                }
                // The join binding of a value-position if or match: only the
                // owner of the branch declares it, so the branch must end
                // with exactly the temporary the owner joined.
                let Some((expected, expected_type)) = &tail else {
                    return Err(invalid(
                        "a temporary binding must end a branch of an if or match statement",
                    ));
                };
                if !last {
                    return Err(invalid("a temporary binding must be the last statement of its branch"));
                }
                if *id != *expected || ty != expected_type {
                    return Err(invalid("temporary binding does not match the joined temporary"));
                }
                // The bootstrap comparison also joins full immutable U8
                // literal views. Keep bytes and lengths on each branch.
                let initializer_type = match initializer {
                    Expression::ByteString { length, bytes }
                        if direct_call::shared_bytes(ty) && *length == bytes.len() as u64 => ty.clone(),
                    _ => expr_type_checked(initializer, active, next, ty)?,
                };
                if initializer_type != *ty {
                    return Err(invalid("noncanonical or mistyped temporary binding"));
                }
                check_try_context(initializer, active, next, result)?;
            }
            Statement::Block { statements } => {
                let old = next.checked_capacity_pair;
                next.checked_capacity_pair = *result == BodyType::boolean() && capacity_pair::check(statements);
                let outcome = validate_block(statements, active, next, result, None, loops, in_closure);
                next.checked_capacity_pair = old;
                returned = outcome?;
            }
            Statement::If { condition, then_branch, else_branch } => {
                if expr_type(condition, active, next)? != BodyType::boolean() {
                    return Err(invalid("if condition must be boolean"));
                }
                check_try_context(condition, active, next, result)?;
                let join = branch_join(then_branch, else_branch, next.checked_authenticated_rewrite)?;
                // The temporary is numbered at its join statement, before
                // the branch interiors, exactly like normalization.
                if let Some((id, _)) = &join {
                    if *id != next_temporary_id(next)? {
                        return Err(invalid("noncanonical temporary identifier"));
                    }
                }
                let then_returns = validate_block(then_branch, active, next, result, join.clone(), loops, in_closure)?;
                let else_returns = validate_block(else_branch, active, next, result, join.clone(), loops, in_closure)?;
                match &join {
                    Some((id, ty)) => {
                        // The joined temporary is live after the if, like a
                        // local declared at this position; a joining if
                        // never exits unconditionally.
                        active.insert(*id, ty.clone());
                        local.push(*id);
                    }
                    None => returned = then_returns && else_returns,
                }
            }
            Statement::Fail { .. } => returned = true,
            Statement::Discard { value } => {
                // The discard form of error propagation (`expr?;`) is the
                // discard of a try: the failure propagates the body's own
                // result exactly like the value form — the propagated sum
                // type must equal the body result — and only the success
                // payload, which no binding observes, is dropped. The try
                // contexts of a discarded expression are checked like those
                // of any other value.
                check_try_context(value, active, next, result)?;
                expr_type(value, active, next)?;
            }
            Statement::Return { value } => {
                if expr_type_checked(value, active, next, result)? != *result {
                    return Err(invalid("return type mismatch"));
                }
                check_try_context(value, active, next, result)?;
                returned = true;
            }
            Statement::Match { scrutinee, arms, temporary } => {
                let scrutinee_type = if let Expression::DirectCall {
                    reference, signature: DirectCallSignature::Checked { checked_scalar }, arguments,
                } = scrutinee {
                    reference.validate()?;
                    let i32_ty = BodyType::Scalar(ScalarType::I32);
                    if next.checked_capacity_pair
                        && matches!(reference.impl_hash.as_str(), ACTIVE_BOOTSTRAP_CAPACITY | ARCHIVED_BOOTSTRAP_CAPACITY)
                    {
                        for argument in arguments {
                            if expr_type(argument, active, next)? != i32_ty {
                                return Err(invalid("checked capacity requires I32 operands"));
                            }
                        }
                    } else {
                        let [argument] = arguments.as_slice() else {
                            return Err(invalid("checked stride requires one I32 operand"));
                        };
                        if !matches!(reference.impl_hash.as_str(), ACTIVE_BOOTSTRAP_STRIDE | ARCHIVED_BOOTSTRAP_STRIDE)
                            || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
                            || checked_scalar.parameters != [ScalarType::I32]
                            || checked_scalar.result != ScalarType::I32
                            || expr_type(argument, active, next)? != i32_ty
                            || temporary.is_some()
                            || !matches!(arms.as_slice(), [
                                MatchArm { pattern: Pattern::Ok { payload: ok }, .. },
                                MatchArm { pattern: Pattern::Err { payload: err }, .. },
                            ] if matches!(ok.as_ref(), Pattern::Binding { .. }) && **err == Pattern::Wildcard)
                        {
                            return Err(invalid("checked stride must match its exact success and error outcomes in order"));
                        }
                        if stride_outcome::has_size_join(arms)
                            && (*result != BodyType::boolean() || !stride_outcome::comparison_call(scrutinee)
                                || !stride_outcome::comparison_arms(arms))
                        {
                            return Err(invalid("checked stride comparison requires its guarded USize join and false exits"));
                        }
                    }
                    BodyType::Result(Box::new(i32_ty), Box::new(BodyType::CheckedScalarError))
                } else {
                    expr_type(scrutinee, active, next)?
                };
                check_try_context(scrutinee, active, next, result)?;
                let byte_match = scrutinee_type == BodyType::Scalar(ScalarType::U8)
                    && temporary.is_none()
                    && arms.iter().any(|arm| matches!(arm.pattern, Pattern::ByteRanges { .. }))
                    && arms.iter().all(|arm| matches!(arm.pattern, Pattern::ByteRanges { .. } | Pattern::Wildcard));
                let byte_string_match = next.checked_link_validator
                    && direct_call::shared_bytes(&scrutinee_type) && temporary.is_none()
                    && arms.iter().all(|arm| matches!(arm.pattern, Pattern::ByteString { .. } | Pattern::Wildcard));
                if !byte_match && !byte_string_match && !matches!(scrutinee_type, BodyType::Option(_) | BodyType::Result(_, _)) {
                    return Err(invalid(
                        "match requires an option or result scrutinee; matches over other types fail closed",
                    ));
                }
                let guards: Vec<_> = arms.iter().map(|arm| guarded_arm(arm, *temporary)).collect();
                let temporaries: Vec<_> = arms.iter().zip(&guards)
                    .map(|(arm, guard)| match guard {
                        Some((_, then_branch, _)) => branch_temporary(then_branch),
                        None => branch_temporary(&arm.statements),
                    })
                    .collect();
                let join = arms_join(&temporaries)?;
                if byte_match && join.is_some() && !arms.iter().all(|arm| {
                    matches!(arm.statements.as_slice(), [Statement::TempLet {
                        ty: BodyType::Scalar(ScalarType::Bool), initializer: Expression::Bool { .. }, ..
                    }])
                }) {
                    return Err(invalid("a value-position byte match requires Boolean literal arms"));
                }
                // The join temporary is numbered at the match, before the
                // arm interiors, exactly like normalization; the scrutinee
                // temporary of a guarded match follows it.
                if let Some((id, _)) = &join {
                    if *id != next_temporary_id(next)? {
                        return Err(invalid("noncanonical temporary identifier"));
                    }
                }
                if let Some(id) = temporary {
                    if *id != next_temporary_id(next)? {
                        return Err(invalid("noncanonical temporary identifier"));
                    }
                }
                // A guarded arm is recognized only in a match that declares
                // the scrutinee temporary; a temporary without a guarded
                // arm is not a lowered form, and the fallthrough match of a
                // guarded arm must repeat the remaining arms verbatim.
                if temporary.is_some() && !guards.iter().any(Option::is_some) {
                    return Err(invalid("a match with a scrutinee temporary requires a guarded arm"));
                }
                for (index, guard) in guards.iter().enumerate() {
                    if let Some((_, _, fallthrough)) = guard {
                        if **fallthrough != arms[index + 1..] {
                            return Err(invalid(
                                "a guarded arm must fall through to the remaining arms verbatim",
                            ));
                        }
                    }
                }
                // Exhaustiveness: a guarded arm covers no variant by
                // itself — its guard may be false — so the coverage rule
                // is that of the plain statement match applied to the
                // plain arms alone. A match without guards is exactly the
                // historical rule over all its arms.
                if guards.iter().any(Option::is_some) {
                    let plain: Vec<MatchArm> = arms.iter().zip(&guards)
                        .filter(|(_, guard)| guard.is_none())
                        .map(|(arm, _)| arm.clone())
                        .collect();
                    check_match_exhaustiveness(&plain, &scrutinee_type)?;
                } else {
                    check_match_exhaustiveness(arms, &scrutinee_type)?;
                }
                // The scrutinee temporary stays visible to every arm,
                // including the fallthrough matches, and only there.
                if let Some(id) = temporary {
                    active.insert(*id, scrutinee_type.clone());
                }
                let mut branch_exits = Vec::with_capacity(arms.len());
                for ((arm, guard), temporary_end) in arms.iter().zip(&guards).zip(&temporaries) {
                    let bindings = check_pattern(&arm.pattern, &scrutinee_type, active, next, byte_match)?;
                    let exits = match guard {
                        None => validate_block(&arm.statements, active, next, result, join.clone(), loops, in_closure)?,
                        Some((condition, then_branch, _)) => {
                            if expr_type(condition, active, next)? != BodyType::boolean() {
                                return Err(invalid("if condition must be boolean"));
                            }
                            check_try_context(condition, active, next, result)?;
                            // The fallthrough match is the verbatim copy of
                            // the remaining arms and is validated there.
                            validate_block(then_branch, active, next, result, join.clone(), loops, in_closure)?
                        }
                    };
                    // An arm that binds no join temporary must exit: a path
                    // that falls through would reach the join unbound.
                    if join.is_some() && temporary_end.is_none() && !exits {
                        return Err(invalid(
                            "every arm of a match that binds a temporary must end with the same temporary binding or exit unconditionally",
                        ));
                    }
                    for id in bindings { active.remove(&id); }
                    branch_exits.push(exits);
                }
                if let Some(id) = temporary {
                    active.remove(&id);
                }
                // The match exits unconditionally only when every arm
                // exits; an arm that falls through lets the following
                // statements run. A guarded arm exits when its guard branch
                // exits and every remaining arm exits.
                let mut arm_exits = vec![false; arms.len()];
                for index in (0..arms.len()).rev() {
                    let guarded = guards[index].is_some();
                    arm_exits[index] = branch_exits[index]
                        && (!guarded || arm_exits[index + 1..].iter().all(|exits| *exits));
                }
                match &join {
                    Some((id, ty)) => {
                        active.insert(*id, ty.clone());
                        local.push(*id);
                    }
                    None => returned = arm_exits.into_iter().all(|exits| exits),
                }
            }
            Statement::While { condition, body, measure } => {
                if in_closure {
                    return Err(invalid("loops are not admitted inside closures"));
                }
                if expr_type(condition, active, next)? != BodyType::boolean() {
                    return Err(invalid("while condition must be boolean"));
                }
                check_try_context(condition, active, next, result)?;
                // The measure is re-derived from the condition and the body
                // and must match the stored measure exactly: the counter,
                // the bound and the direction are identity fields the wire
                // cannot disconnect from the shape they commit to.
                if measure.direction == LoopDirection::ComparisonPositiveStride {
                    if comparison_stride_measure(condition, body).as_ref() != Some(measure) {
                        return Err(invalid("comparison stride measure does not match its condition and body"));
                    }
                } else if !(measure.direction == LoopDirection::ConsumeByteWindow
                    && (next.checked_source_rewrite || next.checked_link_validator))
                    && &loop_measure(condition, body)? != measure
                {
                    return Err(invalid("loop measure does not match its condition and body"));
                }
                // The body validates with its own loop depth; the loop
                // itself never exits unconditionally, so the following
                // statements always run.
                *loops += 1;
                validate_block(body, active, next, result, None, loops, in_closure)?;
                *loops -= 1;
            }
            Statement::Assign { place, value } => {
                let place_type = match place {
                    Place::Local { id } if next.rendered_vectors.contains(id) => {
                        return Err(invalid("cannot replace an archived renderer output in this projection"));
                    }
                    Place::Local { id } if next.original_vector(id)
                        && (next.checked_link_join || !direct_call::replaces_framing_vector(*id, value, active)) =>
                    {
                        return Err(invalid("cannot replace a byte vector in this projection"));
                    }
                    Place::Local { id } => active.get(id).cloned().ok_or_else(|| {
                        invalid("assignment to a local that is not in scope")
                    })?,
                    Place::Element { base, index } => {
                        // The place surface is the exclusive-write surface:
                        // an exclusive sequence or an own local array. A
                        // write through a shared borrow fails closed; bounds
                        // are verification, not admission.
                        let base_type = expr_type(base, active, next)?;
                        if expr_type(index, active, next)? != BodyType::Scalar(ScalarType::Usize) {
                            return Err(invalid("an indexed assignment requires a Usize index"));
                        }
                        match base_type {
                            BodyType::Sequence { element, role } if role.writable() => (*element).clone(),
                            BodyType::Sequence { .. } => {
                                return Err(invalid(
                                    "a write through a shared sequence borrow fails closed",
                                ));
                            }
                            table if shared_byte_table(&table) => {
                                return Err(invalid("cannot replace an immutable shared byte table slot"));
                            }
                            BodyType::Array { element, .. } => (*element).clone(),
                            _ => {
                                return Err(invalid(
                                    "an element assignment requires an exclusive sequence or an own array base",
                                ));
                            }
                        }
                    }
                };
                if shared_byte_table(&place_type) {
                    return Err(invalid("cannot replace an immutable shared byte table"));
                }
                if expr_type_checked(value, active, next, &place_type)? != place_type {
                    return Err(invalid("assignment value type mismatch"));
                }
                if let Place::Local { id } = place {
                    if direct_call::shared_bytes(&place_type) {
                        if next.guard_inputs.contains(id) {
                            return Err(invalid("cannot rebind a bootstrap guard input"));
                        }
                        next.rebound_sequences.insert(*id);
                    }
                }
                if let Place::Element { base, index } = place {
                    check_try_context(base, active, next, result)?;
                    check_try_context(index, active, next, result)?;
                }
                check_try_context(value, active, next, result)?;
            }
            Statement::For { iterator, pattern, body } => {
                // The traversal evaluates the iterator once and pulls one
                // element per iteration; the element role follows the
                // iterator's surface, and the loop itself never exits
                // unconditionally. Loops stay fail-closed inside closures.
                if in_closure {
                    return Err(invalid("loops are not admitted inside closures"));
                }
                check_try_context(iterator, active, next, result)?;
                let element = for_element_type(&expr_type(iterator, active, next)?)?;
                let id = match pattern {
                    Pattern::Binding { id } => *id,
                    Pattern::Wildcard => {
                        *loops += 1;
                        validate_block(body, active, next, result, None, loops, in_closure)?;
                        *loops -= 1;
                        continue;
                    }
                    // The traversal is not a sum: constructor patterns fail
                    // closed.
                    _ => return Err(invalid("a for pattern binds the element or discards it")),
                };
                if id != next_id(next)? {
                    return Err(invalid("noncanonical binding identifier"));
                }
                active.insert(id, element);
                *loops += 1;
                validate_block(body, active, next, result, None, loops, in_closure)?;
                *loops -= 1;
                active.remove(&id);
            }
            Statement::Loop { body } => {
                // The unconditional loop carries no condition; its body
                // validates under its own loop depth, and `break` and
                // `continue` bind to it like to any other loop. The loop
                // diverges exactly when no break belonging to it occurs in
                // its body — the rustc `!` rule — so the statements after a
                // diverging loop fail closed and a diverging loop is a
                // legal exit path of a branch, while a loop with a break
                // may complete and never exits unconditionally.
                if in_closure {
                    return Err(invalid("loops are not admitted inside closures"));
                }
                *loops += 1;
                validate_block(body, active, next, result, None, loops, in_closure)?;
                *loops -= 1;
                returned = !loop_body_reaches_break(body);
            }
            Statement::Break | Statement::Continue => {
                // Unlabeled exit targets the nearest enclosing loop; outside
                // one there is no target and the statement fails closed.
                if *loops == 0 {
                    return Err(invalid("break and continue require an enclosing loop"));
                }
                returned = true;
            }
        }
    }
    for id in local { active.remove(&id); }
    Ok(returned)
}

/// The closed ordinary Result move. Exactly one owned parameter becomes
/// the selected payload; no record field or alias can be reused.
pub(crate) fn owned_record_result_body(ok: &str, err: &str) -> ScalarBody {
    let record = |pin: &str| BodyType::Record(pin.into());
    let bind = |id| Expression::Binding { id };
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![BodyType::Scalar(ScalarType::Bool), record(ok), record(err)],
        result: BodyType::Result(Box::new(record(ok)), Box::new(record(err))),
        statements: vec![
            Statement::Let { id: 3, ty: record(ok), initializer: bind(1) },
            Statement::Let { id: 4, ty: record(err), initializer: bind(2) },
            Statement::If {
                condition: bind(0),
                then_branch: vec![Statement::Return { value: Expression::Ok { operand: Box::new(bind(3)) } }],
                else_branch: Vec::new(),
            },
            Statement::Return { value: Expression::Err { operand: Box::new(bind(4)) } },
        ],
    }
}

impl ScalarBody {
    /// An ordinary standalone SIMD store falls through after the one
    /// effect. The enclosing signature must supply the exclusive borrow.
    pub fn unit_simd_store(&self) -> Option<(ScalarType, u64)> {
        if self.result != BodyType::Unit
            || self.callable_form != ScalarCallableForm::Ordinary
            || self.callable_kind != ScalarCallableKind::Synchronous
        {
            return None;
        }
        let [Statement::Discard { value: Expression::SimdStore { ty, destination, value } }] =
            self.statements.as_slice()
        else { return None };
        let [BodyType::Array { element, length }, vector] = self.parameters.as_slice()
        else { return None };
        let (lane, lanes) = ty.simd_vector()?;
        (*vector == *ty && **element == BodyType::Scalar(lane) && *length == lanes
            && matches!(destination.as_ref(), Expression::Binding { id: 0 })
            && matches!(value.as_ref(), Expression::Binding { id: 1 }))
        .then_some((lane, lanes))
    }

    pub fn normalize(parameters: &[(String, BodyType)], result: BodyType, statements: &[AuthoredStatement]) -> Result<Self> {
        Self::normalize_with_callable_kind(parameters, result, statements, ScalarCallableKind::Synchronous)
    }

    /// Normalize with the callable kind supplied by the resolved signature
    /// boundary: async and suspending bodies validate under their own kind,
    /// so await admission is checked against it in the same pass.
    pub fn normalize_with_callable_kind(
        parameters: &[(String, BodyType)],
        result: BodyType,
        statements: &[AuthoredStatement],
        callable_kind: ScalarCallableKind,
    ) -> Result<Self> {
        Self::normalize_with_loop_rules(parameters, result, statements, callable_kind, false)
    }

    /// Normalize a historical comparison with structurally checked positive strides.
    pub fn normalize_with_comparison_strides(
        parameters: &[(String, BodyType)],
        result: BodyType,
        statements: &[AuthoredStatement],
        callable_kind: ScalarCallableKind,
    ) -> Result<Self> {
        Self::normalize_with_loop_rules(parameters, result, statements, callable_kind, true)
    }

    fn normalize_with_loop_rules(
        parameters: &[(String, BodyType)],
        result: BodyType,
        statements: &[AuthoredStatement],
        callable_kind: ScalarCallableKind,
        comparison_strides: bool,
    ) -> Result<Self> {
        // Value-position if and match forms hoist statements; the order
        // rule is checked before any hoisting happens.
        check_value_forms(statements)?;
        let mut next = BindingIds { comparison_strides, ..BindingIds::default() };
        let mut names = BTreeMap::new();
        for (name, _) in parameters {
            if name.is_empty() || names.insert(name.clone(), next_id(&mut next)?).is_some() {
                return Err(invalid("empty or duplicate parameter name"));
            }
        }
        let statements = normalize_block(statements, &mut vec![names], &mut next)?;
        let body = Self { callable_form: ScalarCallableForm::Ordinary, callable_kind, parameters: parameters.iter().map(|(_, ty)| ty.clone()).collect(), result, statements };
        body.validate()?;
        Ok(body)
    }

    /// Set the form supplied by the resolved source boundary, not by proof IR.
    pub fn with_callable_form(mut self, form: ScalarCallableForm) -> Result<Self> {
        self.callable_form = form;
        self.validate()?;
        Ok(self)
    }

    /// Set the callable kind supplied by the resolved signature boundary.
    pub fn with_callable_kind(mut self, kind: ScalarCallableKind) -> Result<Self> {
        self.callable_kind = kind;
        self.validate()?;
        Ok(self)
    }

    pub fn validate(&self) -> Result<()> {
        if matches!(self.statements.last(), Some(Statement::Return { value: Expression::SharedCStrMatch { .. } })) {
            return if crate::named_function_text::bounded_c_str::extent(self).is_some() { Ok(()) }
                else { Err(invalid("shared C-string match requires exact binding and length guard")) };
        }
        if let [Statement::Return { value: Expression::LiteralCStrMatch { length, bytes } }]
            = self.statements.as_slice()
        {
            if self.callable_form != ScalarCallableForm::Ordinary
                || self.callable_kind != ScalarCallableKind::Synchronous
                || !self.parameters.is_empty() || self.result != BodyType::Scalar(ScalarType::Bool)
                || *length != bytes.len() as u64
            {
                return Err(invalid("expected synchronous closed C-string literal test with exact length"));
            }
            return Ok(());
        }
        if self.callable_form == ScalarCallableForm::FixedIntegerOption {
            return fixed_integer_comparison::validate(self);
        }
        if self.parameters.iter().any(|ty| matches!(ty, BodyType::DependentBytes { .. } | BodyType::ScopedCString | BodyType::ScopedStatOutput))
            || matches!(self.result, BodyType::ScopedCString | BodyType::ScopedStatOutput)
            || matches!(self.statements.as_slice(), [Statement::Return { value: Expression::PackageCall {
                signature: PackageCallSignature::ScopedAbi { .. }, ..
            } }])
        {
            return dependent_call::validate_body(self);
        }
        if utf8_transfer::covers(self) {
            return utf8_transfer::check(self).map(|_| ());
        }
        if self.parameters == [BodyType::LaunchArgs] {
            return launch_arguments::EntryDispatch::from_body(self).map(|_| ());
        }
        if let BodyType::Result(ok, err) = &self.result {
            if let (BodyType::Record(ok), BodyType::Record(err)) = (ok.as_ref(), err.as_ref()) {
                crate::check_hash(ok)?;
                crate::check_hash(err)?;
                return if *self == owned_record_result_body(ok, err) {
                    Ok(())
                } else {
                    Err(invalid("owned record Result must move its exact branch payload"))
                };
            }
        }
        // Historical special types remain decodable. An active I64 tail
        // primitive must use the same exact wrapper mechanics.
        // The normal type-tree walk below rejects them in every other
        // position, including parameters, bindings and nested signatures.
        if matches!(self.result, BodyType::AbiResult | BodyType::Never | BodyType::CMutPtrI32)
            || (self.result == BodyType::Scalar(ScalarType::I64)
                && matches!(self.statements.as_slice(), [Statement::Return {
                    value: Expression::PrimitiveCall { .. }
                }]))
        {
            return self.validate_primitive_wrapper();
        }
        // Sum values carry no callable-boundary semantics: total and
        // overflow-option forms keep their existing proof/result shapes and
        // fail closed on every sum-form node (constructors, match, try).
        if self.callable_form != ScalarCallableForm::Ordinary
            && statements_contain_sum_forms(&self.statements)
        {
            return Err(invalid(
                "sum forms (constructors, match, try) are admitted only in ordinary bodies",
            ));
        }
        // Record values and constructions extend only the ordinary boundary
        // in this increment; the non-ordinary forms keep their scalar shapes.
        if self.callable_form != ScalarCallableForm::Ordinary
            && (statements_contain_record_forms(&self.statements)
                || self.parameters.iter().any(|ty| matches!(ty, BodyType::Record(_)))
                || matches!(self.result, BodyType::Record(_)))
        {
            return Err(invalid(
                "record types and record forms are admitted only in ordinary bodies",
            ));
        }
        // Total and overflow-option bodies are synchronous proof forms:
        // awaits, callback calls and closures are callable-boundary runtime
        // forms rejected there exactly like the sum and record forms, and
        // callback markers stay off their surfaces.
        if self.callable_form != ScalarCallableForm::Ordinary {
            if BoundaryFacts::scan(&self.statements).boundary_forms {
                return Err(invalid(
                    "awaits, callback calls and closures are admitted only in ordinary bodies",
                ));
            }
            if self.parameters.iter().any(|ty| matches!(ty, BodyType::Callable { .. }))
                || matches!(self.result, BodyType::Callable { .. })
            {
                return Err(invalid(
                    "callback types are admitted only in ordinary bodies",
                ));
            }
        }
        // The callable kind rides in identity as an additive envelope field:
        // non-ordinary forms stay synchronous, and awaits are admitted only
        // in async and suspending bodies.
        if self.callable_form != ScalarCallableForm::Ordinary
            && self.callable_kind != ScalarCallableKind::Synchronous
        {
            return Err(invalid(
                "total and overflow-option forms require a synchronous body",
            ));
        }
        let facts = BoundaryFacts::scan(&self.statements);
        if self.callable_kind == ScalarCallableKind::Synchronous && facts.awaits > 0 {
            return Err(invalid("await requires an async or suspending body"));
        }
        // Callback calls must reference body parameters whose surface type
        // is the callback marker — a call outside the signature parameters
        // fails closed — and a once-callable parameter admits exactly one
        // call in the whole body.
        for (parameter, calls) in &facts.callback_calls {
            let Some(BodyType::Callable { mutable, .. }) = self.parameters.get(*parameter as usize)
            else {
                return Err(invalid(
                    "callback call outside the signature parameters",
                ));
            };
            if !mutable && *calls > 1 {
                return Err(invalid("a once-callable parameter admits exactly one call"));
            }
        }
        if matches!(self.result, BodyType::Callable { .. }) {
            return Err(invalid("callback types are not admitted as body results"));
        }
        let unit_store = self.unit_simd_store().is_some();
        if self.parameters.iter().any(|ty| *ty == BodyType::Unit)
            || (self.result == BodyType::Unit && !unit_store)
        {
            return Err(invalid("Unit results require a complete standalone SIMD store"));
        }
        if self.callable_form == ScalarCallableForm::OverflowOption {
            fn arithmetic_operand(expr: &Expression) -> bool {
                match expr {
                    Expression::I64 { .. } | Expression::Integer { .. } | Expression::Binding { .. } => true,
                    Expression::CheckedArithmetic { operator, left, right } =>
                        !matches!(operator, CheckedArithmetic::Divide | CheckedArithmetic::Remainder) && arithmetic_operand(left) && arithmetic_operand(right),
                    _ => false,
                }
            }
            if self.result.clone().integer_bounds().is_none()
                || !matches!(self.statements.as_slice(), [Statement::Return { value }] if arithmetic_operand(value))
            {
                return Err(invalid("overflow-option requires one fixed-width integer arithmetic return"));
            }
        }
        // A closure value carries no body-surface type of its own, so any
        // position that would type it (bindings, returns, call arguments)
        // conflates it with its result type and fails closed. The admitted
        // position is the discarded statement: the closure is evaluated for
        // its capture identity and dropped.
        check_closure_positions(&self.statements)?;
        // Every type variable in the body must carry a canonical spelling:
        // the wire decode restricts the spellings, so a constructed body
        // outside it could never round-trip and admission fails closed.
        if self.parameters.iter().any(shared_byte_table) || shared_byte_table(&self.result) {
            return Err(invalid("a shared byte table cannot cross a function boundary"));
        }
        check_body_type_variables(&self.parameters, &self.result, &self.statements)?;
        let checked_authenticated_rewrite = source_rewrite::checked_authenticated_body(self);
        let mut next = BindingIds {
            cold_locals: cold::validate(self)?,
            checked_source_rewrite: source_rewrite::checked_body(self) || checked_authenticated_rewrite || guard_projector::checked_body(self),
            checked_authenticated_rewrite,
            checked_link_join: link_join::checked_body(self),
            checked_link_validator: link_validator::checked_body(self),
            checked_call_projector: call_projector::checked_body(self),
            checked_fallible_copy: crate::named_function_text::fallible_copy::reference(self).is_some(),
            checked_owned_update: crate::named_function_text::owned_update_reference(self).is_some(),
            ..BindingIds::default()
        };
        let mut active = BTreeMap::new();
        for ty in &self.parameters {
            // Reserve the loan's binding position but never authorize a
            // value read, move, capture, or return from this slot.
            let id = next_id(&mut next)?;
            if ty != &BodyType::SharedInput { active.insert(id, ty.clone()); }
        }
        if !validate_block(&self.statements, &mut active, &mut next, &self.result, None, &mut 0, false)?
            && !unit_store
        {
            return Err(invalid("scalar body must exit on every path"));
        }
        Ok(())
    }

    /// PC-9/10. The sole multi-argument primitive takes the seven wrapper
    /// bindings in signature order. A discard exits only in the Never case.
    /// The graph checks the registered outcome and owning declaration.
    fn validate_primitive_wrapper(&self) -> Result<()> {
        if self.callable_form != ScalarCallableForm::Ordinary
            || self.callable_kind != ScalarCallableKind::Synchronous
        {
            return Err(invalid("primitive wrapper must be ordinary and synchronous"));
        }
        let (call, result, arity) = match (&self.result, self.statements.as_slice()) {
            (BodyType::AbiResult | BodyType::Scalar(ScalarType::I64), [Statement::Return { value }]) =>
                (value, self.result.clone(), 7),
            (BodyType::Never, [Statement::Discard { value }]) => (value, BodyType::Unit, 0),
            (BodyType::CMutPtrI32, [Statement::Return { value }]) => (value, BodyType::CMutPtrI32, 0),
            _ => return Err(invalid("expected one primitive wrapper statement")),
        };
        let Expression::PrimitiveCall { reference, operand: None, arguments, result: actual } = call else {
            return Err(invalid("expected a primitive wrapper call without a single operand"));
        };
        if actual != &result || self.parameters.len() != arity || arguments.len() != arity
            || self.parameters.iter().any(|ty| *ty != BodyType::Scalar(ScalarType::Usize))
            || arguments.iter().enumerate().any(|(index, argument)| {
                !matches!(argument, Expression::Binding { id } if *id as usize == index)
            })
        {
            return Err(invalid("primitive wrapper signature, result or argument order mismatch"));
        }
        check_primitive_reference(reference)
    }

    /// Hash through the shared, strictly validated versioned identity path.
    pub fn body_hash(&self) -> Result<String> {
        let ast = AstEnvelope { encoding_version: AST_ENCODING_VERSION, body: self.clone() };
        crate::semantic_identity::body_hash(&serde_json::to_value(ast)?)
    }
}

/// Exact semantic reference, independent of selected provider version.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageCall {
    pub package_slot: String,
    pub qualified_interface: String,
    pub required_interface_hash: String,
    pub required_contract_hash: String,
    pub function_signature_hash: String,
}

impl PackageCall {
    pub fn validate(&self) -> Result<()> {
        for hash in [&self.required_interface_hash, &self.required_contract_hash, &self.function_signature_hash] {
            crate::check_hash(hash)?;
        }
        let imports = [crate::unified_imports::Import {
            library: self.package_slot.clone(),
            kind: crate::unified_imports::ImportType::NativePackage,
            version: None,
        }];
        let candidates = [(self.package_slot.clone(), self.qualified_interface.clone())];
        crate::unified_imports::resolve_qualified_interface(&self.qualified_interface, &imports, &candidates)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn body(parameter: &str, local: &str) -> ScalarBody {
        ScalarBody::normalize(&[(parameter.into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64), &[
            AuthoredStatement::Block(vec![AuthoredStatement::Let {
                name: local.into(), ty: BodyType::Scalar(ScalarType::I64),
                initializer: AuthoredExpression::Name(parameter.into()),
            }]),
            AuthoredStatement::Return(AuthoredExpression::Name(parameter.into())),
        ]).unwrap()
    }
    #[test]
    fn renames_and_shadowing_preserve_binding_identity() {
        assert_eq!(body("a", "a").body_hash().unwrap(), body("x", "y").body_hash().unwrap());
        let mut changed = body("a", "b");
        changed.statements[1] = Statement::Return { value: Expression::Binding { id: 1 } };
        assert!(changed.body_hash().is_err());
    }
    #[test]
    fn shared_byte_table_retains_literal_bounds_and_borrow_mode() {
        let index = |value: &str| Expression::Integer { ty: ScalarType::Usize, value: value.into() };
        let table: BodyType = parse_body_type_annotation("[ByteSlice; 2]").unwrap();
        let literal = |end| Expression::RangeSlice {
            base: Box::new(Expression::ByteString { bytes: b"abc".to_vec(), length: 3 }),
            start: Box::new(index("1")), end: Some(Box::new(index(end))),
        };
        let mut body = ScalarBody {
            callable_form: Default::default(), callable_kind: Default::default(),
            parameters: vec![], result: BodyType::Scalar(ScalarType::Usize),
            statements: vec![
                Statement::Let { id: 0, ty: table.clone(), initializer: Expression::ArrayLiteral {
                    length: 2, elements: vec![literal("3"), literal("1")],
                }},
                Statement::Return { value: Expression::SliceLen {
                    operand: Box::new(Expression::Binding { id: 0 }),
                }},
            ],
        };
        assert!(body.validate().is_ok());
        let wire = serde_json::to_value(&body).unwrap();
        assert_eq!(wire["statements"][0]["ty"], "[Sequence<U8>; 2]");
        assert!(parse_body_type_annotation("[MutSequence<U8>; 2]").is_err());
        for invalid in ["0", "4", "01"] {
            let mut rejected = body.clone();
            let Statement::Let { initializer: Expression::ArrayLiteral { elements, .. }, .. }
                = &mut rejected.statements[0] else { unreachable!() };
            elements[0] = literal(invalid);
            assert!(rejected.validate().is_err(), "{invalid}");
        }
        let mut escape = body.clone();
        escape.result = table;
        escape.statements[1] = Statement::Return { value: Expression::Binding { id: 0 } };
        assert!(escape.validate().is_err());
        body.statements.insert(1, Statement::Assign {
            place: Place::Element { base: Box::new(Expression::Binding { id: 0 }), index: Box::new(index("0")) },
            value: literal("2"),
        });
        assert!(body.validate().is_err());
    }

    #[test]
    fn strict_nodes_and_types() {
        let mut value = serde_json::to_value(body("a", "b")).unwrap();
        value["statements"][1]["extra"] = serde_json::json!(true);
        assert!(serde_json::from_value::<ScalarBody>(value).is_err());
        let mut wrong = body("a", "b");
        wrong.result = BodyType::Scalar(ScalarType::Bool);
        assert!(wrong.validate().is_err());
    }
    #[test]
    fn distinct_bindings_are_not_collapsed() {
        let make = |name: &str| ScalarBody::normalize(
            &[("a".into(), BodyType::Scalar(ScalarType::I64)),
              ("b".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Return(AuthoredExpression::Name(name.into()))],
        ).unwrap().body_hash().unwrap();
        assert_ne!(make("a"), make("b"));
    }
}


/// Project the already-lowered scalar IR (server/scalar_source.rs) into the
/// experimental subset. The caller supplies resolved parameter/result types.
/// Calls without an explicitly resolved catalog are rejected.
pub fn project_scalar_ir(
    parameters: &[(String, ScalarType)],
    result: ScalarType,
    ir: &Value,
) -> Result<ScalarBody> {
    project_scalar_ir_with_calls(parameters, result, ir, &BTreeMap::new())
}

/// A resolved ordinary scalar call signature. This is a typed projection,
/// not a substitute for validating the actual immutable callee signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalarCallSignature {
    pub parameters: Vec<ScalarType>,
    pub result: ScalarType,
}

/// A resolved floating-point call signature supplied by an authorized
/// resolver: the body-surface parameter and result types of the pinned
/// implementation. This is a typed projection, not a substitute for
/// validating the actual immutable callee signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FloatCallSignature {
    pub parameters: Vec<BodyType>,
    pub result: BodyType,
}

impl FloatCallSignature {
    fn validate(&self) -> Result<()> {
        // Sum values do not cross a call surface in this increment: option
        // and result types stay off the argument list, so sum-typed
        // arguments fail closed like the scalar call signatures. Exact
        // record types enter only through the record fragment's authorized
        // revision resolver, never through a float call signature, and
        // callback markers are body-parameter surfaces only.
        if self.parameters.iter().any(|ty| matches!(ty, BodyType::Option(_) | BodyType::Result(_, _))) {
            return Err(invalid("sum types are not admitted as call parameters"));
        }
        if self.parameters.iter().any(|ty| matches!(ty, BodyType::Record(_)))
            || matches!(self.result, BodyType::Record(_))
        {
            return Err(invalid("record types are not admitted in float call signatures"));
        }
        if self.parameters.iter().any(|ty| matches!(ty, BodyType::Callable { .. }))
            || matches!(self.result, BodyType::Callable { .. })
        {
            return Err(invalid("callback types are not admitted in float call signatures"));
        }
        Ok(())
    }
}

/// A resolved receiver-call signature supplied by an authorized resolver:
/// the body-surface types of the explicit (non-receiver) parameters and the
/// result. The receiver itself is carried by the call node's typed
/// ownership role and never appears in the parameter list. Sums stay off
/// call surfaces; record-valued parameters and results are admitted only
/// through the exact record revisions the resolver admitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordCallSignature {
    pub parameters: Vec<BodyType>,
    pub result: BodyType,
}

impl RecordCallSignature {
    fn validate(&self) -> Result<()> {
        if self.parameters.iter().any(|ty| matches!(ty, BodyType::Option(_) | BodyType::Result(_, _))) {
            return Err(invalid("sum types are not admitted as call parameters"));
        }
        if self.parameters.iter().any(|ty| matches!(ty, BodyType::Callable { .. }))
            || matches!(self.result, BodyType::Callable { .. })
        {
            return Err(invalid("callback types are not admitted as call parameters"));
        }
        Ok(())
    }
}

/// One initialized member of an exact record literal. The member name and
/// its resolved type come from the exact record revision through the
/// authorized resolver, never from the authored spelling; the authored
/// initializer order is identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordField {
    pub name: String,
    pub ty: BodyType,
    pub value: Expression,
}

/// Catalog entries must be supplied by an authorized resolver. Key by the
/// exact implementation AND required contract, never a spelling or alias.
pub type FloatCallCatalog = BTreeMap<(String, String), FloatCallSignature>;

/// Validate the exact registered primitive contract reference: the sha256
/// content-hash spelling the primitive registry emits.
fn check_primitive_reference(reference: &str) -> Result<()> {
    let Some(hex) = reference.strip_prefix("sha256:") else {
        return Err(invalid("primitive call reference must be a sha256 content hash"));
    };
    crate::check_hash(hex)
}

/// Catalog entries must be supplied by an authorized resolver. Key by the
/// exact implementation AND required contract, never a spelling or alias.
pub type ScalarCallCatalog = BTreeMap<(String, String), ScalarCallSignature>;

/// Resolve an exact signature row using its owning manifest and recompute its
/// identity before projecting it. Do not accept caller-supplied scalar types.
pub fn scalar_signature_from_row(
    manifest: &crate::Manifest, hash: &str, signatures: &crate::Rows,
) -> Result<ScalarCallSignature> {
    crate::check_hash(hash)?;
    let row = signatures.get(hash).ok_or_else(|| invalid("missing exact signature row"))?;
    if row.as_object().map(|fields| fields.len()) != Some(2)
        || row["function_signature_hash"].as_str() != Some(hash)
    {
        return Err(invalid("signature row key or shape mismatch"));
    }
    let text = row["function_signature_content"].as_str()
        .ok_or_else(|| invalid("missing signature content"))?;
    let signature = crate::resolve_function_signature(manifest, hash, text)?.into_scalar()?;
    let params = signature.typed["params"].as_array()
        .ok_or_else(|| invalid("missing scalar parameters"))?;
    let parameters = params.iter().map(|param| {
        Ok(serde_json::from_value::<ScalarType>(param[1].clone())?)
    }).collect::<Result<Vec<_>>>()?;
    let result = serde_json::from_value::<ScalarType>(signature.typed["result"].clone())?;
    Ok(ScalarCallSignature { parameters, result })
}

/// Build a conservative direct-call catalog from immutable semantic FUNCTIONS
/// rows and their exact signature rows. Only an identical required/provided
/// contract is admitted here; other compatible contracts need a verified
/// compatibility receipt in the production graph. The input rows must be
/// caller-authorized, and the callback must check exact function-contract
/// admission in the owning graph, not merely hash syntax.
pub fn build_exact_scalar_call_catalog(
    manifest: &crate::Manifest,
    functions: &crate::Rows,
    signatures: &crate::Rows,
    pins: &[(String, String)],
    caller_scope: (&str, &str),
    mut admitted_contract: impl FnMut(&str) -> Result<()>,
) -> Result<ScalarCallCatalog> {
    if !crate::valid_binding_target(caller_scope.0, caller_scope.1) {
        return Err(invalid("invalid caller target scope"));
    }
    let mut catalog = BTreeMap::new();
    for (implementation, required) in pins {
        crate::check_hash(required)?;
        let row = functions.get(implementation).ok_or_else(|| invalid("missing exact implementation row"))?;
        let function = crate::semantic_identity::SemanticFunction::from_row(implementation, row)?;
        if function.provided_contract_hash != *required {
            return Err(invalid("nonidentical required contract needs verified compatibility"));
        }
        admitted_contract(required)?;
        if !crate::BUILD_TARGETS.iter().copied().filter(|target| crate::target_matches(caller_scope, *target))
            .all(|target| crate::target_matches((&function.arch, &function.os), target))
        {
            return Err(invalid("callee does not cover caller target scope"));
        }
        let signature = scalar_signature_from_row(manifest, &function.function_signature_hash, signatures)?;
        let envelope: AstEnvelope = serde_json::from_value(function.canonical_body.clone())?;
        envelope.validate()?;
        let body_parameters: Option<Vec<ScalarType>> =
            envelope.body.parameters.iter().map(|ty| ty.clone().scalar()).collect();
        if envelope.body.callable_form != ScalarCallableForm::Ordinary
            || body_parameters.as_deref() != Some(signature.parameters.as_slice())
            || envelope.body.result.scalar() != Some(signature.result)
        {
            return Err(invalid("callee body does not match ordinary scalar signature"));
        }
        catalog.insert((implementation.clone(), required.clone()), signature);
    }
    Ok(catalog)
}

/// Exact required interface references, independent of provider selections.
/// All keys and signatures must originate in the authorized semantic resolver.
pub type ScalarPackageCallCatalog = BTreeMap<PackageCall, ScalarCallSignature>;

/// Build the caller's exact requirement catalog from retained, authorized
/// interface and signature rows. The interface identity uses the existing
/// server formula; no selected provider row or version enters the projection.
/// The callback must check ownership, visibility, and the semantic association
/// of the required signature and contract with this interface revision. The
/// historical interface row itself commits only to name and public contract.
/// This conservative path accepts only the interface's exact public contract.
pub fn build_exact_scalar_package_catalog(
    manifest: &crate::Manifest,
    imports: &[crate::unified_imports::Import],
    interfaces: &crate::Rows,
    signatures: &crate::Rows,
    requirements: &[PackageCall],
    admitted_requirement: impl FnMut(&PackageCall) -> Result<()>,
) -> Result<ScalarPackageCallCatalog> {
    package_catalog(manifest, imports, interfaces, signatures, requirements, false, admitted_requirement)
}

/// Build the unified catalog from the caller's retained interface revisions.
/// The immutable pin identifies the prototype even with no local implementation.
pub fn build_unified_scalar_package_catalog(
    package: &crate::Package,
    imports: &[crate::unified_imports::Import],
    requirements: &[PackageCall],
    admitted_requirement: impl FnMut(&PackageCall) -> Result<()>,
) -> Result<ScalarPackageCallCatalog> {
    if !package.is_unified_profile() {
        return Err(invalid("a unified requirement catalog requires a unified package"));
    }
    package_catalog(
        &package.manifest, imports, &package.tables["interfaces"],
        &package.tables["function_signatures"], requirements, true, admitted_requirement,
    )
}

fn package_catalog(
    manifest: &crate::Manifest,
    imports: &[crate::unified_imports::Import],
    interfaces: &crate::Rows,
    signatures: &crate::Rows,
    requirements: &[PackageCall],
    unified: bool,
    mut admitted_requirement: impl FnMut(&PackageCall) -> Result<()>,
) -> Result<ScalarPackageCallCatalog> {
    crate::unified_imports::validate_imports(imports, false)?;
    let mut catalog = BTreeMap::new();
    for reference in requirements {
        reference.validate()?;
        if !imports.iter().any(|row| row.library == reference.package_slot
            && row.kind == crate::unified_imports::ImportType::NativePackage)
        {
            return Err(invalid("missing declared native package slot"));
        }
        let row = interfaces.get(&reference.required_interface_hash)
            .ok_or_else(|| invalid("missing exact required interface row"))?;
        if row.as_object().map(|fields| fields.len()) != Some(if unified { 4 } else { 3 })
            || (unified && row["function_signature_hash"].as_str() != Some(&reference.function_signature_hash))
            || row["interface_hash"].as_str() != Some(reference.required_interface_hash.as_str())
            || row["name"].as_str() != Some(reference.qualified_interface.as_str())
            || row["public_contract_hash"].as_str() != Some(reference.required_contract_hash.as_str())
        {
            return Err(invalid("required interface row does not match exact requirement"));
        }
        let computed = if unified {
            crate::semantic_identity::interface_hash(
                &reference.qualified_interface, &reference.required_contract_hash, &reference.function_signature_hash,
            )?
        } else {
            crate::content_hash("llmlang-server-interface-v1",
                &serde_json::json!({"name": reference.qualified_interface,
                    "public_contract_hash": reference.required_contract_hash}))?
        };
        if computed != reference.required_interface_hash {
            return Err(invalid("required interface identity mismatch"));
        }
        let signature = scalar_signature_from_row(manifest, &reference.function_signature_hash, signatures)?;
        admitted_requirement(reference)?;
        catalog.insert(reference.clone(), signature);
    }
    // A qualified source spelling must identify exactly one retained requirement.
    // Reject ambiguity instead of selecting the newest revision or longest slot.
    for reference in catalog.keys() {
        resolve_scalar_package_call(&reference.qualified_interface, imports, &catalog)?;
    }
    Ok(catalog)
}

/// Resolve the authored spelling against declared native imports and authorized
/// interface requirements. Never select a provider or guess a requirement revision.
pub fn resolve_scalar_package_call<'a>(
    authored: &str,
    imports: &[crate::unified_imports::Import],
    packages: &'a ScalarPackageCallCatalog,
) -> Result<&'a PackageCall> {
    resolve_retained_package_call(authored, imports, packages.keys())
}

/// Resolve a path before the source fragment determines which signature
/// checker applies. Consider every matching revision, including non-scalars.
/// This identifies a requirement only. Its prototype and contract must still
/// be checked against the selected interface before projecting a typed body.
pub fn resolve_retained_package_call<'a>(
    authored: &str,
    imports: &[crate::unified_imports::Import],
    references: impl Iterator<Item = &'a PackageCall> + Clone,
) -> Result<&'a PackageCall> {
    let candidates: Vec<_> = references.clone().map(|reference| {
        reference.validate()?;
        Ok((reference.package_slot.clone(), reference.qualified_interface.clone()))
    }).collect::<Result<Vec<_>>>()?;
    let (slot, interface) = crate::unified_imports::resolve_qualified_interface(authored, imports, &candidates)?;
    let mut matches = references.filter(|reference|
        reference.package_slot == slot && reference.qualified_interface == interface);
    let reference = matches.next().ok_or_else(|| invalid("missing exact interface requirement"))?;
    if matches.next().is_some() {
        return Err(invalid("ambiguous exact interface requirement"));
    }
    Ok(reference)
}

/// Exact record revisions authorized for layout queries, keyed by the authored
/// record pin. Values originate in the authorized structure rows, never in
/// caller spellings.
pub type ScalarLayoutQueryCatalog = BTreeMap<String, ExactLayoutQuery>;

/// Build the exact layout-query catalog from authorized structure rows,
/// mirroring the historical `size_type_hash` resolution: every queried record
/// pin must resolve to a C record declaration whose row commits to an exact
/// record-revision type hash. A missing row, a variant (non-C) declaration or
/// a missing or malformed type hash fails closed. The callback must establish
/// record-revision admission in its owning graph (identity re-derivation or
/// membership); hash syntax alone is not authorization.
pub fn build_exact_layout_query_catalog(
    structures: &crate::Rows,
    records: &[String],
    mut admitted_record: impl FnMut(&ExactLayoutQuery) -> Result<()>,
) -> Result<ScalarLayoutQueryCatalog> {
    let mut catalog = BTreeMap::new();
    for record in records {
        if !crate::structure::exact_digest(record) {
            return Err(invalid("invalid exact layout query record pin"));
        }
        let row = structures.get(record)
            .ok_or_else(|| invalid("missing exact structure row for layout query"))?;
        let declaration: crate::structure::Declaration =
            serde_json::from_value(row["canonical_declaration"].clone())?;
        if declaration.variants.is_some() {
            return Err(invalid("layout query requires a C record layout"));
        }
        let type_hash = row["type_hash"].as_str()
            .ok_or_else(|| invalid("missing exact record revision type hash"))?;
        crate::check_hash(type_hash)?;
        let reference = ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash: type_hash.into() };
        admitted_record(&reference)?;
        catalog.insert(record.clone(), reference);
    }
    Ok(catalog)
}

/// One exact record revision admitted for body use. Members are
/// declaration-ordered (parents first, then fields) with their resolved body
/// types; nested inline records resolve recursively through their own
/// admitted revisions. Resource records are not constructible as literals:
/// acquisition is their only admitted construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExactRecordRevision {
    pub type_hash: String,
    pub members: Vec<ExactRecordMember>,
    pub constructible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExactRecordMember {
    pub name: String,
    pub ty: BodyType,
}

/// Exact record revisions authorized for body use, keyed by the authored
/// record pin. Values originate in the authorized structure rows, never in
/// caller spellings.
pub type ScalarRecordCatalog = BTreeMap<String, ExactRecordRevision>;

/// One resolved associated operation admitted for receiver calls, keyed by
/// the exact implementation and required contract, mirroring the scalar and
/// float call catalogs. The declared receiver revision and ownership role
/// come from the pinned implementation's own signature row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExactMethodCall {
    pub receiver_type_hash: String,
    pub receiver_mode: ReceiverMode,
    pub signature: RecordCallSignature,
}

/// Exact receiver calls authorized for the caller, keyed by the exact
/// implementation AND required contract, never a spelling or alias.
pub type RecordMethodCatalog = BTreeMap<(String, String), ExactMethodCall>;

/// Resolve one exact record revision (and, depth-first, every inline record
/// member it needs) from authorized structure rows. A missing row, a variant
/// (non-C) declaration, a missing or malformed type hash, a constant member,
/// a duplicate member name or an ambiguous shared type hash fails closed.
fn resolve_exact_record_revision(
    pin: &str,
    structures: &crate::Rows,
    resolved: &mut ScalarRecordCatalog,
    types: &mut BTreeMap<String, String>,
    in_progress: &mut BTreeSet<String>,
    admitted_record: &mut dyn FnMut(&ExactRecordRevision) -> Result<()>,
) -> Result<()> {
    if resolved.contains_key(pin) {
        return Ok(());
    }
    if !crate::structure::exact_digest(pin) {
        return Err(invalid("invalid exact record body pin"));
    }
    if !in_progress.insert(pin.to_owned()) {
        return Err(invalid("cyclic exact record declarations"));
    }
    let row = structures.get(pin)
        .ok_or_else(|| invalid("missing exact structure row for record body use"))?;
    let declaration: crate::structure::Declaration =
        serde_json::from_value(row["canonical_declaration"].clone())?;
    if declaration.variants.is_some() {
        return Err(invalid("record body types require a C record revision"));
    }
    let type_hash = row["type_hash"].as_str()
        .ok_or_else(|| invalid("missing exact record revision type hash"))?;
    crate::check_hash(type_hash)?;
    if let Some(prior) = types.get(type_hash) {
        return Err(invalid(format!(
            "ambiguous exact record revision type hash {type_hash} shared by {prior} and {pin}"
        )));
    }
    let names: Vec<String> = declaration.parents.iter().map(|parent| parent.name.clone())
        .chain(declaration.fields.iter().map(|field| field.name.clone())).collect();
    let mut members = Vec::with_capacity(names.len());
    for (name, kind) in names.into_iter().zip(declaration.record_members()?) {
        let ty = match kind {
            crate::structure::MemberType::Scalar(kind) => BodyType::from_annotation(&kind)?,
            crate::structure::MemberType::Structure { struct_impl_hash } => {
                resolve_exact_record_revision(&struct_impl_hash, structures, resolved,
                    types, in_progress, admitted_record)?;
                BodyType::Record(resolved[&struct_impl_hash].type_hash.clone())
            }
            crate::structure::MemberType::FixedArray { .. } => {
                return Err(invalid("fixed array fields are unsupported in canonical record values"));
            }
            crate::structure::MemberType::Constant { .. } => {
                return Err(invalid("record body types do not admit constant members"));
            }
        };
        members.push(ExactRecordMember { name, ty });
    }
    let mut seen = BTreeSet::new();
    if members.iter().any(|member| !crate::structure::identifier(&member.name)
        || !seen.insert(member.name.as_str()))
    {
        return Err(invalid("invalid or duplicate record member name"));
    }
    let revision = ExactRecordRevision {
        type_hash: type_hash.to_owned(),
        members,
        constructible: declaration.resource.is_none(),
    };
    admitted_record(&revision)?;
    types.insert(type_hash.to_owned(), pin.to_owned());
    resolved.insert(pin.to_owned(), revision);
    in_progress.remove(pin);
    Ok(())
}

/// Build the exact record catalog from authorized structure rows, mirroring
/// the exact layout-query resolution: every authored record pin must resolve
/// to a C record declaration whose row commits to an exact record-revision
/// type hash, and every inline record member resolves recursively through
/// its own admitted revision. A missing row, a variant (non-C) declaration,
/// a missing or malformed type hash, a constant member, a cyclic declaration
/// or an ambiguous shared type hash fails closed. The callback must
/// establish record-revision admission in its owning graph (identity
/// re-derivation or membership); hash syntax alone is not authorization.
pub fn build_exact_record_catalog(
    structures: &crate::Rows,
    records: &[String],
    mut admitted_record: impl FnMut(&ExactRecordRevision) -> Result<()>,
) -> Result<ScalarRecordCatalog> {
    let mut resolved = BTreeMap::new();
    let mut types = BTreeMap::new();
    let mut in_progress = BTreeSet::new();
    for record in records {
        resolve_exact_record_revision(record, structures, &mut resolved, &mut types,
            &mut in_progress, &mut admitted_record)?;
    }
    Ok(resolved)
}

/// Map one common typed-signature kind to a body type through the admitted
/// record revisions. Scalar and float spellings parse as annotations; exact
/// record pins resolve through their revisions; record borrows and constant
/// kinds fail closed.
fn record_signature_type(
    kind: &Value,
    resolved: &ScalarRecordCatalog,
) -> Result<BodyType> {
    if let Some(name) = kind.as_str() {
        return BodyType::from_annotation(name);
    }
    if let Some(hash) = kind.get("struct_impl_hash").and_then(Value::as_str) {
        let revision = resolved.get(hash)
            .ok_or_else(|| invalid(format!("missing exact record pin {hash}")))?;
        return Ok(BodyType::Record(revision.type_hash.clone()));
    }
    if kind.get("borrow").is_some() {
        return Err(invalid("record borrows are admitted only as the receiver parameter"));
    }
    Err(invalid("unsupported receiver-call parameter type"))
}

/// Build the exact receiver-call catalog from authorized canonical semantic
/// function rows and their exact signature rows, mirroring the scalar direct
/// call catalog: every pin must resolve to an exact implementation whose
/// provided contract equals the required one, whose declared receiver is a
/// `self` parameter pinned to an exact record revision, and whose explicit
/// parameters and result resolve to body types through the admitted record
/// revisions. Nonidentical required contracts, record borrows outside the
/// receiver, generic or callable-effect signatures and callees that do not
/// cover the caller target scope fail closed. The callback must establish
/// exact function-contract admission in the owning graph; hash syntax alone
/// is not authorization.
pub fn build_exact_method_call_catalog(
    manifest: &crate::Manifest,
    functions: &crate::Rows,
    signatures: &crate::Rows,
    structures: &crate::Rows,
    pins: &[(String, String)],
    caller_scope: (&str, &str),
    mut admitted_contract: impl FnMut(&str) -> Result<()>,
) -> Result<RecordMethodCatalog> {
    if !crate::valid_binding_target(caller_scope.0, caller_scope.1) {
        return Err(invalid("invalid caller target scope"));
    }
    let mut types = BTreeMap::new();
    let mut in_progress = BTreeSet::new();
    let mut resolved = BTreeMap::new();
    let mut admit_unused = |_revision: &ExactRecordRevision| Ok(());
    let mut catalog = BTreeMap::new();
    for (implementation, required) in pins {
        crate::check_hash(required)?;
        let row = functions.get(implementation)
            .ok_or_else(|| invalid("missing exact implementation row"))?;
        let function = crate::semantic_identity::SemanticFunction::from_row(implementation, row)?;
        if function.provided_contract_hash != *required {
            return Err(invalid("nonidentical required contract needs verified compatibility"));
        }
        admitted_contract(required)?;
        if !crate::BUILD_TARGETS.iter().copied().filter(|target| crate::target_matches(caller_scope, *target))
            .all(|target| crate::target_matches((&function.arch, &function.os), target))
        {
            return Err(invalid("callee does not cover caller target scope"));
        }
        let row = signatures.get(&function.function_signature_hash)
            .ok_or_else(|| invalid("missing exact signature row"))?;
        if row.as_object().map(|fields| fields.len()) != Some(2)
            || row["function_signature_hash"].as_str() != Some(function.function_signature_hash.as_str())
        {
            return Err(invalid("signature row key or shape mismatch"));
        }
        let text = row["function_signature_content"].as_str()
            .ok_or_else(|| invalid("missing signature content"))?;
        let signature = crate::resolve_function_signature(
            manifest, &function.function_signature_hash, text,
        )?;
        if signature.typed.get("type_parameters").is_some() || signature.typed.get("callable_kind").is_some() {
            return Err(invalid(
                "receiver calls require a synchronous operation over concrete record revisions",
            ));
        }
        let parameters = signature.typed["parameters"].as_array()
            .ok_or_else(|| invalid("missing signature parameters"))?;
        let [receiver, explicit @ ..] = &parameters[..] else {
            return Err(invalid("receiver call requires a receiver parameter"));
        };
        if receiver["name"] != "self" {
            return Err(invalid("receiver call requires a self receiver parameter"));
        }
        let (receiver_pin, receiver_mode) = crate::structure::receiver_type(&receiver["type"])
            .ok_or_else(|| invalid("receiver call requires an exact record receiver"))?;
        resolve_exact_record_revision(receiver_pin, structures, &mut resolved, &mut types,
            &mut in_progress, &mut admit_unused)?;
        let receiver_type_hash = resolved[receiver_pin].type_hash.clone();
        let mut resolved_parameters = Vec::with_capacity(explicit.len());
        for parameter in explicit {
            resolved_parameters.push(record_signature_type(&parameter["type"], &resolved)?);
        }
        let result = record_signature_type(&signature.typed["result"], &resolved)?;
        let signature = RecordCallSignature { parameters: resolved_parameters, result };
        catalog.insert((implementation.clone(), required.clone()), ExactMethodCall {
            receiver_type_hash, receiver_mode, signature,
        });
    }
    Ok(catalog)
}

/// Project direct calls before proof lowering introduces temporary aliases.
/// Graph admission must independently verify each catalog entry against its
/// implementation, signature, required contract, target and visibility.
pub fn project_scalar_ir_with_calls(
    parameters: &[(String, ScalarType)],
    result: ScalarType,
    ir: &Value,
    calls: &ScalarCallCatalog,
) -> Result<ScalarBody> {
    project_scalar_ir_with_references(parameters, result, ir, calls, &BTreeMap::new(), &BTreeMap::new())
}

/// Project already-resolved package call objects, never provider-pinned proof IR.
/// The intermediate object has exactly package_call and arguments fields.
/// A source adapter must resolve qualified paths against the caller's imports
/// and authorized interface catalog before constructing these objects.
pub fn project_scalar_ir_with_references(
    parameters: &[(String, ScalarType)],
    result: ScalarType,
    ir: &Value,
    calls: &ScalarCallCatalog,
    packages: &ScalarPackageCallCatalog,
    layouts: &ScalarLayoutQueryCatalog,
) -> Result<ScalarBody> {
    project_named_scalar(parameters, result, ir, calls, packages, layouts, false)
}

pub(crate) fn project_named_scalar(
    parameters: &[(String, ScalarType)],
    result: ScalarType,
    ir: &Value,
    calls: &ScalarCallCatalog,
    packages: &ScalarPackageCallCatalog,
    layouts: &ScalarLayoutQueryCatalog,
    counted: bool,
) -> Result<ScalarBody> {
    #[derive(Clone, Default)]
    struct Types {
        scalars: BTreeMap<String, ScalarType>,
        arrays: BTreeMap<String, ScalarType>,
    }
    let mut types = Types::default();
    for (name, ty) in parameters {
        if types.scalars.insert(name.clone(), *ty).is_some() {
            return Err(invalid("duplicate parameter"));
        }
    }
    fn expr(value: &Value, types: &Types, calls: &ScalarCallCatalog, packages: &ScalarPackageCallCatalog, layouts: &ScalarLayoutQueryCatalog) -> Result<(AuthoredExpression, ScalarType)> {
        if let Some(fields) = value.as_object() {
            if let Some(record) = fields.get("exact_layout_size") {
                // The frontend object carries only the authored record pin;
                // the exact revision reference comes from the authorized
                // resolver, never from the spelling.
                if fields.len() != 1 {
                    return Err(invalid("unexpected layout query fields"));
                }
                let pin = record.as_str()
                    .ok_or_else(|| invalid("invalid exact layout query record pin"))?;
                let reference = layouts.get(pin)
                    .ok_or_else(|| invalid("unresolved exact layout query record"))?;
                return Ok((AuthoredExpression::LayoutQuery { reference: reference.clone() }, ScalarType::U64));
            }
            if let Some(required) = fields.get("package_call") {
                if fields.len() != 2 || !fields.contains_key("arguments") {
                    return Err(invalid("unexpected package call fields"));
                }
                let reference: PackageCall = serde_json::from_value(required.clone())?;
                reference.validate()?;
                let signature = packages.get(&reference)
                    .ok_or_else(|| invalid("unresolved exact package interface requirement"))?;
                let args = value["arguments"].as_array().ok_or_else(|| invalid("missing package call arguments"))?;
                if args.len() != signature.parameters.len() {
                    return Err(invalid("package call argument count mismatch"));
                }
                let mut arguments = Vec::new();
                for (arg, expected) in args.iter().zip(&signature.parameters) {
                    let (arg, actual) = expr(arg, types, calls, packages, layouts)?;
                    if actual != *expected { return Err(invalid("package call argument type mismatch")); }
                    arguments.push(arg);
                }
                return Ok((AuthoredExpression::PackageCall {
                    reference, signature: PackageCallSignature::Scalar(signature.clone()), arguments,
                }, signature.result));
            }
            if fields.len() != 3 {
                return Err(invalid("unexpected direct call fields"));
            }
            let reference = DirectCall {
                impl_hash: value["callee_impl_hash"].as_str().ok_or_else(|| invalid("missing exact implementation"))?.into(),
                required_contract_hash: value["required_contract_hash"].as_str().ok_or_else(|| invalid("missing required contract"))?.into(),
            };
            reference.validate()?;
            let signature = calls.get(&(reference.impl_hash.clone(), reference.required_contract_hash.clone()))
                .ok_or_else(|| invalid("unresolved exact scalar call"))?;
            let args = value["arguments"].as_array().ok_or_else(|| invalid("missing call arguments"))?;
            if args.len() != signature.parameters.len() {
                return Err(invalid("direct call argument count mismatch"));
            }
            let mut arguments = Vec::new();
            for (arg, expected) in args.iter().zip(&signature.parameters) {
                let (arg, actual) = expr(arg, types, calls, packages, layouts)?;
                if actual != *expected { return Err(invalid("direct call argument type mismatch")); }
                arguments.push(arg);
            }
            return Ok((AuthoredExpression::DirectCall {
                reference, signature: signature.clone().into(), arguments,
            }, signature.result));
        }
        match value.as_array().map(Vec::as_slice) {
            Some([tag, condition, yes, no]) if tag == "value_if" => {
                let (condition, test) = expr(condition, types, calls, packages, layouts)?;
                let (yes, kind) = expr(yes, types, calls, packages, layouts)?;
                let (no, other) = expr(no, types, calls, packages, layouts)?;
                if test != ScalarType::Bool || kind != other || matches!(kind, ScalarType::IWord | ScalarType::UWord) {
                    return Err(invalid("expected boolean test and matching fixed scalar branches"));
                }
                Ok((choice(BodyType::Scalar(kind), condition, yes, no), kind))
            }
            Some([tag, name]) if tag == "len" => {
                let name = name.as_str().filter(|name| types.arrays.contains_key(*name))
                    .ok_or_else(|| invalid("expected a fixed array binding"))?;
                Ok((AuthoredExpression::SliceLen {
                    operand: Box::new(AuthoredExpression::Name(name.into())),
                }, ScalarType::Usize))
            }
            Some([tag, name, index]) if tag == "index" => {
                let name = name.as_str().ok_or_else(|| invalid("expected an array name"))?;
                let ty = types.arrays.get(name).ok_or_else(|| invalid("unknown array binding"))?;
                let (index, width) = expr(index, types, calls, packages, layouts)?;
                if width != ScalarType::Usize { return Err(invalid("array indices require USize")); }
                Ok((AuthoredExpression::Index {
                    base: Box::new(AuthoredExpression::Name(name.into())), index: Box::new(index),
                }, *ty))
            }
            Some([tag, value]) if tag == "bool" => Ok((
                AuthoredExpression::Bool(value.as_bool().ok_or_else(|| invalid("invalid boolean"))?),
                ScalarType::Bool,
            )),
            Some([tag, value]) if tag == "i64" => Ok((
                AuthoredExpression::I64(value.as_i64().ok_or_else(|| invalid("invalid i64"))?),
                ScalarType::I64,
            )),
            Some([tag, value]) if ScalarType::from_integer_tag(tag).is_some() => {
                let ty = ScalarType::from_integer_tag(tag).unwrap();
                let value = if let Some(number) = value.as_i64() {
                    number.to_string()
                } else if let Some(number) = value.as_u64() {
                    number.to_string()
                } else {
                    return Err(invalid("expected exact integer IR literal"));
                };
                ty.validate_integer(&value)?;
                Ok((AuthoredExpression::Integer { ty, value }, ty))
            }
            Some([tag, value]) if tag == "var" => {
                let name = value.as_str().ok_or_else(|| invalid("invalid local reference"))?;
                Ok((AuthoredExpression::Name(name.into()), *types.scalars.get(name)
                    .ok_or_else(|| invalid("unresolved local reference"))?))
            }
            Some([tag, target, mode, line, column, operand]) if tag == "integer_conversion" => {
                if !line.as_u64().is_some_and(|n| n > 0) || !column.as_u64().is_some_and(|n| n > 0) {
                    return Err(invalid("invalid integer conversion diagnostic coordinates"));
                }
                let target = ScalarType::from_integer_tag(target)
                    .ok_or_else(|| invalid("invalid integer conversion target"))?;
                let mode = ConversionMode::from_ir(mode)?;
                let (operand, source) = expr(operand, types, calls, packages, layouts)?;
                conversion_type(source, target)?;
                Ok((AuthoredExpression::IntegerConversion {
                    source, target, mode, operand: Box::new(operand),
                }, target))
            }
            Some([tag, inner]) if tag == "not" => {
                let (operand, ty) = expr(inner, types, calls, packages, layouts)?;
                if ty != ScalarType::Bool { return Err(invalid("logical negation requires Bool")); }
                Ok((AuthoredExpression::LogicalNot { operand: Box::new(operand) }, ScalarType::Bool))
            }
            Some([tag, operator, left, right]) if tag == "bin" => {
                let (left, left_type) = expr(left, types, calls, packages, layouts)?;
                let (right, right_type) = expr(right, types, calls, packages, layouts)?;
                if operator == "&&" || operator == "||" {
                    if left_type != ScalarType::Bool || right_type != ScalarType::Bool {
                        return Err(invalid("logical operands must both be Bool"));
                    }
                    let (left, right) = (Box::new(left), Box::new(right));
                    let logical = if operator == "&&" {
                        AuthoredExpression::LogicalAnd { left, right }
                    } else {
                        AuthoredExpression::LogicalOr { left, right }
                    };
                    return Ok((logical, ScalarType::Bool));
                }
                if let Some(operator) = CheckedArithmetic::from_ir(operator) {
                    let result = operator.result_type(left_type, right_type)?;
                    return Ok((AuthoredExpression::CheckedArithmetic {
                        operator, left: Box::new(left), right: Box::new(right),
                    }, result));
                }
                let operator = Comparison::from_ir(operator)?;
                let result = operator.result_type(left_type, right_type)?;
                Ok((AuthoredExpression::Compare {
                    operator,
                    left: Box::new(left),
                    right: Box::new(right),
                }, result))
            }
            _ => Err(invalid("unsupported scalar IR expression for experimental AST")),
        }
    }
    fn array(
        value: &Value, types: &Types, calls: &ScalarCallCatalog,
        packages: &ScalarPackageCallCatalog, layouts: &ScalarLayoutQueryCatalog,
    ) -> Result<(Vec<AuthoredExpression>, ScalarType)> {
        let entries = value[1].as_array().filter(|items|
            value.as_array().is_some_and(|parts| parts.len() == 2) && (1..=256).contains(&items.len()))
            .ok_or_else(|| invalid("expected 1 to 256 initialized scalar elements"))?;
        // All elements are evaluated in the enclosing scope. The
        // new storage is not visible until initialization finishes.
        let mut elements = Vec::new();
        let mut kind = None;
        for entry in entries {
            let (operand, ty) = expr(entry, types, calls, packages, layouts)?;
            if kind.replace(ty).is_some_and(|old| old != ty)
                || matches!(ty, ScalarType::IWord | ScalarType::UWord)
            {
                return Err(invalid("expected one fixed scalar element type"));
            }
            elements.push(operand);
        }
        let element = kind.ok_or_else(|| invalid("empty scalar array"))?;
        Ok((elements, element))
    }
    fn choice(ty: BodyType, condition: AuthoredExpression, yes: AuthoredExpression, no: AuthoredExpression)
        -> AuthoredExpression
    {
        AuthoredExpression::ValueIf {
            ty, condition: Box::new(condition),
            then_statements: vec![], then_value: Box::new(yes),
            else_statements: vec![], else_value: Box::new(no),
        }
    }
    fn array_form(value: &Value) -> bool {
        value[0] == "array" || (value[0] == "value_if" && array_form(&value[2]))
    }
    fn array_value(
        value: &Value, types: &Types, calls: &ScalarCallCatalog,
        packages: &ScalarPackageCallCatalog, layouts: &ScalarLayoutQueryCatalog,
    ) -> Result<(AuthoredExpression, ScalarType, u64)> {
        if value[0] == "array" {
            let (elements, kind) = array(value, types, calls, packages, layouts)?;
            let length = elements.len() as u64;
            return Ok((AuthoredExpression::ArrayLiteral { elements }, kind, length));
        }
        let Some([tag, condition, yes, no]) = value.as_array().map(Vec::as_slice) else {
            return Err(invalid("expected a fixed array literal or choice"));
        };
        if tag != "value_if" { return Err(invalid("expected an array choice")); }
        let (condition, test) = expr(condition, types, calls, packages, layouts)?;
        let (yes, kind, length) = array_value(yes, types, calls, packages, layouts)?;
        let (no, other, size) = array_value(no, types, calls, packages, layouts)?;
        if test != ScalarType::Bool || kind != other || length != size {
            return Err(invalid("expected boolean test and matching fixed array branches"));
        }
        let ty = BodyType::Array { element: Box::new(BodyType::Scalar(kind)), length };
        Ok((choice(ty, condition, yes, no), kind, length))
    }
    fn block(
        ir: &Value,
        counted: bool,
        mut types: Types,
        mut writable: BTreeSet<String>,
        calls: &ScalarCallCatalog,
        packages: &ScalarPackageCallCatalog,
        layouts: &ScalarLayoutQueryCatalog,
    ) -> Result<Vec<AuthoredStatement>> {
        let items = ir.as_array().ok_or_else(|| invalid("expected scalar IR statements"))?;
        let mut authored = Vec::with_capacity(items.len());
        for item in items {
            authored.push(match item.as_array().map(Vec::as_slice) {
                Some([tag, name, source, body]) if !counted && tag == "for" => {
                    let mut inner = types.clone();
                    let mut mutable = writable.clone();
                    let (iterator, element) = match source.as_array().map(Vec::as_slice) {
                        Some([kind, array_name]) if kind == "var" => {
                            let key = array_name.as_str().ok_or_else(|| invalid("expected local array"))?;
                            let element = *types.arrays.get(key).ok_or_else(|| invalid("expected fixed scalar array"))?;
                            mutable.remove(key);
                            (AuthoredExpression::Name(key.into()), element)
                        }
                        Some([kind, _]) if kind == "array" => {
                            let (elements, element) = array(source, &types, calls, packages, layouts)?;
                            (AuthoredExpression::ArrayLiteral { elements }, element)
                        }
                        _ => return Err(invalid("scalar traversal requires a fixed array")),
                    };
                    let name = name.as_str().ok_or_else(|| invalid("expected scalar traversal pattern"))?;
                    let pattern = if name == "_" {
                        AuthoredPattern::Wildcard
                    } else {
                        mutable.remove(name);
                        inner.arrays.remove(name);
                        inner.scalars.insert(name.into(), element);
                        AuthoredPattern::Binding(name.into())
                    };
                    AuthoredStatement::For {
                        iterator, pattern,
                        body: block(body, false, inner, mutable, calls, packages, layouts)?,
                    }
                }
                Some([tag, condition, body]) if tag == "while" => AuthoredStatement::While {
                    condition: expr(condition, &types, calls, packages, layouts)?.0,
                    body: block(body, counted, types.clone(), writable.clone(), calls, packages, layouts)?,
                },
                Some([tag, name, value]) if counted && tag == "assign" => AuthoredStatement::Assign {
                    place: AuthoredPlace::Local(name.as_str().ok_or_else(|| invalid("invalid counter"))?.into()),
                    compound: None,
                    value: expr(value, &types, calls, packages, layouts)?.0,
                },
                Some([tag]) if tag == "break" => AuthoredStatement::Break,
                Some([tag]) if tag == "continue" => AuthoredStatement::Continue,
                Some([tag, name, value]) if (tag == "let" || tag == "let_mut") && array_form(value) => {
                    let name = name.as_str().ok_or_else(|| invalid("expected an array binding"))?;
                    let (initializer, element, length) = array_value(value, &types, calls, packages, layouts)?;
                    types.scalars.remove(name);
                    types.arrays.insert(name.into(), element);
                    if tag == "let_mut" { writable.insert(name.into()); } else { writable.remove(name); }
                    AuthoredStatement::Let {
                        name: name.into(),
                        ty: BodyType::Array { element: Box::new(BodyType::Scalar(element)), length },
                        initializer,
                    }
                }
                Some([tag, name, index, value]) if tag == "store" => {
                    let name = name.as_str().filter(|name| writable.contains(*name))
                        .ok_or_else(|| invalid("array write requires a mutable local"))?;
                    let (index, width) = expr(index, &types, calls, packages, layouts)?;
                    let (value, ty) = expr(value, &types, calls, packages, layouts)?;
                    if width != ScalarType::Usize || types.arrays.get(name) != Some(&ty) {
                        return Err(invalid("expected USize index and exact array element type"));
                    }
                    AuthoredStatement::Assign {
                        place: AuthoredPlace::Element {
                            base: Box::new(AuthoredExpression::Name(name.into())), index: Box::new(index),
                        },
                        compound: None, value,
                    }
                }
                Some([tag, name, value]) if matches!(tag.as_str(),
                    Some("let" | "let_bool" | "let_mut" | "let_mut_bool")) => {
                    let name = name.as_str().ok_or_else(|| invalid("invalid local name"))?;
                    let (initializer, ty) = expr(value, &types, calls, packages, layouts)?;
                    if (tag == "let_bool" || tag == "let_mut_bool") && ty != ScalarType::Bool {
                        return Err(invalid("expected a Bool initializer"));
                    }
                    // Mutability authorizes source writes. Identity records
                    // the resolved binding, type and actual write sequence.
                    if tag == "let_mut" || tag == "let_mut_bool" {
                        writable.insert(name.into());
                    } else {
                        writable.remove(name);
                    }
                    types.arrays.remove(name);
                    types.scalars.insert(name.into(), ty);
                    AuthoredStatement::Let { name: name.into(), ty: BodyType::Scalar(ty), initializer }
                }
                Some([tag, name, value]) if tag == "assign" => {
                    let name = name.as_str().filter(|name| writable.contains(*name))
                        .ok_or_else(|| invalid("assignment requires a live mutable scalar local"))?;
                    let (value, ty) = expr(value, &types, calls, packages, layouts)?;
                    if types.scalars.get(name) != Some(&ty) {
                        return Err(invalid("scalar assignment type mismatch"));
                    }
                    AuthoredStatement::Assign {
                        place: AuthoredPlace::Local(name.into()), compound: None, value,
                    }
                }
                Some([tag, value]) if tag == "return" => {
                    AuthoredStatement::Return(expr(value, &types, calls, packages, layouts)?.0)
                }
                Some([tag, error]) if tag == "fail" => AuthoredStatement::Fail(ScalarError::from_ir(error)?),
                Some([tag, condition, then_branch, else_branch]) if tag == "if" => {
                    AuthoredStatement::If {
                        condition: expr(condition, &types, calls, packages, layouts)?.0,
                        then_branch: block(then_branch, counted, types.clone(), writable.clone(), calls, packages, layouts)?,
                        else_branch: block(else_branch, counted, types.clone(), writable.clone(), calls, packages, layouts)?,
                    }
                }
                _ => return Err(invalid("unsupported scalar IR statement for experimental AST")),
            });
        }
        Ok(authored)
    }
    let authored = block(ir, counted, types, BTreeSet::new(), calls, packages, layouts)?;
    let typed = parameters.iter().map(|(name, ty)| (name.clone(), BodyType::Scalar(*ty)))
        .collect::<Vec<_>>();
    ScalarBody::normalize(&typed, BodyType::Scalar(result), &authored)
}

/// Project the authorized record-source fragment IR into the experimental
/// AST. The admitted fragment covers immutable let bindings, explicit
/// returns, exact record literals in authored member order, field access
/// chains, receiver calls desugared from the dot-call form with an explicit
/// receiver role, local references, and Boolean and typed fixed-width
/// integer literals; every other construct fails closed. Record-typed
/// parameters, results and locals are admitted through the exact record
/// catalog. All record revisions, member types, receiver revisions and
/// ownership roles resolve through the authorized catalogs: unresolvable
/// pins, unknown members, missing, extra or duplicate literal members,
/// resource-record literals, receiver revision mismatches and receiver
/// ownership roles incompatible with the resolved operation fail closed.
/// The projection admits exactly the receiver roles the frontend infers
/// (owned values, shared and exclusive borrows, dereferenced borrows); the
/// compatibility table mirrors the historical dot-call desugaring.
pub fn project_record_ir(
    parameters: &[(String, BodyType)],
    result: BodyType,
    ir: &Value,
    records: &ScalarRecordCatalog,
    methods: &RecordMethodCatalog,
) -> Result<ScalarBody> {
    // The builder guarantees the type-hash mapping is unambiguous; the
    // projection relies on it for member resolution by type.
    let by_type: BTreeMap<&str, &ExactRecordRevision> = records.values()
        .map(|revision| (revision.type_hash.as_str(), revision))
        .collect();
    if by_type.len() != records.len() {
        return Err(invalid("ambiguous exact record revision type hash"));
    }
    let mut types = BTreeMap::new();
    for (name, ty) in parameters {
        if types.insert(name.clone(), ty.clone()).is_some() {
            return Err(invalid("duplicate parameter"));
        }
    }
    fn receiver_role(spelling: &Value) -> Result<ReceiverMode> {
        match spelling.as_str() {
            Some("owned") => Ok(ReceiverMode::Owned),
            Some("shared") => Ok(ReceiverMode::Shared),
            Some("exclusive") => Ok(ReceiverMode::Exclusive),
            _ => Err(invalid("invalid receiver ownership role")),
        }
    }
    /// The ownership-role compatibility of the authored receiver operand
    /// with the resolved operation's declared receiver mode, mirroring the
    /// historical dot-call desugaring: an owned value auto-borrows, a shared
    /// or exclusive borrow reborrows, and a borrow never passes as an owner.
    fn role_compatible(authored: ReceiverMode, declared: ReceiverMode) -> bool {
        use ReceiverMode::{Exclusive, Owned, Shared};
        matches!((authored, declared),
            (Owned, Owned) | (Owned, Shared) | (Owned, Exclusive)
            | (Shared, Shared) | (Exclusive, Shared) | (Exclusive, Exclusive))
    }
    fn expr(
        value: &Value,
        types: &BTreeMap<String, BodyType>,
        records: &ScalarRecordCatalog,
        by_type: &BTreeMap<&str, &ExactRecordRevision>,
        methods: &RecordMethodCatalog,
    ) -> Result<(AuthoredExpression, BodyType)> {
        if let Some(fields) = value.as_object() {
            if let Some(pin) = fields.get("record_literal") {
                if fields.len() != 2 || !fields.contains_key("fields") {
                    return Err(invalid("unexpected record literal fields"));
                }
                let pin = pin.as_str()
                    .ok_or_else(|| invalid("invalid record literal pin"))?;
                let revision = records.get(pin)
                    .ok_or_else(|| invalid("unresolved exact record revision"))?;
                if !revision.constructible {
                    return Err(invalid("resource record construction requires resource acquisition"));
                }
                let items = fields["fields"].as_array()
                    .ok_or_else(|| invalid("missing record literal members"))?;
                let mut authored = Vec::with_capacity(items.len());
                let mut initialized = BTreeSet::new();
                for item in items {
                    let Some([name, initializer]) = item.as_array().map(Vec::as_slice) else {
                        return Err(invalid("invalid record literal member"));
                    };
                    let name = name.as_str()
                        .ok_or_else(|| invalid("invalid record member name"))?;
                    if !crate::structure::identifier(name) || !initialized.insert(name) {
                        return Err(invalid("invalid or duplicate record literal member"));
                    }
                    let member = revision.members.iter().find(|member| member.name == name)
                        .ok_or_else(|| invalid(format!("unknown record member {name}")))?;
                    let (value, actual) = expr(initializer, types, records, by_type, methods)?;
                    if actual != member.ty {
                        return Err(invalid("record literal member type mismatch"));
                    }
                    authored.push(AuthoredRecordField {
                        name: name.to_owned(), ty: member.ty.clone(), value,
                    });
                }
                for member in &revision.members {
                    if !initialized.contains(member.name.as_str()) {
                        return Err(invalid(format!("missing record initializer {}", member.name)));
                    }
                }
                let type_hash = revision.type_hash.clone();
                return Ok((AuthoredExpression::RecordLiteral { type_hash: type_hash.clone(), fields: authored },
                    BodyType::Record(type_hash)));
            }
            if let Some(base) = fields.get("field_access") {
                if fields.len() != 2 || !fields.contains_key("field") {
                    return Err(invalid("unexpected field access fields"));
                }
                let field = fields["field"].as_str()
                    .ok_or_else(|| invalid("invalid record member name"))?;
                let (base, base_type) = expr(base, types, records, by_type, methods)?;
                let BodyType::Record(type_hash) = base_type else {
                    return Err(invalid("field access requires an exact record base"));
                };
                let revision = by_type.get(type_hash.as_str())
                    .ok_or_else(|| invalid("unresolved exact record revision"))?;
                let member = revision.members.iter().find(|member| member.name == field)
                    .ok_or_else(|| invalid(format!("unknown record member {field}")))?;
                return Ok((AuthoredExpression::FieldAccess {
                    base: Box::new(base), field: field.to_owned(), ty: member.ty.clone(),
                }, member.ty.clone()));
            }
            if let Some(call) = fields.get("method_call") {
                if fields.len() != 1 {
                    return Err(invalid("unexpected method call fields"));
                }
                let Some(authored_mode) = call.get("receiver_mode")
                    .map(receiver_role)
                    .transpose()? else {
                    return Err(invalid("missing receiver ownership role"));
                };
                let reference: DirectCall = serde_json::from_value(call.get("reference")
                    .cloned()
                    .ok_or_else(|| invalid("missing receiver call reference"))?)?;
                reference.validate()?;
                let entry = methods.get(&(reference.impl_hash.clone(), reference.required_contract_hash.clone()))
                    .ok_or_else(|| invalid("unresolved exact receiver call"))?;
                let receiver = call.get("receiver")
                    .cloned()
                    .ok_or_else(|| invalid("missing receiver operand"))?;
                let (receiver, receiver_type) = expr(&receiver, types, records, by_type, methods)?;
                let BodyType::Record(type_hash) = receiver_type else {
                    return Err(invalid("a receiver call requires an exact record receiver"));
                };
                if type_hash != entry.receiver_type_hash {
                    return Err(invalid(
                        "receiver call requires the operation's exact record revision",
                    ));
                }
                if !role_compatible(authored_mode, entry.receiver_mode) {
                    return Err(invalid(
                        "receiver ownership role is incompatible with the resolved operation",
                    ));
                }
                let arguments = call.get("arguments").and_then(Value::as_array)
                    .ok_or_else(|| invalid("missing receiver call arguments"))?;
                if arguments.len() != entry.signature.parameters.len() {
                    return Err(invalid("receiver call argument count mismatch"));
                }
                let mut forwarded = Vec::with_capacity(arguments.len());
                for (argument, expected) in arguments.iter().zip(&entry.signature.parameters) {
                    let (argument, actual) = expr(argument, types, records, by_type, methods)?;
                    if actual != *expected {
                        return Err(invalid("receiver call argument type mismatch"));
                    }
                    forwarded.push(argument);
                }
                let result = entry.signature.result.clone();
                return Ok((AuthoredExpression::MethodCall {
                    receiver: Box::new(receiver),
                    receiver_mode: authored_mode,
                    reference,
                    signature: entry.signature.clone(),
                    arguments: forwarded,
                }, result));
            }
            return Err(invalid("unsupported record fragment object"));
        }
        match value.as_array().map(Vec::as_slice) {
            Some([tag, value]) if tag == "bool" => Ok((
                AuthoredExpression::Bool(value.as_bool().ok_or_else(|| invalid("invalid boolean"))?),
                BodyType::boolean(),
            )),
            Some([tag, value]) if tag == "i64" => Ok((
                AuthoredExpression::I64(value.as_i64().ok_or_else(|| invalid("invalid i64"))?),
                BodyType::Scalar(ScalarType::I64),
            )),
            Some([tag, kind, value]) if tag == "integer" => {
                let ty = ScalarType::from_integer_tag(kind)
                    .ok_or_else(|| invalid("unsupported integer literal type"))?;
                let value = value.as_str()
                    .ok_or_else(|| invalid("expected exact integer IR literal"))?;
                ty.validate_integer(value)?;
                Ok((AuthoredExpression::Integer { ty, value: value.to_owned() }, BodyType::Scalar(ty)))
            }
            Some([tag, name]) if tag == "var" => {
                let name = name.as_str().ok_or_else(|| invalid("invalid local reference"))?;
                Ok((AuthoredExpression::Name(name.to_owned()), types.get(name)
                    .cloned()
                    .ok_or_else(|| invalid("unresolved local reference"))?))
            }
            _ => Err(invalid("unsupported record fragment expression")),
        }
    }
    fn block(
        ir: &Value,
        types: &mut BTreeMap<String, BodyType>,
        records: &ScalarRecordCatalog,
        by_type: &BTreeMap<&str, &ExactRecordRevision>,
        methods: &RecordMethodCatalog,
    ) -> Result<Vec<AuthoredStatement>> {
        let items = ir.as_array().ok_or_else(|| invalid("expected record fragment statements"))?;
        let mut authored = Vec::with_capacity(items.len());
        for item in items {
            authored.push(match item.as_array().map(Vec::as_slice) {
                Some([tag, name, value]) if tag == "let" => {
                    let name = name.as_str().ok_or_else(|| invalid("invalid local name"))?;
                    if name.is_empty() {
                        return Err(invalid("empty local name"));
                    }
                    let (initializer, ty) = expr(value, types, records, by_type, methods)?;
                    types.insert(name.to_owned(), ty.clone());
                    AuthoredStatement::Let { name: name.to_owned(), ty, initializer }
                }
                Some([tag, value]) if tag == "return" => {
                    AuthoredStatement::Return(expr(value, types, records, by_type, methods)?.0)
                }
                _ => return Err(invalid("unsupported record fragment statement")),
            });
        }
        Ok(authored)
    }
    let authored = block(ir, &mut types, records, &by_type, methods)?;
    ScalarBody::normalize(parameters, result, &authored)
}

/// Project the checked floating-point proof IR (server/float_verification.rs
/// body shape: `[statements, tail expression]`) into the experimental AST
/// through the same authored-statement infrastructure as the scalar
/// projection. The admitted fragment covers float literals of all six
/// formats, same-format IEEE `+ - * /`, unary negation, IEEE comparisons,
/// short-circuit `&&`, `||`, `not` over booleans, float-to-float casts
/// (`float_cast`), bit reinterpretation (`bitcast`, `f80_words`), word casts
/// including the word-only U128 (`word_cast`, `u128` literals), the minimal
/// integer-option forms (`some_integer`, `None`) of checked F80-to-integer
/// conversions, the general sum constructors (`some`, `None` over
/// non-integer option payloads, `ok`/`err` against a result-typed
/// annotation or result), typed non-U128 integer literals, word comparisons,
/// word addition, checked unsigned subtraction, literal and dynamic word
/// shifts, bitwise and/or/xor over matching words, the observable
/// `discard` statement, exact direct calls resolved
/// through a float call catalog, the registered primitive call node, error
/// propagation (`try`) over a closed sum operand, and the four `libm::` F80
/// conversion spellings that project onto the conversion nodes.
/// Guards and tail if-expressions desugar into statement form with a return
/// on every exit; no expression-if node exists. A tail match desugars into a
/// statement match with a return on every arm over a closed sum scrutinee.
/// An if or match in any other value position (a let initializer, an
/// operand, a return or discard value) hoists into the same statement form
/// over a temporary binding: every branch ends with the same `temp_let`
/// and the expression reads that temporary.
/// Observe sites are diagnostic coordinates excluded from identity, exactly
/// like conversion coordinates. Other named calls, signed word subtraction, word
/// multiplication and division, and unsuffixed integers without an
/// explicit unsigned operand in a comparison or checked sum/difference
/// fail closed, except for signed I32/I64 masks and equality tests.
pub fn project_float_ir(
    parameters: &[(String, BodyType)],
    result: BodyType,
    ir: &Value,
) -> Result<ScalarBody> {
    project_float_ir_with_calls(parameters, result, ir, &BTreeMap::new())
}

/// [`project_float_ir`] with the authorized float call catalog for exact
/// direct calls. The catalog is keyed by the exact implementation and
/// required contract; without an entry the pin fails closed. The `libm::`
/// F80 conversion projections are structural and need no catalog.
pub fn project_float_ir_with_calls(
    parameters: &[(String, BodyType)],
    result: BodyType,
    ir: &Value,
    calls: &FloatCallCatalog,
) -> Result<ScalarBody> {
    let Some([statements, tail]) = ir.as_array().map(Vec::as_slice) else {
        return Err(invalid("expected float proof IR body shape"));
    };
    let mut types = BTreeMap::new();
    for (name, ty) in parameters {
        if types.insert(name.clone(), ty.clone()).is_some() {
            return Err(invalid("duplicate parameter"));
        }
    }
    let mut authored = float_statements(
        statements.as_array().ok_or_else(|| invalid("expected float proof IR statements"))?,
        &mut types,
        result.clone(),
        calls,
    )?;
    authored.extend(float_tail(tail, &types, result.clone(), calls)?);
    ScalarBody::normalize(parameters, result, &authored)
}

/// An expression whose type may still be open. Unprefixed decimal literals
/// infer their float format from the other operand, a negation context, an
/// annotation or the body result, mirroring the proof fragment's requirement
/// that every literal become typed before use. The `None` form of a
/// body-surface option infers its payload from the same contexts; `ok` and
/// `err` resolve their result payloads only against a result-typed
/// annotation or body result.
enum FloatDraft {
    Typed(AuthoredExpression, BodyType),
    Inferred(String),
    NoneValue,
}

fn float_literal(ty: FloatType, digits: &str) -> AuthoredExpression {
    AuthoredExpression::FloatLiteral { ty, value: digits.to_owned() }
}

/// Settle one draft against its context type. Unsuffixed float literals need
/// a float context; `None` needs an option context — the historical
/// integer-option payloads keep their dedicated node, other payloads
/// construct the general `none` node.
fn resolve_float(
    draft: FloatDraft,
    expected: Option<BodyType>,
    what: &str,
) -> Result<(AuthoredExpression, BodyType)> {
    match draft {
        FloatDraft::Typed(expr, ty) => Ok((expr, ty)),
        FloatDraft::Inferred(value) => match expected.and_then(BodyType::float) {
            Some(ty) => Ok((float_literal(ty, &value), BodyType::Float(ty))),
            None => Err(invalid(
                "unsuffixed float literal needs an annotation, an operand or a typed result",
            )),
        },
        FloatDraft::NoneValue => match expected {
            Some(BodyType::Option(payload)) => {
                if let BodyType::Scalar(scalar) = &*payload {
                    if scalar.integer_bounds().is_some() {
                        // The historical integer-option form: unchanged wire
                        // and identity.
                        let ty = BodyType::Option(Box::new(BodyType::Scalar(*scalar)));
                        return Ok((AuthoredExpression::OptionNone { payload: *scalar }, ty));
                    }
                }
                check_option_payload(&payload)?;
                Ok((
                    AuthoredExpression::None { payload: (*payload).clone() },
                    BodyType::Option(payload),
                ))
            }
            _ => Err(invalid(format!("{what}: None requires an option context"))),
        },
    }
}

/// Settle the operand formats of one binary float operation: one unsuffixed
/// literal inherits the other operand's format; two unsuffixed literals need
/// an expected format from an annotation or the body result. Options and
/// word-only values are not float operands and fail closed.
fn settle_float_pair(
    left: FloatDraft,
    right: FloatDraft,
    expected: Option<FloatType>,
) -> Result<(AuthoredExpression, FloatType, AuthoredExpression, FloatType)> {
    match (left, right) {
        (FloatDraft::NoneValue, _) | (_, FloatDraft::NoneValue) => {
            Err(invalid("float operations require float operands"))
        }
        (FloatDraft::Inferred(left_value), FloatDraft::Inferred(right_value)) => {
            let ty = expected
                .ok_or_else(|| invalid("two unsuffixed float literals have no inferred format"))?;
            Ok((float_literal(ty, &left_value), ty, float_literal(ty, &right_value), ty))
        }
        (FloatDraft::Inferred(left_value), FloatDraft::Typed(right, ty)) => {
            let ty = ty.float().ok_or_else(|| invalid("float operations require float operands"))?;
            Ok((float_literal(ty, &left_value), ty, right, ty))
        }
        (FloatDraft::Typed(left, ty), FloatDraft::Inferred(right_value)) => {
            let ty = ty.float().ok_or_else(|| invalid("float operations require float operands"))?;
            Ok((left, ty, float_literal(ty, &right_value), ty))
        }
        (FloatDraft::Typed(left, left_type), FloatDraft::Typed(right, right_type)) => {
            let left_ty = left_type.float().ok_or_else(|| invalid("float operations require float operands"))?;
            let right_ty = right_type.float().ok_or_else(|| invalid("float operations require float operands"))?;
            if left_ty != right_ty {
                return Err(invalid("float operations require matching formats"));
            }
            Ok((left, left_ty, right, right_ty))
        }
    }
}

fn float_bool_operand(
    value: &Value,
    types: &BTreeMap<String, BodyType>,
    result: &BodyType,
    calls: &FloatCallCatalog,
) -> Result<AuthoredExpression> {
    match float_expr(value, types, result, None, calls)? {
        FloatDraft::Typed(expr, BodyType::Scalar(ScalarType::Bool)) => Ok(expr),
        _ => Err(invalid("logical operators require boolean operands")),
    }
}

fn float_condition(
    value: &Value,
    types: &BTreeMap<String, BodyType>,
    result: &BodyType,
    calls: &FloatCallCatalog,
) -> Result<AuthoredExpression> {
    match float_expr(value, types, result, None, calls)? {
        FloatDraft::Typed(expr, BodyType::Scalar(ScalarType::Bool)) => Ok(expr),
        _ => Err(invalid("a float body condition must be boolean")),
    }
}

fn float_return(
    value: &Value,
    types: &BTreeMap<String, BodyType>,
    result: BodyType,
    calls: &FloatCallCatalog,
) -> Result<AuthoredExpression> {
    let draft = float_expr(value, types, &result, Some(result.clone()), calls)?;
    let (expr, actual) = resolve_float(draft, Some(result.clone()), "return")?;
    if actual != result {
        return Err(invalid("return type mismatch"));
    }
    Ok(expr)
}

fn validate_observe_site(site: &Value) -> Result<()> {
    let fields = site.as_object().ok_or_else(|| invalid("invalid observe site"))?;
    if fields.len() != 3
        || !fields["operation"].is_string()
        || !fields["line"].as_u64().is_some_and(|line| line > 0)
        || !fields["column"].as_u64().is_some_and(|column| column > 0)
    {
        return Err(invalid("invalid observe site coordinates"));
    }
    Ok(())
}

/// The ADR-047 explicit truncation, mirrored from the server admission: an
/// admitted F80-to-integer conversion call takes the direct
/// `libm::trunc_f80(value)` or `libm::truncl(value)` argument. The projection
/// consumes the required wrapper, so the conversion operand is the
/// truncation input; a local holding the truncation result fails authoring
/// before projection, so no other admitted source shape exists.
const EXPLICIT_F80_TRUNCATION: &str =
    "F80 to integer conversion requires an explicit libm::trunc_f80(value) or libm::truncl(value) argument";

fn f80_trunc_operand(argument: &Value) -> Result<&Value> {
    let Some([tag, name, args, ..]) = argument.as_array().map(Vec::as_slice) else {
        return Err(invalid(EXPLICIT_F80_TRUNCATION));
    };
    if tag != "call" || !matches!(name.as_str(), Some("libm::trunc_f80") | Some("libm::truncl")) {
        return Err(invalid(EXPLICIT_F80_TRUNCATION));
    }
    let Some([value]) = args.as_array().map(Vec::as_slice) else {
        return Err(invalid(EXPLICIT_F80_TRUNCATION));
    };
    Ok(value)
}

/// The exact CamelCase tag of a fixed-width integer literal or conversion.
fn integer_kind(tag: &str) -> Option<ScalarType> {
    match tag {
        "I8" => Some(ScalarType::I8), "I16" => Some(ScalarType::I16),
        "I32" => Some(ScalarType::I32), "I64" => Some(ScalarType::I64),
        "U8" => Some(ScalarType::U8), "U16" => Some(ScalarType::U16),
        "U32" => Some(ScalarType::U32), "U64" => Some(ScalarType::U64),
        _ => None,
    }
}

/// The `libm::to_<int>_f80` (proof) and `libm::try_to_<int>_f80` (checked)
/// conversion spellings over the eight fixed-width integer targets. The
/// float-kind `to_*_f80` projections are casts and stay outside this mapping.
pub(crate) fn f80_conversion_spelling(name: &str) -> Option<(ScalarType, F80ConversionMode)> {
    let rest = name.strip_prefix("libm::")?.strip_suffix("_f80")?;
    let (direction, kind) = rest.rsplit_once('_')?;
    let ty = integer_kind(&kind.to_ascii_uppercase())?;
    let mode = match direction {
        "to" => F80ConversionMode::Proof,
        "try_to" => F80ConversionMode::Checked,
        _ => return None,
    };
    Some((ty, mode))
}

/// The `libm::from_<int>_f80` exact-widening spelling.
pub(crate) fn f80_widening_spelling(name: &str) -> Option<ScalarType> {
    let kind = name.strip_prefix("libm::from_")?.strip_suffix("_f80")?;
    integer_kind(&kind.to_ascii_uppercase())
}

/// Infer integer literals only from the other operand. Signed masks and
/// equality tests use the exact width of the conversion or word, never
/// a default integer type or the enclosing result.
fn float_numeric_operands(
    operator: &str,
    left: &Value,
    right: &Value,
    types: &BTreeMap<String, BodyType>,
    result: &BodyType,
    calls: &FloatCallCatalog,
) -> Result<(FloatDraft, FloatDraft)> {
    fn bare_integer(value: &Value) -> Option<&str> {
        match value.as_array().map(Vec::as_slice) {
            Some([tag, suffix, digits]) if tag == "integer" && suffix == "" => digits.as_str(),
            _ => None,
        }
    }
    let project = |value| float_expr(value, types, result, None, calls);
    let literal = |digits: &str, peer: &FloatDraft| {
        if matches!(operator, "&" | "|" | "^" | "==" | "!=") {
            let signed = match peer {
                FloatDraft::Typed(_, BodyType::Scalar(ScalarType::I32)) => Some("I32"),
                FloatDraft::Typed(_, BodyType::Scalar(ScalarType::I64)) => Some("I64"),
                _ => None,
            };
            if let Some(kind) = signed {
                return float_expr(&serde_json::json!(["integer", kind, digits]), types, result, None, calls);
            }
        }
        let FloatDraft::Typed(_, BodyType::Scalar(ty @ (
            ScalarType::U8 | ScalarType::U16 | ScalarType::U32 | ScalarType::U64
        ))) = peer else {
            return Err(invalid("an unsuffixed integer requires a typed unsigned word operand"));
        };
        ty.validate_integer(digits)?;
        Ok(FloatDraft::Typed(
            AuthoredExpression::Integer { ty: *ty, value: digits.into() }, BodyType::Scalar(*ty),
        ))
    };
    match (bare_integer(left), bare_integer(right)) {
        (Some(_), Some(_)) => Err(invalid("two unsuffixed integers have no operand type")),
        (Some(digits), None) => {
            let right = project(right)?;
            Ok((literal(digits, &right)?, right))
        }
        (None, Some(digits)) => {
            let left = project(left)?;
            let right = literal(digits, &left)?;
            Ok((left, right))
        }
        (None, None) => Ok((project(left)?, project(right)?)),
    }
}

fn float_expr(
    value: &Value,
    types: &BTreeMap<String, BodyType>,
    result: &BodyType,
    expected: Option<BodyType>,
    calls: &FloatCallCatalog,
) -> Result<FloatDraft> {
    if value.is_object() {
        return Err(invalid("unexpected object node in the float proof IR"));
    }
    let unsupported = || {
        invalid(
            "expression outside the admitted float fragment (literals, same-format \
             arithmetic, comparisons, negation, short-circuit logic, conversions, \
             bit reinterpretation and the sum constructors)",
        )
    };
    match value.as_array().map(Vec::as_slice) {
        Some([tag, kind, digits]) if tag == "float" => {
            let digits = digits.as_str().ok_or_else(|| invalid("invalid float literal spelling"))?;
            match kind.as_str() {
                Some("") => match expected.and_then(BodyType::float) {
                    Some(ty) => Ok(FloatDraft::Typed(float_literal(ty, digits), BodyType::Float(ty))),
                    None => Ok(FloatDraft::Inferred(digits.to_owned())),
                },
                Some(name) => {
                    let ty = FloatType::parse(name)
                        .ok_or_else(|| invalid("unsupported float literal format"))?;
                    Ok(FloatDraft::Typed(float_literal(ty, digits), BodyType::Float(ty)))
                }
                None => Err(unsupported()),
            }
        }
        Some([tag, value]) if tag == "bool" => Ok(FloatDraft::Typed(
            AuthoredExpression::Bool(value.as_bool().ok_or_else(|| invalid("invalid boolean"))?),
            BodyType::boolean(),
        )),
        Some([tag, name]) if tag == "name" && name.as_str() == Some("None") => {
            // The absent tag of the minimal integer-option form; its payload
            // comes from the surrounding annotation or body result.
            Ok(FloatDraft::NoneValue)
        }
        Some([tag, name]) if tag == "name" => {
            let name = name.as_str().ok_or_else(|| invalid("invalid local reference"))?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::Name(name.to_owned()),
                types.get(name).cloned().ok_or_else(|| invalid("unresolved local reference"))?,
            ))
        }
        Some([tag, kind, digits]) if tag == "integer" => {
            // Typed fixed-width integer literals are admitted with their exact
            // type; the word-only U128 literal keeps its bit-context rule and
            // only float_numeric_operands may resolve a bare integer from
            // the other operand before this expression is reached.
            let kind = kind.as_str().ok_or_else(unsupported)?;
            let digits = digits.as_str().ok_or_else(|| invalid("invalid integer literal spelling"))?;
            if kind == "U128" {
                validate_u128_literal(digits)?;
                Ok(FloatDraft::Typed(
                    AuthoredExpression::U128 { value: digits.to_owned() },
                    BodyType::U128,
                ))
            } else if kind == "I64" {
                // I64 has its own scalar literal node. Keep the same
                // canonical decimal spelling rule as the other words.
                let value = digits.parse::<i64>()
                    .ok().filter(|value| value.to_string() == digits)
                    .ok_or_else(|| invalid("noncanonical or out-of-range integer literal"))?;
                Ok(FloatDraft::Typed(
                    AuthoredExpression::I64(value),
                    BodyType::Scalar(ScalarType::I64),
                ))
            } else {
                let ty = integer_kind(kind).ok_or_else(|| invalid(
                    "expected an explicit fixed-width integer literal type",
                ))?;
                ty.validate_integer(digits)?;
                Ok(FloatDraft::Typed(
                    AuthoredExpression::Integer { ty, value: digits.to_owned() },
                    BodyType::Scalar(ty),
                ))
            }
        }
        Some([tag, feature]) if tag == "cpu_supports" && feature == "f16c" => {
            Ok(FloatDraft::Typed(
                AuthoredExpression::CpuSupports { feature: "f16c".into() },
                BodyType::Scalar(ScalarType::Bool),
            ))
        }
        Some([tag, op, operand]) if tag == "guarded_float" => {
            let operation: GuardedFloat = serde_json::from_value(op.clone())
                .map_err(|_| invalid("unknown guarded float operation"))?;
            let (input, output) = operation.signature();
            let operand = float_typed_operand(operand, types, result, BodyType::Float(input), "guarded float", calls)?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::GuardedFloat { operation, operand: Box::new(operand) },
                output,
            ))
        }
        Some([tag, target, operand]) if tag == "float_cast" => {
            let target = FloatType::parse(target.as_str().ok_or_else(|| invalid("invalid float cast target"))?)
                .ok_or_else(|| invalid("unsupported float cast target"))?;
            let (operand, source) = resolve_float(float_expr(operand, types, result, None, calls)?, None, "float cast")?;
            let source = source
                .float()
                .ok_or_else(|| invalid("float cast requires a float operand"))?;
            if source == target {
                return Err(invalid("float cast requires distinct source and target formats"));
            }
            Ok(FloatDraft::Typed(
                AuthoredExpression::FloatCast {
                    source,
                    target,
                    operand: Box::new(operand),
                },
                BodyType::Float(target),
            ))
        }
        Some([tag, target, operand]) if tag == "word_cast" => {
            let target = WordType::from_annotation(
                target.as_str().ok_or_else(|| invalid("invalid word cast target"))?,
            )
            .ok_or_else(|| invalid("unsupported word cast target"))?;
            let (operand, source) = resolve_float(float_expr(operand, types, result, None, calls)?, None, "word cast")?;
            let source = source
                .word()
                .ok_or_else(|| invalid("word cast requires an integer word operand"))?;
            check_word_cast(source, target)?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::WordCast {
                    source,
                    target,
                    operand: Box::new(operand),
                },
                target.body_type(),
            ))
        }
        Some([tag, source, target, operand]) if tag == "bitcast" => {
            let source = source.as_str().ok_or_else(|| invalid("invalid bitcast source"))?;
            let target = target.as_str().ok_or_else(|| invalid("invalid bitcast target"))?;
            let node = match (FloatType::parse(source), FloatType::parse(target)) {
                (Some(ty), None) => {
                    // to_bits: the target must be the format's exact word.
                    let word = bit_word(ty)
                        .ok_or_else(|| invalid("F80 has no single-word bit form; use the F80 word operations"))?;
                    if word_type_annotation(word) != Some(target) {
                        return Err(invalid("bitcast word does not match the float format"));
                    }
                    AuthoredExpression::FloatToBits {
                        ty,
                        operand: Box::new(float_typed_operand(operand, types, result, BodyType::Float(ty), "bitcast", calls)?),
                    }
                }
                (None, Some(ty)) => {
                    // from_bits: the source must be the format's exact word.
                    let word = bit_word(ty)
                        .ok_or_else(|| invalid("F80 has no single-word bit form; use the F80 word operations"))?;
                    if word_type_annotation(word) != Some(source) {
                        return Err(invalid("bitcast word does not match the float format"));
                    }
                    AuthoredExpression::FloatFromBits {
                        ty,
                        operand: Box::new(float_typed_operand(operand, types, result, BodyType::Scalar(word),
                            "bitcast",
                            calls,
                        )?),
                    }
                }
                _ => return Err(invalid("unsupported bitcast pair")),
            };
            let ty = match &node {
                AuthoredExpression::FloatToBits { ty, .. } => {
                    BodyType::Scalar(bit_word(*ty).ok_or_else(|| invalid("F80 has no single-word bit form"))?)
                }
                AuthoredExpression::FloatFromBits { ty, .. } => BodyType::Float(*ty),
                _ => unreachable!("bitcast node kinds"),
            };
            Ok(FloatDraft::Typed(node, ty))
        }
        Some([tag, name, args]) if tag == "f80_words" => {
            let name = name.as_str().ok_or_else(|| invalid("invalid F80 word operation"))?;
            let operands = args
                .as_array()
                .ok_or_else(|| invalid("invalid F80 word operation arguments"))?;
            let node = match name {
                "f80::from_words" => {
                    if operands.len() != 2 {
                        return Err(invalid("wrong F80 word operation arity"));
                    }
                    let sign_exponent = float_typed_operand(&operands[0], types, result, BodyType::Scalar(ScalarType::U16),
                        "f80::from_words",
                        calls,
                    )?;
                    let significand = float_typed_operand(&operands[1], types, result, BodyType::Scalar(ScalarType::U64),
                        "f80::from_words",
                        calls,
                    )?;
                    AuthoredExpression::F80FromWords {
                        sign_exponent: Box::new(sign_exponent),
                        significand: Box::new(significand),
                    }
                }
                "f80::sign_exponent" => {
                    if operands.len() != 1 {
                        return Err(invalid("wrong F80 word operation arity"));
                    }
                    let operand = float_typed_operand(&operands[0], types, result, BodyType::Float(FloatType::F80),
                        "f80::sign_exponent",
                        calls,
                    )?;
                    AuthoredExpression::F80SignExponent {
                        operand: Box::new(operand),
                    }
                }
                "f80::significand" => {
                    if operands.len() != 1 {
                        return Err(invalid("wrong F80 word operation arity"));
                    }
                    let operand = float_typed_operand(&operands[0], types, result, BodyType::Float(FloatType::F80),
                        "f80::significand",
                        calls,
                    )?;
                    AuthoredExpression::F80Significand {
                        operand: Box::new(operand),
                    }
                }
                _ => return Err(invalid("unknown F80 word operation")),
            };
            let ty = match &node {
                AuthoredExpression::F80FromWords { .. } => BodyType::Float(FloatType::F80),
                AuthoredExpression::F80SignExponent { .. } => BodyType::Scalar(ScalarType::U16),
                AuthoredExpression::F80Significand { .. } => BodyType::Scalar(ScalarType::U64),
                _ => unreachable!("F80 word node kinds"),
            };
            Ok(FloatDraft::Typed(node, ty))
        }
        Some([tag, operand]) if tag == "some_integer" => {
            let (operand, payload) = resolve_float(float_expr(operand, types, result, None, calls)?, None, "Some")?;
            let payload = payload
                .scalar()
                .ok_or_else(|| invalid("Some requires a fixed-width integer operand"))?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::SomeInteger {
                    payload,
                    operand: Box::new(operand),
                },
                BodyType::Option(Box::new(BodyType::Scalar(payload))),
            ))
        }
        Some([tag, operand]) if tag == "some" => {
            // The general some constructor spelling. Like the `None`
            // precedent, the constructor family disambiguates by the
            // operand's own type: a fixed-width integer payload keeps the
            // dedicated some_integer node, other payloads construct the
            // general some node.
            let (operand, payload) = resolve_float(float_expr(operand, types, result, None, calls)?, None, "some")?;
            if let BodyType::Scalar(scalar) = &payload {
                if scalar.integer_bounds().is_some() {
                    return Ok(FloatDraft::Typed(
                        AuthoredExpression::SomeInteger { payload: *scalar, operand: Box::new(operand) },
                        BodyType::Option(Box::new(BodyType::Scalar(*scalar))),
                    ));
                }
            }
            check_option_payload(&payload)?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::Some { operand: Box::new(operand) },
                BodyType::Option(Box::new(payload)),
            ))
        }
        Some([tag, operand]) if tag == "ok" => {
            // The ok constructor resolves its result payloads only against a
            // result-typed annotation or body result, exactly like the
            // float-inference contexts.
            let expected = expected
                .ok_or_else(|| invalid("ok needs a result-typed annotation or result"))?;
            let BodyType::Result(ok_payload, _) = &expected else {
                return Err(invalid("ok needs a result-typed annotation or result"));
            };
            let payload = (**ok_payload).clone();
            let (operand, operand_type) =
                resolve_float(float_expr(operand, types, result, Some(payload.clone()), calls)?, Some(payload), "ok")?;
            if operand_type != **ok_payload {
                return Err(invalid("ok operand type mismatch"));
            }
            check_sum_payload(ok_payload)?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::Ok { operand: Box::new(operand) },
                expected,
            ))
        }
        Some([tag, operand]) if tag == "err" => {
            let expected = expected
                .ok_or_else(|| invalid("err needs a result-typed annotation or result"))?;
            let BodyType::Result(_, err_payload) = &expected else {
                return Err(invalid("err needs a result-typed annotation or result"));
            };
            let payload = (**err_payload).clone();
            let (operand, operand_type) =
                resolve_float(float_expr(operand, types, result, Some(payload.clone()), calls)?, Some(payload), "err")?;
            if operand_type != **err_payload {
                return Err(invalid("err operand type mismatch"));
            }
            check_sum_payload(err_payload)?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::Err { operand: Box::new(operand) },
                expected,
            ))
        }
        Some([tag, operand]) if tag == "try" => {
            // Error propagation (`?`): the operand is a closed sum and the
            // success payload flows onward. The equality between the
            // operand's sum type and the body result is checked against the
            // body result in validate_block, not here.
            let (operand, operand_type) =
                resolve_float(float_expr(operand, types, result, None, calls)?, None, "try")?;
            let payload = match operand_type {
                BodyType::Option(payload) => *payload,
                BodyType::Result(ok, _) => *ok,
                _ => return Err(invalid("try requires an option or result operand")),
            };
            Ok(FloatDraft::Typed(
                AuthoredExpression::Try { operand: Box::new(operand) },
                payload,
            ))
        }
        Some([tag, operator, left, right]) if tag == "binary" => {
            let operator = operator.as_str().ok_or_else(unsupported)?;
            match operator {
                "and" | "or" => {
                    let left = float_bool_operand(left, types, result, calls)?;
                    let right = float_bool_operand(right, types, result, calls)?;
                    let expr = if operator == "and" {
                        AuthoredExpression::LogicalAnd {
                            left: Box::new(left), right: Box::new(right),
                        }
                    } else {
                        AuthoredExpression::LogicalOr {
                            left: Box::new(left), right: Box::new(right),
                        }
                    };
                    Ok(FloatDraft::Typed(expr, BodyType::boolean()))
                }
                "&" | "|" | "^" => {
                    let (left, right) = float_numeric_operands(operator, left, right, types, result, calls)?;
                    let (FloatDraft::Typed(left_expr, left_type),
                         FloatDraft::Typed(right_expr, right_type)) = (left, right) else {
                        return Err(invalid("bitwise operations require typed word operands"));
                    };
                    let left_word = left_type.clone().word()
                        .ok_or_else(|| invalid("bitwise operations require word operands"))?;
                    let right_word = right_type.clone().word()
                        .ok_or_else(|| invalid("bitwise operations require word operands"))?;
                    if left_word != right_word {
                        return Err(invalid("bitwise operations require matching word operands"));
                    }
                    let expr = match operator {
                        "&" => AuthoredExpression::BitwiseAnd {
                            left: Box::new(left_expr), right: Box::new(right_expr),
                        },
                        "|" => AuthoredExpression::BitwiseOr {
                            left: Box::new(left_expr), right: Box::new(right_expr),
                        },
                        _ => AuthoredExpression::BitwiseXor {
                            left: Box::new(left_expr), right: Box::new(right_expr),
                        },
                    };
                    Ok(FloatDraft::Typed(expr, left_type))
                }
                "+" | "-" | "*" | "/" | "==" | "!=" | "<" | "<=" | ">" | ">=" => {
                    let (left, right) = float_numeric_operands(operator, left, right, types, result, calls)?;
                    // Keep word operations distinct from IEEE operations.
                    // The proof fragment checks unsigned subtraction for
                    // underflow. Its word comparisons use the operands'
                    // signedness. The canonical nodes check matching types
                    // and exclude the bit-only U128.
                    let (left, right) = match (left, right) {
                        (FloatDraft::Typed(lhs, lhs_type), FloatDraft::Typed(rhs, rhs_type))
                            if lhs_type == rhs_type && lhs_type.clone().word().is_some() => {
                            let left = Box::new(lhs);
                            let right = Box::new(rhs);
                            let arithmetic = match operator {
                                "+" => Some(CheckedArithmetic::Add),
                                "-" if rhs_type.word().is_some_and(|word| !word.signed()) => {
                                    Some(CheckedArithmetic::Subtract)
                                }
                                "-" | "*" | "/" => return Err(invalid("unsupported word arithmetic in the float fragment")),
                                _ => None,
                            };
                            return if let Some(operator) = arithmetic {
                                Ok(FloatDraft::Typed(AuthoredExpression::CheckedArithmetic {
                                    operator, left, right,
                                }, lhs_type))
                            } else {
                                Ok(FloatDraft::Typed(AuthoredExpression::Compare {
                                    operator: Comparison::from_symbol(operator)?, left, right,
                                }, BodyType::boolean()))
                            };
                        }
                        pair => pair,
                    };
                    let (left, left_type, right, _) = settle_float_pair(left, right, expected.and_then(BodyType::float))?;
                    if let Some(operator) = FloatOperator::from_symbol(operator) {
                        return Ok(FloatDraft::Typed(AuthoredExpression::FloatArithmetic {
                            operator,
                            left: Box::new(left), right: Box::new(right),
                        }, BodyType::Float(left_type)));
                    }
                    let operator = Comparison::from_symbol(operator)?;
                    Ok(FloatDraft::Typed(AuthoredExpression::FloatCompare {
                        operator,
                        left: Box::new(left), right: Box::new(right),
                    }, BodyType::boolean()))
                }
                _ => Err(unsupported()),
            }
        }
        Some([tag, operand]) if tag == "negate" => {
            let draft = float_expr(operand, types, result, expected.clone(), calls)?;
            let (operand, ty) = resolve_float(draft, expected, "negation")?;
            let ty = ty
                .float()
                .ok_or_else(|| invalid("negation requires float operands"))?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::FloatNegate { operand: Box::new(operand) },
                BodyType::Float(ty),
            ))
        }
        Some([tag, operand]) if tag == "not" => {
            // The proof IR uses a single tag for Boolean negation and
            // fixed-width complement. Resolve the operand exactly once.
            let FloatDraft::Typed(operand, ty) = float_expr(operand, types, result, None, calls)? else {
                return Err(invalid("not requires a boolean or fixed-width word operand"));
            };
            let operand = Box::new(operand);
            let expression = if ty == BodyType::boolean() {
                AuthoredExpression::LogicalNot { operand }
            } else if ty.clone().word().is_some() {
                AuthoredExpression::BitwiseNot { operand }
            } else {
                return Err(invalid("not requires a boolean or fixed-width word operand"));
            };
            Ok(FloatDraft::Typed(expression, ty))
        }
        Some([tag, site, inner]) if tag == "observe" => {
            // Observe sites carry diagnostic operator and source coordinates
            // only; they never enter identity, like conversion coordinates.
            validate_observe_site(site)?;
            float_expr(inner, types, result, expected, calls)
        }
        Some([tag, left_shift, operand, count]) if tag == "word_shift" => {
            let left_shift = left_shift.as_bool().ok_or_else(|| invalid("expected shift direction"))?;
            let count = count.as_u64().and_then(|count| u32::try_from(count).ok())
                .ok_or_else(|| invalid("expected a nonnegative literal shift count"))?;
            let (operand, ty) = resolve_float(float_expr(operand, types, result, None, calls)?, None, "word shift")?;
            if ty.clone().word().is_none() {
                return Err(invalid("word shift requires an integer word operand"));
            }
            Ok(FloatDraft::Typed(
                AuthoredExpression::WordShift { left_shift, operand: Box::new(operand), count },
                ty,
            ))
        }
        Some([tag, left_shift, operand, count]) if tag == "dynamic_word_shift" => {
            let left_shift = left_shift.as_bool().ok_or_else(|| invalid("expected shift direction"))?;
            let (operand, ty) = resolve_float(float_expr(operand, types, result, None, calls)?, None, "word shift")?;
            if ty.clone().word().is_none() {
                return Err(invalid("word shift requires an integer word operand"));
            }
            let (count, count_type) = resolve_float(float_expr(count, types, result, None, calls)?, None, "word shift count")?;
            match count_type.word() {
                Some(word) if !word.signed() => {}
                _ => return Err(invalid("a variable word shift requires an unsigned word count")),
            }
            Ok(FloatDraft::Typed(
                AuthoredExpression::DynamicWordShift {
                    left_shift,
                    operand: Box::new(operand),
                    count: Box::new(count),
                },
                ty,
            ))
        }
        Some([tag, implementation, contract, arguments, _site]) if tag == "direct_call" => {
            // The exact direct call: the reference pins the callee and the
            // required contract; the float signature comes from the
            // authorized catalog, never from a spelling. The diagnostic site
            // coordinates stay outside identity.
            let reference = DirectCall {
                impl_hash: implementation.as_str()
                    .ok_or_else(|| invalid("missing exact implementation"))?.into(),
                required_contract_hash: contract.as_str()
                    .ok_or_else(|| invalid("missing required contract"))?.into(),
            };
            reference.validate()?;
            let signature = calls.get(&(reference.impl_hash.clone(), reference.required_contract_hash.clone()))
                .ok_or_else(|| invalid("unresolved exact float call"))?;
            signature.validate()?;
            let arguments = arguments.as_array().ok_or_else(|| invalid("missing float call arguments"))?;
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("float direct call argument count mismatch"));
            }
            let mut projected = Vec::with_capacity(arguments.len());
            for (argument, parameter) in arguments.iter().zip(&signature.parameters) {
                let draft = float_expr(argument, types, result, Some(parameter.clone()), calls)?;
                let (argument, _) = resolve_float(draft, Some(parameter.clone()), "float call argument")?;
                projected.push(argument);
            }
            Ok(FloatDraft::Typed(
                AuthoredExpression::FloatDirectCall {
                    reference, signature: signature.clone(), arguments: projected,
                },
                signature.result.clone(),
            ))
        }
        Some([tag, name, arguments, _site]) if tag == "call" => {
            let name = name.as_str().ok_or_else(unsupported)?;
            let arguments = arguments.as_array().ok_or_else(|| invalid("invalid float call arguments"))?;
            if let Some((ty, mode)) = f80_conversion_spelling(name) {
                // The named F80-to-integer conversion projection: the
                // ADR-047 explicit truncation argument is required and
                // consumed, so the node operand is the truncation input.
                let [argument] = arguments.as_slice() else {
                    return Err(invalid("F80 integer conversion takes exactly one argument"));
                };
                let value = f80_trunc_operand(argument)?;
                let (operand, actual) =
                    resolve_float(float_expr(value, types, result, None, calls)?, None, "F80 integer conversion")?;
                if actual != BodyType::Float(FloatType::F80) {
                    return Err(invalid("F80 integer conversion requires an F80 operand"));
                }
                let result = match mode {
                    F80ConversionMode::Proof => BodyType::Scalar(ty),
                    F80ConversionMode::Checked => {
                        BodyType::Option(Box::new(BodyType::Scalar(ty)))
                    }
                };
                Ok(FloatDraft::Typed(
                    AuthoredExpression::F80ToInteger { ty, mode, operand: Box::new(operand) },
                    result,
                ))
            } else if let Some(ty) = f80_widening_spelling(name) {
                // The named exact-widening projection: the integer operand
                // carries the declared type and the result is F80.
                let [argument] = arguments.as_slice() else {
                    return Err(invalid("F80 integer widening takes exactly one argument"));
                };
                let (operand, actual) =
                    resolve_float(float_expr(argument, types, result, None, calls)?, None, "F80 integer widening")?;
                if actual != BodyType::Scalar(ty) {
                    return Err(invalid("F80 integer widening requires the declared integer operand type"));
                }
                Ok(FloatDraft::Typed(
                    AuthoredExpression::F80FromInteger { ty, operand: Box::new(operand) },
                    BodyType::Float(FloatType::F80),
                ))
            } else {
                Err(invalid(
                    "named float calls outside the libm F80 conversion projections are a later increment",
                ))
            }
        }
        Some([tag, model, _site]) if tag == "primitive" => {
            // The registered primitive call: the exact contract reference is
            // identity; the outcome and effects stay committed by that
            // reference and the platform premise stays in verification. The
            // diagnostic site coordinates stay outside identity. The
            // registry outcome keeps the operand correspondence: an outcome
            // that names its parameter projects onto an operand read of
            // that parameter, an outcome without one projects onto the
            // operand-free node, and the two shapes never mix.
            let expected = expected
                .ok_or_else(|| invalid("a primitive call needs an expected result type"))?;
            if !matches!(expected, BodyType::Float(_) | BodyType::Scalar(ScalarType::Bool)) {
                return Err(invalid("primitive calls return float or Boolean results"));
            }
            // The verification model also carries an ADR-040 contract_hash.
            // Only the registration identity may enter a stored body (PC-7).
            let reference = model.get("primitive_reference").and_then(Value::as_str)
                .ok_or_else(|| invalid("primitive call model carries no registration reference"))?;
            check_primitive_reference(reference)?;
            let outcome = model.get("outcome").ok_or_else(|| invalid("primitive call model carries no outcome"))?;
            let kind = outcome.get("kind").and_then(Value::as_str);
            let parameter = outcome.get("parameter").and_then(Value::as_str);
            // The registry keeps the operand correspondence. Only the
            // square-root provider model projects in this increment: its
            // outcome must name the parameter, and the operand reads that
            // parameter with the result's own format. An outcome without a
            // parameter (the trap boundary, the source operations) carries
            // no operand here — a source operation has no projected operand
            // form yet and fails closed instead of guessing one.
            let operand = match (kind, parameter) {
                (Some("floating_square_root"), Some(parameter)) => {
                    let (operand, actual) = resolve_float(
                        float_expr(&serde_json::json!(["name", parameter]), types, result, None, calls)?,
                        None, "primitive call operand",
                    )?;
                    if actual != expected {
                        return Err(invalid(
                            "the square-root primitive takes the result's own format",
                        ));
                    }
                    Some(Box::new(operand))
                }
                (Some("floating_square_root"), None) => {
                    return Err(invalid("the square-root provider model names no operand parameter"));
                }
                _ => {
                    return Err(invalid(
                        "registered primitive outcomes outside the square-root projection fail closed",
                    ));
                }
            };
            Ok(FloatDraft::Typed(
                AuthoredExpression::PrimitiveCall {
                    reference: reference.to_owned(), operand, result: expected.clone(),
                },
                expected,
            ))
        }
        // A value-position if or match in a non-tail position (a let
        // initializer, an operand, a return or discard value) becomes an
        // authored value form; normalization hoists it into a statement
        // join over a temporary. The tail keeps its historical statement
        // form with a return on every exit.
        Some(items @ [tag, ..]) if tag == "if" => float_value_if(items, types, result, expected, calls),
        Some(items @ [tag, ..]) if tag == "match" => float_value_match(items, types, result, expected, calls),
        _ => Err(unsupported()),
    }
}

/// Lower one value branch — `["block", [statements, value]]` or a bare
/// value — of a value-position if: the statements lower in a branch-local
/// copy of the lexical types exactly like a block, then the value settles
/// against the expected type. Returns the statements, the value and the
/// value's own type.
fn float_value_branch(
    body: &Value,
    types: &BTreeMap<String, BodyType>,
    result: &BodyType,
    expected: Option<BodyType>,
    calls: &FloatCallCatalog,
) -> Result<(Vec<AuthoredStatement>, AuthoredExpression, BodyType)> {
    let mut branch_types = types.clone();
    let (statements, tail) = match body.as_array().map(Vec::as_slice) {
        Some([tag, block_body]) if tag == "block" => {
            let Some([block_statements, tail]) = block_body.as_array().map(Vec::as_slice) else {
                return Err(invalid("invalid value branch block"));
            };
            let block_statements = block_statements.as_array()
                .ok_or_else(|| invalid("invalid value branch statements"))?;
            let statements = float_statements(block_statements, &mut branch_types, result.clone(), calls)?;
            (statements, tail)
        }
        _ => (Vec::new(), body),
    };
    let (value, ty) = resolve_float(float_expr(tail, &branch_types, result, expected.clone(), calls)?, expected, "value branch")?;
    Ok((statements, value, ty))
}

/// Lower a value-position if: `["if", condition, ["block", [statements,
/// value]], else]`. The condition lowers first; the then branch keeps its
/// block; the else side is a block, a nested else-if or a bare value. The
/// join type is the context's expected type when there is one and otherwise
/// the then branch's own type, and both branches must have exactly it.
fn float_value_if(
    items: &[Value],
    types: &BTreeMap<String, BodyType>,
    result: &BodyType,
    expected: Option<BodyType>,
    calls: &FloatCallCatalog,
) -> Result<FloatDraft> {
    let [_, condition, then_block, else_value] = items else {
        return Err(invalid("invalid value-position if"));
    };
    let condition = float_condition(condition, types, result, calls)?;
    let Some([tag, _then_body]) = then_block.as_array().map(Vec::as_slice) else {
        return Err(invalid("a value-position if requires a block then branch"));
    };
    if tag.as_str() != Some("block") {
        return Err(invalid("a value-position if requires a block then branch"));
    }
    let (then_statements, then_value, then_type) = float_value_branch(then_block, types, result, expected.clone(), calls)?;
    let ty = expected.clone().unwrap_or_else(|| then_type.clone());
    if then_type != ty {
        return Err(invalid("the branches of a value-position if must share the context type"));
    }
    let (else_statements, else_value, else_type) = float_value_branch(else_value, types, result, Some(ty.clone()), calls)?;
    if else_type != ty {
        return Err(invalid("the branches of a value-position if must share one type"));
    }
    Ok(FloatDraft::Typed(
        AuthoredExpression::ValueIf {
            ty: ty.clone(),
            condition: Box::new(condition),
            then_statements,
            then_value: Box::new(then_value),
            else_statements,
            else_value: Box::new(else_value),
        },
        ty,
    ))
}

/// Lower a value-position match: `["match", scrutinee, arms]` with arm
/// bodies `[statements, value]`. The scrutinee lowers first and the pattern
/// bindings carry their payload types into the arm exactly like a tail
/// match; every arm value must have the join type, which is the context's
/// expected type when there is one and otherwise the first arm's own type.
fn float_value_match(
    items: &[Value],
    types: &BTreeMap<String, BodyType>,
    result: &BodyType,
    expected: Option<BodyType>,
    calls: &FloatCallCatalog,
) -> Result<FloatDraft> {
    let [_, scrutinee, arms] = items else {
        return Err(invalid("invalid value-position match"));
    };
    let (scrutinee, scrutinee_type) =
        resolve_float(float_expr(scrutinee, types, result, None, calls)?, None, "match")?;
    let arm_items = arms.as_array().ok_or_else(|| invalid("invalid match arms"))?;
    let mut authored = Vec::with_capacity(arm_items.len());
    let mut ty = expected;
    for arm in arm_items {
        let (pattern, arm_body, guard) = match_arm(arm)?;
        let (pattern, bindings) = float_pattern(pattern, &scrutinee_type)?;
        let Some([arm_statements, arm_tail]) = arm_body.as_array().map(Vec::as_slice) else {
            return Err(invalid("a value match arm must produce a value"));
        };
        let mut arm_types = types.clone();
        for (name, payload) in bindings {
            if arm_types.insert(name, payload).is_some() {
                return Err(invalid("duplicate match pattern binding name"));
            }
        }
        // The guard is a Boolean expression in the arm's pattern scope,
        // evaluated before the arm statements and the arm value.
        let guard = match guard {
            Some(guard) => Some(float_typed_operand(
                guard, &arm_types, result, BodyType::boolean(), "match guard", calls,
            )?),
            None => None,
        };
        let statements = float_statements(
            arm_statements.as_array().ok_or_else(|| invalid("invalid match arm statements"))?,
            &mut arm_types,
            result.clone(),
            calls,
        )?;
        let (value, arm_type) = resolve_float(
            float_expr(arm_tail, &arm_types, result, ty.clone(), calls)?,
            ty.clone(),
            "match arm",
        )?;
        match &ty {
            None => ty = Some(arm_type),
            Some(ty) if *ty != arm_type => {
                return Err(invalid("the arms of a value-position match must share one type"));
            }
            Some(_) => {}
        }
        authored.push(AuthoredValueArm { pattern, guard, statements, value });
    }
    let ty = ty.ok_or_else(|| invalid("a value-position match requires at least one arm"))?;
    Ok(FloatDraft::Typed(
        AuthoredExpression::ValueMatch { ty: ty.clone(), scrutinee: Box::new(scrutinee), arms: authored },
        ty,
    ))
}

/// Split one lowered match arm: `[pattern, body]` or, for a guarded arm,
/// `[pattern, body, guard]`. Any other shape fails closed.
fn match_arm(arm: &Value) -> Result<(&Value, &Value, Option<&Value>)> {
    match arm.as_array().map(Vec::as_slice) {
        Some([pattern, body]) => Ok((pattern, body, None)),
        Some([pattern, body, guard]) => Ok((pattern, body, Some(guard))),
        _ => Err(invalid("invalid match arm")),
    }
}

/// Resolve an already-typed operand and require its exact body type. Bit
/// operations carry no inference context of their own.
fn float_typed_operand(
    value: &Value,
    types: &BTreeMap<String, BodyType>,
    result: &BodyType,
    expected: BodyType,
    what: &str,
    calls: &FloatCallCatalog,
) -> Result<AuthoredExpression> {
    let (operand, actual) = resolve_float(float_expr(value, types, result, None, calls)?, None, what)?;
    if actual != expected {
        return Err(invalid(format!("{what} operand type mismatch")));
    }
    Ok(operand)
}

/// The lowercase annotation of a bit word, used to check bitcast pairs.
fn word_type_annotation(word: ScalarType) -> Option<&'static str> {
    match word {
        ScalarType::U8 => Some("U8"),
        ScalarType::U16 => Some("U16"),
        ScalarType::U32 => Some("U32"),
        ScalarType::U64 => Some("U64"),
        _ => None,
    }
}

fn float_statements(
    items: &[Value],
    types: &mut BTreeMap<String, BodyType>,
    result: BodyType,
    calls: &FloatCallCatalog,
) -> Result<Vec<AuthoredStatement>> {
    let mut authored = Vec::with_capacity(items.len());
    for item in items {
        match item.as_array().map(Vec::as_slice) {
            Some([tag, name, annotation, initializer]) if tag == "let" => {
                let name = name.as_str().ok_or_else(|| invalid("invalid local name"))?;
                let annotation = match annotation.as_str() {
                    Some(name) => Some(BodyType::from_annotation(name)?),
                    None if annotation.is_null() => None,
                    None => return Err(invalid("invalid float body type annotation")),
                };
                let draft = float_expr(initializer, types, &result, annotation.clone(), calls)?;
                let (initializer, actual) = match draft {
                    FloatDraft::Typed(initializer, ty) => (initializer, ty),
                    FloatDraft::Inferred(_) => {
                        return Err(invalid(format!(
                            "binding {name} needs a floating-point type annotation"
                        )));
                    }
                    FloatDraft::NoneValue => match &annotation {
                        Some(BodyType::Option(payload)) => {
                            // The historical integer-option form keeps its
                            // dedicated node; other payloads construct the
                            // general none node.
                            let integer_scalar = match &**payload {
                                BodyType::Scalar(scalar) if scalar.integer_bounds().is_some() => {
                                    Some(*scalar)
                                }
                                _ => None,
                            };
                            if let Some(scalar) = integer_scalar {
                                (
                                    AuthoredExpression::OptionNone { payload: scalar },
                                    BodyType::Option(Box::new(BodyType::Scalar(scalar))),
                                )
                            } else {
                                check_option_payload(payload)?;
                                (
                                    AuthoredExpression::None { payload: (**payload).clone() },
                                    BodyType::Option(payload.clone()),
                                )
                            }
                        }
                        _ => {
                            return Err(invalid(format!(
                                "binding {name}: None requires an option annotation"
                            )));
                        }
                    },
                };
                let ty = annotation.unwrap_or(actual);
                types.insert(name.to_owned(), ty.clone());
                authored.push(AuthoredStatement::Let { name: name.to_owned(), ty, initializer });
            }
            Some([tag, condition, body]) if tag == "guard" => {
                // A guard desugars to an if statement with an empty else
                // branch: the taken branch exits, the remaining path falls
                // through to the following statements, and the all-path exit
                // check still covers the whole body.
                let condition = float_condition(condition, types, &result, calls)?;
                let Some([branch_statements, branch_value]) = body.as_array().map(Vec::as_slice)
                else {
                    return Err(invalid("invalid float guard body"));
                };
                let mut branch_types = types.clone();
                let mut then_branch = float_statements(
                    branch_statements.as_array()
                        .ok_or_else(|| invalid("invalid float guard body"))?,
                    &mut branch_types,
                    result.clone(),
                    calls,
                )?;                then_branch.push(AuthoredStatement::Return(float_return(branch_value, &branch_types, result.clone(), calls)?));
                authored.push(AuthoredStatement::If { condition, then_branch, else_branch: Vec::new() });
            }
            Some([tag, value]) if tag == "discard" => {
                // An observable discard: the value is evaluated for its
                // effects and observations and the result is dropped. The
                // discard of a `try` (`expr?;`) propagates the failure and
                // drops the success payload; the admission checks the
                // propagated sum type against the body result.
                let (value, _) = resolve_float(float_expr(value, types, &result, None, calls)?, None, "discard")?;
                authored.push(AuthoredStatement::Discard(value));
            }
            Some([tag, pattern, scrutinee, otherwise]) if tag == "let_else" => {
                // A let-else lowers into the match of its pattern against
                // the scrutinee: the matching arm binds the pattern's
                // binding into the join temporary and the catch-all arm
                // runs the else statements, which end with the exit the
                // source lowering requires. The pattern is a constructor:
                // a catch-all would leave the else branch unreachable.
                let (scrutinee, scrutinee_type) =
                    resolve_float(float_expr(scrutinee, types, &result, None, calls)?, None, "let-else scrutinee")?;
                let (pattern, bindings) = float_pattern(pattern, &scrutinee_type)?;
                if !matches!(pattern, AuthoredPattern::Some(_) | AuthoredPattern::None
                    | AuthoredPattern::Ok(_) | AuthoredPattern::Err(_))
                {
                    return Err(invalid("let-else requires a refutable constructor pattern"));
                }
                let Some([else_statements, else_tail]) = otherwise.as_array().map(Vec::as_slice) else {
                    return Err(invalid("invalid let-else else branch"));
                };
                let mut else_types = types.clone();
                let mut statements = float_statements(
                    else_statements.as_array().ok_or_else(|| invalid("invalid let-else else branch"))?,
                    &mut else_types,
                    result.clone(),
                    calls,
                )?;
                let tail = float_tail(else_tail, &else_types, result.clone(), calls)?;
                let [AuthoredStatement::Return { .. }] = tail.as_slice() else {
                    return Err(invalid("a let-else else branch must exit"));
                };
                statements.extend(tail);
                let binding = bindings.first().map(|(_, ty)| ty.clone());
                // The pattern binding stays visible after the statement
                // with its payload type, exactly like the join temporary it
                // lowers into.
                for (name, ty) in &bindings {
                    types.insert(name.clone(), ty.clone());
                }
                authored.push(AuthoredStatement::LetElse { scrutinee, pattern, binding, else_statements: statements });
            }
            _ => return Err(invalid("unsupported float proof IR statement")),
        }
    }
    Ok(authored)
}

fn float_tail(
    value: &Value,
    types: &BTreeMap<String, BodyType>,
    result: BodyType,
    calls: &FloatCallCatalog,
) -> Result<Vec<AuthoredStatement>> {
    let unsupported = || invalid("unsupported float proof IR tail");
    if value.is_object() {
        return Err(unsupported());
    }
    match value.as_array().map(Vec::as_slice) {
        // A tail if-expression desugars into statement form with a return on
        // every exit; nested else-if chains keep their order without any
        // expression-if node.
        Some([tag, condition, then_block, else_expr]) if tag == "if" => {
            let condition = float_condition(condition, types, &result, calls)?;
            let Some([tag, block_body]) = then_block.as_array().map(Vec::as_slice) else {
                return Err(unsupported());
            };
            if tag.as_str() != Some("block") {
                return Err(unsupported());
            }
            let Some([branch_statements, branch_tail]) = block_body.as_array().map(Vec::as_slice)
            else {
                return Err(unsupported());
            };
            let Some(branch_statements) = branch_statements.as_array() else {
                return Err(unsupported());
            };
            let mut branch_types = types.clone();
            let mut then_branch = float_statements(branch_statements, &mut branch_types, result.clone(), calls)?;
            then_branch.extend(float_tail(branch_tail, &branch_types, result.clone(), calls)?);
            let else_branch = float_tail(else_expr, types, result, calls)?;
            Ok(vec![AuthoredStatement::If { condition, then_branch, else_branch }])
        }
        Some([tag, block_body]) if tag == "block" => {
            let Some([block_statements, block_tail]) = block_body.as_array().map(Vec::as_slice)
            else {
                return Err(unsupported());
            };
            let Some(block_statements) = block_statements.as_array() else {
                return Err(unsupported());
            };
            let mut block_types = types.clone();
            let mut block = float_statements(block_statements, &mut block_types, result.clone(), calls)?;
            block.extend(float_tail(block_tail, &block_types, result, calls)?);
            Ok(vec![AuthoredStatement::Block(block)])
        }
        // A tail match desugars into a statement match with a return on
        // every arm, mirroring the tail-if precedent. The scrutinee must be
        // a closed sum; constructor tags must match its form and the payload
        // types of pattern bindings come from the scrutinee's own sum type.
        // A match in a non-tail value position never reaches the tail: the
        // expression lowering turns it into a statement match whose arms end
        // with the same temporary binding.
        Some([tag, scrutinee, arms]) if tag == "match" => {
            let (scrutinee_expr, scrutinee_type) =
                resolve_float(float_expr(scrutinee, types, &result, None, calls)?, None, "match")?;
            let arm_items = arms.as_array().ok_or_else(|| invalid("invalid match arms"))?;
            let mut desugared = Vec::with_capacity(arm_items.len());
            for arm in arm_items {
                // An arm is `[pattern, body]` or `[pattern, body, guard]`.
                let (pattern, arm_body, guard) = match_arm(arm)?;
                let (authored_pattern, bindings) = float_pattern(pattern, &scrutinee_type)?;
                let Some([arm_statements, arm_tail]) = arm_body.as_array().map(Vec::as_slice) else {
                    return Err(invalid("a tail match arm must produce a value"));
                };
                let mut arm_types = types.clone();
                for (name, ty) in bindings {
                    if arm_types.insert(name, ty).is_some() {
                        return Err(invalid("duplicate match pattern binding name"));
                    }
                }
                // The guard is a Boolean expression in the arm's pattern
                // scope, evaluated before the arm statements.
                let guard = match guard {
                    Some(guard) => Some(float_typed_operand(
                        guard, &arm_types, &result, BodyType::boolean(), "match guard", calls,
                    )?),
                    None => None,
                };
                let mut statements = float_statements(
                    arm_statements.as_array()
                        .ok_or_else(|| invalid("invalid match arm statements"))?,
                    &mut arm_types,
                    result.clone(),
                    calls,
                )?;
                statements.extend(float_tail(arm_tail, &arm_types, result.clone(), calls)?);
                desugared.push(AuthoredMatchArm { pattern: authored_pattern, guard, statements });
            }
            Ok(vec![AuthoredStatement::Match { scrutinee: scrutinee_expr, arms: desugared }])
        }
        _ => Ok(vec![AuthoredStatement::Return(float_return(value, types, result, calls)?)]),
    }
}

/// Lower one match arm pattern against its expected value type. Constructor
/// tags must match the expected sum form; binding names carry their payload
/// types so the arm statements resolve them lexically. Wildcards and the
/// constructor tags bind nothing.
fn float_pattern(
    pattern: &Value,
    expected: &BodyType,
) -> Result<(AuthoredPattern, Vec<(String, BodyType)>)> {
    let items = pattern.as_array().map(Vec::as_slice)
        .ok_or_else(|| invalid("invalid match pattern"))?;
    match items {
        [tag] if tag == "wildcard" => Ok((AuthoredPattern::Wildcard, Vec::new())),
        [tag, name] if tag == "bind" => {
            let name = name.as_str()
                .ok_or_else(|| invalid("invalid pattern binding name"))?
                .to_owned();
            Ok((AuthoredPattern::Binding(name.clone()), vec![(name, expected.clone())]))
        }
        [tag] if tag == "none" => {
            if !matches!(expected, BodyType::Option(_)) {
                return Err(invalid("a none pattern requires an option scrutinee"));
            }
            Ok((AuthoredPattern::None, Vec::new()))
        }
        [tag, payload] if tag == "some" => {
            let BodyType::Option(payload_type) = expected else {
                return Err(invalid("a some pattern requires an option scrutinee"));
            };
            check_sum_payload(payload_type)?;
            let (payload, bindings) = float_pattern(payload, payload_type)?;
            Ok((AuthoredPattern::Some(Box::new(payload)), bindings))
        }
        [tag, payload] if tag == "ok" => {
            let BodyType::Result(ok_payload, _) = expected else {
                return Err(invalid("an ok pattern requires a result scrutinee"));
            };
            check_sum_payload(ok_payload)?;
            let (payload, bindings) = float_pattern(payload, ok_payload)?;
            Ok((AuthoredPattern::Ok(Box::new(payload)), bindings))
        }
        [tag, payload] if tag == "err" => {
            let BodyType::Result(_, err_payload) = expected else {
                return Err(invalid("an err pattern requires a result scrutinee"));
            };
            check_sum_payload(err_payload)?;
            let (payload, bindings) = float_pattern(payload, err_payload)?;
            Ok((AuthoredPattern::Err(Box::new(payload)), bindings))
        }
        _ => Err(invalid("unsupported match pattern")),
    }
}

#[cfg(test)]
mod scalar_projection_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn scalar_ir_projection_rejects_unknown_semantics() {
        let a = project_scalar_ir(&[("a".into(), ScalarType::I64)], ScalarType::I64,
            &json!([["let","b",["var","a"]],["return",["var","b"]]])).unwrap();
        let b = project_scalar_ir(&[("x".into(), ScalarType::I64)], ScalarType::I64,
            &json!([["let","y",["var","x"]],["return",["var","y"]]])).unwrap();
        assert_eq!(a.body_hash().unwrap(), b.body_hash().unwrap());
        assert!(project_scalar_ir(&[], ScalarType::I64,
            &json!([["return",["bin","%",["i64",1],["i64",2]]]])).is_err());
    }

    #[test]
    fn exact_package_catalog_checks_retained_identity_and_ignores_provider_version() {
        use crate::unified_imports::{Import, ImportType};
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest.clone());
        let signature_hash = package.stage_function_signature(&json!({
            "parameters":[{"name":"a","type":"I64"}],"result":"I64"
        })).unwrap();
        let name = "org.pkg.io.read";
        let contract = "cd".repeat(32);
        let interface_hash = crate::content_hash("llmlang-server-interface-v1",
            &json!({"name":name,"public_contract_hash":contract})).unwrap();
        let reference = PackageCall {
            package_slot: "org.pkg".into(), qualified_interface: name.into(),
            required_interface_hash: interface_hash.clone(), required_contract_hash: contract.clone(),
            function_signature_hash: signature_hash.clone(),
        };
        let interfaces = BTreeMap::from([(interface_hash.clone(), json!({
            "interface_hash":interface_hash,"name":name,"public_contract_hash":contract
        }))]);
        let imports = |version: &str| vec![Import {
            library: "org.pkg".into(), kind: ImportType::NativePackage, version: Some(version.into()),
        }];
        let signatures = &package.tables["function_signatures"];
        let requirements = [reference.clone()];
        let build = |version: &str| build_exact_scalar_package_catalog(
            &manifest, &imports(version), &interfaces, signatures, &requirements,
            |actual| if actual == &reference { Ok(()) } else { Err(invalid("unadmitted requirement")) });
        let a = build(&"01".repeat(32)).unwrap();
        let b = build(&"02".repeat(32)).unwrap();
        assert_eq!(a, b);
        assert_eq!(a[&reference], ScalarCallSignature { parameters: vec![ScalarType::I64], result: ScalarType::I64 });
        let valid_imports = imports(&"01".repeat(32));
        assert!(build_exact_scalar_package_catalog(&manifest, &[], &interfaces, signatures,
            &requirements, |_| Ok(())).is_err());
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &interfaces, signatures,
            &requirements, |_| Err(invalid("unadmitted requirement"))).is_err());
        let mut bad = interfaces.clone();
        bad.get_mut(&interface_hash).unwrap()["name"] = json!("org.pkg.io.other");
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &bad, signatures,
            &requirements, |_| Ok(())).is_err());
        let mut forged = reference.clone();
        forged.required_interface_hash = "ef".repeat(32);
        let mut row = interfaces[&interface_hash].clone();
        row["interface_hash"] = json!(forged.required_interface_hash);
        let forged_rows = BTreeMap::from([(forged.required_interface_hash.clone(), row)]);
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &forged_rows, signatures,
            &[forged], |_| Ok(())).is_err());
        let mut bad_signatures = signatures.clone();
        bad_signatures.get_mut(&signature_hash).unwrap()["function_signature_content"] = json!("() -> Bool");
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &interfaces, &bad_signatures,
            &requirements, |_| Ok(())).is_err());
    }

    #[test]
    fn exact_direct_catalog_rechecks_rows_signatures_contracts_and_scope() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest.clone());
        let hash = package.stage_function_signature(&json!({
            "parameters":[{"name":"a","type":"I64"}],"result":"I64"
        })).unwrap();
        let body = project_scalar_ir(&[("a".into(), ScalarType::I64)], ScalarType::I64,
            &json!([["return",["var","a"]]])).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let contract = "cd".repeat(32);
        let function = crate::semantic_identity::SemanticFunction::new(&hash, ast, &contract, "x86_64", "linux").unwrap();
        let pins = vec![(function.impl_hash.clone(), contract.clone())];
        let rows = BTreeMap::from([(function.impl_hash.clone(), function.to_row().unwrap())]);
        let signatures = &package.tables["function_signatures"];
        let catalog = build_exact_scalar_call_catalog(&manifest, &rows, signatures, &pins,
            ("x86_64","linux"), |key| if key == contract { Ok(()) } else { Err(invalid("missing contract")) }).unwrap();
        assert_eq!(catalog[&pins[0]], ScalarCallSignature { parameters: vec![ScalarType::I64], result: ScalarType::I64 });
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, signatures, &pins,
            ("",""), |_| Ok(())).is_err());
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, signatures, &pins,
            ("x86_64","linux"), |_| Err(invalid("missing contract"))).is_err());
        let other = vec![(function.impl_hash.clone(), "ab".repeat(32))];
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, signatures, &other,
            ("x86_64","linux"), |_| Ok(())).is_err());
        let mut bad = signatures.clone();
        bad.get_mut(&hash).unwrap()["function_signature_content"] = json!("() -> Bool");
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, &bad, &pins,
            ("x86_64","linux"), |_| Ok(())).is_err());
        let mut bad = rows.clone();
        bad.get_mut(&function.impl_hash).unwrap()["body_hash"] = json!("ef".repeat(32));
        assert!(build_exact_scalar_call_catalog(&manifest, &bad, signatures, &pins,
            ("x86_64","linux"), |_| Ok(())).is_err());
    }

    #[test]
    fn package_requirement_resolution_rejects_ambiguous_revisions_and_slots() {
        use crate::unified_imports::{Import, ImportType};
        let reference = PackageCall {
            package_slot: "org.pkg".into(), qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: "ab".repeat(32), required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        let sig = ScalarCallSignature { parameters: vec![], result: ScalarType::I64 };
        let imports = |version: &str| vec![Import {
            library: "org.pkg".into(), kind: ImportType::NativePackage, version: Some(version.into()),
        }];
        let mut catalog = BTreeMap::from([(reference.clone(), sig.clone())]);
        for version in ["01".repeat(32), "02".repeat(32)] {
            for path in ["org.pkg::io::read", "org::pkg::io::read"] {
                assert_eq!(resolve_scalar_package_call(path, &imports(&version), &catalog).unwrap(), &reference);
            }
        }
        assert!(resolve_scalar_package_call("read", &imports(&"01".repeat(32)), &catalog).is_err());
        assert!(resolve_scalar_package_call("org.pkg.io.read", &[], &catalog).is_err());
        let mut revision = reference.clone();
        revision.required_interface_hash = "12".repeat(32);
        catalog.insert(revision.clone(), sig.clone());
        assert!(resolve_scalar_package_call("org.pkg.io.read", &imports(&"01".repeat(32)), &catalog).is_err());
        catalog.remove(&revision);
        let mut other = reference.clone();
        other.package_slot = "org".into();
        catalog.insert(other, sig);
        let mut both = imports(&"01".repeat(32));
        both.push(Import { library: "org".into(), kind: ImportType::NativePackage, version: None });
        assert!(resolve_scalar_package_call("org.pkg.io.read", &both, &catalog).is_err());
    }

    #[test]
    fn package_calls_preserve_exact_requirements_without_provider_identity() {
        let reference = PackageCall {
            package_slot: "org.pkg".into(),
            qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: "ab".repeat(32),
            required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        let signature = ScalarCallSignature {
            parameters: vec![ScalarType::I64, ScalarType::I64], result: ScalarType::I64,
        };
        let params = [("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)];
        let args = json!([["var","a"],["var","b"]]);
        let ir = |reference: &PackageCall, arguments: Value| json!([["return", {
            "package_call":reference, "arguments":arguments
        }]]);
        let original = ir(&reference, args.clone());
        let direct = BTreeMap::new();
        let packages = BTreeMap::from([(reference.clone(), signature.clone())]);
        let project = |value: &Value| project_scalar_ir_with_references(&params, ScalarType::I64, value, &direct, &packages, &BTreeMap::new());
        assert!(project_scalar_ir(&params, ScalarType::I64, &original).is_err());
        let body = project(&original).unwrap();
        assert_ne!(body.body_hash().unwrap(), project(&ir(&reference, json!([["var","b"],["var","a"]]))).unwrap().body_hash().unwrap());
        assert!(project(&ir(&reference, json!([["bool",true],["var","b"]]))).is_err());
        assert!(project(&ir(&reference, json!([["var","a"]]))).is_err());
        for field in ["required_interface_hash", "required_contract_hash", "function_signature_hash"] {
            let mut changed = serde_json::to_value(&reference).unwrap();
            changed[field] = json!("12".repeat(32));
            let changed: PackageCall = serde_json::from_value(changed).unwrap();
            let changed_ir = ir(&changed, args.clone());
            assert!(project(&changed_ir).is_err());
            let catalog = BTreeMap::from([(changed, signature.clone())]);
            let resolved = project_scalar_ir_with_references(&params, ScalarType::I64, &changed_ir, &direct, &catalog, &BTreeMap::new()).unwrap();
            assert_ne!(body.body_hash().unwrap(), resolved.body_hash().unwrap());
        }
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        for field in ["version", "selected_impl_hash"] {
            let mut bad = original.clone();
            bad[0][1]["package_call"][field] = json!("34".repeat(32));
            assert!(project(&bad).is_err());
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"]["reference"][field] = json!("34".repeat(32));
            assert!(encode_body(&bad).is_err());
        }
    }

    #[test]
    fn direct_calls_require_exact_resolution_and_preserve_order() {
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let other_contract = "ef".repeat(32);
        let signature = ScalarCallSignature { parameters: vec![ScalarType::I64, ScalarType::I64], result: ScalarType::I64 };
        let calls = BTreeMap::from([
            ((implementation.clone(), contract.clone()), signature.clone()),
            ((implementation.clone(), other_contract.clone()), signature),
        ]);
        let params = [("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)];
        let ir = |required: &str, args: Value| json!([["return", {
            "callee_impl_hash":implementation, "required_contract_hash":required, "arguments":args
        }]]);
        let args = json!([["var","a"],["var","b"]]);
        let original = ir(&contract, args.clone());
        assert!(project_scalar_ir(&params, ScalarType::I64, &original).is_err());
        let project = |value: &Value| project_scalar_ir_with_calls(&params, ScalarType::I64, value, &calls);
        let body = project(&original).unwrap();
        assert_ne!(body.body_hash().unwrap(), project(&ir(&contract, json!([["var","b"],["var","a"]]))).unwrap().body_hash().unwrap());
        assert_ne!(body.body_hash().unwrap(), project(&ir(&other_contract, args.clone())).unwrap().body_hash().unwrap());
        assert!(project(&ir(&"12".repeat(32), args)).is_err());
        assert!(project(&ir(&contract, json!([["bool",true],["var","b"]]))).is_err());
        assert!(project(&ir(&contract, json!([["var","a"]]))).is_err());
        let mut bad = original;
        bad[0][1]["alias"] = json!("replacement");
        assert!(project(&bad).is_err());
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["signature"]["parameters"][0] = json!("bool");
        assert!(encode_body(&bad).is_err());
    }

    #[test]
    fn explicit_failures_preserve_error_identity_and_complete_control_flow() {
        let project = |ir: Value| project_scalar_ir(&[("flag".into(), ScalarType::Bool)], ScalarType::I64, &ir);
        let hashes: std::collections::BTreeSet<_> = ["ArithmeticOverflow", "DivisionByZero", "InvalidInput"].iter()
            .map(|error| project(json!([["fail", error]])).unwrap().body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
        let body = project(json!([["if", ["var","flag"], [["fail","InvalidInput"]], [["return",["i64",1]]]]])).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["then_branch"][0]["error"] = json!("Unknown");
        assert!(encode_body(&bad).is_err());
        assert!(project(json!([["fail","Unknown"]])).is_err());
        assert!(project(json!([["fail","InvalidInput"],["return",["i64",1]]])).is_err());
        assert!(project(json!([["if",["var","flag"],[["fail","InvalidInput"]],[]]])).is_err());
        assert!(project(json!([["if",["var","flag"],[["fail","InvalidInput"]],[["fail","DivisionByZero"]]]])).is_ok());
        assert!(project(json!([["fail","ArithmeticOverflow"]])).unwrap()
            .with_callable_form(ScalarCallableForm::OverflowOption).is_err());
    }

    #[test]
    fn callable_form_preserves_boundary_and_rejects_unsupported_option_bodies() {
        let parameters = [("a".into(), ScalarType::I64)];
        let ordinary = project_scalar_ir(&parameters, ScalarType::I64,
            &json!([["return", ["bin", "+", ["var", "a"], ["i64", 1]]]])).unwrap();
        let total = ordinary.clone().with_callable_form(ScalarCallableForm::Total).unwrap();
        let option = ordinary.clone().with_callable_form(ScalarCallableForm::OverflowOption).unwrap();
        let hashes: std::collections::BTreeSet<_> = [&ordinary, &total, &option].iter()
            .map(|body| body.body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
        for body in [ordinary.clone(), total, option] {
            let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
            assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        }
        let mut ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: ordinary }).unwrap();
        assert!(ast["body"].get("callable_form").is_none());
        ast["body"]["callable_form"] = json!("ordinary");
        assert!(encode_body(&ast).is_err());
        ast["body"]["callable_form"] = json!("unsupported");
        assert!(encode_body(&ast).is_err());
        for ir in [
            json!([["return", ["bin", "/", ["var", "a"], ["i64", 1]]]]),
            json!([["let", "x", ["var", "a"]], ["return", ["var", "x"]]]),
            json!([["return", ["integer_conversion", "i64", "proof", 1, 1, ["var", "a"]]]]),
        ] {
            assert!(project_scalar_ir(&parameters, ScalarType::I64, &ir).unwrap()
                .with_callable_form(ScalarCallableForm::OverflowOption).is_err());
        }
        assert!(project_scalar_ir(&[], ScalarType::Bool, &json!([["return", ["bool", true]]])).unwrap()
            .with_callable_form(ScalarCallableForm::OverflowOption).is_err());
    }

    #[test]
    fn integer_conversion_hash_preserves_policy_and_types_not_coordinates() {
        let project = |mode: &str, line: u64, column: u64, source: Value| {
            project_scalar_ir(&[], ScalarType::U8, &json!([
                ["return", ["integer_conversion", "u8", mode, line, column, source]]
            ]))
        };
        let hashes: std::collections::BTreeSet<_> = ["proof", "runtime", "disable"].iter()
            .map(|mode| project(mode, 1, 1, json!(["i64", 256])).unwrap().body_hash().unwrap())
            .collect();
        assert_eq!(hashes.len(), 3);
        let body = project("proof", 1, 1, json!(["i64", 256])).unwrap();
        assert_eq!(body.body_hash().unwrap(),
            project("proof", 100, 25, json!(["i64", 256])).unwrap().body_hash().unwrap());
        assert_ne!(body.body_hash().unwrap(),
            project("proof", 1, 1, json!(["u64", 256])).unwrap().body_hash().unwrap());
        assert!(project("unknown", 1, 1, json!(["i64", 1])).is_err());
        assert!(project("proof", 0, 1, json!(["i64", 1])).is_err());
        assert!(project("proof", 1, 1, json!(["bool", true])).is_err());
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let bytes = encode_body(&ast).unwrap();
        assert_eq!(decode_body(&bytes).unwrap(), ast);
        for (field, value) in [("source", json!("u64")), ("target", json!("bool")),
            ("mode", json!("unknown")), ("line", json!(1))] {
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"][field] = value;
            assert!(encode_body(&bad).is_err());
        }
    }

    #[test]
    fn fixed_width_integer_literals_are_exact_and_unique() {
        let cases = [
            ("i8", ScalarType::I8, json!(-128), json!(127), json!(128)),
            ("i16", ScalarType::I16, json!(-32768), json!(32767), json!(32768)),
            ("i32", ScalarType::I32, json!(i32::MIN), json!(i32::MAX), json!(2147483648_u64)),
            ("u8", ScalarType::U8, json!(0), json!(255), json!(256)),
            ("u16", ScalarType::U16, json!(0), json!(65535), json!(65536)),
            ("u32", ScalarType::U32, json!(0), json!(u32::MAX), json!(4294967296_u64)),
            ("u64", ScalarType::U64, json!(0), json!(u64::MAX), json!(-1)),
        ];
        for (tag, ty, low, high, invalid_value) in cases {
            let project = |value: Value| project_scalar_ir(&[], ty, &json!([["return", [tag, value]]]));
            let low_body = project(low.clone()).unwrap();
            let high_body = project(high.clone()).unwrap();
            assert_ne!(low_body.body_hash().unwrap(), high_body.body_hash().unwrap());
            assert!(project(invalid_value).is_err());
            assert!(project(json!(1.5)).is_err());
            assert!(project(json!("1")).is_err());
            let mut ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: high_body }).unwrap();
            let bytes = encode_body(&ast).unwrap();
            assert_eq!(decode_body(&bytes).unwrap(), ast);
            assert_eq!(ast["body"]["statements"][0]["value"]["value"], json!(high.to_string()));
            ast["body"]["statements"][0]["value"]["value"] = json!("01");
            assert!(encode_body(&ast).is_err());
        }
        for ty in [ScalarType::Bool, ScalarType::I64] {
            assert!(ty.validate_integer("1").is_err());
        }
        let max = project_scalar_ir(&[], ScalarType::U64,
            &json!([["return", ["u64", u64::MAX]]])).unwrap();
        let adjacent = project_scalar_ir(&[], ScalarType::U64,
            &json!([["return", ["u64", u64::MAX - 1]]])).unwrap();
        assert_ne!(max.body_hash().unwrap(), adjacent.body_hash().unwrap());
        assert!(project_scalar_ir(&[], ScalarType::U8,
            &json!([["return", ["bin", "+", ["u8", 1], ["u16", 1]]]])).is_err());
        assert!(project_scalar_ir(&[], ScalarType::U8,
            &json!([["return", ["bin", "+", ["u8", 1], ["u8", 2]]]])).is_ok());
    }

    #[test]
    fn checked_arithmetic_preserves_operator_order_and_nesting() {
        let project = |value: Value| project_scalar_ir(&[], ScalarType::I64,
            &json!([["return", value]]));
        let hash = |value| project(value).unwrap().body_hash().unwrap();
        let hashes: std::collections::BTreeSet<_> = ["+", "-", "*", "/"].iter()
            .map(|op| hash(json!(["bin", op, ["i64", 7], ["i64", 2]]))).collect();
        assert_eq!(hashes.len(), 4);
        assert_ne!(hash(json!(["bin", "-", ["i64", 7], ["i64", 2]])),
                   hash(json!(["bin", "-", ["i64", 2], ["i64", 7]])));
        assert_ne!(hash(json!(["bin", "+", ["bin", "+", ["i64", 1], ["i64", 2]], ["i64", 3]])),
                   hash(json!(["bin", "+", ["i64", 1], ["bin", "+", ["i64", 2], ["i64", 3]]])));
        assert!(project(json!(["bin", "+", ["bool", true], ["i64", 2]])).is_err());
        let body = project(json!(["bin", "/", ["i64", i64::MIN], ["i64", -1]])).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let bytes = encode_body(&ast).unwrap();
        assert_eq!(decode_body(&bytes).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["left"] = json!({"kind":"bool","value":true});
        assert!(encode_body(&bad).is_err());
    }

    #[test]
    fn scalar_branches_preserve_order_scope_and_return_paths() {
        let parameters = [("flag".into(), ScalarType::Bool), ("value".into(), ScalarType::I64)];
        let project = |ir: &serde_json::Value| project_scalar_ir(&parameters, ScalarType::I64, ir);
        let mut ir = json!([
            ["if", ["var", "flag"],
                [["let", "value", ["bool", false]], ["let", "only_then", ["i64", 1]],
                    ["return", ["var", "only_then"]]],
                [["return", ["var", "value"]]]]
        ]);
        let body = project(&ir).unwrap();
        let Statement::If { then_branch, else_branch, .. } = &body.statements[0] else {
            panic!("expected an if statement");
        };
        assert_eq!(
            then_branch[2],
            Statement::Return { value: Expression::Binding { id: 3 } },
        );
        assert_eq!(
            else_branch[0],
            Statement::Return { value: Expression::Binding { id: 1 } },
        );

        ir[0].as_array_mut().unwrap().swap(2, 3);
        assert_ne!(body.body_hash().unwrap(), project(&ir).unwrap().body_hash().unwrap());

        ir[0][2] = json!([["return", ["var", "only_then"]]]);
        assert!(project(&ir).is_err());

        ir[0][2] = json!([]);
        assert!(project(&ir).is_err());
        ir.as_array_mut().unwrap().push(json!(["return", ["var", "value"]]));
        assert!(project(&ir).is_ok());

        ir[0][1] = json!(["var", "value"]);
        assert!(project(&ir).is_err());
    }

    #[test]
    fn comparisons_check_operand_types_and_preserve_order() {
        let project = |operator, left: Value, right: Value| {
            project_scalar_ir(&[], ScalarType::Bool, &json!([
                ["return", ["bin", operator, left, right]],
            ]))
        };
        let smaller = json!(["i64", -1]);
        let larger = json!(["i64", 0]);
        let forward = project("<", smaller.clone(), larger.clone()).unwrap();
        let reversed = project("<", larger, smaller.clone()).unwrap();
        assert_ne!(forward.body_hash().unwrap(), reversed.body_hash().unwrap());
        assert!(project("<", json!(["bool", false]), json!(["bool", true])).is_err());
        assert!(project("==", smaller, json!(["bool", false])).is_err());
        assert!(project("==", json!(["bool", false]), json!(["bool", true])).is_ok());
    }

    #[test]
    fn exact_layout_queries_keep_revision_identity_without_numeric_size() {
        let pin = "ab".repeat(32);
        let query = |type_hash: String| ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash };
        let layouts = |reference: &ExactLayoutQuery| BTreeMap::from([(pin.clone(), reference.clone())]);
        let project = |result: ScalarType, reference: &ExactLayoutQuery| project_scalar_ir_with_references(
            &[], result, &json!([["return", {"exact_layout_size": &pin}]]),
            &BTreeMap::new(), &BTreeMap::new(), &layouts(reference),
        );
        // Different record revisions hash differently even at an equal numeric
        // size: the query result number never enters the canonical node.
        let first = project(ScalarType::U64, &query("11".repeat(32))).unwrap();
        let second = project(ScalarType::U64, &query("22".repeat(32))).unwrap();
        assert_ne!(first.body_hash().unwrap(), second.body_hash().unwrap());
        // Renaming bindings around the query does not change identity.
        let around = |parameter: &str, local: &str| project_scalar_ir_with_references(
            &[(parameter.into(), ScalarType::I64)], ScalarType::U64,
            &json!([["let", local, ["var", parameter]], ["return", {"exact_layout_size": &pin}]]),
            &BTreeMap::new(), &BTreeMap::new(), &layouts(&query("11".repeat(32))),
        ).unwrap();
        assert_eq!(around("value", "copy").body_hash().unwrap(), around("seed", "kept").body_hash().unwrap());
        // The query result is an exact unsigned size.
        assert!(project(ScalarType::U64, &query("11".repeat(32))).is_ok());
        assert!(project(ScalarType::I64, &query("11".repeat(32))).is_err());
        // An unresolvable record pin fails closed at projection.
        assert!(project_scalar_ir_with_references(
            &[], ScalarType::U64, &json!([["return", {"exact_layout_size": &pin}]]),
            &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new(),
        ).is_err());
        assert!(project_scalar_ir_with_references(
            &[], ScalarType::U64, &json!([["return", {"exact_layout_size": "short"}]]),
            &BTreeMap::new(), &BTreeMap::new(), &layouts(&query("11".repeat(32))),
        ).is_err());
        // Codec round-trip and strict validation of the exact reference.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: first }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind":"layout_query","reference":{"kind":"size","type_hash":"11".repeat(32)}}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        for (field, value) in [("type_hash", json!("zz")), ("kind", json!("alignment")), ("extra", json!(1))] {
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"]["reference"][field] = value;
            assert!(encode_body(&bad).is_err());
        }
    }

    #[test]
    fn exact_layout_query_catalog_resolves_authorized_rows_fail_closed() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest.clone());
        let wide = package.stage_structure(&serde_json::from_value(json!({
            "name": "records.Wide", "parents": [], "copy_policy": "forbidden",
            "fields": [{"name": "value", "type": "I64"}],
        })).unwrap()).unwrap();
        let split = package.stage_structure(&serde_json::from_value(json!({
            "name": "records.Split", "parents": [], "copy_policy": "forbidden",
            "fields": [{"name": "low", "type": "I32"}, {"name": "high", "type": "I32"}],
        })).unwrap()).unwrap();
        // Both revisions carry the same numeric size under distinct identities.
        let graph = crate::Graph::from_package(&package).unwrap();
        let structures = &package.tables["structures"];
        let wide_hash = structures[&wide]["type_hash"].as_str().unwrap().to_owned();
        let split_hash = structures[&split]["type_hash"].as_str().unwrap().to_owned();
        assert_ne!(wide_hash, split_hash);
        assert_eq!(graph.c_structure_layout(&wide_hash).unwrap().size, 8);
        assert_eq!(graph.c_structure_layout(&split_hash).unwrap().size, 8);
        let catalog = build_exact_layout_query_catalog(structures, &[wide.clone(), split.clone()],
            |_| Ok(())).unwrap();
        assert_eq!(catalog[&wide], ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash: wide_hash });
        assert_eq!(catalog[&split], ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash: split_hash });
        let mut enum_records = structures.clone();
        enum_records.insert("ff".repeat(32), json!({"type_hash": "aa".repeat(32),
            "canonical_declaration": {"name": "records.Choice", "parents": [], "copy_policy": "forbidden",
                "fields": [], "variants": [{"name": "Some", "payload": ["I64"]}]}}));
        for (rows, records) in [
            (structures.clone(), vec!["ee".repeat(32)]),
            (enum_records, vec!["ff".repeat(32)]),
            (structures.clone(), vec!["short".to_owned()]),
            (structures.clone(), vec!["12".repeat(32)]),
        ] {
            assert!(build_exact_layout_query_catalog(&rows, &records, |_| Ok(())).is_err(),
                "{records:?}");
        }
        let mut tampered = structures.clone();
        tampered.get_mut(&wide).unwrap()["type_hash"] = json!("zz".repeat(32));
        assert!(build_exact_layout_query_catalog(&tampered, &[wide.clone()], |_| Ok(())).is_err());
        assert!(build_exact_layout_query_catalog(structures, &[wide.clone()],
            |_| Err(invalid("unadmitted record revision"))).is_err());
    }
}


/// Strict version envelope for the currently supported subset. This is not
/// the production wire profile; unsupported versions and bodies fail closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstEnvelope {
    pub encoding_version: u32,
    pub body: ScalarBody,
}

impl AstEnvelope {
    /// A suspension-qualified signature can retain the ordinary scalar
    /// package tail from item 102. No await, direct helper, or stackful
    /// operation is part of this projection.
    pub fn scalar_package_tail(&self) -> bool {
        self.body.callable_kind == ScalarCallableKind::Synchronous
            && self.body.callable_form == ScalarCallableForm::Ordinary
            && matches!(&self.body.result, BodyType::Scalar(_))
            && self.body.parameters.iter().all(|p| matches!(p, BodyType::Scalar(_)))
            && matches!(self.body.statements.as_slice(), [Statement::Return {
                value: Expression::PackageCall {
                    signature: PackageCallSignature::Scalar(_), arguments, ..
                }
            }] if arguments.iter().all(|a| matches!(a, Expression::Binding { .. }
                | Expression::Integer { .. } | Expression::I64 { .. } | Expression::Bool { .. })))
    }

    pub fn validate(&self) -> Result<()> {
        check_encoding_version(self.encoding_version)?;
        self.body.validate()
    }

    /// Parse and validate a scalar envelope prior to canonical encoding.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let value: Self = serde_json::from_slice(bytes)?;
        value.validate()?;
        Ok(value)
    }
}

/// A direct implementation reference is never substituted by a name lookup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectCall {
    pub impl_hash: String,
    pub required_contract_hash: String,
}
impl DirectCall {
    pub fn validate(&self) -> Result<()> {
        crate::check_hash(&self.impl_hash)?;
        crate::check_hash(&self.required_contract_hash)
    }
}

#[cfg(test)]
mod reference_and_encoding_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exact_reference_excludes_provider_selection() {
        let reference = PackageCall {
            package_slot: "org.pkg".into(),
            qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: "ab".repeat(32),
            required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        reference.validate().unwrap();
        let mut row = serde_json::to_value(&reference).unwrap();
        row["version"] = json!("01".repeat(32));
        assert!(serde_json::from_value::<PackageCall>(row).is_err());
        let mut bad = reference.clone();
        bad.qualified_interface = "other.io.read".into();
        assert!(bad.validate().is_err());
        let direct = DirectCall { impl_hash: "ab".repeat(32), required_contract_hash: "cd".repeat(32) };
        direct.validate().unwrap();
        let mut row = serde_json::to_value(&direct).unwrap();
        row["name"] = json!("replacement");
        assert!(serde_json::from_value::<DirectCall>(row).is_err());
    }

    #[test]
    fn envelope_rejects_unknown_versions_and_fields() {
        let body = ScalarBody::normalize(&[], BodyType::Scalar(ScalarType::Bool),
            &[AuthoredStatement::Return(AuthoredExpression::Bool(true))]).unwrap();
        let envelope = AstEnvelope { encoding_version: 1, body };
        let mut value = serde_json::to_value(&envelope).unwrap();
        assert_eq!(AstEnvelope::decode(&serde_json::to_vec(&value).unwrap()).unwrap(), envelope);
        value["encoding_version"] = json!(2);
        assert!(AstEnvelope::decode(&serde_json::to_vec(&value).unwrap()).is_err());
        value["encoding_version"] = json!(1);
        value["unknown"] = json!(true);
        assert!(AstEnvelope::decode(&serde_json::to_vec(&value).unwrap()).is_err());
    }

    #[test]
    fn body_codec_rejects_alternate_bytes_and_duplicate_keys() {
        let canonical = br#"{"body":{"parameters":[],"result":"bool","statements":[{"kind":"return","value":{"kind":"bool","value":true}}]},"encoding_version":1}"#;
        let ast = decode_body(canonical).unwrap();
        assert_eq!(encode_body(&ast).unwrap(), canonical);
        assert!(decode_body(&serde_json::to_vec_pretty(&ast).unwrap()).is_err());

        let mut duplicate = b"{\"encoding_version\":1,".to_vec();
        duplicate.extend_from_slice(&canonical[1..]);
        assert!(decode_body(&duplicate).is_err());
    }
}

#[cfg(test)]
mod float_ast_tests {
    use super::*;
    use serde_json::json;

    fn single_literal_body(ty: FloatType, suffix: &str, spelling: &str) -> Result<ScalarBody> {
        project_float_ir(
            &[],
            BodyType::Float(ty),
            &json!([[], ["float", suffix, spelling]]),
        )
    }

    fn literal_bits(ty: FloatType, suffix: &str, spelling: &str) -> FloatLiteralBits {
        let body = single_literal_body(ty, suffix, spelling).unwrap();
        let Statement::Return { value } = body.statements.first()
            .unwrap_or_else(|| panic!("expected a return statement")) else {
            panic!("expected a return statement");
        };
        let Expression::FloatLiteral { bits, .. } = value else {
            panic!("expected a float literal");
        };
        bits.clone()
    }

    #[test]
    fn float_literals_cover_all_six_formats_with_boundaries() {
        // Boundary expectations were verified with an independent Python
        // exact-arithmetic script (fractions.Fraction, nearest-even).
        assert_eq!(literal_bits(FloatType::F16, "", "65504"), FloatLiteralBits::U16(0x7bff));
        assert_eq!(literal_bits(FloatType::F16, "", "65519"), FloatLiteralBits::U16(0x7bff));
        assert_eq!(literal_bits(FloatType::F16, "", "65520"), FloatLiteralBits::U16(0x7c00));
        assert_eq!(literal_bits(FloatType::F16, "", "0.000000059604644775390625"),
            FloatLiteralBits::U16(1));
        assert_eq!(literal_bits(FloatType::F32, "F32", "1e39"), FloatLiteralBits::U32(0x7f80_0000));
        assert_eq!(literal_bits(FloatType::F64, "F64", "5e-324"), FloatLiteralBits::U64(1));
        assert_eq!(literal_bits(FloatType::F64, "F64", "1e309"),
            FloatLiteralBits::U64(0x7ff0_0000_0000_0000));
        assert_eq!(literal_bits(FloatType::F8E4M3FN, "", "464"), FloatLiteralBits::U8(0x7e));
        assert_eq!(literal_bits(FloatType::F8E4M3FN, "", "465"), FloatLiteralBits::U8(0x7f));
        assert_eq!(literal_bits(FloatType::F8E4M3FN, "", "448"), FloatLiteralBits::U8(0x7e));
        assert_eq!(literal_bits(FloatType::F8E4M3FN, "", "0.001953125"), FloatLiteralBits::U8(1));
        assert_eq!(literal_bits(FloatType::F8E5M2, "", "57344"), FloatLiteralBits::U8(0x7b));
        assert_eq!(literal_bits(FloatType::F8E5M2, "", "61440"), FloatLiteralBits::U8(0x7c));
        assert_eq!(literal_bits(FloatType::F8E5M2, "", "0.0000152587890625"), FloatLiteralBits::U8(1));
        assert_eq!(
            literal_bits(FloatType::F80, "F80", "5e-4932"),
            FloatLiteralBits::F80 { sign_exponent: 1, significand: 13_716_670_257_054_136_241 }
        );
        assert_eq!(
            literal_bits(FloatType::F80, "F80", "2e-4951"),
            FloatLiteralBits::F80 { sign_exponent: 0, significand: 1 }
        );
        assert_eq!(
            literal_bits(FloatType::F80, "F80", "0"),
            FloatLiteralBits::F80 { sign_exponent: 0, significand: 0 }
        );
        assert!(single_literal_body(FloatType::F80, "F80", "2e4932").is_err());
        // The E4M3FN overflow NaN payload is the only NaN pattern a decimal
        // literal can produce and the only one the codec admits.
        assert_eq!(literal_bits(FloatType::F8E4M3FN, "", "1e99"), FloatLiteralBits::U8(0x7f));
        // Unsuffixed literals infer their format from the body result.
        assert!(single_literal_body(FloatType::F16, "", "65504").is_ok());
    }

    #[test]
    fn spellings_of_one_value_share_identity_across_formats() {
        let hash = |ty, suffix, spelling| single_literal_body(ty, suffix, spelling)
            .unwrap()
            .body_hash()
            .unwrap();
        let first = hash(FloatType::F64, "F64", "1");
        for spelling in ["1.0", "1e0", "10e-1", "0.1e1"] {
            assert_eq!(hash(FloatType::F64, "F64", spelling), first, "{spelling}");
        }
        assert_ne!(first, hash(FloatType::F64, "F64", "2"));
        // The same decimal in a different format is a different identity.
        for ty in [FloatType::F16, FloatType::F32, FloatType::F80,
                   FloatType::F8E4M3FN, FloatType::F8E5M2] {
            assert_ne!(first, hash(ty, "", "1"), "{ty:?}");
        }
        // Negation is an operation, not a literal spelling: signed zero
        // differs from positive zero through the negate node.
        let positive = project_float_ir(&[], BodyType::Float(FloatType::F64),
            &json!([[], ["float", "", "0"]])).unwrap();
        let negative = project_float_ir(&[], BodyType::Float(FloatType::F64),
            &json!([[], ["negate", ["float", "", "0"]]])).unwrap();
        assert_ne!(positive.body_hash().unwrap(), negative.body_hash().unwrap());
        match negative.statements.as_slice() {
            [Statement::Return { value: Expression::FloatNegate { operand } }] => match **operand {
                Expression::FloatLiteral { bits: FloatLiteralBits::U64(0), ty: FloatType::F64 } => {}
                ref other => panic!("expected the positive zero literal: {other:?}"),
            },
            other => panic!("expected a negated return: {other:?}"),
        }
    }

    #[test]
    fn float_arithmetic_preserves_order_and_rejects_mixed_formats() {
        let typed: [(String, BodyType); 1] = [("x".into(), BodyType::Float(FloatType::F64))];
        let arithmetic = |operator: &str| project_float_ir(
            &typed,
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", operator, ["name", "x"], ["float", "", "1"]]]),
        ).unwrap();
        let hashes: std::collections::BTreeSet<_> = ["+", "-", "*", "/"].iter()
            .map(|operator| arithmetic(operator).body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 4);
        let reversed = project_float_ir(
            &typed,
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "-", ["float", "", "1"], ["name", "x"]]]),
        ).unwrap();
        assert_ne!(arithmetic("-").body_hash().unwrap(), reversed.body_hash().unwrap());
        // Mixed formats fail closed at admission.
        assert!(project_float_ir(
            &[("a".into(), BodyType::Float(FloatType::F64)),
              ("b".into(), BodyType::Float(FloatType::F32))],
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "+", ["name", "a"], ["name", "b"]]]),
        ).is_err());
        assert!(project_float_ir(
            &[("a".into(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "+", ["name", "a"], ["float", "F32", "1"]]]),
        ).is_err());
        // Floats never mix with integers in this increment.
        assert!(project_float_ir(
            &[("a".into(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "+", ["name", "a"], ["integer", "I64", "1"]]]),
        ).is_err());
        // Comparisons keep operand order and produce Boolean results.
        let compared = [("a".into(), BodyType::Float(FloatType::F64)),
                        ("b".into(), BodyType::Float(FloatType::F64))];
        let forward = project_float_ir(
            &compared,
            BodyType::boolean(),
            &json!([[], ["binary", "<", ["name", "a"], ["name", "b"]]]),
        ).unwrap();
        let backward = project_float_ir(
            &compared,
            BodyType::boolean(),
            &json!([[], ["binary", ">", ["name", "a"], ["name", "b"]]]),
        ).unwrap();
        assert_ne!(forward.body_hash().unwrap(), backward.body_hash().unwrap());
        let operators: std::collections::BTreeSet<_> = ["==", "!=", "<", "<=", ">", ">="].iter()
            .map(|operator| project_float_ir(
                &compared,
                BodyType::boolean(),
                &json!([[], ["binary", operator, ["name", "a"], ["name", "b"]]]),
            ).unwrap().body_hash().unwrap()).collect();
        assert_eq!(operators.len(), 6);
        // A comparison against a scalar parameter fails closed.
        assert!(project_float_ir(
            &[("a".into(), BodyType::Float(FloatType::F64)),
              ("b".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::boolean(),
            &json!([[], ["binary", "<", ["name", "a"], ["name", "b"]]]),
        ).is_err());
    }

    #[test]
    fn guard_and_tail_if_desugar_to_equivalent_statement_form() {
        // The guard's BodyHash must equal the statement form a source author
        // would have written: if with the taken branch returning and an empty
        // else branch.
        let guard_ir = json!([
            [["guard", ["binary", "<", ["float", "F64", "1.0"], ["float", "F64", "2.0"]],
                [[], ["float", "", "3.5"]]]],
            ["float", "", "4.0"],
        ]);
        let projected = project_float_ir(&[], BodyType::Float(FloatType::F64), &guard_ir).unwrap();
        let manual = ScalarBody::normalize(&[], BodyType::Float(FloatType::F64), &[
            AuthoredStatement::If {
                condition: AuthoredExpression::FloatCompare {
                    operator: Comparison::Less,
                    left: Box::new(AuthoredExpression::FloatLiteral {
                        ty: FloatType::F64, value: "1.0".into() }),
                    right: Box::new(AuthoredExpression::FloatLiteral {
                        ty: FloatType::F64, value: "2.0".into() }),
                },
                then_branch: vec![AuthoredStatement::Return(AuthoredExpression::FloatLiteral {
                    ty: FloatType::F64, value: "3.5".into() })],
                else_branch: Vec::new(),
            },
            AuthoredStatement::Return(AuthoredExpression::FloatLiteral {
                ty: FloatType::F64, value: "4.0".into() }),
        ]).unwrap();
        assert_eq!(projected, manual);
        assert_eq!(projected.body_hash().unwrap(), manual.body_hash().unwrap());

        // A tail if-expression desugars with a return on every exit; an
        // else-if chain stays nested in statement form.
        let tail_ir = json!([
            [],
            ["if", ["name", "flag"], ["block", [[], ["float", "", "1.0"]]],
                ["if", ["name", "other"], ["block", [[], ["float", "", "2.0"]]],
                    ["float", "", "3.0"]]],
        ]);
        let parameters = [("flag".into(), BodyType::boolean()),
                          ("other".into(), BodyType::boolean())];
        let desugared = project_float_ir(&parameters, BodyType::Float(FloatType::F64), &tail_ir)
            .unwrap();
        let expected = ScalarBody::normalize(&parameters, BodyType::Float(FloatType::F64), &[
            AuthoredStatement::If {
                condition: AuthoredExpression::Name("flag".into()),
                then_branch: vec![AuthoredStatement::Return(AuthoredExpression::FloatLiteral {
                    ty: FloatType::F64, value: "1.0".into() })],
                else_branch: vec![AuthoredStatement::If {
                    condition: AuthoredExpression::Name("other".into()),
                    then_branch: vec![AuthoredStatement::Return(AuthoredExpression::FloatLiteral {
                        ty: FloatType::F64, value: "2.0".into() })],
                    else_branch: vec![AuthoredStatement::Return(AuthoredExpression::FloatLiteral {
                        ty: FloatType::F64, value: "3.0".into() })],
                }],
            },
        ]).unwrap();
        assert_eq!(desugared, expected);
        // Branch order changes identity.
        let swapped = json!([
            [],
            ["if", ["name", "flag"], ["block", [[], ["float", "", "2.0"]]],
                ["block", [[], ["float", "", "1.0"]]]],
        ]);
        assert_ne!(desugared.body_hash().unwrap(),
            project_float_ir(&parameters, BodyType::Float(FloatType::F64), &swapped)
                .unwrap().body_hash().unwrap());
    }

    #[test]
    fn observe_sites_are_diagnostic_and_outside_identity() {
        let with = json!([
            [["let", "y", "F64", ["observe", {"operation": "+", "line": 3, "column": 9},
                ["binary", "+", ["float", "", "1.0"], ["float", "", "2.0"]]]]],
            ["name", "y"],
        ]);
        let without = json!([
            [["let", "y", "F64", ["binary", "+", ["float", "", "1.0"], ["float", "", "2.0"]]]],
            ["name", "y"],
        ]);
        let project = |ir: &Value| project_float_ir(&[], BodyType::Float(FloatType::F64), ir);
        assert_eq!(project(&with).unwrap().body_hash().unwrap(),
            project(&without).unwrap().body_hash().unwrap());
        for site in [
            json!({"operation": "+", "line": 0, "column": 9}),
            json!({"operation": "+", "line": 3}),
            json!({"operation": 4, "line": 3, "column": 9}),
        ] {
            let bad = json!([[], ["observe", site, ["float", "", "1.0"]]]);
            assert!(project(&bad).is_err());
        }
    }

    #[test]
    fn logical_operators_are_separate_short_circuit_nodes() {
        let parameters: [(String, BodyType); 2] = [("flag".into(), BodyType::boolean()),
                                                   ("other".into(), BodyType::boolean())];
        let project = |ir: Value| project_float_ir(&parameters, BodyType::boolean(),
            &json!([[], ir]));
        let and = project(json!(["binary", "and", ["name", "flag"], ["name", "other"]])).unwrap();
        let or = project(json!(["binary", "or", ["name", "flag"], ["name", "other"]])).unwrap();
        let not = project(json!(["not", ["name", "flag"]])).unwrap();
        // Operand order is part of identity.
        let swapped = project(json!(["binary", "and", ["name", "other"], ["name", "flag"]])).unwrap();
        let hashes: std::collections::BTreeSet<_> =
            [&and, &or, &not, &swapped].iter().map(|body| body.body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 4);
        match and.statements.as_slice() {
            [Statement::Return { value: Expression::LogicalAnd { left, right } }] => {
                assert_eq!(**left, Expression::Binding { id: 0 });
                assert_eq!(**right, Expression::Binding { id: 1 });
            }
            other => panic!("expected a logical and node: {other:?}"),
        }
        // Non-boolean operands fail closed.
        assert!(project(json!(["binary", "and", ["float", "F64", "1"], ["name", "flag"]])).is_err());
        assert!(project(json!(["not", ["float", "F64", "1"]])).is_err());
    }

    #[test]
    fn float_codec_round_trips_and_rejects_noncanonical_bits() {
        let body = project_float_ir(
            &[("x".into(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "*", ["name", "x"], ["float", "", "2"]]]),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let bytes = encode_body(&ast).unwrap();
        assert_eq!(decode_body(&bytes).unwrap(), ast);
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "float_arithmetic", "left": {"id": 0, "kind": "binding"},
                "operator": "multiply",
                "right": {"bits": {"u64": 4611686018427387904u64},
                          "kind": "float_literal", "ty": "f64"}}));

        let reject = |value: Value| {
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"] = value;
            encode_body(&bad).is_err()
        };
        // A NaN payload no decimal literal can produce.
        assert!(reject(json!({"bits": {"u16": 0x7e00}, "kind": "float_literal", "ty": "f16"})));
        assert!(reject(json!({"bits": {"u16": 0xfe00}, "kind": "float_literal", "ty": "f16"})));
        // Signed-zero literal bits are unreachable through the projection.
        assert!(reject(json!({"bits": {"u16": 0x8000}, "kind": "float_literal", "ty": "f16"})));
        // Noncanonical x87 words fail closed.
        assert!(reject(json!({"bits": {"f80": {"sign_exponent": 0, "significand": 9223372036854775808u64}},
            "kind": "float_literal", "ty": "f80"})));
        assert!(reject(json!({"bits": {"f80": {"sign_exponent": 1, "significand": 1}},
            "kind": "float_literal", "ty": "f80"})));
        assert!(reject(json!({"bits": {"f80": {"sign_exponent": 0x7fff, "significand": 0xC000000000000000u64}},
            "kind": "float_literal", "ty": "f80"})));
        // Bits must match the declared format.
        assert!(reject(json!({"bits": {"u32": 0x3f800000}, "kind": "float_literal", "ty": "f64"})));
        // Unknown fields and formats stay rejected.
        let mut extra = ast.clone();
        extra["body"]["statements"][0]["value"]["decimal"] = json!("2.0");
        assert!(encode_body(&extra).is_err());
        assert!(reject(json!({"bits": {"u8": 1}, "kind": "float_literal", "ty": "f9"})));
        // Float surface type names are exact on the wire.
        let mut bad_type = ast.clone();
        bad_type["body"]["result"] = json!("F64");
        assert!(encode_body(&bad_type).is_err());
    }

    #[test]
    fn float_fragment_rejects_forms_reserved_for_later_increments() {
        let project = |ir: Value| project_float_ir(
            &[("x".into(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64), &json!([[], ir]));
        // Named calls outside the libm F80 conversion projections, direct
        // calls without a catalog entry, and unsuffixed integer literals
        // fail closed; the conversion projections, word shifts, primitives,
        // discards and typed integer literals are admitted above and in the
        // dedicated tests.
        assert!(project(json!(["call", "f", [], {"line": 1, "column": 1}])).is_err());
        assert!(project(json!(["call", "libm::abs_f64", [["name", "x"]], {"line": 1, "column": 1}])).is_err());
        assert!(project(json!(["call", "libm::to_f64_f80", [["name", "x"]], {"line": 1, "column": 1}])).is_err());
        assert!(project(json!(["direct_call", "ab".repeat(32), "cd".repeat(32), [],
            {"line": 1, "column": 1}])).is_err());
        assert!(project(json!(["integer", "", "1"])).is_err());
        assert!(project(json!(["integer", "I128", "1"])).is_err());
        // A value-position if whose branches carry only unsuffixed literals
        // has no type context in an operand position and fails closed; the
        // typed forms project through a temporary join (see the dedicated
        // temporary-binding tests).
        assert!(project(json!(["binary", "+", ["name", "x"],
            ["if", ["bool", true], ["block", [[], ["float", "", "1"]]], ["float", "", "2"]]])).is_err());
        assert!(project_float_ir(
            &[],
            BodyType::Float(FloatType::F64),
            &json!([["let", "y", ["if", ["bool", true], ["block", [[], ["float", "", "1"]]],
                ["float", "", "2"]]], ["name", "y"]]),
        ).is_err());
        // A discarded unsuffixed literal has no context to infer its format.
        assert!(project_float_ir(
            &[],
            BodyType::Float(FloatType::F64),
            &json!([[["discard", ["float", "", "1"]]], ["float", "", "1"]]),
        ).is_err());
        // Scalar integer arithmetic with an untyped mix stays rejected.
        assert!(project(json!(["binary", "-", ["integer", "I64", "1"], ["integer", "I64", "2"]]))
            .is_err());
        // Two unsuffixed literals infer through the body result type...
        let inferred = project_float_ir(
            &[],
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "+", ["float", "", "1"], ["float", "", "2"]]]),
        ).unwrap();
        match inferred.statements.as_slice() {
            [Statement::Return { value: Expression::FloatArithmetic { left, right, .. } }] => {
                let literal = |operand: &Expression| match operand {
                    Expression::FloatLiteral { ty, bits } => (*ty, bits.clone()),
                    other => panic!("expected a resolved literal: {other:?}"),
                };
                assert_eq!(literal(left), (FloatType::F64,
                    FloatLiteralBits::U64(0x3ff0_0000_0000_0000)));
                assert_eq!(literal(right), (FloatType::F64,
                    FloatLiteralBits::U64(0x4000_0000_0000_0000)));
            }
            other => panic!("expected an arithmetic return: {other:?}"),
        }
        // ...but a Boolean context gives them no format to infer.
        assert!(project_float_ir(
            &[],
            BodyType::boolean(),
            &json!([[], ["binary", "<", ["float", "", "1"], ["float", "", "2"]]]),
        ).is_err());
        // An unannotated let of a bare unsuffixed literal fails closed.
        assert!(project_float_ir(
            &[],
            BodyType::Float(FloatType::F64),
            &json!([[["let", "y", ["float", "", "1"]]], ["name", "y"]]),
        ).is_err());
        // A let annotated with another format mismatches its initializer.
        assert!(project_float_ir(
            &[],
            BodyType::Float(FloatType::F64),
            &json!([[["let", "y", "F32", ["float", "", "1"]]], ["name", "y"]]),
        ).is_err());
        // Scalar integer operations stay in the scalar projection.
        assert!(project(json!(["binary", "+", ["integer", "I64", "1"], ["integer", "I64", "2"]]))
            .is_err());
    }

    #[test]
    fn float_body_hash_vectors_match_independent_sha256() {
        // The canonical bytes were reconstructed and hashed independently of
        // Rust with the following Python script (canonical JSON with sorted
        // keys over the exact serde structure, domain-separated BodyHash):
        //
        //   import hashlib, json
        //   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
        //   def bh(e): return hashlib.sha256(
        //       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        //   lit = lambda b: {"bits": {"u64": b}, "kind": "float_literal", "ty": "f64"}
        //   bind = lambda i: {"id": i, "kind": "binding"}
        //   e = {"body": {"parameters": ["f64"], "result": "f64", "statements": [
        //       {"id": 1, "initializer": {"kind": "float_arithmetic", "left": bind(0),
        //           "operator": "add", "right": lit(4609434218613702656)}, "kind": "let",
        //           "ty": "f64"},
        //       {"condition": {"kind": "logical_and", "left": {"kind": "bool", "value": True},
        //           "right": {"kind": "float_compare", "left": bind(1), "operator": "less",
        //               "right": lit(4611686018427387904)}},
        //           "else_branch": [], "kind": "if",
        //           "then_branch": [{"kind": "return", "value": lit(4602678819172646912)}]},
        //       {"kind": "return", "value": {"kind": "float_arithmetic", "left": bind(1),
        //           "operator": "multiply", "right": lit(4616189618054758400)}}]},
        //       "encoding_version": 1}
        //   assert bh(e) == "8dd235eb0af3443d4e83c7de2b02b7717583d2e4d583e873d29683e03e9d7b5f"
        let vector_a = project_float_ir(
            &[("x".into(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64),
            &json!([
                [["let", "y", "F64", ["observe", {"operation": "+", "line": 3, "column": 9},
                    ["binary", "+", ["name", "x"], ["float", "", "1.5"]]]],
                 ["guard", ["binary", "and", ["bool", true],
                     ["binary", "<", ["name", "y"], ["float", "", "2.0"]]],
                     [[], ["float", "", "0.5"]]]],
                ["binary", "*", ["name", "y"], ["float", "", "4.0"]],
            ]),
        ).unwrap();
        assert_eq!(vector_a.body_hash().unwrap(),
            "8dd235eb0af3443d4e83c7de2b02b7717583d2e4d583e873d29683e03e9d7b5f");

        //   f80 = lambda se, sig: {"bits": {"f80": {"sign_exponent": se,
        //       "significand": sig}}, "kind": "float_literal", "ty": "f80"}
        //   e = {"body": {"parameters": [], "result": "f80", "statements": [
        //       {"id": 0, "initializer": f80(16383, 13835058055282163712),
        //           "kind": "let", "ty": "f80"},
        //       {"id": 1, "initializer": f80(16382, 9223372036854775808),
        //           "kind": "let", "ty": "f80"},
        //       {"kind": "return", "value": {"kind": "float_arithmetic", "left": {"id": 0},
        //           "operator": "add", "right": {"id": 1}}}]}, "encoding_version": 1}
        //   assert bh(e) == "18fc8f25148afd5d73c8ec6c139a3bd281b8c25e5965a5b8b802b27515a64eff"
        let vector_b = project_float_ir(
            &[],
            BodyType::Float(FloatType::F80),
            &json!([
                [["let", "a", "F80", ["float", "", "1.5"]],
                 ["let", "b", "F80", ["float", "", "0.5"]]],
                ["binary", "+", ["name", "a"], ["name", "b"]],
            ]),
        ).unwrap();
        assert_eq!(vector_b.body_hash().unwrap(),
            "18fc8f25148afd5d73c8ec6c139a3bd281b8c25e5965a5b8b802b27515a64eff");

        // Historical scalar identities are unchanged by the surface extension.
        let scalar = project_scalar_ir(&[], ScalarType::I64,
            &json!([["return", ["bin", "+", ["i64", 1], ["i64", 2]]]])).unwrap();
        assert_eq!(scalar.body_hash().unwrap(),
            crate::semantic_identity::body_hash(&serde_json::to_value(AstEnvelope {
                encoding_version: 1, body: scalar.clone(),
            }).unwrap()).unwrap());
        let bytes = encode_body(&serde_json::to_value(AstEnvelope {
            encoding_version: 1, body: scalar,
        }).unwrap()).unwrap();
        assert_eq!(decode_body(&bytes).unwrap()["body"]["parameters"], json!([]));
    }
}


#[cfg(test)]
mod float_call_primitive_word_tests {
    use super::*;
    use serde_json::json;

    fn ir(statements: Value, tail: Value) -> Value {
        json!([statements, tail])
    }

    fn project_with(
        parameters: &[(String, BodyType)],
        result: BodyType,
        statements: Value,
        tail: Value,
        calls: &FloatCallCatalog,
    ) -> Result<ScalarBody> {
        project_float_ir_with_calls(parameters, result, &ir(statements, tail), calls)
    }

    /// The exact direct float call: the catalog pins the signature, argument
    /// order and count are identity, unresolved pins and option-parameter
    /// signatures fail closed, and the diagnostic site stays outside identity.
    #[test]
    fn float_direct_calls_resolve_through_the_exact_catalog() {
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let other_contract = "ef".repeat(32);
        let signature = FloatCallSignature {
            parameters: vec![BodyType::Float(FloatType::F64)],
            result: BodyType::Float(FloatType::F64),
        };
        let calls = BTreeMap::from([
            ((implementation.clone(), contract.clone()), signature.clone()),
            ((implementation.clone(), other_contract.clone()), signature),
        ]);
        let parameters = [("x".into(), BodyType::Float(FloatType::F64))];
        let call = |required: &str, site: Value| json!(["direct_call",
            implementation.as_str(), required, [["name", "x"]], site]);
        let body = project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([]), call(&contract, json!({"line": 3, "column": 7})), &calls).unwrap();
        match body.statements.as_slice() {
            [Statement::Return { value: Expression::FloatDirectCall { reference, signature, arguments } }] => {
                assert_eq!(reference.impl_hash, implementation);
                assert_eq!(reference.required_contract_hash, contract);
                assert_eq!(signature.parameters, vec![BodyType::Float(FloatType::F64)]);
                assert_eq!(arguments[0], Expression::Binding { id: 0 });
            }
            other => panic!("expected a float direct call return: {other:?}"),
        }
        // A different required contract is a different identity; the site
        // coordinates are diagnostic only.
        let other = project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([]), call(&other_contract, json!({"line": 3, "column": 7})), &calls).unwrap();
        assert_ne!(body.body_hash().unwrap(), other.body_hash().unwrap());
        let moved = project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([]), call(&contract, json!({"line": 99, "column": 1})), &calls).unwrap();
        assert_eq!(body.body_hash().unwrap(), moved.body_hash().unwrap());
        // Unresolved pins and catalog-less projection fail closed.
        assert!(project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([]), call(&"12".repeat(32), json!({"line": 1, "column": 1})), &calls).is_err());
        assert!(project_float_ir(&parameters, BodyType::Float(FloatType::F64),
            &ir(json!([]), call(&contract, json!({"line": 1, "column": 1})))).is_err());
        // Argument count and type mismatches fail closed.
        assert!(project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([]), json!(["direct_call", implementation.as_str(), &contract,
                [], {"line": 1, "column": 1}]), &calls).is_err());
        assert!(project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([]), json!(["direct_call", implementation.as_str(), &contract,
                [["bool", true]], {"line": 1, "column": 1}]), &calls).is_err());
        // An unsuffixed literal argument infers its format from the
        // parameter type; a float argument keeps the typed identity.
        let literal = project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([]), json!(["direct_call", implementation.as_str(), &contract,
                [["float", "", "1.5"]], {"line": 1, "column": 1}]), &calls).unwrap();
        match literal.statements.as_slice() {
            [Statement::Return { value: Expression::FloatDirectCall { arguments, .. } }] => {
                assert!(matches!(&arguments[0],
                    Expression::FloatLiteral { ty: FloatType::F64, .. }));
            }
            other => panic!("expected an inferred literal argument: {other:?}"),
        }
        assert_ne!(body.body_hash().unwrap(), literal.body_hash().unwrap());
        // The node round-trips through the strict codec and rejects extra
        // fields.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"], json!({
            "kind": "float_direct_call",
            "reference": {"impl_hash": implementation, "required_contract_hash": contract},
            "signature": {"parameters": ["f64"], "result": "f64"},
            "arguments": [{"id": 0, "kind": "binding"}],
        }));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["value"]["signature"]["result"] = json!("f32");
        assert!(encode_body(&bad).is_err());
        // An integer-option parameter is not an argument surface.
        let option_signature = FloatCallSignature {
            parameters: vec![BodyType::Option(Box::new(BodyType::Scalar(ScalarType::U64)))],
            result: BodyType::Float(FloatType::F64),
        };
        let option_calls = BTreeMap::from([(
            (implementation.clone(), contract.clone()), option_signature,
        )]);
        assert!(project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([]), call(&contract, json!({"line": 1, "column": 1})), &option_calls).is_err());
    }

    /// The libm F80 conversion projections: the four spellings project onto
    /// the typed conversion nodes with the ADR-047 explicit truncation
    /// argument required and consumed; modes, types and operand order are
    /// identity, and wrong shapes fail closed.
    #[test]
    fn libm_f80_conversion_spellings_project_onto_the_conversion_nodes() {
        let float = [("x".into(), BodyType::Float(FloatType::F80))];
        let conversion = |spelling: &str, result: BodyType| project_with(
            &float, result, json!([]),
            json!(["call", spelling,
                [["call", "libm::trunc_f80", [["name", "x"]], {"line": 2, "column": 5}]],
                {"line": 1, "column": 1}]),
            &BTreeMap::new(),
        );
        let proof = conversion("libm::to_i64_f80", BodyType::Scalar(ScalarType::I64)).unwrap();
        match proof.statements.as_slice() {
            [Statement::Return { value: Expression::F80ToInteger { ty, mode, operand } }] => {
                assert_eq!(*ty, ScalarType::I64);
                assert_eq!(*mode, F80ConversionMode::Proof);
                assert_eq!(**operand, Expression::Binding { id: 0 });
            }
            other => panic!("expected a proof conversion return: {other:?}"),
        }
        let checked = conversion("libm::try_to_u64_f80", BodyType::from_annotation("Option<U64>").unwrap()).unwrap();
        match checked.statements.as_slice() {
            [Statement::Return { value: Expression::F80ToInteger { ty, mode, .. } }] => {
                assert_eq!(*ty, ScalarType::U64);
                assert_eq!(*mode, F80ConversionMode::Checked);
            }
            other => panic!("expected a checked conversion return: {other:?}"),
        }
        // Proof and checked modes are distinct identities with distinct
        // result surfaces.
        assert_ne!(proof.body_hash().unwrap(), checked.body_hash().unwrap());
        // Every fixed-width target kind projects; different targets are
        // distinct identities.
        let hashes: std::collections::BTreeSet<_> = [
            ("libm::to_i8_f80", ScalarType::I8), ("libm::to_i16_f80", ScalarType::I16),
            ("libm::to_i32_f80", ScalarType::I32), ("libm::to_i64_f80", ScalarType::I64),
            ("libm::to_u8_f80", ScalarType::U8), ("libm::to_u16_f80", ScalarType::U16),
            ("libm::to_u32_f80", ScalarType::U32), ("libm::to_u64_f80", ScalarType::U64),
        ].iter().map(|(spelling, ty)| conversion(spelling, BodyType::Scalar(*ty))
            .unwrap().body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 8);
        // The widening projection maps onto F80FromInteger with the declared
        // operand type.
        let integer = [("n".into(), BodyType::Scalar(ScalarType::I64))];
        let widened = project_with(
            &integer, BodyType::Float(FloatType::F80), json!([]),
            json!(["call", "libm::from_i64_f80", [["name", "n"]], {"line": 1, "column": 1}]),
            &BTreeMap::new(),
        ).unwrap();
        match widened.statements.as_slice() {
            [Statement::Return { value: Expression::F80FromInteger { ty, operand } }] => {
                assert_eq!(*ty, ScalarType::I64);
                assert_eq!(**operand, Expression::Binding { id: 0 });
            }
            other => panic!("expected a widening return: {other:?}"),
        }
        // The ADR-047 explicit truncation is required: a raw operand, a
        // parenthesized local and a wrong arity fail closed.
        for tail in [
            json!(["call", "libm::to_i64_f80", [["name", "x"]], {"line": 1, "column": 1}]),
            json!(["call", "libm::to_i64_f80", [], {"line": 1, "column": 1}]),
            json!(["call", "libm::to_i64_f80", [["call", "libm::trunc_f80",
                [["name", "x"], ["name", "x"]], {"line": 1, "column": 1}]], {"line": 1, "column": 1}]),
        ] {
            assert!(project_with(&float, BodyType::Scalar(ScalarType::I64), json!([]), tail.clone(), &BTreeMap::new())
                .is_err(), "{tail}");
        }
        // A non-F80 conversion operand and a wrongly typed widening operand
        // fail closed; float-kind and unknown spellings are not conversions.
        let f64_parameter = [("x".into(), BodyType::Float(FloatType::F64))];
        assert!(project_with(&f64_parameter, BodyType::Scalar(ScalarType::I64), json!([]),
            json!(["call", "libm::to_i64_f80",
                [["call", "libm::trunc_f80", [["name", "x"]], {"line": 1, "column": 1}]],
                {"line": 1, "column": 1}]), &BTreeMap::new()).is_err());
        let wide = [("n".into(), BodyType::Scalar(ScalarType::I32))];
        assert!(project_with(&wide, BodyType::Float(FloatType::F80), json!([]),
            json!(["call", "libm::from_i64_f80", [["name", "n"]], {"line": 1, "column": 1}]),
            &BTreeMap::new()).is_err());
        // The conversion projections round-trip through the strict codec.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: checked }).unwrap();
        assert_eq!(ast["body"]["result"], json!("Option<U64>"));
        assert_eq!(ast["body"]["statements"][0]["value"], json!({
            "kind": "f80_to_integer", "mode": "checked",
            "operand": {"id": 0, "kind": "binding"}, "ty": "u64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["mode"] = json!("proof");
        assert!(encode_body(&bad).is_err(), "the checked result disagrees with the proof mode");
    }

    /// The registered primitive call node: the exact sha256 reference is the
    /// identity, the operand reads the registry parameter and is identity,
    /// the platform premise stays in verification and outside the node,
    /// effects are never duplicated as fields, and unmodeled result types
    /// fail closed.
    #[test]
    fn primitive_calls_carry_the_exact_registered_reference() {
        let reference = format!("sha256:{}", "11".repeat(32));
        let model = |premise: bool, parameter: &str| {
            let mut value = json!({
                "outcome": {"kind": "floating_square_root", "parameter": parameter},
                "primitive_reference": reference,
            });
            if premise {
                value["platform_premise"] = json!("linux_x86_64_guarded_floating");
            }
            value
        };
        let parameters = [("x".into(), BodyType::Float(FloatType::F64))];
        let body = |premise: bool| project_with(
            &parameters, BodyType::Float(FloatType::F64), json!([]),
            json!(["primitive", model(premise, "x"), {"line": 4, "column": 9}]), &BTreeMap::new(),
        ).unwrap();
        let call = body(false);
        // A runtime-dependent digest is never a fallback for the registration.
        let mut verification = model(false, "x");
        verification["contract_hash"] = json!(format!("sha256:{}", "aa".repeat(32)));
        let projected = |model: Value| project_with(
            &parameters, BodyType::Float(FloatType::F64), json!([]),
            json!(["primitive", model, {}]), &BTreeMap::new(),
        );
        assert_eq!(projected(verification.clone()).unwrap().body_hash().unwrap(), call.body_hash().unwrap());
        verification.as_object_mut().unwrap().remove("primitive_reference");
        assert!(projected(verification).unwrap_err().to_string().contains("registration reference"));
        match call.statements.as_slice() {
            [Statement::Return { value: Expression::PrimitiveCall { reference, operand, result, .. } }] => {
                assert_eq!(reference, &format!("sha256:{}", "11".repeat(32)));
                assert_eq!(operand.as_deref(), Some(&Expression::Binding { id: 0 }));
                assert_eq!(*result, BodyType::Float(FloatType::F64));
            }
            other => panic!("expected a primitive call return: {other:?}"),
        }
        // The platform premise is verification context, not node identity.
        assert_eq!(call.body_hash().unwrap(), body(true).body_hash().unwrap());
        // A different reference is a different identity; the moved site
        // coordinates are not.
        let other_reference = format!("sha256:{}", "22".repeat(32));
        let other = project_with(&parameters, BodyType::Float(FloatType::F64), json!([]),
            json!(["primitive", {"outcome": {"kind": "floating_square_root", "parameter": "x"},
                "primitive_reference": other_reference}, {"line": 4, "column": 9}]), &BTreeMap::new()).unwrap();
        assert_ne!(call.body_hash().unwrap(), other.body_hash().unwrap());
        let moved = project_with(&parameters, BodyType::Float(FloatType::F64), json!([]),
            json!(["primitive", model(false, "x"), {"line": 90, "column": 2}]), &BTreeMap::new()).unwrap();
        assert_eq!(call.body_hash().unwrap(), moved.body_hash().unwrap());
        // The operand is identity: the same reference over another declared
        // float parameter carries another operand and another BodyHash.
        let twin = [("x".into(), BodyType::Float(FloatType::F64)),
            ("w".into(), BodyType::Float(FloatType::F64))];
        let other_operand = project_with(&twin, BodyType::Float(FloatType::F64), json!([]),
            json!(["primitive", model(false, "w"), {"line": 4, "column": 9}]), &BTreeMap::new()).unwrap();
        assert_ne!(call.body_hash().unwrap(), other_operand.body_hash().unwrap());
        // A parameter outside the lexical scope, a parameterless
        // square-root model and a source-operation outcome fail closed.
        assert!(project_with(&parameters, BodyType::Float(FloatType::F64), json!([]),
            json!(["primitive", model(false, "w"), {"line": 1, "column": 1}]), &BTreeMap::new()).is_err());
        assert!(project_with(&parameters, BodyType::Float(FloatType::F64), json!([]),
            json!(["primitive", {"outcome": {"kind": "floating_square_root"},
                "primitive_reference": reference}, {"line": 1, "column": 1}]), &BTreeMap::new()).is_err());
        assert!(project_with(&parameters, BodyType::Float(FloatType::F64), json!([]),
            json!(["primitive", {"outcome": {"kind": "source_operation", "operation": "abs_f64"},
                "primitive_reference": reference}, {"line": 1, "column": 1}]), &BTreeMap::new()).is_err());
        // A malformed reference, a missing reference and an unmodeled result
        // type fail closed.
        for bad_reference in ["11".repeat(32), format!("sha256:{}", "zz".repeat(32)),
            format!("md5:{}", "11".repeat(32))] {
            assert!(project_with(&parameters, BodyType::Float(FloatType::F64), json!([]),
                json!(["primitive", {"primitive_reference": bad_reference}, {"line": 1, "column": 1}]),
                &BTreeMap::new()).is_err(), "{bad_reference}");
        }
        assert!(project_with(&parameters, BodyType::Float(FloatType::F64), json!([]),
            json!(["primitive", {"outcome": {}}, {"line": 1, "column": 1}]), &BTreeMap::new()).is_err());
        assert!(project_with(&parameters, BodyType::Scalar(ScalarType::I64), json!([]),
            json!(["primitive", model(false, "x"), {"line": 1, "column": 1}]), &BTreeMap::new()).is_err());
        // The node round-trips through the strict codec; the carried operand
        // rides the wire and an effects field is rejected like every unknown
        // field.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: call }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"], json!({
            "kind": "primitive_call", "reference": format!("sha256:{}", "11".repeat(32)),
            "operand": {"id": 0, "kind": "binding"}, "result": "f64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["effects"] = json!([]);
        assert!(encode_body(&bad).is_err());
        // The parameterless shape keeps the historical bytes: an authored
        // node without an operand omits the field on the wire and
        // round-trips byte-exactly, so the zero-argument trap encoding is
        // unchanged. The trap rides in the discard position: the no-value
        // surface stays off the body's result.
        let trap = ScalarBody::normalize(&[("x".to_owned(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64), &[
            AuthoredStatement::Discard(AuthoredExpression::PrimitiveCall {
                reference: format!("sha256:{}", "44".repeat(32)),
                operand: None, result: BodyType::Unit,
            }),
            AuthoredStatement::Return(AuthoredExpression::Name("x".to_owned())),
        ]).unwrap();
        let trap_ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: trap }).unwrap();
        assert_eq!(trap_ast["body"]["statements"][0]["value"], json!({
            "kind": "primitive_call", "reference": format!("sha256:{}", "44".repeat(32)),
            "result": "Unit"}));
        assert_eq!(decode_body(&encode_body(&trap_ast).unwrap()).unwrap(), trap_ast);
    }

    /// The observable discard statement: the discarded value stays typed and
    /// ordered, the discard itself is identity, and the codec round-trips.
    #[test]
    fn discard_statements_preserve_the_dropped_value() {
        let parameters = [("x".into(), BodyType::Float(FloatType::F64))];
        let discarded = project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([["discard", ["binary", "+", ["name", "x"], ["float", "F64", "1"]]]]),
            json!(["name", "x"]), &BTreeMap::new()).unwrap();
        match discarded.statements.as_slice() {
            [Statement::Discard { value }, Statement::Return { .. }] => {
                assert!(matches!(value,
                    Expression::FloatArithmetic { operator: FloatOperator::Add, .. }));
            }
            other => panic!("expected a discard statement: {other:?}"),
        }
        // The discard is observable structure: removing it changes identity,
        // and an untyped discarded literal has no format to infer.
        let plain = project_with(&parameters, BodyType::Float(FloatType::F64), json!([]),
            json!(["name", "x"]), &BTreeMap::new()).unwrap();
        assert_ne!(discarded.body_hash().unwrap(), plain.body_hash().unwrap());
        assert!(project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([["discard", ["float", "", "1"]]]), json!(["name", "x"]), &BTreeMap::new()).is_err());
        // A discarded exact direct call keeps the call node under the
        // authorized catalog.
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let calls = BTreeMap::from([(
            (implementation.clone(), contract.clone()),
            FloatCallSignature {
                parameters: vec![BodyType::Float(FloatType::F64)],
                result: BodyType::Float(FloatType::F64),
            },
        )]);
        let call_discarded = project_with(&parameters, BodyType::Float(FloatType::F64),
            json!([["discard", ["direct_call", implementation.as_str(), &contract,
                [["name", "x"]], {"line": 2, "column": 3}]]]),
            json!(["float", "", "0"]), &calls).unwrap();
        match call_discarded.statements.as_slice() {
            [Statement::Discard { value }, Statement::Return { .. }] =>
                assert!(matches!(value,
                Expression::FloatDirectCall { .. })),
            other => panic!("expected a discarded call: {other:?}"),
        }
        // The statement round-trips through the strict codec.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: discarded }).unwrap();
        assert_eq!(ast["body"]["statements"][0],
            json!({"kind": "discard", "value": {"kind": "float_arithmetic",
                "left": {"id": 0, "kind": "binding"}, "operator": "add",
                "right": {"bits": {"u64": 4607182418800017408u64}, "kind": "float_literal", "ty": "f64"}}}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["site"] = json!({"line": 1, "column": 1});
        assert!(encode_body(&bad).is_err());
    }

    /// Typed integer literals and word operations in float bodies
    /// reuse the canonical scalar nodes; mixed and untyped forms fail closed.
    #[test]
    fn integer_literals_and_word_arithmetic_reuse_the_scalar_nodes() {
        let words = [("s".into(), BodyType::Scalar(ScalarType::U64))];
        let addition = project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["binary", "+", ["name", "s"], ["integer", "U64", "1"]]), &BTreeMap::new()).unwrap();
        match addition.statements.as_slice() {
            [Statement::Return { value: Expression::CheckedArithmetic { operator, left, right } }] => {
                assert_eq!(*operator, CheckedArithmetic::Add);
                assert_eq!(**left, Expression::Binding { id: 0 });
                assert_eq!(**right, Expression::Integer { ty: ScalarType::U64, value: "1".into() });
            }
            other => panic!("expected a word addition return: {other:?}"),
        }
        let equality = project_with(&words, BodyType::boolean(), json!([]),
            json!(["binary", "==", ["name", "s"], ["integer", "U64", "2"]]), &BTreeMap::new()).unwrap();
        match equality.statements.as_slice() {
            [Statement::Return { value: Expression::Compare { operator, .. } }] => {
                assert_eq!(*operator, Comparison::Equal);
            }
            other => panic!("expected a word equality return: {other:?}"),
        }
        assert_ne!(addition.body_hash().unwrap(), equality.body_hash().unwrap());
        // Signed and unsigned words preserve exact boundary values.
        for (kind, ty, digits) in [
            ("I8", ScalarType::I8, "-128"), ("U64", ScalarType::U64, "18446744073709551615"),
        ] {
            let literal = project_with(&[], BodyType::Scalar(ty), json!([]),
                json!(["integer", kind, digits]), &BTreeMap::new()).unwrap();
            match literal.statements.as_slice() {
                [Statement::Return { value: Expression::Integer { ty: node_ty, value } }] => {
                    assert_eq!(*node_ty, ty);
                    assert_eq!(value, digits);
                }
                other => panic!("expected an integer literal return: {other:?}"),
            }
        }
        // Out-of-range and noncanonical literals fail closed.
        assert!(project_with(&[], BodyType::Scalar(ScalarType::U8), json!([]),
            json!(["integer", "U8", "256"]), &BTreeMap::new()).is_err());
        assert!(project_with(&[], BodyType::Scalar(ScalarType::U8), json!([]),
            json!(["integer", "U8", "01"]), &BTreeMap::new()).is_err());
        let contextual = project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["binary", "+", ["name", "s"], ["integer", "", "1"]]), &BTreeMap::new()).unwrap();
        assert_eq!(contextual, addition);
        let subtraction = project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["binary", "-", ["name", "s"], ["integer", "U64", "1"]]), &BTreeMap::new()).unwrap();
        assert!(matches!(subtraction.statements.as_slice(), [Statement::Return {
            value: Expression::CheckedArithmetic { operator: CheckedArithmetic::Subtract, left, right },
        }] if **left == (Expression::Binding { id: 0 })
            && **right == (Expression::Integer { ty: ScalarType::U64, value: "1".into() })));
        assert_ne!(addition.body_hash().unwrap(), subtraction.body_hash().unwrap());
        // The proof fragment has no checked signed subtraction or word
        // multiplication/division. Preserve each refusal.
        for (kind, ty, op) in [
            ("I64", ScalarType::I64, "-"), ("U64", ScalarType::U64, "*"), ("U64", ScalarType::U64, "/"),
        ] {
            assert!(project_with(&[], BodyType::Scalar(ty), json!([]),
                json!(["binary", op, ["integer", kind, "1"], ["integer", kind, "1"]]), &BTreeMap::new()).is_err());
        }
        let wide = [("w".into(), BodyType::U128)];
        assert!(project_with(&wide, BodyType::U128, json!([]),
            json!(["binary", "+", ["integer", "U128", "1"], ["integer", "U128", "1"]]), &BTreeMap::new()).is_err());
        let float = [("x".into(), BodyType::Float(FloatType::F64))];
        assert!(project_with(&float, BodyType::Float(FloatType::F64), json!([]),
            json!(["binary", "+", ["name", "x"], ["integer", "I64", "1"]]), &BTreeMap::new()).is_err());
        // The word addition round-trips through the strict codec.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: addition }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"], json!({
            "kind": "checked_arithmetic", "left": {"id": 0, "kind": "binding"},
            "operator": "add", "right": {"kind": "integer", "ty": "u64", "value": "1"}}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
    }

    #[test]
    fn word_comparisons_preserve_signedness_operator_and_order() {
        let compare = |op: &str, lhs: Value, rhs: Value| {
            project_with(&[], BodyType::boolean(), json!([]),
                json!(["binary", op, lhs, rhs]), &BTreeMap::new())
        };
        let low = json!(["integer", "I64", i64::MIN.to_string()]);
        let high = json!(["integer", "I64", i64::MAX.to_string()]);
        for (symbol, expected) in [
            ("==", Comparison::Equal), ("!=", Comparison::NotEqual),
            ("<", Comparison::Less), ("<=", Comparison::LessOrEqual),
            (">", Comparison::Greater), (">=", Comparison::GreaterOrEqual),
        ] {
            let body = compare(symbol, low.clone(), high.clone()).unwrap();
            assert!(matches!(body.statements.as_slice(), [Statement::Return {
                value: Expression::Compare { operator, left, right },
            }] if *operator == expected
                && **left == (Expression::I64 { value: i64::MIN })
                && **right == (Expression::I64 { value: i64::MAX })));
            let reversed = compare(symbol, high.clone(), low.clone()).unwrap();
            assert_ne!(body.body_hash().unwrap(), reversed.body_hash().unwrap());
            let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
            assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        }
        for invalid in ["01", "+1", "-0", "9223372036854775808", "-9223372036854775809"] {
            assert!(compare("<", low.clone(), json!(["integer", "I64", invalid])).is_err());
        }
        for rhs in [json!(["integer", "U64", "1"]), json!(["integer", "I32", "1"]),
                    json!(["integer", "", "1"]), json!(["float", "F64", "1"])] {
            assert!(compare("<", low.clone(), rhs).is_err());
        }
        let wide = json!(["integer", "U128", "1"]);
        assert!(compare("<", wide.clone(), wide).is_err());
    }

    #[test]
    fn word_literal_needs_one_typed_unsigned_peer_and_a_canonical_value() {
        let word = BodyType::Scalar(ScalarType::U8);
        let x = json!(["name", "x"]);
        let bare = |digits: &str| json!(["integer", "", digits]);
        let typed = |digits: &str| json!(["integer", "U8", digits]);
        let project = |op: &str, lhs: &Value, rhs: &Value| project_with(
            &[("x".into(), word.clone())],
            if op == "<" { BodyType::boolean() } else { word.clone() },
            json!([]), json!(["binary", op, lhs, rhs]), &BTreeMap::new(),
        );
        for op in ["<", "-", "+"] {
            let before = project(op, &bare("255"), &x).unwrap();
            let after = project(op, &x, &bare("255")).unwrap();
            assert_eq!(before, project(op, &typed("255"), &x).unwrap());
            assert_eq!(after, project(op, &x, &typed("255")).unwrap());
            assert_ne!(before.body_hash().unwrap(), after.body_hash().unwrap());
            assert!(project(op, &bare("0"), &bare("1")).is_err());
            for invalid in ["256", "-1", "01", "0x1", "1 + 1", "x", ""] {
                assert!(project(op, &x, &bare(invalid)).is_err(), "{invalid:?}");
            }
            for bad in [json!(["integer", "", ["name", "x"]]), json!(["integer", "", 1]),
                        json!(["integer", "U16", "1"]), json!(["name", "unknown"])] {
                assert!(project(op, &bad, &x).is_err());
            }
        }
        assert!(project_with(&[], word, json!([]), bare("1"), &BTreeMap::new()).is_err());
    }

    #[test]
    fn word_complement_preserves_width_and_has_its_own_identity() {
        let project = |ty: BodyType| project_with(
            &[("x".into(), ty.clone())], ty, json!([]),
            json!(["not", ["name", "x"]]), &BTreeMap::new(),
        );
        let mut hashes = std::collections::BTreeSet::new();
        for word in [
            WordType::I8, WordType::I16, WordType::I32, WordType::I64,
            WordType::U8, WordType::U16, WordType::U32, WordType::U64, WordType::U128,
        ] {
            let ty = word.body_type();
            let body = project(ty.clone()).unwrap();
            let authored = ScalarBody::normalize(
                &[("renamed".into(), ty.clone())], ty,
                &[AuthoredStatement::Return(AuthoredExpression::BitwiseNot {
                    operand: Box::new(AuthoredExpression::Name("renamed".into())),
                })],
            ).unwrap();
            assert_eq!(body, authored);
            assert!(hashes.insert(body.body_hash().unwrap()));
            let envelope = serde_json::to_value(AstEnvelope {
                encoding_version: AST_ENCODING_VERSION, body,
            }).unwrap();
            assert_eq!(envelope["body"]["statements"][0]["value"], json!({
                "kind": "bitwise_not", "operand": {"kind": "binding", "id": 0}
            }));
            assert_eq!(decode_body(&encode_body(&envelope).unwrap()).unwrap(), envelope);
        }
        let u64_type = BodyType::Scalar(ScalarType::U64);
        let complement = project(u64_type.clone()).unwrap();
        // SHA-256 of the independently encoded v1 envelope with one u64
        // parameter, u64 result and return(bitwise_not(binding(0))).
        assert_eq!(complement.body_hash().unwrap(),
            "c535b24bd05b416d4df2797038072523236de4f52314c72a2465cf4759ef0048");
        let xor = project_with(
            &[("x".into(), u64_type.clone())], u64_type, json!([]),
            json!(["binary", "^", ["name", "x"], ["integer", "U64", u64::MAX.to_string()]]),
            &BTreeMap::new(),
        ).unwrap();
        assert_ne!(complement.body_hash().unwrap(), xor.body_hash().unwrap());
        assert!(matches!(project(BodyType::boolean()).unwrap().statements.as_slice(),
            [Statement::Return { value: Expression::LogicalNot { .. } }]));
        for ty in [BodyType::boolean(), BodyType::Float(FloatType::F32), BodyType::Scalar(ScalarType::Usize)] {
            let mut forged = complement.clone();
            forged.parameters[0] = ty.clone();
            forged.result = ty;
            assert!(forged.body_hash().is_err());
        }
    }

    /// Literal and dynamic word shifts and the bitwise word operations: the
    /// operator, operand order and counts are identity; the server-fragment
    /// width and signedness rules hold and U128 joins as the word-only type.
    #[test]
    fn word_bit_operations_follow_the_server_fragment_rules() {
        let words = [("s".into(), BodyType::Scalar(ScalarType::U64))];
        let left = project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["word_shift", true, ["name", "s"], 3]), &BTreeMap::new()).unwrap();
        let right = project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["word_shift", false, ["name", "s"], 3]), &BTreeMap::new()).unwrap();
        match left.statements.as_slice() {
            [Statement::Return { value: Expression::WordShift { left_shift, operand, count } }] => {
                assert!(*left_shift);
                assert_eq!(**operand, Expression::Binding { id: 0 });
                assert_eq!(*count, 3);
            }
            other => panic!("expected a word shift return: {other:?}"),
        }
        // Direction, operand order and count are identity.
        assert_ne!(left.body_hash().unwrap(), right.body_hash().unwrap());
        let swapped = project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["word_shift", true, ["integer", "U64", "7"], 3]), &BTreeMap::new()).unwrap();
        assert_ne!(left.body_hash().unwrap(), swapped.body_hash().unwrap());
        let wider_count = project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["word_shift", true, ["name", "s"], 4]), &BTreeMap::new()).unwrap();
        assert_ne!(left.body_hash().unwrap(), wider_count.body_hash().unwrap());
        // The literal count must stay below the operand width.
        assert!(project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["word_shift", true, ["name", "s"], 64]), &BTreeMap::new()).is_err());
        // A dynamic shift takes an unsigned word count; signed counts fail.
        let mut parameters = words.to_vec();
        parameters.push(("n".into(), BodyType::Scalar(ScalarType::U32)));
        let dynamic = project_with(&parameters, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["dynamic_word_shift", true, ["name", "s"], ["name", "n"]]), &BTreeMap::new()).unwrap();
        match dynamic.statements.as_slice() {
            [Statement::Return { value: Expression::DynamicWordShift { left_shift, operand, count } }] => {
                assert!(*left_shift);
                assert_eq!(**operand, Expression::Binding { id: 0 });
                assert_eq!(**count, Expression::Binding { id: 1 });
            }
            other => panic!("expected a dynamic shift return: {other:?}"),
        }
        let mut signed_parameters = words.to_vec();
        signed_parameters.push(("i".into(), BodyType::Scalar(ScalarType::I32)));
        assert!(project_with(&signed_parameters, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["dynamic_word_shift", true, ["name", "s"], ["name", "i"]]), &BTreeMap::new()).is_err());
        // Bitwise operations over matching words, including the word-only
        // U128; mixed words and floats fail closed.
        let bitwise = project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["binary", "&", ["name", "s"], ["integer", "U64", "255"]]), &BTreeMap::new()).unwrap();
        match bitwise.statements.as_slice() {
            [Statement::Return { value: Expression::BitwiseAnd { left, right } }] => {
                assert_eq!(**left, Expression::Binding { id: 0 });
                assert_eq!(**right, Expression::Integer { ty: ScalarType::U64, value: "255".into() });
            }
            other => panic!("expected a bitwise return: {other:?}"),
        }
        let hashes: std::collections::BTreeSet<_> = ["&", "|", "^"].iter()
            .map(|operator| project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
                json!(["binary", operator, ["name", "s"], ["integer", "U64", "255"]]), &BTreeMap::new())
                .unwrap().body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
        let wide = [("w".into(), BodyType::U128)];
        assert!(project_with(&wide, BodyType::U128, json!([]),
            json!(["binary", "^", ["integer", "U128", "1"], ["integer", "U128", "3"]]), &BTreeMap::new()).is_ok());
        let mut mixed = words.to_vec();
        mixed.push(("t".into(), BodyType::Scalar(ScalarType::U32)));
        assert!(project_with(&mixed, BodyType::Scalar(ScalarType::U64), json!([]),
            json!(["binary", "&", ["name", "s"], ["name", "t"]]), &BTreeMap::new()).is_err());
        let float = [("x".into(), BodyType::Float(FloatType::F64))];
        assert!(project_with(&float, BodyType::Float(FloatType::F64), json!([]),
            json!(["binary", "&", ["name", "x"], ["float", "F64", "1"]]), &BTreeMap::new()).is_err());
        // The shift and bitwise nodes round-trip through the strict codec.
        for body in [left, dynamic, bitwise] {
            let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
            assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        }
        let ast = serde_json::to_value(AstEnvelope {
            encoding_version: 1,
            body: project_with(&words, BodyType::Scalar(ScalarType::U64), json!([]),
                json!(["word_shift", false, ["name", "s"], 3]), &BTreeMap::new()).unwrap(),
        }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"], json!({
            "kind": "word_shift", "count": 3, "left_shift": false,
            "operand": {"id": 0, "kind": "binding"}}));
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["count"] = json!(64);
        assert!(encode_body(&bad).is_err());
    }

    /// Byte-exact BodyHash vectors for the new nodes, cross-checked with an
    /// independent Python canonical-JSON SHA-256 script.
    #[test]
    fn call_word_hash_vectors_match_independent_sha256() {
        let project_ir = |parameters: &[(String, BodyType)], result: BodyType, ir_value: Value| {
            project_float_ir_with_calls(parameters, result, &ir_value, &BTreeMap::new())
        };
        // The canonical bytes were reconstructed and hashed independently of
        // Rust with the following Python script (canonical JSON with sorted
        // keys over the exact serde structure, domain-separated BodyHash):
        //
        //   import hashlib, json
        //   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
        //   def bh(e): return hashlib.sha256(
        //       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        //   bind = lambda i: {"id": i, "kind": "binding"}
        //   lit = lambda w: {"kind": "integer", "ty": "u64", "value": str(w)}
        //   e = {"body": {"parameters": ["f64"], "result": "u64", "statements": [
        //       {"id": 1, "initializer": {"kind": "float_to_bits", "operand": bind(0),
        //           "ty": "f64"}, "kind": "let", "ty": "u64"},
        //       {"id": 2, "initializer": {"kind": "bitwise_and", "left": bind(1),
        //           "right": lit(9218868437227405312)}, "kind": "let", "ty": "u64"},
        //       {"id": 3, "initializer": {"kind": "word_shift", "count": 3,
        //           "left_shift": False, "operand": bind(2)}, "kind": "let", "ty": "u64"},
        //       {"kind": "discard", "value": bind(0)},
        //       {"kind": "return", "value": {"kind": "checked_arithmetic",
        //           "left": bind(3), "operator": "add", "right": lit(1)}}]},
        //       "encoding_version": 1}
        //   assert bh(e) == "42a230ad05d3691bb5c646fbafcabe7eace5cc6ca754aa6e9b25bbe24720cb95"
        let vector_a = project_ir(
            &[("x".into(), BodyType::Float(FloatType::F64))],
            BodyType::Scalar(ScalarType::U64),
            json!([
                [["let", "s", "U64", ["bitcast", "F64", "U64", ["name", "x"]]],
                 ["let", "h", "U64", ["binary", "&", ["name", "s"],
                     ["integer", "U64", "9218868437227405312"]]],
                 ["let", "shifted", "U64", ["word_shift", false, ["name", "h"], 3]],
                 ["discard", ["name", "x"]]],
                ["binary", "+", ["name", "shifted"], ["integer", "U64", "1"]],
            ]),
        ).unwrap();
        assert_eq!(vector_a.body_hash().unwrap(), "42a230ad05d3691bb5c646fbafcabe7eace5cc6ca754aa6e9b25bbe24720cb95");

        //   e = {"body": {"parameters": ["f64", "i64"], "result": "f80", "statements": [
        //       {"id": 2, "initializer": {"kind": "primitive_call",
        //           "operand": bind(0),
        //           "reference": "sha256:" + "33" * 32, "result": "f64"},
        //           "kind": "let", "ty": "f64"},
        //       {"id": 3, "initializer": {"kind": "f80_from_integer", "operand": bind(1),
        //           "ty": "i64"}, "kind": "let", "ty": "f80"},
        //       {"kind": "return", "value": bind(3)}]}, "encoding_version": 1}
        //   assert bh(e) == "7a7fcf9e9efddb359cb55464effe41a6a6c3a8727d9d4d03be5bb60b3ad93f8f"
        // The vector carried no operand field before the operand decision of
        // 2026-12-12 and hashed to
        // 12e3bc14b28899507c61ff764f1cd96d8f97a709a7bf09db660652a293c82625;
        // the experimental node gained its operand, the square-root model
        // names its parameter and the operand rides the wire.
        let vector_b = project_ir(
            &[("x".into(), BodyType::Float(FloatType::F64)),
              ("n".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Float(FloatType::F80),
            json!([
                [["let", "root", "F64", ["primitive",
                    {"outcome": {"kind": "floating_square_root", "parameter": "x"},
                     "primitive_reference": format!("sha256:{}", "33".repeat(32))},
                    {"line": 2, "column": 3}]],
                 ["let", "widened", "F80",
                     ["call", "libm::from_i64_f80", [["name", "n"]], {"line": 3, "column": 5}]]],
                ["name", "widened"],
            ]),
        ).unwrap();
        assert_eq!(vector_b.body_hash().unwrap(), "7a7fcf9e9efddb359cb55464effe41a6a6c3a8727d9d4d03be5bb60b3ad93f8f");}
}

#[cfg(test)]
mod float_conversion_tests {
    use super::*;
    use serde_json::json;

    /// A float body over the checked proof-IR fragment with the conversion
    /// and bit-reinterpretation forms of this increment.
    fn project_body(parameters: &[(String, BodyType)], result: BodyType, ir: Value)
        -> Result<ScalarBody>
    {
        let mut types = BTreeMap::new();
        for (name, ty) in parameters {
            types.insert(name.clone(), ty.clone());
        }
        let Some([statements, tail]) = ir.as_array().map(Vec::as_slice) else {
            return Err(invalid("expected float proof IR body shape"));
        };
        let mut authored = float_statements(
            statements.as_array().ok_or_else(|| invalid("expected statements"))?,
            &mut types,
            result.clone(),
            &BTreeMap::new(),
        )?;
        authored.extend(float_tail(tail, &types, result.clone(), &BTreeMap::new())?);
        ScalarBody::normalize(parameters, result, &authored)
    }

    fn ir(statements: Value, tail: Value) -> Value {
        json!([statements, tail])
    }

    #[test]
    fn float_cast_preserves_source_target_and_operand_order() {
        let parameters = [("x".into(), BodyType::Float(FloatType::F64))];
        let cast = |target: &str, tail_value: Value| project_body(
            &parameters,
            BodyType::Float(FloatType::F32),
            ir(json!([]), json!(["observe", {"operation": "as", "line": 7, "column": 3},
                ["float_cast", target, tail_value]])),
        );
        let from_parameter = cast("F32", json!(["name", "x"])).unwrap();
        // A cast operand must already be typed: an unsuffixed literal has no
        // source format and fails closed.
        let from_literal = cast("F32", json!(["float", "F64", "1.5"])).unwrap();
        // Operand order and target are identity; the diagnostic observe
        // coordinates around the cast are not.
        assert_ne!(from_parameter.body_hash().unwrap(), from_literal.body_hash().unwrap());
        let moved = project_body(
            &parameters,
            BodyType::Float(FloatType::F32),
            ir(json!([]), json!(["observe", {"operation": "as", "line": 99, "column": 88},
                ["float_cast", "F32", ["name", "x"]]])),
        ).unwrap();
        assert_eq!(from_parameter.body_hash().unwrap(), moved.body_hash().unwrap());
        // A different target format is a different identity at the same
        // body shape.
        let f32_target = project_body(
            &parameters,
            BodyType::Float(FloatType::F32),
            ir(json!([]), json!(["binary", "+", ["float_cast", "F32", ["name", "x"]],
                ["float", "F32", "0"]])),
        ).unwrap();
        let f16_target = project_body(
            &[("x".into(), BodyType::Float(FloatType::F16))],
            BodyType::Float(FloatType::F32),
            ir(json!([]), json!(["binary", "+", ["float_cast", "F32", ["name", "x"]],
                ["float", "F32", "0"]])),
        ).unwrap();
        assert_ne!(f32_target.body_hash().unwrap(), f16_target.body_hash().unwrap());
        // The cast flows through a binding under a matching annotation; a
        // rename of that binding keeps the identity (the let statement
        // itself is a real node, so binding and inlining are distinct).
        let bound = project_body(
            &parameters,
            BodyType::Float(FloatType::F32),
            ir(
                json!([["let", "y", "F32", ["float_cast", "F32", ["name", "x"]]]]),
                json!(["binary", "+", ["name", "y"], ["float", "F32", "0"]])),
        ).unwrap();
        let renamed = project_body(
            &parameters,
            BodyType::Float(FloatType::F32),
            ir(
                json!([["let", "z", "F32", ["float_cast", "F32", ["name", "x"]]]]),
                json!(["binary", "+", ["name", "z"], ["float", "F32", "0"]])),
        ).unwrap();
        assert_eq!(bound.body_hash().unwrap(), renamed.body_hash().unwrap());
        match bound.statements.as_slice() {
            [Statement::Let { initializer: Expression::FloatCast { source, target, .. }, .. },
             Statement::Return { value: Expression::FloatArithmetic { left, .. } }] => {
                assert_eq!((*source, *target), (FloatType::F64, FloatType::F32));
                assert_eq!(**left, Expression::Binding { id: 1 });
            }
            other => panic!("unexpected cast body: {other:?}"),
        }
        // A cast to the source format and a non-float operand fail closed.
        assert!(cast("F64", json!(["name", "x"])).is_err());
        let words = [("w".into(), BodyType::U128)];
        assert!(project_body(
            &words,
            BodyType::Float(FloatType::F32),
            ir(json!([]), json!(["float_cast", "F32", ["name", "w"]])),
        ).is_err());
        // An unknown target format fails closed.
        assert!(cast("F48", json!(["name", "x"])).is_err());
        // The cast node round-trips through the strict codec.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: from_parameter }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "float_cast", "operand": {"id": 0, "kind": "binding"},
                "source": "f64", "target": "f32"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["source"] = json!("f32");
        assert!(encode_body(&bad).is_err(), "same-format casts fail closed");
    }

    #[test]
    fn bit_reinterpretation_is_typed_and_pattern_exact() {
        // to_bits/from_bits keep the exact word types of the formats; F80 has
        // no single word and fails closed.
        let parameters = [("x".into(), BodyType::Float(FloatType::F64))];
        let bits = project_body(
            &parameters,
            BodyType::Scalar(ScalarType::U64),
            ir(json!([]), json!(["bitcast", "F64", "U64", ["name", "x"]])),
        ).unwrap();
        match bits.statements.as_slice() {
            [Statement::Return { value: Expression::FloatToBits { ty, operand } }] => {
                assert_eq!(*ty, FloatType::F64);
                assert_eq!(**operand, Expression::Binding { id: 0 });
            }
            other => panic!("expected a to_bits return: {other:?}"),
        }
        let round_trip = project_body(
            &parameters,
            BodyType::Float(FloatType::F64),
            ir(json!([]), json!(["bitcast", "U64", "F64",
                ["bitcast", "F64", "U64", ["name", "x"]]])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: round_trip }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "float_from_bits", "operand": {"kind": "float_to_bits",
                "operand": {"id": 0, "kind": "binding"}, "ty": "f64"}, "ty": "f64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // The FP8 formats reinterpret through U8 words.
        let small = [("b".into(), BodyType::Float(FloatType::F8E4M3FN))];
        assert!(project_body(
            &small,
            BodyType::Scalar(ScalarType::U8),
            ir(json!([]), json!(["bitcast", "F8E4M3FN", "U8", ["name", "b"]])),
        ).is_ok());
        // The bitcast word must match the format exactly.
        assert!(project_body(
            &small,
            BodyType::Scalar(ScalarType::U16),
            ir(json!([]), json!(["bitcast", "F8E4M3FN", "U16", ["name", "b"]])),
        ).is_err());
        // F80 uses the word operations instead of a single word.
        let f80 = [("z".into(), BodyType::Float(FloatType::F80))];
        for ir_value in [
            json!(["bitcast", "F80", "U64", ["name", "z"]]),
            json!(["bitcast", "U128", "F80", ["name", "z"]]),
        ] {
            assert!(project_body(&f80, BodyType::Scalar(ScalarType::U64), ir(json!([]), ir_value)).is_err());
        }
        // The two canonical F80 words are separate typed nodes.
        let se = project_body(
            &f80,
            BodyType::Scalar(ScalarType::U16),
            ir(json!([]), json!(["f80_words", "f80::sign_exponent", [["name", "z"]]])),
        ).unwrap();
        let sig = project_body(
            &f80,
            BodyType::Scalar(ScalarType::U64),
            ir(json!([]), json!(["f80_words", "f80::significand", [["name", "z"]]])),
        ).unwrap();
        let rebuilt = project_body(
            &f80,
            BodyType::Float(FloatType::F80),
            ir(json!([]), json!(["f80_words", "f80::from_words",
                [["f80_words", "f80::sign_exponent", [["name", "z"]]],
                 ["f80_words", "f80::significand", [["name", "z"]]]]])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: rebuilt }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "f80_from_words",
                "sign_exponent": {"kind": "f80_sign_exponent", "operand": {"id": 0, "kind": "binding"}},
                "significand": {"kind": "f80_significand", "operand": {"id": 0, "kind": "binding"}}}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Swapping the word order is not admitted: the words are typed.
        assert!(project_body(
            &f80,
            BodyType::Float(FloatType::F80),
            ir(json!([]), json!(["f80_words", "f80::from_words",
                [["f80_words", "f80::significand", [["name", "z"]]],
                 ["f80_words", "f80::sign_exponent", [["name", "z"]]]]])),
        ).is_err());
        assert!(project_body(
            &f80,
            BodyType::Float(FloatType::F80),
            ir(json!([]), json!(["f80_words", "f80::from_words", [["name", "z"]]])),
        ).is_err(), "wrong arity fails closed");
        assert!(project_body(
            &f80,
            BodyType::Float(FloatType::F80),
            ir(json!([]), json!(["f80_words", "f80::words", [["name", "z"]]])),
        ).is_err(), "unknown word operations fail closed");
        // sign_exponent on a non-F80 operand fails closed.
        assert!(project_body(
            &parameters,
            BodyType::Scalar(ScalarType::U16),
            ir(json!([]), json!(["f80_words", "f80::sign_exponent", [["name", "x"]]])),
        ).is_err());
        // Bit identities are distinct per node kind and direction.
        let hashes: std::collections::BTreeSet<_> = [&bits, &se, &sig]
            .iter().map(|body| body.body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
    }

    #[test]
    fn word_casts_follow_width_and_signedness_rules() {
        let wide = [("w".into(), BodyType::U128)];
        // Word-only U128 narrows into every fixed-width word.
        let narrowed = project_body(
            &wide,
            BodyType::Scalar(ScalarType::U64),
            ir(json!([]), json!(["word_cast", "U64", ["name", "w"]])),
        ).unwrap();
        match narrowed.statements.as_slice() {
            [Statement::Return { value: Expression::WordCast { source, target, operand } }] => {
                assert_eq!((*source, *target), (WordType::U128, WordType::U64));
                assert_eq!(**operand, Expression::Binding { id: 0 });
            }
            other => panic!("expected a word cast return: {other:?}"),
        }
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: narrowed }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "word_cast", "operand": {"id": 0, "kind": "binding"},
                "source": "u128", "target": "u64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Signed widening from U128 is rejected (word-only, unsigned).
        assert!(project_body(
            &wide,
            BodyType::Scalar(ScalarType::I64),
            ir(json!([]), json!(["word_cast", "I64", ["name", "w"]])),
        ).is_err());
        // Equal-width casts keep their bits regardless of signedness.
        let signed = [("s".into(), BodyType::Scalar(ScalarType::I32))];
        assert!(project_body(
            &signed,
            BodyType::Scalar(ScalarType::U32),
            ir(json!([]), json!(["word_cast", "U32", ["name", "s"]])),
        ).is_ok());
        // Width changes with matching signedness extend; mismatched
        // signedness fails closed.
        let unsigned = [("u".into(), BodyType::Scalar(ScalarType::U32))];
        for (parameters, result, target, admitted) in [
            (signed.clone(), BodyType::Scalar(ScalarType::I64), "I64", true),
            (signed.clone(), BodyType::Scalar(ScalarType::U64), "U64", false),
            (unsigned.clone(), BodyType::Scalar(ScalarType::U64), "U64", true),
            (unsigned.clone(), BodyType::Scalar(ScalarType::I64), "I64", false),
        ] {
            let projected = project_body(
                &parameters,
                result,
                ir(json!([]), json!(["word_cast", target, ["name", "s"]])),
            );
            // The unsigned fixture binds a different parameter name, so its
            // projection fails on the unresolved name before the cast rule.
            let expected = if parameters[0].1 == BodyType::Scalar(ScalarType::I32) {
                admitted
            } else {
                false
            };
            assert_eq!(projected.is_ok(), expected, "{target} over {:?}", parameters[0].1);
        }
        let unsigned_projection = project_body(
            &unsigned,
            BodyType::Scalar(ScalarType::U64),
            ir(json!([]), json!(["word_cast", "U64", ["name", "u"]])),
        ).unwrap();
        // Widening casts of equal width and direction stay distinct
        // identities when the source signedness differs.
        let signed_projection = project_body(
            &signed,
            BodyType::Scalar(ScalarType::I64),
            ir(json!([]), json!(["word_cast", "I64", ["name", "s"]])),
        ).unwrap();
        assert_ne!(unsigned_projection.body_hash().unwrap(), signed_projection.body_hash().unwrap());
        assert!(project_body(
            &unsigned,
            BodyType::Scalar(ScalarType::I64),
            ir(json!([]), json!(["word_cast", "I64", ["name", "u"]])),
        ).is_err(), "U32 into I64 changes width and signedness");
        // A float operand is not a word.
        let float = [("x".into(), BodyType::Float(FloatType::F64))];
        assert!(project_body(
            &float,
            BodyType::Scalar(ScalarType::U64),
            ir(json!([]), json!(["word_cast", "U64", ["name", "x"]])),
        ).is_err());
        // Word-cast identity distinguishes source, target and operand.
        let base = project_body(
            &wide,
            BodyType::Scalar(ScalarType::U32),
            ir(json!([]), json!(["word_cast", "U32", ["name", "w"]])),
        ).unwrap();
        let other = project_body(
            &wide,
            BodyType::Scalar(ScalarType::U16),
            ir(json!([]), json!(["word_cast", "U16", ["name", "w"]])),
        ).unwrap();
        assert_ne!(base.body_hash().unwrap(), other.body_hash().unwrap());
    }

    #[test]
    fn u128_is_word_only_and_literals_are_canonical() {
        let wide = [("w".into(), BodyType::U128)];
        let maximum = "340282366920938463463374607431768211455";
        let literal = project_body(
            &wide,
            BodyType::U128,
            ir(json!([["let", "c", "U128", ["integer", "U128", maximum]]]), json!(["name", "c"])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: literal }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["initializer"],
            json!({"kind": "u128", "value": maximum}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Noncanonical decimal spellings and out-of-range values fail closed.
        for value in ["01", "1_0", "+1", "-1",
            "340282366920938463463374607431768211456"] {
            assert!(project_body(
                &wide,
                BodyType::U128,
                ir(json!([["let", "c", "U128", ["integer", "U128", value]]]), json!(["name", "c"])),
            ).is_err(), "{value}");
        }
        // Arithmetic and comparisons over U128 fail closed with a clear
        // diagnostic; the word-only type is not an arithmetic type.
        for tail in [
            json!(["binary", "+", ["integer", "U128", "1"], ["integer", "U128", "1"]]),
            json!(["binary", "==", ["name", "w"], ["integer", "U128", "1"]]),
            json!(["binary", "<", ["integer", "U128", "1"], ["integer", "U128", "2"]]),
        ] {
            assert!(project_body(&wide, BodyType::boolean(), ir(json!([]), tail)).is_err());
        }
        // Integer conversions and scalar arithmetic reject the word-only type.
        assert!(project_body(
            &wide,
            BodyType::Scalar(ScalarType::U8),
            ir(json!([]), json!(["integer_conversion", "u8", "proof", 1, 1, ["name", "w"]])),
        ).is_err());
        // Float operations are not admitted over U128 either.
        assert!(project_body(
            &wide,
            BodyType::U128,
            ir(json!([]), json!(["negate", ["name", "w"]])),
        ).is_err());
        // A U128 parameter surface is admitted and hash-stable.
        let explicit = project_body(
            &[("w".into(), BodyType::U128)],
            BodyType::Scalar(ScalarType::U8),
            ir(json!([]), json!(["word_cast", "U8", ["name", "w"]])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: explicit }).unwrap();
        assert_eq!(ast["body"]["parameters"], json!(["u128"]));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // A scalar U128 wire spelling is rejected: the wire name is exact.
        let mut bad = ast;
        bad["body"]["parameters"] = json!(["U128"]);
        assert!(encode_body(&bad).is_err());
    }

    #[test]
    fn f80_integer_modes_are_identity_distinct_with_option_result() {
        // The F80-to-integer conversion node has no proof-IR form yet (the
        // libm conversion calls are a later increment), so the typed nodes
        // are constructed through the authored interface directly.
        let authored = |payload: ScalarType, mode: F80ConversionMode| {
            let result = match mode {
                F80ConversionMode::Proof => BodyType::Scalar(payload),
                F80ConversionMode::Checked => {
                    BodyType::Option(Box::new(BodyType::Scalar(payload)))
                }
            };
            ScalarBody::normalize(
                &[("x".into(), BodyType::Float(FloatType::F80))],
                result,
                &[AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                    ty: payload,
                    mode,
                    operand: Box::new(AuthoredExpression::Name("x".into())),
                })],
            )
        };
        // Proof mode yields the plain integer and checked mode the option:
        // they are distinct identities with distinct result types.
        let proof = authored(ScalarType::U64, F80ConversionMode::Proof).unwrap();
        let checked = authored(ScalarType::U64, F80ConversionMode::Checked).unwrap();
        let checked_i32 = authored(ScalarType::I32, F80ConversionMode::Checked).unwrap();
        let hashes: std::collections::BTreeSet<_> = [&proof, &checked, &checked_i32]
            .iter().map(|body| body.body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
        // The checked result is the minimal option form: tag plus payload.
        match checked.statements.as_slice() {
            [Statement::Return { value: Expression::F80ToInteger { ty, mode, operand } }] => {
                assert_eq!(*ty, ScalarType::U64);
                assert_eq!(*mode, F80ConversionMode::Checked);
                assert_eq!(**operand, Expression::Binding { id: 0 });
            }
            other => panic!("expected a checked conversion return: {other:?}"),
        }
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: checked }).unwrap();
        assert_eq!(ast["body"]["result"], json!("Option<U64>"));
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "f80_to_integer", "mode": "checked",
                "operand": {"id": 0, "kind": "binding"}, "ty": "u64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Option surfaces are admitted as parameters and results (owner
        // decision, 2026-12-11): the dedicated integer forms keep their
        // nodes and identity, and the wire alternate spellings stay
        // rejected.
        let parameters = [("o".into(), BodyType::from_annotation("Option<U64>").unwrap())];
        let bound = ScalarBody::normalize(
            &parameters,
            BodyType::from_annotation("Option<U64>").unwrap(),
            &[AuthoredStatement::Return(AuthoredExpression::OptionNone { payload: ScalarType::U64 })],
        ).unwrap();
        let bound_ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: bound }).unwrap();
        assert_eq!(bound_ast["body"]["parameters"], json!(["Option<U64>"]));
        assert_eq!(decode_body(&encode_body(&bound_ast).unwrap()).unwrap(), bound_ast);
        let mut bad = ast;
        bad["body"]["result"] = json!("option<u64>");
        assert!(encode_body(&bad).is_err());
        // Word-only U128 and booleans are not integer targets.
        assert!(ScalarBody::normalize(
            &[("x".into(), BodyType::Float(FloatType::F80))],
            BodyType::U128,
            &[AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                ty: ScalarType::U64,
                mode: F80ConversionMode::Proof,
                operand: Box::new(AuthoredExpression::Name("x".into())),
            })],
        ).is_err());
        // Exact widening from integers is its own typed node.
        let widened = ScalarBody::normalize(
            &[("n".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Float(FloatType::F80),
            &[AuthoredStatement::Return(AuthoredExpression::F80FromInteger {
                ty: ScalarType::I64,
                operand: Box::new(AuthoredExpression::Name("n".into())),
            })],
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: widened }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "f80_from_integer", "operand": {"id": 0, "kind": "binding"}, "ty": "i64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // A return type that disagrees with the mode fails closed.
        assert!(ScalarBody::normalize(
            &[("x".into(), BodyType::Float(FloatType::F80))],
            BodyType::Option(Box::new(BodyType::Scalar(ScalarType::U64))),
            &[AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                ty: ScalarType::U64,
                mode: F80ConversionMode::Proof,
                operand: Box::new(AuthoredExpression::Name("x".into())),
            })],
        ).is_err());
    }

    #[test]
    fn option_forms_are_minimal_tag_payload_nodes() {
        let f80 = [("x".into(), BodyType::Float(FloatType::F80))];
        let option = BodyType::from_annotation("Option<U64>").unwrap();
        // The None form infers its payload from the body result; a float
        // result gives it no context and fails closed.
        let none = project_body(
            &f80,
            option.clone(),
            ir(json!([]), json!(["name", "None"])),
        ).unwrap();
        match none.statements.as_slice() {
            [Statement::Return { value: Expression::OptionNone { payload } }] => {
                assert_eq!(*payload, ScalarType::U64);
            }
            other => panic!("expected an option none return: {other:?}"),
        }
        assert!(project_body(
            &f80,
            BodyType::Float(FloatType::F80),
            ir(json!([]), json!(["name", "None"])),
        ).is_err());
        // The Some form carries the payload of its integer operand.
        let some = project_body(
            &[("n".into(), BodyType::Scalar(ScalarType::U32))],
            BodyType::from_annotation("Option<U32>").unwrap(),
            ir(json!([]), json!(["some_integer", ["name", "n"]])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: some }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "some_integer", "operand": {"id": 0, "kind": "binding"},
                "payload": "u32"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // A float or word-only operand has no integer payload.
        assert!(project_body(
            &f80,
            BodyType::from_annotation("Option<U64>").unwrap(),
            ir(json!([]), json!(["some_integer", ["name", "x"]])),
        ).is_err());
        assert!(project_body(
            &[("w".into(), BodyType::U128)],
            BodyType::from_annotation("Option<U64>").unwrap(),
            ir(json!([]), json!(["some_integer", ["name", "w"]])),
        ).is_err());
        // Option values bind under an option annotation and return, but no
        // arithmetic or comparison consumes the tag outside the contract.
        let bound = project_body(
            &f80,
            option.clone(),
            ir(json!([["let", "r", "Option<U64>", ["name", "None"]]]), json!(["name", "r"])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: bound }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["ty"], json!("Option<U64>"));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        assert!(project_body(
            &f80,
            BodyType::boolean(),
            ir(json!([]), json!(["binary", "==", ["name", "None"], ["name", "None"]])),
        ).is_err());
        // A guard can return None on the taken path of a checked conversion.
        // The conversion tail has no proof-IR form yet, so the desugared
        // statement body is constructed through the authored interface.
        let option = BodyType::from_annotation("Option<U64>").unwrap();
        let guarded = ScalarBody::normalize(
            &[("x".into(), BodyType::Float(FloatType::F80))],
            option,
            &[
                AuthoredStatement::If {
                    condition: AuthoredExpression::FloatCompare {
                        operator: Comparison::Less,
                        left: Box::new(AuthoredExpression::Name("x".into())),
                        right: Box::new(AuthoredExpression::FloatLiteral {
                            ty: FloatType::F80,
                            value: "0".into(),
                        }),
                    },
                    then_branch: vec![AuthoredStatement::Return(AuthoredExpression::OptionNone {
                        payload: ScalarType::U64,
                    })],
                    else_branch: Vec::new(),
                },
                AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                    ty: ScalarType::U64,
                    mode: F80ConversionMode::Checked,
                    operand: Box::new(AuthoredExpression::Name("x".into())),
                }),
            ],
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: guarded }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["then_branch"][0]["value"],
            json!({"kind": "option_none", "payload": "u64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
    }

    #[test]
    fn conversion_body_hash_vectors_match_independent_sha256() {
        // The canonical bytes were reconstructed and hashed independently of
        // Rust with the following Python script (canonical JSON with sorted
        // keys over the exact serde structure, domain-separated BodyHash):
        //
        //   import hashlib, json
        //   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
        //   def bh(e): return hashlib.sha256(
        //       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        //   bind = lambda i: {"id": i, "kind": "binding"}
        //   e = {"body": {"parameters": ["f64"], "result": "u16", "statements": [
        //       {"kind": "return", "value": {"kind": "float_to_bits",
        //           "operand": {"kind": "float_cast", "operand": bind(0),
        //               "source": "f64", "target": "f16"}, "ty": "f16"}}]},
        //       "encoding_version": 1}
        //   assert bh(e) == "20a5091f053c6c385ea444610a5d8014fbefe86606a9c61116ef4aa11faee552"
        let vector_a = project_body(
            &[("x".into(), BodyType::Float(FloatType::F64))],
            BodyType::Scalar(ScalarType::U16),
            ir(json!([]), json!(["bitcast", "F16", "U16",
                ["float_cast", "F16", ["name", "x"]]])),
        ).unwrap();
        assert_eq!(vector_a.body_hash().unwrap(),
            "20a5091f053c6c385ea444610a5d8014fbefe86606a9c61116ef4aa11faee552");

        //   lit = lambda ty, w: {"bits": {ty: w}, "kind": "float_literal", "ty": ty}
        //   e = {"body": {"parameters": ["f80"], "result": "Option<U64>",
        //       "statements": [
        //       {"condition": {"kind": "float_compare", "left": bind(0),
        //           "operator": "less", "right": lit("f80", {"sign_exponent": 0,
        //               "significand": 0})}, "else_branch": [], "kind": "if",
        //           "then_branch": [{"kind": "return",
        //               "value": {"kind": "option_none", "payload": "u64"}}]},
        //       {"kind": "return", "value": {"kind": "f80_to_integer",
        //           "mode": "checked", "operand": bind(0), "ty": "u64"}}]},
        //       "encoding_version": 1}
        //   assert bh(e) == "9fce53d9c0215dd17b39b0acd2e6c60623030e9c51ac7d0b3476b6da1d9d4a1e"
        // The conversion tail has no proof-IR form yet (the libm conversion
        // calls are a later increment), so the desugared statement body is
        // constructed through the authored interface.
        let vector_b = ScalarBody::normalize(
            &[("x".into(), BodyType::Float(FloatType::F80))],
            BodyType::from_annotation("Option<U64>").unwrap(),
            &[
                AuthoredStatement::If {
                    condition: AuthoredExpression::FloatCompare {
                        operator: Comparison::Less,
                        left: Box::new(AuthoredExpression::Name("x".into())),
                        right: Box::new(AuthoredExpression::FloatLiteral {
                            ty: FloatType::F80,
                            value: "0".into(),
                        }),
                    },
                    then_branch: vec![AuthoredStatement::Return(AuthoredExpression::OptionNone {
                        payload: ScalarType::U64,
                    })],
                    else_branch: Vec::new(),
                },
                AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                    ty: ScalarType::U64,
                    mode: F80ConversionMode::Checked,
                    operand: Box::new(AuthoredExpression::Name("x".into())),
                }),
            ],
        ).unwrap();
        assert_eq!(vector_b.body_hash().unwrap(),
            "9fce53d9c0215dd17b39b0acd2e6c60623030e9c51ac7d0b3476b6da1d9d4a1e");

        // Historical scalar identities are unchanged by the surface extension.
        let scalar = project_scalar_ir(&[], ScalarType::I64,
            &json!([["return", ["bin", "+", ["i64", 1], ["i64", 2]]]])).unwrap();
        let bytes = encode_body(&serde_json::to_value(AstEnvelope {
            encoding_version: 1, body: scalar,
        }).unwrap()).unwrap();
        assert_eq!(decode_body(&bytes).unwrap()["body"]["parameters"], json!([]));
    }
}

#[cfg(test)]
mod sum_type_tests {
    use super::*;
    use serde_json::json;

    fn ir(statements: Value, tail: Value) -> Value {
        json!([statements, tail])
    }

    /// Monomorphic Some/None bodies over one concrete payload type, without
    /// calls: the general constructors project, bind, return and round-trip
    /// through the strict codec byte-exactly.
    #[test]
    fn sum_constructors_project_and_round_trip() {
        let option = |spelling: &str| BodyType::from_annotation(spelling).unwrap();
        // some over a Float payload: Option<F64>.
        let some = project_float_ir(
            &[],
            option("Option<F64>"),
            &ir(json!([]), json!(["some", ["float", "F64", "1.5"]])),
        ).unwrap();
        match some.statements.as_slice() {
            [Statement::Return { value: Expression::Some { operand } }] => {
                assert_eq!(**operand, Expression::FloatLiteral {
                    ty: FloatType::F64, bits: FloatLiteralBits::U64(4609434218613702656u64),
                });
            }
            other => panic!("expected a some return: {other:?}"),
        }
        // The some node carries no payload field: the payload is the
        // operand's own type and lives in the result surface.
        let some_ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: some }).unwrap();
        assert_eq!(some_ast["body"]["result"], json!("Option<F64>"));
        assert_eq!(some_ast["body"]["statements"][0]["value"],
            json!({"kind": "some", "operand": {"bits": {"u64": 4609434218613702656u64},
                "kind": "float_literal", "ty": "f64"}}));
        assert_eq!(decode_body(&encode_body(&some_ast).unwrap()).unwrap(), some_ast);
        // none over a Bool payload: a required payload field, like the
        // option_none precedent, closing the historical Option<Bool> decode
        // asymmetry.
        let none = project_float_ir(
            &[], option("Option<Bool>"), &ir(json!([]), json!(["name", "None"])),
        ).unwrap();
        match none.statements.as_slice() {
            [Statement::Return { value: Expression::None { payload } }] => {
                assert_eq!(*payload, BodyType::boolean());
            }
            other => panic!("expected a none return: {other:?}"),
        }
        let none_ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: none }).unwrap();
        assert_eq!(none_ast["body"]["result"], json!("Option<Bool>"));
        assert_eq!(none_ast["body"]["statements"][0]["value"],
            json!({"kind": "none", "payload": "bool"}));
        assert_eq!(decode_body(&encode_body(&none_ast).unwrap()).unwrap(), none_ast);
    }

    /// Result surfaces: ok/err resolve their payloads only in a result-typed
    /// return or binding context; nested sums and integer result payloads
    /// are admitted, wrong payloads and U128 fail closed.
    #[test]
    fn result_constructors_type_through_contexts() {
        let result_type = BodyType::from_annotation("Result<U64, Option<I32>>").unwrap();
        let parameters = [("n".into(), BodyType::Scalar(ScalarType::U64))];
        // ok with a let binding of the exact result type...
        let ok = project_float_ir(
            &parameters.clone(),
            result_type.clone(),
            &ir(
                json!([["let", "r", "Result<U64, Option<I32>>", ["ok", ["name", "n"]]]]),
                json!(["name", "r"]),
            ),
        ).unwrap();
        // ...and err whose operand is the historical none form of the
        // Option<I32> error payload.
        let err = project_float_ir(
            &parameters.clone(),
            result_type.clone(),
            &ir(json!([]), json!(["err", ["name", "None"]])),
        ).unwrap();
        match err.statements.as_slice() {
            [Statement::Return { value: Expression::Err { operand } }] => {
                assert_eq!(**operand, Expression::OptionNone { payload: ScalarType::I32 });
            }
            other => panic!("expected an err return: {other:?}"),
        }
        // ok and err over the same body shape are distinct identities.
        assert_ne!(ok.body_hash().unwrap(), err.body_hash().unwrap());
        // A nested sum payload binds through the recursive annotation.
        let nested = project_float_ir(
            &parameters.clone(),
            BodyType::from_annotation("Option<Result<U64, Option<I32>>>").unwrap(),
            &ir(
                json!([
                    ["let", "r", "Result<U64, Option<I32>>", ["ok", ["name", "n"]]],
                    ["let", "w", "Option<Result<U64, Option<I32>>>", ["some", ["name", "r"]]],
                ]),
                json!(["name", "w"]),
            ),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: nested }).unwrap();
        assert_eq!(ast["body"]["result"], json!("Option<Result<U64, Option<I32>>>"));
        assert_eq!(ast["body"]["statements"][1]["ty"], json!("Option<Result<U64, Option<I32>>>"));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // ok/err outside a result-typed context fail closed.
        assert!(project_float_ir(
            &parameters.clone(),
            BodyType::Scalar(ScalarType::U64),
            &ir(json!([]), json!(["ok", ["name", "n"]])),
        ).is_err());
        assert!(project_float_ir(
            &parameters.clone(),
            BodyType::Scalar(ScalarType::U64),
            &ir(json!([]), json!(["err", ["name", "n"]])),
        ).is_err());
        // A wrong operand payload fails closed.
        let signed = [("n".into(), BodyType::Scalar(ScalarType::I64))];
        assert!(project_float_ir(
            &signed,
            result_type.clone(),
            &ir(json!([]), json!(["ok", ["name", "n"]])),
        ).is_err());
        // A U128 payload has no sum constructor.
        let wide = [("w".into(), BodyType::U128)];
        assert!(project_float_ir(
            &wide,
            BodyType::from_annotation("Result<U128, Bool>").unwrap(),
            &ir(json!([]), json!(["ok", ["name", "w"]])),
        ).is_err());
        assert!(project_float_ir(
            &wide,
            BodyType::from_annotation("Option<U128>").unwrap(),
            &ir(json!([]), json!(["name", "None"])),
        ).is_err());
    }

    /// Mutual exclusivity of the constructor families: integer payloads keep
    /// their dedicated some_integer/option_none nodes, and the payload stays
    /// identity through the annotation and result types.
    #[test]
    fn sum_constructor_families_stay_exclusive_and_identity_bearing() {
        let hash = |result: &str, tail: Value| project_float_ir(
            &[("n".into(), BodyType::Scalar(ScalarType::U64))],
            BodyType::from_annotation(result).unwrap(),
            &ir(json!([]), tail),
        ).unwrap().body_hash().unwrap();
        // The general constructors reject integer payloads.
        assert!(ScalarBody::normalize(
            &[("n".into(), BodyType::Scalar(ScalarType::U64))],
            BodyType::from_annotation("Option<U64>").unwrap(),
            &[AuthoredStatement::Return(AuthoredExpression::Some {
                operand: Box::new(AuthoredExpression::Name("n".into())),
            })],
        ).is_err());
        assert!(ScalarBody::normalize(
            &[],
            BodyType::from_annotation("Option<U64>").unwrap(),
            &[AuthoredStatement::Return(AuthoredExpression::None {
                payload: BodyType::Scalar(ScalarType::U64),
            })],
        ).is_err());
        // The dedicated forms reject the non-integer payloads (unchanged).
        assert!(project_float_ir(
            &[("x".into(), BodyType::Float(FloatType::F64))],
            BodyType::from_annotation("Option<F64>").unwrap(),
            &ir(json!([]), json!(["some_integer", ["name", "x"]])),
        ).is_err());
        assert!(ScalarBody::normalize(
            &[],
            BodyType::from_annotation("Option<Bool>").unwrap(),
            &[AuthoredStatement::Return(AuthoredExpression::OptionNone {
                payload: ScalarType::Bool,
            })],
        ).is_err());
        // Different payloads hash differently at the same node shape.
        let f64_some = hash("Option<F64>", json!(["some", ["float", "F64", "1"]]));
        let f32_some = hash("Option<F32>", json!(["some", ["float", "F32", "1"]]));
        let bool_none = project_float_ir(
            &[], BodyType::from_annotation("Option<Bool>").unwrap(),
            &ir(json!([]), json!(["name", "None"])),
        ).unwrap().body_hash().unwrap();
        let f64_none = project_float_ir(
            &[], BodyType::from_annotation("Option<F64>").unwrap(),
            &ir(json!([]), json!(["name", "None"])),
        ).unwrap().body_hash().unwrap();
        assert_ne!(f64_some, f32_some);
        assert_ne!(bool_none, f64_none);
        // Changing an ok payload through the let annotation changes identity:
        // the payload enters identity only through the type.
        let parameters = [("n".into(), BodyType::Scalar(ScalarType::U64))];
        let i32_err = project_float_ir(
            &parameters.clone(),
            BodyType::from_annotation("Result<U64, Option<I32>>").unwrap(),
            &ir(json!([["let", "r", "Result<U64, Option<I32>>", ["ok", ["name", "n"]]]]),
               json!(["name", "r"])),
        ).unwrap();
        let i64_err = project_float_ir(
            &parameters,
            BodyType::from_annotation("Result<U64, Option<I64>>").unwrap(),
            &ir(json!([["let", "r", "Result<U64, Option<I64>>", ["ok", ["name", "n"]]]]),
               json!(["name", "r"])),
        ).unwrap();
        assert_ne!(i32_err.body_hash().unwrap(), i64_err.body_hash().unwrap());
    }

    /// The recursive wire parser: historical Option spellings stay
    /// byte-identical, alternate spellings and generic or missing payloads
    /// fail closed, and nesting is bounded.
    #[test]
    fn sum_wire_spellings_are_strict_and_history_preserving() {
        // The historical integer-option spellings round-trip byte for byte,
        // including the previously undecodable Option<Bool>.
        for (payload, name) in [
            (ScalarType::I8, "Option<I8>"), (ScalarType::I16, "Option<I16>"),
            (ScalarType::I32, "Option<I32>"), (ScalarType::I64, "Option<I64>"),
            (ScalarType::U8, "Option<U8>"), (ScalarType::U16, "Option<U16>"),
            (ScalarType::U32, "Option<U32>"), (ScalarType::U64, "Option<U64>"),
            (ScalarType::Bool, "Option<Bool>"),
        ] {
            let ty = BodyType::Option(Box::new(BodyType::Scalar(payload)));
            assert_eq!(serde_json::to_value(ty.clone()).unwrap(), json!(name));
            assert_eq!(BodyType::from_wire_name(name).unwrap(), ty);
        }
        // The recursive annotation spellings round-trip exactly.
        for spelling in ["Option<F64>", "Option<Option<U64>>",
            "Result<U64, Option<I32>>", "Result<Option<I32>, U64>",
            "Result<Result<U8, I8>, Bool>"]
        {
            let ty = BodyType::from_annotation(spelling).unwrap();
            assert_eq!(ty.sum_annotation().unwrap(), spelling, "{spelling}");
            assert_eq!(BodyType::from_wire_name(spelling).unwrap(), ty);
        }
        // Alternate spellings and missing payloads fail closed. The
        // canonical variable spellings join the admitted payload surface
        // (`Option<T>` decodes), so only undeclared or malformed payload
        // names stay fail closed here.
        for spelling in ["Option<u64>", "option<u64>", "Option<E4M3FN>",
            "Result<U64,Option<I32>>", "Result<U64, Option<I32>, Bool>",
            "Option<>", "Result<U64>", "Result<U64,>", "Option<Q>",
            "Option< U64>", "Option<U64> ", "Option<U64>>", "Result<a, b, c>",
            "Option<Option<Option<Option<Option<Option<Option<Option<Option<U64>>>>>>>>>"]
        {
            assert!(BodyType::from_annotation(spelling).is_err(), "{spelling}");
            assert!(BodyType::from_wire_name(spelling).is_err(), "{spelling}");
        }
        // The admitted depth stays available.
        assert!(BodyType::from_annotation(
            "Option<Option<Option<Option<Option<Option<Option<Option<U64>>>>>>>>"
        ).is_ok());
    }

    /// Sum values carry no callable-boundary semantics: total and
    /// overflow-option forms fail closed on sum constructors, on the wire
    /// and through the authored interface, and sum values stay off every
    /// call argument surface.
    #[test]
    fn sum_constructors_fail_closed_outside_ordinary_bodies_and_call_surfaces() {
        let authored = || ScalarBody::normalize(
            &[],
            BodyType::from_annotation("Option<Bool>").unwrap(),
            &[AuthoredStatement::Return(AuthoredExpression::None {
                payload: BodyType::boolean(),
            })],
        ).unwrap();
        assert!(authored().with_callable_form(ScalarCallableForm::Total).is_err());
        assert!(authored().with_callable_form(ScalarCallableForm::OverflowOption).is_err());
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: authored() }).unwrap();
        let mut total = ast.clone();
        total["body"]["callable_form"] = json!("total");
        assert!(encode_body(&total).is_err());
        // Sum-typed arguments fail closed at both call surfaces: the scalar
        // signatures stay scalar and the float signatures reject sums.
        let scalar_signature = ScalarCallSignature {
            parameters: vec![ScalarType::I64], result: ScalarType::I64,
        };
        assert!(ScalarBody::normalize(
            &[],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Return(AuthoredExpression::DirectCall {
                reference: DirectCall {
                    impl_hash: "ab".repeat(32), required_contract_hash: "cd".repeat(32),
                },
                signature: scalar_signature.into(),
                arguments: vec![AuthoredExpression::None { payload: BodyType::boolean() }],
            })],
        ).is_err());
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let calls = BTreeMap::from([(
            (implementation.clone(), contract.clone()),
            FloatCallSignature {
                parameters: vec![BodyType::Option(Box::new(BodyType::boolean()))],
                result: BodyType::Float(FloatType::F64),
            },
        )]);
        let parameters = [("x".into(), BodyType::Option(Box::new(BodyType::boolean())))];
        assert!(project_float_ir_with_calls(
            &parameters,
            BodyType::Float(FloatType::F64),
            &ir(json!([]), json!(["direct_call", implementation.as_str(), contract.as_str(),
                [["name", "x"]], {"line": 1, "column": 1}])),
            &calls,
        ).is_err());
    }

    /// Byte-exact BodyHash vectors for the sum constructors, cross-checked
    /// with an independent Python canonical-JSON SHA-256 script, plus the
    /// historical integer-option regression vector.
    #[test]
    fn sum_hash_vectors_match_independent_sha256() {
        // The canonical bytes were reconstructed and hashed independently of
        // Rust with the following Python script (canonical JSON with sorted
        // keys over the exact serde structure, domain-separated BodyHash):
        //
        //   import hashlib, json
        //   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
        //   def bh(e): return hashlib.sha256(
        //       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        //   lit = lambda w: {"bits": {"u64": w}, "kind": "float_literal", "ty": "f64"}
        //   e = {"body": {"parameters": [], "result": "Option<F64>", "statements": [
        //       {"kind": "return", "value": {"kind": "some", "operand": lit(4609434218613702656)}}]},
        //       "encoding_version": 1}
        //   assert bh(e) == "4cbe464fd218dfe5bf83d54aa68c5c0d9c2a167534745298f3fa8b828396bd6a"
        let vector_a = project_float_ir(
            &[],
            BodyType::from_annotation("Option<F64>").unwrap(),
            &ir(json!([]), json!(["some", ["float", "F64", "1.5"]])),
        ).unwrap();
        assert_eq!(vector_a.body_hash().unwrap(),
            "4cbe464fd218dfe5bf83d54aa68c5c0d9c2a167534745298f3fa8b828396bd6a");

        //   bind = lambda i: {"id": i, "kind": "binding"}
        //   e = {"body": {"parameters": ["u64"], "result": "Result<U64, Option<I32>>",
        //       "statements": [
        //       {"id": 1, "initializer": {"kind": "ok", "operand": bind(0)}, "kind": "let",
        //           "ty": "Result<U64, Option<I32>>"},
        //       {"kind": "return", "value": {"kind": "err",
        //           "operand": {"kind": "option_none", "payload": "i32"}}}]},
        //       "encoding_version": 1}
        //   assert bh(e) == "b9705db27b41fd53518ba8f7df61bf943ace04db5ed435522b11742dad5a57e5"
        // The err operand is the historical option_none form: its payload
        // I32 is an integer scalar, so the dedicated node applies.
        let vector_b = project_float_ir(
            &[("n".into(), BodyType::Scalar(ScalarType::U64))],
            BodyType::from_annotation("Result<U64, Option<I32>>").unwrap(),
            &ir(
                json!([["let", "r", "Result<U64, Option<I32>>", ["ok", ["name", "n"]]]]),
                json!(["err", ["name", "None"]]),
            ),
        ).unwrap();
        assert_eq!(vector_b.body_hash().unwrap(),
            "b9705db27b41fd53518ba8f7df61bf943ace04db5ed435522b11742dad5a57e5");

        // The historical integer-option identity is unchanged by the sum
        // extension: the dedicated node and the byte-identical Option<U64>
        // spelling keep the pinned conversion vector.
        let historical = ScalarBody::normalize(
            &[("x".into(), BodyType::Float(FloatType::F80))],
            BodyType::from_annotation("Option<U64>").unwrap(),
            &[
                AuthoredStatement::If {
                    condition: AuthoredExpression::FloatCompare {
                        operator: Comparison::Less,
                        left: Box::new(AuthoredExpression::Name("x".into())),
                        right: Box::new(AuthoredExpression::FloatLiteral {
                            ty: FloatType::F80, value: "0".into(),
                        }),
                    },
                    then_branch: vec![AuthoredStatement::Return(AuthoredExpression::OptionNone {
                        payload: ScalarType::U64,
                    })],
                    else_branch: Vec::new(),
                },
                AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                    ty: ScalarType::U64,
                    mode: F80ConversionMode::Checked,
                    operand: Box::new(AuthoredExpression::Name("x".into())),
                }),
            ],
        ).unwrap();
        assert_eq!(historical.body_hash().unwrap(),
            "9fce53d9c0215dd17b39b0acd2e6c60623030e9c51ac7d0b3476b6da1d9d4a1e");
    }
}

#[cfg(test)]
mod match_try_tests {
    use super::*;
    use serde_json::json;

    fn ir(statements: Value, tail: Value) -> Value {
        json!([statements, tail])
    }

    fn option(payload: BodyType) -> BodyType {
        BodyType::Option(Box::new(payload))
    }

    fn result(ok: BodyType, err: BodyType) -> BodyType {
        BodyType::Result(Box::new(ok), Box::new(err))
    }

    fn arm(pattern: AuthoredPattern, statements: Vec<AuthoredStatement>) -> AuthoredMatchArm {
        AuthoredMatchArm { pattern, guard: None, statements }
    }

    fn ret(expr: AuthoredExpression) -> AuthoredStatement {
        AuthoredStatement::Return(expr)
    }

    fn name(binding: &str) -> AuthoredExpression {
        AuthoredExpression::Name(binding.into())
    }

    /// Normalize one authored match body in one call.
    fn match_body(
        scrutinee: (&str, BodyType),
        result: BodyType,
        arms: Vec<AuthoredMatchArm>,
    ) -> Result<ScalarBody> {
        ScalarBody::normalize(&[(scrutinee.0.into(), scrutinee.1)], result, &[
            AuthoredStatement::Match { scrutinee: name(scrutinee.0), arms },
        ])
    }

    fn some_pattern(payload: AuthoredPattern) -> AuthoredPattern {
        AuthoredPattern::Some(Box::new(payload))
    }

    fn ok_pattern(payload: AuthoredPattern) -> AuthoredPattern {
        AuthoredPattern::Ok(Box::new(payload))
    }

    fn err_pattern(payload: AuthoredPattern) -> AuthoredPattern {
        AuthoredPattern::Err(Box::new(payload))
    }

    fn binding(name: &str) -> AuthoredPattern {
        AuthoredPattern::Binding(name.into())
    }

    fn int_literal(value: i64) -> AuthoredExpression {
        AuthoredExpression::I64(value)
    }

    /// Exhaustive constructor coverage, one catch-all arm, and unit arms are
    /// admitted; incomplete constructor sets, uncovered payload refinements
    /// and duplicate catch-alls fail closed.
    #[test]
    fn match_admission_requires_closed_sums_and_exhaustive_coverage() {
        let boolean = BodyType::boolean();
        let option_bool = option(boolean.clone());
        let return_true = ret(AuthoredExpression::Bool(true));
        // {Some(x), None} and its reversed order are exhaustive.
        let covered = match_body(("o", option_bool.clone()), boolean.clone(), vec![
            arm(some_pattern(binding("x")), vec![return_true.clone()]),
            arm(AuthoredPattern::None, vec![return_true.clone()]),
        ]).unwrap();
        let reversed = match_body(("o", option_bool.clone()), boolean.clone(), vec![
            arm(AuthoredPattern::None, vec![return_true.clone()]),
            arm(some_pattern(binding("x")), vec![return_true.clone()]),
        ]).unwrap();
        assert_ne!(covered.body_hash().unwrap(), reversed.body_hash().unwrap());
        // One catch-all arm alone is exhaustive; a whole-value binding too.
        assert!(match_body(("o", option_bool.clone()), boolean.clone(), vec![
            arm(AuthoredPattern::Wildcard, vec![return_true.clone()]),
        ]).is_ok());
        assert!(match_body(("o", option_bool.clone()), boolean.clone(), vec![
            arm(binding("whole"), vec![return_true.clone()]),
        ]).is_ok());
        // Constructor arms plus one catch-all stay admitted: the catch-all
        // guarantees totality.
        assert!(match_body(("o", option_bool.clone()), boolean.clone(), vec![
            arm(some_pattern(binding("x")), vec![return_true.clone()]),
            arm(AuthoredPattern::Wildcard, vec![return_true.clone()]),
        ]).is_ok());
        // A unit arm falls through and the following statements run.
        let fall_through = ScalarBody::normalize(&[], boolean.clone(), &[
            AuthoredStatement::Match {
                scrutinee: AuthoredExpression::None { payload: boolean.clone() },
                arms: vec![
                    arm(some_pattern(binding("x")), Vec::new()),
                    arm(AuthoredPattern::None, vec![ret(AuthoredExpression::Bool(true))]),
                ],
            },
            ret(AuthoredExpression::Bool(false)),
        ]).unwrap();
        assert!(matches!(fall_through.statements.as_slice(),
            [Statement::Match { .. }, Statement::Return { .. }]));
        // An incomplete constructor set fails closed.
        assert!(match_body(("o", option_bool.clone()), boolean.clone(), vec![
            arm(some_pattern(binding("x")), vec![return_true.clone()]),
        ]).is_err());
        assert!(match_body(("o", option_bool.clone()), boolean.clone(), vec![
            arm(AuthoredPattern::None, vec![return_true.clone()]),
        ]).is_err());
        // An uncovered payload refinement: Err(Some(x)) plus Ok(w) leaves
        // Err(None) unreachable through the constructor arms.
        let nested_type = result(boolean.clone(), option(BodyType::Scalar(ScalarType::U64)));
        assert!(match_body(("r", nested_type.clone()), BodyType::Scalar(ScalarType::I64), vec![
            arm(err_pattern(some_pattern(binding("x"))), vec![ret(int_literal(1))]),
            arm(ok_pattern(binding("w")), vec![ret(int_literal(2))]),
        ]).is_err());
        // The refinement plus Err(_) covers the err variant completely.
        assert!(match_body(("r", nested_type.clone()), BodyType::Scalar(ScalarType::I64), vec![
            arm(err_pattern(some_pattern(binding("x"))), vec![ret(int_literal(1))]),
            arm(err_pattern(AuthoredPattern::Wildcard), vec![ret(int_literal(0))]),
            arm(ok_pattern(binding("w")), vec![ret(int_literal(2))]),
        ]).is_ok());
        // Two catch-alls fail closed.
        assert!(match_body(("o", option_bool.clone()), boolean.clone(), vec![
            arm(AuthoredPattern::Wildcard, vec![return_true.clone()]),
            arm(binding("w"), vec![return_true.clone()]),
        ]).is_err());
        assert!(match_body(("o", option_bool.clone()), boolean.clone(), vec![
            arm(some_pattern(binding("x")), vec![return_true.clone()]),
            arm(AuthoredPattern::Wildcard, vec![return_true.clone()]),
            arm(AuthoredPattern::Wildcard, vec![return_true.clone()]),
        ]).is_err());
        // Empty arms admit no coverage.
        assert!(match_body(("o", option_bool.clone()), boolean.clone(), Vec::new()).is_err());
        // A match over a non-sum scrutinee fails closed.
        for scrutinee in [
            BodyType::Scalar(ScalarType::I64),
            BodyType::boolean(),
            BodyType::Float(FloatType::F64),
            BodyType::U128,
        ] {
            assert!(match_body(("n", scrutinee), BodyType::Scalar(ScalarType::I64), vec![
                arm(AuthoredPattern::Wildcard, vec![ret(int_literal(1))]),
            ]).is_err(), "match over a non-sum scrutinee must fail closed");
        }
        // A pattern constructor must match the scrutinee sum form.
        assert!(match_body(("o", option_bool.clone()), boolean.clone(), vec![
            arm(ok_pattern(binding("w")), vec![return_true.clone()]),
            arm(AuthoredPattern::None, vec![return_true.clone()]),
        ]).is_err());
        assert!(match_body(("r", result(boolean.clone(), boolean.clone())), boolean.clone(), vec![
            arm(some_pattern(binding("x")), vec![return_true.clone()]),
            arm(AuthoredPattern::Wildcard, vec![return_true.clone()]),
        ]).is_err());
        // The word-only U128 is never a sum payload, on the wire or in a
        // pattern binding.
        assert!(match_body(("o", option(BodyType::U128)), boolean.clone(), vec![
            arm(some_pattern(binding("w")), vec![return_true.clone()]),
            arm(AuthoredPattern::None, vec![return_true.clone()]),
        ]).is_err());
        // A statement after an all-arms-exit match fails closed.
        assert!(ScalarBody::normalize(&[], boolean.clone(), &[
            AuthoredStatement::Match {
                scrutinee: AuthoredExpression::None { payload: boolean.clone() },
                arms: vec![
                    arm(some_pattern(binding("x")), vec![ret(AuthoredExpression::Bool(true))]),
                    arm(AuthoredPattern::None, vec![ret(AuthoredExpression::None {
                        payload: boolean.clone(),
                    })]),
                ],
            },
            ret(AuthoredExpression::Bool(false)),
        ]).is_err());
    }

    /// Pattern binding identifiers are assigned in deterministic traversal
    /// order (scrutinee, then arms in order, nesting outside-in); unnamed
    /// constructor tags and wildcards consume none. Renaming a pattern
    /// binding or an outer local preserves the BodyHash; shadowing keeps the
    /// bindings distinct.
    #[test]
    fn match_pattern_bindings_normalize_deterministically() {
        // Nested Err(Some(os_status)): os_status takes the next identifier
        // after the parameters; the Err and Some tags consume none. The same
        // binding name in two arms normalizes to distinct identifiers.
        let nested_type = result(BodyType::boolean(), option(BodyType::Scalar(ScalarType::U64)));
        let body = match_body(("r", nested_type.clone()), BodyType::Scalar(ScalarType::I64), vec![
            arm(err_pattern(some_pattern(binding("v"))), vec![ret(int_literal(1))]),
            arm(err_pattern(AuthoredPattern::Wildcard), vec![ret(int_literal(0))]),
            arm(ok_pattern(binding("v")), vec![ret(int_literal(2))]),
        ]).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: body.clone() }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["arms"][0]["pattern"],
            json!({"kind": "err", "payload": {"kind": "some",
                "payload": {"id": 1, "kind": "binding"}}}));
        assert_eq!(ast["body"]["statements"][0]["arms"][1]["pattern"],
            json!({"kind": "err", "payload": {"kind": "wildcard"}}));
        assert_eq!(ast["body"]["statements"][0]["arms"][2]["pattern"],
            json!({"kind": "ok", "payload": {"id": 2, "kind": "binding"}}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Renaming every pattern binding preserves the hash.
        let renamed = match_body(("r", nested_type.clone()), BodyType::Scalar(ScalarType::I64), vec![
            arm(err_pattern(some_pattern(binding("status"))), vec![ret(int_literal(1))]),
            arm(err_pattern(AuthoredPattern::Wildcard), vec![ret(int_literal(0))]),
            arm(ok_pattern(binding("value")), vec![ret(int_literal(2))]),
        ]).unwrap();
        assert_eq!(body.body_hash().unwrap(), renamed.body_hash().unwrap());
        // Renaming the parameter too: parameter names never enter identity.
        let renamed_parameter = match_body(("res", nested_type.clone()), BodyType::Scalar(ScalarType::I64), vec![
            arm(err_pattern(some_pattern(binding("v"))), vec![ret(int_literal(1))]),
            arm(err_pattern(AuthoredPattern::Wildcard), vec![ret(int_literal(0))]),
            arm(ok_pattern(binding("v")), vec![ret(int_literal(2))]),
        ]).unwrap();
        assert_eq!(body.body_hash().unwrap(), renamed_parameter.body_hash().unwrap());
        // A pattern binding shadows an outer local; the two bindings stay
        // distinct and every consistent rename keeps the hash.
        let shadowed = |outer: &str, payload: &str, arm_returns_payload: bool| ScalarBody::normalize(
            &[("o".into(), option(BodyType::Scalar(ScalarType::U64)))],
            BodyType::Scalar(ScalarType::U64),
            &[
                AuthoredStatement::Let {
                    name: outer.into(),
                    ty: BodyType::Scalar(ScalarType::U64),
                    initializer: AuthoredExpression::Integer {
                        ty: ScalarType::U64,
                        value: "7".into(),
                    },
                },
                AuthoredStatement::Match {
                    scrutinee: name("o"),
                    arms: vec![
                        arm(some_pattern(binding(payload)), vec![ret(name(if arm_returns_payload {
                            payload
                        } else {
                            outer
                        }))]),
                        arm(AuthoredPattern::None, vec![ret(name(outer))]),
                    ],
                },
            ],
        ).unwrap();
        let original = shadowed("outer", "v", true);
        // Renames of the outer local, the pattern binding, or both preserve
        // the identity.
        assert_eq!(original.body_hash().unwrap(), shadowed("a", "v", true).body_hash().unwrap());
        assert_eq!(original.body_hash().unwrap(), shadowed("outer", "w", true).body_hash().unwrap());
        assert_eq!(original.body_hash().unwrap(), shadowed("a", "b", true).body_hash().unwrap());
        // Returning the shadowed outer binding through its own name in the
        // first arm resolves to the other identifier and changes identity:
        // the bindings are never collapsed.
        assert_ne!(original.body_hash().unwrap(),
            shadowed("outer", "v", false).body_hash().unwrap());
        // A malformed pattern binding name fails closed.
        assert!(ScalarBody::normalize(&[], BodyType::boolean(), &[
            AuthoredStatement::Match {
                scrutinee: AuthoredExpression::None { payload: BodyType::boolean() },
                arms: vec![arm(binding(""), vec![ret(AuthoredExpression::Bool(true))])],
            },
        ]).is_err());
    }

    /// Try propagation admits option and result operands, checks the
    /// propagated sum type against the body result, and fails closed on
    /// payload mismatches, non-sum operands, a discard-try whose propagated
    /// sum type is not the body result and the total or overflow-option
    /// boundaries.
    #[test]
    fn try_propagates_sum_payloads_and_fails_closed() {
        // Option propagation: let v = x?; return Some(v) over U64 keeps the
        // dedicated some_integer node.
        let option_body = ScalarBody::normalize(
            &[("x".into(), option(BodyType::Scalar(ScalarType::U64)))],
            option(BodyType::Scalar(ScalarType::U64)),
            &[
                AuthoredStatement::Let {
                    name: "v".into(),
                    ty: BodyType::Scalar(ScalarType::U64),
                    initializer: AuthoredExpression::Try { operand: Box::new(name("x")) },
                },
                ret(AuthoredExpression::SomeInteger {
                    payload: ScalarType::U64,
                    operand: Box::new(name("v")),
                }),
            ],
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: option_body }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["initializer"],
            json!({"kind": "try", "operand": {"id": 0, "kind": "binding"}}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Result propagation through the general constructors.
        let result_body = ScalarBody::normalize(
            &[("r".into(), result(BodyType::boolean(), BodyType::boolean()))],
            result(BodyType::boolean(), BodyType::boolean()),
            &[
                AuthoredStatement::Let {
                    name: "v".into(),
                    ty: BodyType::boolean(),
                    initializer: AuthoredExpression::Try { operand: Box::new(name("r")) },
                },
                ret(AuthoredExpression::Err {
                    operand: Box::new(AuthoredExpression::LogicalNot {
                        operand: Box::new(name("v")),
                    }),
                }),
            ],
        ).unwrap();
        let result_hash = result_body.body_hash().unwrap();
        // A try inside an operand position is admitted when the propagated
        // sum type still matches the body result.
        let operand_body = ScalarBody::normalize(
            &[
                ("x".into(), option(BodyType::boolean())),
                ("y".into(), BodyType::boolean()),
            ],
            option(BodyType::boolean()),
            &[
                AuthoredStatement::Let {
                    name: "w".into(),
                    ty: BodyType::boolean(),
                    initializer: AuthoredExpression::Compare {
                        operator: Comparison::Equal,
                        left: Box::new(AuthoredExpression::Try { operand: Box::new(name("x")) }),
                        right: Box::new(name("y")),
                    },
                },
                ret(AuthoredExpression::Some { operand: Box::new(name("w")) }),
            ],
        ).unwrap();
        assert_ne!(operand_body.body_hash().unwrap(), result_hash);
        // A payload mismatch between the operand and the body result fails.
        assert!(ScalarBody::normalize(
            &[("x".into(), option(BodyType::Scalar(ScalarType::I64)))],
            option(BodyType::Scalar(ScalarType::U64)),
            &[
                AuthoredStatement::Let {
                    name: "v".into(),
                    ty: BodyType::Scalar(ScalarType::I64),
                    initializer: AuthoredExpression::Try { operand: Box::new(name("x")) },
                },
                ret(AuthoredExpression::SomeInteger {
                    payload: ScalarType::I64,
                    operand: Box::new(name("v")),
                }),
            ],
        ).is_err());
        // A non-sum operand fails closed.
        assert!(ScalarBody::normalize(
            &[("n".into(), BodyType::Scalar(ScalarType::U64))],
            BodyType::Scalar(ScalarType::U64),
            &[ret(AuthoredExpression::Try { operand: Box::new(name("n")) })],
        ).is_err());
        // The discard form of try follows the same payload rule: the body
        // result here is the payload, not the propagated sum type, so both
        // a direct and a nested discarded try fail closed on the mismatch.
        // The admitted discard-try forms are covered with the guard and
        // let-else fixtures.
        assert!(ScalarBody::normalize(
            &[("x".into(), option(BodyType::Scalar(ScalarType::U64)))],
            BodyType::Scalar(ScalarType::U64),
            &[
                AuthoredStatement::Discard(AuthoredExpression::Try {
                    operand: Box::new(name("x")),
                }),
                ret(int_literal(1)),
            ],
        ).is_err());
        assert!(ScalarBody::normalize(
            &[("x".into(), option(BodyType::Scalar(ScalarType::U64)))],
            BodyType::Scalar(ScalarType::U64),
            &[
                AuthoredStatement::Discard(AuthoredExpression::LogicalNot {
                    operand: Box::new(AuthoredExpression::Try { operand: Box::new(name("x")) }),
                }),
                ret(int_literal(1)),
            ],
        ).is_err());
        // A body without an explicit exit after propagation still fails the
        // all-path exit rule: `?` only exits on the failure path.
        assert!(ScalarBody::normalize(
            &[("x".into(), option(BodyType::Scalar(ScalarType::U64)))],
            option(BodyType::Scalar(ScalarType::U64)),
            &[AuthoredStatement::Let {
                name: "v".into(),
                ty: BodyType::Scalar(ScalarType::U64),
                initializer: AuthoredExpression::Try { operand: Box::new(name("x")) },
            }],
        ).is_err());
        // Total and overflow-option forms fail closed on try and match.
        let propagating = ScalarBody::normalize(
            &[("x".into(), option(BodyType::Scalar(ScalarType::U64)))],
            option(BodyType::Scalar(ScalarType::U64)),
            &[
                AuthoredStatement::Let {
                    name: "v".into(),
                    ty: BodyType::Scalar(ScalarType::U64),
                    initializer: AuthoredExpression::Try { operand: Box::new(name("x")) },
                },
                ret(AuthoredExpression::SomeInteger {
                    payload: ScalarType::U64,
                    operand: Box::new(name("v")),
                }),
            ],
        ).unwrap();
        assert!(propagating.clone().with_callable_form(ScalarCallableForm::Total).is_err());
        assert!(propagating.with_callable_form(ScalarCallableForm::OverflowOption).is_err());
        let matched = match_body(
            ("o", option(BodyType::boolean())),
            BodyType::Scalar(ScalarType::I64),
            vec![
                arm(some_pattern(binding("x")), vec![ret(int_literal(1))]),
                arm(AuthoredPattern::None, vec![ret(int_literal(0))]),
            ],
        ).unwrap();
        assert!(matched.clone().with_callable_form(ScalarCallableForm::Total).is_err());
        assert!(matched.with_callable_form(ScalarCallableForm::OverflowOption).is_err());
    }

    /// Byte-exact BodyHash vectors for the match statement and try
    /// propagation, cross-checked with an independent Python SHA-256 script
    /// over the canonical JSON structure.
    #[test]
    fn match_try_hash_vectors_match_independent_sha256() {
        // The canonical bytes were reconstructed and hashed independently of
        // Rust with the following Python script (canonical JSON with sorted
        // keys over the exact serde structure, domain-separated BodyHash):
        //
        //   import hashlib, json
        //   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
        //   def bh(e): return hashlib.sha256(
        //       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        //   bind = lambda i: {"id": i, "kind": "binding"}
        //   ret = lambda v: {"kind": "return", "value": v}
        //   lit = lambda d: {"kind": "integer", "ty": "u64", "value": d}
        //   e = {"body": {"parameters": ["Result<Bool, Option<U64>>"],
        //       "result": "u64", "statements": [
        //       {"arms": [
        //           {"pattern": {"kind": "err", "payload": {"kind": "some",
        //               "payload": bind(1)}}, "statements": [ret(lit("1"))]},
        //           {"pattern": {"kind": "err", "payload": {"kind": "wildcard"}},
        //               "statements": [ret(lit("0"))]},
        //           {"pattern": {"kind": "ok", "payload": bind(2)},
        //               "statements": [ret(lit("2"))]}],
        //        "kind": "match", "scrutinee": bind(0)}]},
        //       "encoding_version": 1}
        //   assert bh(e) == "b1f506ed27a0f1a4a5b576500f60d95f5caa1204eedde28dc0c285e2a69fe672"
        let vector_a = project_float_ir(
            &[("r".into(), result(BodyType::boolean(), option(BodyType::Scalar(ScalarType::U64))))],
            BodyType::Scalar(ScalarType::U64),
            &ir(json!([]), json!(["match", ["name", "r"], [
                [["err", ["some", ["bind", "x"]]], [[], ["integer", "U64", "1"]]],
                [["err", ["wildcard"]], [[], ["integer", "U64", "0"]]],
                [["ok", ["bind", "w"]], [[], ["integer", "U64", "2"]]],
            ]])),
        ).unwrap();
        assert_eq!(vector_a.body_hash().unwrap(),
            "b1f506ed27a0f1a4a5b576500f60d95f5caa1204eedde28dc0c285e2a69fe672");

        //   e = {"body": {"parameters": ["Result<Bool, Bool>"],
        //       "result": "Result<Bool, Bool>", "statements": [
        //       {"id": 1, "initializer": {"kind": "try", "operand": bind(0)},
        //           "kind": "let", "ty": "bool"},
        //       ret({"kind": "err", "operand": {"kind": "logical_not",
        //           "operand": bind(1)}})]},
        //       "encoding_version": 1}
        //   assert bh(e) == "06eade616a777be2fe2072a0cae148b11948ed19f709fb7a850fb8a2a10975b0"
        let vector_b = project_float_ir(
            &[("r".into(), result(BodyType::boolean(), BodyType::boolean()))],
            result(BodyType::boolean(), BodyType::boolean()),
            &ir(
                json!([["let", "v", null, ["try", ["name", "r"]]]]),
                json!(["err", ["not", ["name", "v"]]]),
            ),
        ).unwrap();
        assert_eq!(vector_b.body_hash().unwrap(),
            "06eade616a777be2fe2072a0cae148b11948ed19f709fb7a850fb8a2a10975b0");

        // The historical scalar and sum identities are unchanged by the
        // match/try extension.
        let scalar = project_scalar_ir(&[], ScalarType::I64,
            &json!([["return", ["bin", "+", ["i64", 1], ["i64", 2]]]])).unwrap();
        let bytes = encode_body(&serde_json::to_value(AstEnvelope {
            encoding_version: 1, body: scalar,
        }).unwrap()).unwrap();
        assert_eq!(decode_body(&bytes).unwrap()["body"]["parameters"], json!([]));
    }

    /// Strict wire parsing for the new nodes: unknown fields, missing
    /// payloads and alternate spellings fail closed, and the match and try
    /// nodes round-trip byte-exactly.
    #[test]
    fn match_try_wire_is_strict_and_byte_exact() {
        let body = match_body(("o", option(BodyType::boolean())), BodyType::boolean(), vec![
            arm(some_pattern(binding("x")), vec![ret(AuthoredExpression::Bool(true))]),
            arm(AuthoredPattern::None, vec![ret(AuthoredExpression::Bool(false))]),
        ]).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["kind"], json!("match"));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        for mutation in [
            json!({"kind": "some"}),
            json!({"kind": "some", "payload": {"kind": "wildcard"}, "extra": true}),
            json!({"kind": "binding"}),
            json!({"kind": "binding", "id": 1, "name": "x"}),
            json!({"kind": "ok"}),
            json!({"kind": "err", "payload": {}}),
            json!({"kind": "SOME", "payload": {"kind": "wildcard"}}),
        ] {
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["arms"][0]["pattern"] = mutation.clone();
            assert!(encode_body(&bad).is_err(), "{mutation}");
        }
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["arms"][0]["extra"] = json!(true);
        assert!(encode_body(&bad).is_err());
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["unknown"] = json!(true);
        assert!(encode_body(&bad).is_err());
        // The try node: byte-exact round trip and strict fields.
        let try_body = ScalarBody::normalize(
            &[("x".into(), option(BodyType::Scalar(ScalarType::U64)))],
            option(BodyType::Scalar(ScalarType::U64)),
            &[
                AuthoredStatement::Let {
                    name: "v".into(),
                    ty: BodyType::Scalar(ScalarType::U64),
                    initializer: AuthoredExpression::Try { operand: Box::new(name("x")) },
                },
                ret(AuthoredExpression::SomeInteger {
                    payload: ScalarType::U64,
                    operand: Box::new(name("v")),
                }),
            ],
        ).unwrap();
        let try_ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: try_body }).unwrap();
        assert_eq!(decode_body(&encode_body(&try_ast).unwrap()).unwrap(), try_ast);
        let mut bad = try_ast.clone();
        bad["body"]["statements"][0]["initializer"]["operand_extra"] = json!(true);
        assert!(encode_body(&bad).is_err());
        let mut bad = try_ast;
        bad["body"]["statements"][0]["initializer"]["payload"] = json!("u64");
        assert!(encode_body(&bad).is_err());
    }
}

#[cfg(test)]
mod record_ast_tests {
    use super::*;
    use serde_json::json;

    const PIN: &str = "11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa";
    const OTHER_PIN: &str = "22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb";
    const IMPL: &str = "33cc33cc33cc33cc33cc33cc33cc33cc33cc33cc33cc33cc33cc33cc33cc33cc";
    const CONTRACT: &str = "44dd44dd44dd44dd44dd44dd44dd44dd44dd44dd44dd44dd44dd44dd44dd44dd";

    /// One exact U64-by-U64 point revision with the given type hash.
    fn point_revision(type_hash: &str) -> ExactRecordRevision {
        ExactRecordRevision {
            type_hash: type_hash.into(),
            members: vec![
                ExactRecordMember { name: "x".into(), ty: BodyType::Scalar(ScalarType::U64) },
                ExactRecordMember { name: "y".into(), ty: BodyType::Scalar(ScalarType::U64) },
            ],
            constructible: true,
        }
    }

    fn records(type_hash: &str) -> ScalarRecordCatalog {
        BTreeMap::from([(PIN.to_owned(), point_revision(type_hash))])
    }

    fn shift_method(type_hash: &str, mode: ReceiverMode) -> RecordMethodCatalog {
        BTreeMap::from([((IMPL.to_owned(), CONTRACT.to_owned()), ExactMethodCall {
            receiver_type_hash: type_hash.into(),
            receiver_mode: mode,
            signature: RecordCallSignature {
                parameters: vec![BodyType::Scalar(ScalarType::U64)],
                result: BodyType::Scalar(ScalarType::U64),
            },
        })])
    }

    fn literal_ir(order: [&str; 2]) -> Value {
        let members = order.iter().enumerate().map(|(index, name)| {
            let digit = char::from(b'1' + index as u8);
            json!([name, ["integer", "u64", digit.to_string()]])
        }).collect::<Vec<_>>();
        json!([["let", "p", {"record_literal": PIN, "fields": members}],
            ["return", {"field_access": ["var", "p"], "field": order[0]}]])
    }

    /// Identity: record revisions, member order and receiver roles are
    /// identity; renaming the receiver binding is not.
    #[test]
    fn record_identity_tracks_revisions_members_and_roles() {
        let project = |type_hash: &str| project_record_ir(
            &[], BodyType::Scalar(ScalarType::U64),
            &literal_ir(["x", "y"]), &records(type_hash), &BTreeMap::new(),
        ).unwrap();
        // Distinct record revisions of the same shape hash differently.
        let first = project("55".repeat(32).as_str());
        let second = project("66".repeat(32).as_str());
        assert_ne!(first.body_hash().unwrap(), second.body_hash().unwrap());
        // The authored member order is identity: a permutation changes
        // BodyHash even though the member set matches the revision.
        let permuted = project_record_ir(
            &[], BodyType::Scalar(ScalarType::U64),
            &literal_ir(["y", "x"]),
            &records("55".repeat(32).as_str()), &BTreeMap::new(),
        ).unwrap();
        assert_ne!(first.body_hash().unwrap(), permuted.body_hash().unwrap());
        // Renaming the receiver binding preserves BodyHash.
        let around = |local: &str| project_record_ir(
            &[], BodyType::Scalar(ScalarType::U64),
            &json!([["let", local, {"record_literal": PIN, "fields":
                [["x", ["integer", "u64", "1"]], ["y", ["integer", "u64", "2"]]]}],
                ["return", {"field_access": ["var", local], "field": "x"}]]),
            &records("55".repeat(32).as_str()), &BTreeMap::new(),
        ).unwrap();
        assert_eq!(around("p").body_hash().unwrap(), around("point").body_hash().unwrap());

        // The receiver ownership role is identity: the same call through an
        // owned value and through a shared borrow hash differently.
        let call = |mode: &str| project_record_ir(
            &[("p".into(), BodyType::Record("55".repeat(32)))],
            BodyType::Scalar(ScalarType::U64),
            &json!([["return", {"method_call": {"receiver": ["var", "p"],
                "receiver_mode": mode,
                "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT},
                "arguments": [["integer", "u64", "3"]]}}]]),
            &records("55".repeat(32).as_str()), &shift_method("55".repeat(32).as_str(), ReceiverMode::Shared),
        ).unwrap();
        assert_ne!(call("owned").body_hash().unwrap(), call("shared").body_hash().unwrap());
    }

    /// Admission fails closed on every unauthorized or mismatched form.
    #[test]
    fn record_admission_fails_closed() {
        let type_hash = "55".repeat(32);
        let project = |ir: &Value| project_record_ir(
            &[("p".into(), BodyType::Record(type_hash.clone()))],
            BodyType::Scalar(ScalarType::U64), ir,
            &records(type_hash.as_str()), &shift_method(type_hash.as_str(), ReceiverMode::Shared),
        );
        // Extra, unknown and missing members fail closed.
        assert!(project(&json!([["return", {"record_literal": PIN, "fields":
            [["x", ["integer", "u64", "1"]], ["y", ["integer", "u64", "2"]],
             ["z", ["integer", "u64", "3"]]]}]])).is_err());
        assert!(project(&json!([["return", {"record_literal": PIN, "fields":
            [["x", ["integer", "u64", "1"]], ["w", ["integer", "u64", "2"]]]}]])).is_err());
        assert!(project(&json!([["return", {"record_literal": PIN, "fields":
            [["x", ["integer", "u64", "1"]]]}]]), ).is_err());
        assert!(project(&json!([["return", {"record_literal": PIN, "fields":
            [["x", ["integer", "u64", "1"]], ["x", ["integer", "u64", "2"]]]}]]), ).is_err());
        // Unresolvable pins and unknown members fail closed.
        assert!(project(&json!([["return", {"record_literal": OTHER_PIN, "fields":
            [["x", ["integer", "u64", "1"]], ["y", ["integer", "u64", "2"]]]}]])).is_err());
        assert!(project(&json!([["return", {"field_access": ["var", "p"], "field": "z"}]])).is_err());
        assert!(project(&json!([["return", {"field_access": ["integer", "u64", "1"], "field": "x"}]])).is_err());
        // Receiver revision and ownership-role mismatches fail closed.
        let other_revision = shift_method("66".repeat(32).as_str(), ReceiverMode::Shared);
        let mismatched = BTreeMap::from([((IMPL.to_owned(), CONTRACT.to_owned()),
            other_revision[&(IMPL.to_owned(), CONTRACT.to_owned())].clone())]);
        assert!(project_record_ir(
            &[("p".into(), BodyType::Record(type_hash.clone()))],
            BodyType::Scalar(ScalarType::U64),
            &json!([["return", {"method_call": {"receiver": ["var", "p"],
                "receiver_mode": "owned",
                "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT},
                "arguments": [["integer", "u64", "3"]]}}]]),
            &records(type_hash.as_str()), &mismatched,
        ).is_err());
        let exclusive = BTreeMap::from([((IMPL.to_owned(), CONTRACT.to_owned()), ExactMethodCall {
            receiver_type_hash: type_hash.clone(),
            receiver_mode: ReceiverMode::Exclusive,
            signature: RecordCallSignature {
                parameters: vec![], result: BodyType::Scalar(ScalarType::U64),
            },
        })]);
        assert!(project_record_ir(
            &[("p".into(), BodyType::Record(type_hash.clone()))],
            BodyType::Scalar(ScalarType::U64),
            &json!([["return", {"method_call": {"receiver": ["var", "p"],
                "receiver_mode": "shared",
                "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT},
                "arguments": []}}]]),
            &records(type_hash.as_str()), &exclusive,
        ).is_err());
        // Unresolved method pins and mistyped arguments fail closed.
        assert!(project(&json!([["return", {"method_call": {"receiver": ["var", "p"],
            "receiver_mode": "owned",
            "reference": {"impl_hash": OTHER_PIN, "required_contract_hash": CONTRACT},
            "arguments": [["integer", "u64", "3"]]}}]])).is_err());
        assert!(project(&json!([["return", {"method_call": {"receiver": ["var", "p"],
            "receiver_mode": "owned",
            "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT},
            "arguments": [["bool", true]]}}]])).is_err());
        // Resource records are not constructible as literals.
        let mut resource = point_revision(type_hash.as_str());
        resource.constructible = false;
        let guarded = BTreeMap::from([(PIN.to_owned(), resource)]);
        let guarded_error = project_record_ir(
            &[], BodyType::Scalar(ScalarType::U64),
            &literal_ir(["x", "y"]), &guarded, &BTreeMap::new(),
        ).unwrap_err();
        assert!(guarded_error.to_string()
            .contains("resource record construction requires resource acquisition"));

        // The authorized record builder fails closed on missing rows,
        // variant declarations, constant members and ambiguous type hashes.
        let declaration = json!({"name": "example.Point", "parents": [],
            "fields": [{"name": "x", "type": "U64"}, {"name": "y", "type": "U64"}],
            "copy_policy": "copyable"});
        let structures = BTreeMap::from([
            (PIN.to_owned(), json!({"struct_impl_hash": PIN, "type_hash": type_hash,
                "canonical_declaration": declaration})),
        ]);
        assert!(build_exact_record_catalog(&structures, &[OTHER_PIN.to_owned()], |_| Ok(())).is_err());
        assert!(build_exact_record_catalog(&structures, &["short".to_owned()], |_| Ok(())).is_err());
        let unadmitted = |revision: &ExactRecordRevision| {
            Err(crate::Error::Invalid(format!("unadmitted {}", revision.type_hash)))
        };
        assert!(build_exact_record_catalog(&structures, &[PIN.to_owned()], unadmitted).is_err());
        assert!(build_exact_record_catalog(&BTreeMap::new(), &[PIN.to_owned()], |_| Ok(())).is_err());
        // Two declarations sharing one type hash are ambiguous.
        let twin = json!({"name": "example.Pair", "parents": [],
            "fields": [{"name": "x", "type": "U64"}, {"name": "y", "type": "U64"}],
            "copy_policy": "copyable"});
        let twin_pin = OTHER_PIN.to_owned();
        let shared = BTreeMap::from([
            (PIN.to_owned(), json!({"struct_impl_hash": PIN, "type_hash": type_hash,
                "canonical_declaration": declaration})),
            (twin_pin.clone(), json!({"struct_impl_hash": twin_pin, "type_hash": type_hash,
                "canonical_declaration": twin})),
        ]);
        let ambiguous = build_exact_record_catalog(&shared, &[PIN.to_owned(), twin_pin], |_| Ok(()));
        assert!(ambiguous.unwrap_err().to_string().contains("ambiguous exact record revision type hash"));
        // A variant (enum) declaration is not a C record revision.
        let variant = serde_json::from_value::<crate::structure::Declaration>(json!({
            "name": "example.Choice", "parents": [], "fields": [], "copy_policy": "copyable",
            "variants": [{"name": "Nothing", "payload": []}],
        })).unwrap();
        let (row, _) = variant.rows(|_| unreachable!("no members")).unwrap();
        assert!(build_exact_record_catalog(&BTreeMap::from([(
            PIN.to_owned(), row,
        )]), &[PIN.to_owned()], |_| Ok(())).is_err());
    }

    /// The authorized receiver-call builder resolves the declared receiver
    /// revision and mode from the pinned implementation's own signature row,
    /// and fails closed on foreign pins, nonidentical contracts and borrowed
    /// non-receiver parameters.
    #[test]
    fn method_catalog_resolves_declared_receiver_from_authorized_rows() {
        use crate::semantic_identity::SemanticFunction;
        let mut package = crate::Package::empty(crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let type_hash = "55".repeat(32);
        let declaration = json!({"name": "example.Point", "parents": [],
            "fields": [{"name": "x", "type": "U64"}, {"name": "y", "type": "U64"}],
            "copy_policy": "copyable"});
        let structures = BTreeMap::from([
            (PIN.to_owned(), json!({"struct_impl_hash": PIN, "type_hash": type_hash,
                "canonical_declaration": declaration})),
        ]);
        let receiver = json!({"struct_impl_hash": PIN});
        let typed = json!({"parameters": [
            {"name": "self", "type": {"borrow": "shared", "type": receiver.clone()}},
            {"name": "delta", "type": "U64"}], "result": "U64"});
        let signature = package.stage_function_signature(&typed).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body:
            ScalarBody::normalize(&[("delta".into(), BodyType::Scalar(ScalarType::U64))],
                BodyType::Scalar(ScalarType::U64),
                &[AuthoredStatement::Return(AuthoredExpression::Name("delta".into()))]).unwrap(),
        }).unwrap();
        let function = SemanticFunction::new(&signature, ast, CONTRACT, "", "").unwrap();
        let functions = BTreeMap::from([(function.impl_hash.clone(), function.to_row().unwrap())]);
        let signatures = package.tables["function_signatures"].clone();
        let pins = vec![(function.impl_hash.clone(), CONTRACT.to_owned())];
        let catalog = build_exact_method_call_catalog(&package.manifest, &functions,
            &signatures, &structures, &pins, ("", ""), |_| Ok(())).unwrap();
        let entry = &catalog[&(function.impl_hash.clone(), CONTRACT.to_owned())];
        assert_eq!(entry.receiver_type_hash, type_hash);
        assert_eq!(entry.receiver_mode, ReceiverMode::Shared);
        assert_eq!(entry.signature, RecordCallSignature {
            parameters: vec![BodyType::Scalar(ScalarType::U64)],
            result: BodyType::Scalar(ScalarType::U64),
        });

        // A nonidentical required contract needs verified compatibility.
        let other = vec![(function.impl_hash.clone(), "66".repeat(32))];
        assert!(build_exact_method_call_catalog(&package.manifest, &functions,
            &signatures, &structures, &other, ("", ""), |_| Ok(())).is_err());
        // An unadmitted contract fails closed through the callback.
        assert!(build_exact_method_call_catalog(&package.manifest, &functions,
            &signatures, &structures, &pins, ("", ""),
            |_| Err(crate::Error::Invalid("unadmitted contract".into()))).is_err());
        // A borrowed non-receiver parameter fails closed.
        let borrowed = json!({"parameters": [
            {"name": "self", "type": receiver.clone()},
            {"name": "peer", "type": {"borrow": "exclusive", "type": receiver.clone()}}],
            "result": "U64"});
        let borrowed_signature = package.stage_function_signature(&borrowed).unwrap();
        let borrowed_ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body:
            ScalarBody::normalize(&[("self".into(), BodyType::Record(type_hash.clone())),
                ("peer".into(), BodyType::Record(type_hash.clone()))],
                BodyType::Scalar(ScalarType::U64),
                &[AuthoredStatement::Return(AuthoredExpression::Integer {
                    ty: ScalarType::U64, value: "0".into() })]).unwrap(),
        }).unwrap();
        let borrowed_function = SemanticFunction::new(&borrowed_signature, borrowed_ast,
            CONTRACT, "", "").unwrap();
        let borrowed_functions = BTreeMap::from([
            (borrowed_function.impl_hash.clone(), borrowed_function.to_row().unwrap())]);
        let borrowed_signatures = package.tables["function_signatures"].clone();
        assert!(build_exact_method_call_catalog(&package.manifest, &borrowed_functions,
            &borrowed_signatures, &structures,
            &[(borrowed_function.impl_hash.clone(), CONTRACT.to_owned())], ("", ""), |_| Ok(()))
            .unwrap_err().to_string().contains("record borrows are admitted only as the receiver"));
    }

    /// Byte-exact BodyHash vectors for the record fragment: a field access
    /// over a record-typed parameter and a receiver call with its typed
    /// ownership role, cross-checked with an independent Python SHA-256
    /// script over the canonical JSON structure.
    #[test]
    fn record_hash_vectors_match_independent_sha256() {
        // The canonical bytes were reconstructed and hashed independently of
        // Rust with the following Python script (canonical JSON with sorted
        // keys over the exact serde structure, domain-separated BodyHash):
        //
        //   import hashlib, json
        //   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
        //   def bh(e): return hashlib.sha256(
        //       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        //   th = "77ee" * 16
        //   impl = "33cc" * 16
        //   contract = "44dd" * 16
        //   a = {"body": {"parameters": ["Record_" + th], "result": "u64", "statements": [
        //       {"id": 1, "initializer": {"base": {"id": 0, "kind": "binding"},
        //           "field": "x", "kind": "field_access", "ty": "u64"},
        //           "kind": "let", "ty": "u64"},
        //       {"kind": "return", "value": {"id": 1, "kind": "binding"}}]},
        //       "encoding_version": 1}
        //   assert bh(a) == "bed1234ceea3de1ab99ecf38300501257c1f66d35fbba412e2297ea4a82d0e5a"
        //   b = {"body": {"parameters": ["Record_" + th], "result": "u64", "statements": [
        //       {"kind": "return", "value": {"arguments": [
        //           {"kind": "integer", "ty": "u64", "value": "3"}],
        //           "kind": "method_call", "receiver": {"id": 0, "kind": "binding"},
        //           "receiver_mode": "owned",
        //           "reference": {"impl_hash": impl, "required_contract_hash": contract},
        //           "signature": {"parameters": ["u64"], "result": "u64"}}}]},
        //       "encoding_version": 1}
        //   assert bh(b) == "333399ec3591e2bb435b0978c22c7362d1b3f1db4d2b57cd86a4a34801f47867"
        let type_hash = "77ee".repeat(16);
        let field_access = project_record_ir(
            &[("p".into(), BodyType::Record(type_hash.clone()))],
            BodyType::Scalar(ScalarType::U64),
            &json!([["let", "w", {"field_access": ["var", "p"], "field": "x"}],
                ["return", ["var", "w"]]]),
            &records(type_hash.as_str()), &BTreeMap::new(),
        ).unwrap();
        assert_eq!(field_access.body_hash().unwrap(),
            "bed1234ceea3de1ab99ecf38300501257c1f66d35fbba412e2297ea4a82d0e5a");
        let call = project_record_ir(
            &[("p".into(), BodyType::Record(type_hash.clone()))],
            BodyType::Scalar(ScalarType::U64),
            &json!([["return", {"method_call": {"receiver": ["var", "p"],
                "receiver_mode": "owned",
                "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT},
                "arguments": [["integer", "u64", "3"]]}}]]),
            &records(type_hash.as_str()), &shift_method(type_hash.as_str(), ReceiverMode::Shared),
        ).unwrap();
        assert_eq!(call.body_hash().unwrap(),
            "333399ec3591e2bb435b0978c22c7362d1b3f1db4d2b57cd86a4a34801f47867");

        // The historical scalar, sum and float identities are unchanged by
        // the record extension.
        let scalar = project_scalar_ir(&[], ScalarType::I64,
            &json!([["return", ["bin", "+", ["i64", 1], ["i64", 2]]]])).unwrap();
        let bytes = encode_body(&serde_json::to_value(AstEnvelope {
            encoding_version: 1, body: scalar,
        }).unwrap()).unwrap();
        assert_eq!(decode_body(&bytes).unwrap()["body"]["parameters"], json!([]));
    }

    /// Strict wire parsing for the record nodes: unknown fields, malformed
    /// hashes, duplicate members and alternate role spellings fail closed,
    /// and the record bodies round-trip byte-exactly.
    #[test]
    fn record_wire_is_strict_and_byte_exact() {
        let type_hash = "55".repeat(32);
        let body = project_record_ir(
            &[("p".into(), BodyType::Record(type_hash.clone()))],
            BodyType::Scalar(ScalarType::U64),
            &json!([["return", {"method_call": {"receiver": ["var", "p"],
                "receiver_mode": "owned",
                "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT},
                "arguments": [["integer", "u64", "3"]]}}]]),
            &records(type_hash.as_str()), &shift_method(type_hash.as_str(), ReceiverMode::Shared),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "method_call", "receiver": {"id": 0, "kind": "binding"},
                "receiver_mode": "owned",
                "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT},
                "signature": {"parameters": ["u64"], "result": "u64"},
                "arguments": [{"kind": "integer", "ty": "u64", "value": "3"}]}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        for mutation in [
            json!({"kind": "method_call", "receiver": {"id": 0, "kind": "binding"},
                "receiver_mode": "owned",
                "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT},
                "signature": {"parameters": ["u64"], "result": "u64"},
                "arguments": [{"kind": "integer", "ty": "u64", "value": "3"}],
                "extra": true}),
            json!({"kind": "method_call", "receiver": {"id": 0, "kind": "binding"},
                "receiver_mode": "borrowed",
                "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT},
                "signature": {"parameters": ["u64"], "result": "u64"},
                "arguments": [{"kind": "integer", "ty": "u64", "value": "3"}]}),
            json!({"kind": "method_call", "receiver": {"id": 0, "kind": "binding"},
                "receiver_mode": "owned",
                "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT,
                    "version": "01".repeat(32)},
                "signature": {"parameters": ["u64"], "result": "u64"},
                "arguments": [{"kind": "integer", "ty": "u64", "value": "3"}]}),
            json!({"kind": "method_call", "receiver": {"id": 0, "kind": "binding"},
                "receiver_mode": "owned",
                "reference": {"impl_hash": IMPL, "required_contract_hash": CONTRACT},
                "signature": {"parameters": ["Option<u64>"], "result": "u64"},
                "arguments": [{"kind": "option_none", "payload": "u64"}]}),
        ] {
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"] = mutation.clone();
            assert!(encode_body(&bad).is_err(), "{mutation}");
        }

        let literal = project_record_ir(
            &[], BodyType::Scalar(ScalarType::U64),
            &literal_ir(["x", "y"]), &records(type_hash.as_str()),
            &BTreeMap::new(),
        ).unwrap();
        let literal_ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: literal }).unwrap();
        assert_eq!(literal_ast["body"]["statements"][0]["initializer"],
            json!({"kind": "record_literal", "type_hash": type_hash, "fields": [
                {"name": "x", "ty": "u64", "value": {"kind": "integer", "ty": "u64", "value": "1"}},
                {"name": "y", "ty": "u64", "value": {"kind": "integer", "ty": "u64", "value": "2"}}]}));
        assert_eq!(decode_body(&encode_body(&literal_ast).unwrap()).unwrap(), literal_ast);
        // The library validator checks node structure; member membership
        // against the revision is the resolver's admission obligation. It
        // rejects mistyped member values, invalid member names and unknown
        // fields, and the projection rejects unknown members.
        for mutation in [
            json!({"kind": "record_literal", "type_hash": "short", "fields": [
                {"name": "x", "ty": "u64", "value": {"kind": "integer", "ty": "u64", "value": "1"}},
                {"name": "y", "ty": "u64", "value": {"kind": "integer", "ty": "u64", "value": "2"}}]}),
            json!({"kind": "record_literal", "type_hash": type_hash, "fields": [
                {"name": "x", "ty": "u64", "value": {"kind": "bool", "value": true}},
                {"name": "y", "ty": "u64", "value": {"kind": "integer", "ty": "u64", "value": "2"}}]}),
            json!({"kind": "record_literal", "type_hash": type_hash, "fields": [
                {"name": "9x", "ty": "u64", "value": {"kind": "integer", "ty": "u64", "value": "1"}},
                {"name": "y", "ty": "u64", "value": {"kind": "integer", "ty": "u64", "value": "2"}}]}),
            json!({"kind": "record_literal", "type_hash": type_hash, "fields": [
                {"name": "x", "ty": "u64", "value": {"kind": "integer", "ty": "u64", "value": "1"}},
                {"name": "y", "ty": "u64", "value": {"kind": "integer", "ty": "u64", "value": "2"}},
                {"name": "x", "ty": "u64", "value": {"kind": "integer", "ty": "u64", "value": "3"}}]}),
        ] {
            let mut bad = literal_ast.clone();
            bad["body"]["statements"][0]["initializer"] = mutation.clone();
            assert!(encode_body(&bad).is_err(), "{mutation}");
        }
    }

    /// The exact record body surface: the `Record_<hash>` spelling round
    /// trips on parameters, results and let bindings; malformed spellings
    /// and record sum payloads fail closed; non-ordinary callable forms
    /// reject record surfaces and forms.
    #[test]
    fn record_body_surface_admission() {
        let type_hash = "55".repeat(32);
        let spelling = format!("Record_{type_hash}");
        let ty: BodyType = serde_json::from_value(json!(spelling)).unwrap();
        assert_eq!(ty, BodyType::Record(type_hash.clone()));
        assert_eq!(serde_json::to_value(&ty).unwrap(), json!(spelling));
        for malformed in [
            "Record_".to_owned(), "Record_short".to_owned(), "Record_55".to_owned(),
            format!("Record_{}", "5G".repeat(31)),
            format!("record_{type_hash}"), format!("Record_{}", "AB".repeat(32)),
        ] {
            assert!(serde_json::from_value::<BodyType>(json!(malformed)).is_err(), "{malformed}");
        }
        // Record revisions are not sum payloads in this increment.
        assert!(serde_json::from_value::<BodyType>(json!(format!("Option<Record_{type_hash}>"))).is_err());
        // Record-typed parameters and locals decode through the wire form.
        let body = ScalarBody::normalize(
            &[("p".into(), BodyType::Record(type_hash.clone()))],
            BodyType::Scalar(ScalarType::U64),
            &[AuthoredStatement::Return(AuthoredExpression::FieldAccess {
                base: Box::new(AuthoredExpression::Name("p".into())),
                field: "x".into(),
                ty: BodyType::Scalar(ScalarType::U64),
            })],
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: body.clone() }).unwrap();
        assert_eq!(ast["body"]["parameters"], json!([spelling]));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Non-ordinary callable forms reject record surfaces and forms.
        assert!(body.clone().with_callable_form(ScalarCallableForm::Total).is_err());
        assert!(body.with_callable_form(ScalarCallableForm::OverflowOption).is_err());
    }
}

#[cfg(test)]
mod callable_ast_tests {
    use super::*;
    use serde_json::json;

    const IMPL: &str = "11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa11aa";
    const CONTRACT: &str = "22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb22bb";

    fn direct(value: AuthoredExpression) -> AuthoredExpression {
        AuthoredExpression::DirectCall {
            reference: DirectCall {
                impl_hash: IMPL.into(),
                required_contract_hash: CONTRACT.into(),
            },
            signature: ScalarCallSignature { parameters: vec![ScalarType::I64], result: ScalarType::I64 }.into(),
            arguments: vec![value],
        }
    }

    fn plain_call_body(parameter: &str) -> ScalarBody {
        ScalarBody::normalize(
            &[(parameter.into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Return(direct(AuthoredExpression::Name(parameter.into())))],
        ).unwrap()
    }

    fn callback_parameters() -> Vec<(String, BodyType)> {
        vec![
            ("cb".into(), BodyType::Callable { mutable: false, input: Box::new(BodyType::Scalar(ScalarType::I64)), result: Box::new(BodyType::boolean()) }),
            ("x".into(), BodyType::Scalar(ScalarType::I64)),
        ]
    }

    #[test]
    fn callable_kind_hashes_distinctly_with_equal_statements() {
        // Equal statement sets over one parameter list hash differently per
        // callable kind, exactly like the ordinary/total form discriminator.
        let sync = plain_call_body("x");
        let async_kind = sync.clone().with_callable_kind(ScalarCallableKind::Async).unwrap();
        let suspending = sync.clone().with_callable_kind(ScalarCallableKind::Suspending).unwrap();
        assert_ne!(sync.body_hash().unwrap(), async_kind.body_hash().unwrap());
        assert_ne!(async_kind.body_hash().unwrap(), suspending.body_hash().unwrap());
        assert_ne!(sync.body_hash().unwrap(), suspending.body_hash().unwrap());
        // The synchronous kind keeps the omitted default field byte for
        // byte; async and suspending spell it in the body envelope.
        let value = serde_json::to_value(&sync).unwrap();
        assert!(value.get("callable_kind").is_none());
        let value = serde_json::to_value(&async_kind).unwrap();
        assert_eq!(value["callable_kind"], json!("async"));
        let value = serde_json::to_value(&suspending).unwrap();
        assert_eq!(value["callable_kind"], json!("suspending"));
        // Unknown kind spellings fail closed on the wire.
        let mut unknown = serde_json::to_value(&async_kind).unwrap();
        unknown["callable_kind"] = json!("movable");
        assert!(serde_json::from_value::<ScalarBody>(unknown).is_err());
        // Total and overflow-option forms stay synchronous.
        let total = plain_call_body("x").with_callable_form(ScalarCallableForm::Total).unwrap();
        assert!(total.clone().with_callable_kind(ScalarCallableKind::Async).is_err());
        assert!(total.with_callable_kind(ScalarCallableKind::Suspending).is_err());
    }

    fn await_body(parameter: &str) -> ScalarBody {
        ScalarBody::normalize_with_callable_kind(
            &[(parameter.into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Return(AuthoredExpression::Await {
                operand: Box::new(direct(AuthoredExpression::Name(parameter.into()))),
            })],
            ScalarCallableKind::Async,
        ).unwrap()
    }

    #[test]
    fn await_position_is_identity_and_admission_is_fail_closed() {
        // The await node is identity: the same awaited call with and without
        // the await hash differently, and the plain call stays valid.
        let awaited = await_body("x");
        let plain = plain_call_body("x").with_callable_kind(ScalarCallableKind::Async).unwrap();
        assert_ne!(awaited.body_hash().unwrap(), plain.body_hash().unwrap());
        // Suspending bodies admit the await node too.
        assert!(awaited.clone().with_callable_kind(ScalarCallableKind::Suspending).is_ok());
        // Await outside async and suspending bodies fails closed.
        let sync = ScalarBody::normalize(
            &[("x".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Return(AuthoredExpression::Await {
                operand: Box::new(direct(AuthoredExpression::Name("x".into()))),
            })],
        ).unwrap_err();
        assert_eq!(sync.to_string(), "await requires an async or suspending body");
        // Scalar bindings are not live computations. A literal cannot
        // take the separate direct-call route either.
        for (operand, expected) in [
            (AuthoredExpression::Name("x".into()), "await requires a live computation binding"),
            (AuthoredExpression::Bool(false), "await requires a direct computation call operand"),
        ] {
            let unsupported = ScalarBody::normalize_with_callable_kind(
                &[("x".into(), BodyType::Scalar(ScalarType::I64))],
                BodyType::Scalar(ScalarType::I64),
                &[AuthoredStatement::Return(AuthoredExpression::Await {
                    operand: Box::new(operand),
                })],
                ScalarCallableKind::Async,
            ).unwrap_err();
            assert_eq!(unsupported.to_string(), expected);
        }
        // Await inside a closure fails closed regardless of the body kind.
        let in_closure = ScalarBody::normalize_with_callable_kind(
            &[("x".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Discard(AuthoredExpression::Closure {
                captures: vec![AuthoredCapture { name: "x".into(), mode: CaptureMode::Shared }],
                parameters: vec![],
                result: BodyType::Scalar(ScalarType::I64),
                statements: vec![AuthoredStatement::Return(AuthoredExpression::Await {
                    operand: Box::new(direct(AuthoredExpression::Name("x".into()))),
                })],
            }), AuthoredStatement::Return(AuthoredExpression::Name("x".into()))],
            ScalarCallableKind::Async,
        ).unwrap_err();
        assert_eq!(in_closure.to_string(), "await requires an async function body outside closures");
        // Codec round-trip stays byte-exact.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: AST_ENCODING_VERSION, body: awaited.clone() }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
    }

    fn callback_body(callee: &str, value: &str) -> ScalarBody {
        ScalarBody::normalize(
            &callback_parameters(),
            BodyType::boolean(),
            &[AuthoredStatement::Return(AuthoredExpression::CallbackCall {
                parameter: callee.into(),
                arguments: vec![AuthoredExpression::Name(value.into())],
            })],
        ).unwrap()
    }

    #[test]
    fn callback_calls_reference_signature_parameters_fail_closed() {
        let body = callback_body("cb", "x");
        // Renaming the callback parameter and its argument preserves
        // BodyHash; the projected result types the call site.
        let renamed = ScalarBody::normalize(
            &[("handler".into(), BodyType::Callable { mutable: false, input: Box::new(BodyType::Scalar(ScalarType::I64)), result: Box::new(BodyType::boolean()) }),
              ("value".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::boolean(),
            &[AuthoredStatement::Return(AuthoredExpression::CallbackCall {
                parameter: "handler".into(),
                arguments: vec![AuthoredExpression::Name("value".into())],
            })],
        ).unwrap();
        assert_eq!(body.body_hash().unwrap(), renamed.body_hash().unwrap());
        // A once-callable parameter admits exactly one call.
        let twice = ScalarBody::normalize(
            &callback_parameters(),
            BodyType::boolean(),
            &[AuthoredStatement::Discard(AuthoredExpression::CallbackCall {
                parameter: "cb".into(), arguments: vec![AuthoredExpression::Name("x".into())],
            }), AuthoredStatement::Return(AuthoredExpression::CallbackCall {
                parameter: "cb".into(), arguments: vec![AuthoredExpression::Name("x".into())],
            })],
        ).unwrap_err();
        assert_eq!(twice.to_string(), "a once-callable parameter admits exactly one call");
        // A repeated-call (CallableMut) parameter may be called twice and
        // hashes differently from the once-callable surface.
        let repeated = ScalarBody::normalize(
            &[("cb".into(), BodyType::Callable { mutable: true, input: Box::new(BodyType::Scalar(ScalarType::I64)), result: Box::new(BodyType::boolean()) }),
              ("x".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::boolean(),
            &[AuthoredStatement::Discard(AuthoredExpression::CallbackCall {
                parameter: "cb".into(), arguments: vec![AuthoredExpression::Name("x".into())],
            }), AuthoredStatement::Return(AuthoredExpression::CallbackCall {
                parameter: "cb".into(), arguments: vec![AuthoredExpression::Name("x".into())],
            })],
        ).unwrap();
        assert_ne!(repeated.body_hash().unwrap(), body.body_hash().unwrap());
        // Calling a name outside the signature parameters fails closed.
        let outside = ScalarBody::normalize(
            &callback_parameters(),
            BodyType::boolean(),
            &[AuthoredStatement::Return(AuthoredExpression::CallbackCall {
                parameter: "helper".into(),
                arguments: vec![AuthoredExpression::Name("x".into())],
            })],
        ).unwrap_err();
        assert_eq!(outside.to_string(), "unresolved callback parameter");
        // A call referencing a non-parameter binding id fails closed on the
        // wire: only the signature's callable parameters are admitted.
        let mut forged = serde_json::to_value(AstEnvelope { encoding_version: AST_ENCODING_VERSION, body }).unwrap();
        forged["body"]["statements"][0]["value"]["parameter"] = json!(7);
        assert!(AstEnvelope::decode(&serde_json::to_vec(&forged).unwrap()).is_err());
        // A scalar parameter is not callable: the marker is required.
        let scalar = ScalarBody::normalize(
            &[("cb".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::boolean(),
            &[AuthoredStatement::Return(AuthoredExpression::CallbackCall {
                parameter: "cb".into(), arguments: vec![AuthoredExpression::Name("cb".into())],
            })],
        ).unwrap_err();
        assert_eq!(scalar.to_string(), "callback call outside the signature parameters");
    }

    fn capture_body(parameter: &str, mode: CaptureMode) -> ScalarBody {
        ScalarBody::normalize(
            &[(parameter.into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Discard(AuthoredExpression::Closure {
                captures: vec![AuthoredCapture { name: parameter.into(), mode }],
                parameters: vec![],
                result: BodyType::Scalar(ScalarType::I64),
                statements: vec![AuthoredStatement::Return(direct(
                    AuthoredExpression::Name(parameter.into()),
                ))],
            }), AuthoredStatement::Return(AuthoredExpression::Name(parameter.into()))],
        ).unwrap()
    }

    #[test]
    fn capture_roles_are_identity_and_capture_happens_by_use() {
        // The typed ownership role is identity: the same closure over the
        // same binding with a different role hashes differently.
        let shared = capture_body("x", CaptureMode::Shared);
        let owned = capture_body("x", CaptureMode::Owned);
        let exclusive = capture_body("x", CaptureMode::Exclusive);
        assert_ne!(shared.body_hash().unwrap(), owned.body_hash().unwrap());
        assert_ne!(shared.body_hash().unwrap(), exclusive.body_hash().unwrap());
        assert_ne!(owned.body_hash().unwrap(), exclusive.body_hash().unwrap());
        // Renaming the captured variable preserves BodyHash.
        let renamed = capture_body("y", CaptureMode::Shared);
        assert_eq!(shared.body_hash().unwrap(), renamed.body_hash().unwrap());
        // An unused capture does not exist: capture happens by use, so a
        // declared capture the body never references fails closed.
        let unused = ScalarBody::normalize(
            &[("x".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Discard(AuthoredExpression::Closure {
                captures: vec![AuthoredCapture { name: "x".into(), mode: CaptureMode::Owned }],
                parameters: vec![],
                result: BodyType::Scalar(ScalarType::I64),
                statements: vec![AuthoredStatement::Return(direct(
                    AuthoredExpression::I64(7),
                ))],
            }), AuthoredStatement::Return(AuthoredExpression::Name("x".into()))],
        ).unwrap_err();
        assert_eq!(unused.to_string(), "closure captures a binding it never uses");
        // An outer reference without a declared capture fails closed.
        let undeclared = ScalarBody::normalize(
            &[("x".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Discard(AuthoredExpression::Closure {
                captures: vec![],
                parameters: vec![],
                result: BodyType::Scalar(ScalarType::I64),
                statements: vec![AuthoredStatement::Return(direct(
                    AuthoredExpression::Name("x".into())),
                )],
            }), AuthoredStatement::Return(AuthoredExpression::Name("x".into()))],
        ).unwrap_err();
        assert_eq!(
            undeclared.to_string(),
            "closure references an outer binding without a declared capture",
        );
        // Wire-level capture admissions fail closed: duplicates, unknown
        // scopes, unknown modes and unknown fields.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: AST_ENCODING_VERSION, body: shared }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let duplicate = json!({"kind": "closure",
            "captures": [{"id": 0, "mode": "owned"}, {"id": 0, "mode": "shared"}],
            "parameters": [], "result": "i64",
            "statements": [{"kind": "return", "value": {"kind": "i64", "value": 1}}]});
        let mut wire = ast.clone();
        wire["body"]["statements"][0]["initializer"] = duplicate;
        assert!(AstEnvelope::decode(&serde_json::to_vec(&wire).unwrap()).is_err());
        let mut outside = ast.clone();
        outside["body"]["statements"][0]["initializer"]["captures"] =
            json!([{"id": 99, "mode": "shared"}]);
        assert!(AstEnvelope::decode(&serde_json::to_vec(&outside).unwrap()).is_err());
        let mut mode = ast.clone();
        mode["body"]["statements"][0]["initializer"]["captures"] =
            json!([{"id": 0, "mode": "borrowed"}]);
        assert!(serde_json::from_value::<ScalarBody>(mode).is_err());
        let mut extra = ast.clone();
        extra["body"]["statements"][0]["initializer"]["captures"] =
            json!([{"id": 0, "mode": "shared", "extra": true}]);
        assert!(serde_json::from_value::<ScalarBody>(extra).is_err());
        // Noncanonical closure parameter identifiers fail closed.
        let mut parameter = ast.clone();
        parameter["body"]["statements"][0]["initializer"]["parameters"] =
            json!([{"id": 5, "ty": "i64"}]);
        assert!(AstEnvelope::decode(&serde_json::to_vec(&parameter).unwrap()).is_err());
    }

    #[test]
    fn callable_fragment_codec_round_trips_and_rejects_mutations() {
        // One body exercising the whole fragment: async kind, a discarded
        // shared-role capture closure with a typed parameter that calls the
        // repeated callback parameter, and an await of a direct computation
        // call whose value feeds the callback argument.
        let body = ScalarBody::normalize_with_callable_kind(
            &[("cb".into(), BodyType::Callable { mutable: true, input: Box::new(BodyType::Scalar(ScalarType::I64)), result: Box::new(BodyType::boolean()) }),
              ("x".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::boolean(),
            &[AuthoredStatement::Discard(AuthoredExpression::Closure {
                captures: vec![AuthoredCapture { name: "cb".into(), mode: CaptureMode::Shared }],
                parameters: vec![AuthoredClosureParameter {
                    name: "seed".into(), ty: BodyType::Scalar(ScalarType::I64),
                }],
                result: BodyType::boolean(),
                statements: vec![AuthoredStatement::Return(AuthoredExpression::CallbackCall {
                    parameter: "cb".into(),
                    arguments: vec![AuthoredExpression::Name("seed".into())],
                })],
            }), AuthoredStatement::Return(AuthoredExpression::CallbackCall {
                parameter: "cb".into(),
                arguments: vec![AuthoredExpression::Await {
                    operand: Box::new(direct(AuthoredExpression::Name("x".into()))),
                }],
            })],
            ScalarCallableKind::Async,
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: AST_ENCODING_VERSION, body: body.clone() }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Mutations fail closed on the wire: a callback call outside the
        // signature parameters, a mistyped callback argument, an await of a
        // non-call operand and a closure outside a discard position.
        for (index, mutation) in [
            json!({"kind": "callback_call", "parameter": 9, "arguments": [{"kind": "i64", "value": 1}]}),
            json!({"kind": "callback_call", "parameter": 1, "arguments": [{"kind": "i64", "value": 1}]}),
            json!({"kind": "callback_call", "parameter": 0, "arguments": [
                {"kind": "i64", "value": 1}, {"kind": "i64", "value": 2}]}),
            json!({"kind": "await", "operand": {"kind": "i64", "value": 1}}),
        ].into_iter().enumerate() {
            let mut bad = ast.clone();
            bad["body"]["statements"][1]["value"] = mutation.clone();
            assert!(AstEnvelope::decode(&serde_json::to_vec(&bad).unwrap()).is_err(), "{mutation}");
            let _ = index;
        }
        let mut closure_field = ast.clone();
        closure_field["body"]["statements"][0]["value"]["extra"] = json!(true);
        assert!(serde_json::from_value::<ScalarBody>(closure_field).is_err());
        let mut capture_extra = ast.clone();
        capture_extra["body"]["statements"][0]["value"]["captures"] =
            json!([{"id": 0, "mode": "owned", "role": "shared"}]);
        assert!(serde_json::from_value::<ScalarBody>(capture_extra).is_err());
        // A closure bound to a typed local conflates the closure with its
        // result type and fails closed.
        let bound = ScalarBody::normalize_with_callable_kind(
            &[("x".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Let {
                name: "f".into(),
                ty: BodyType::Scalar(ScalarType::I64),
                initializer: AuthoredExpression::Closure {
                    captures: vec![],
                    parameters: vec![],
                    result: BodyType::Scalar(ScalarType::I64),
                    statements: vec![AuthoredStatement::Return(direct(
                        AuthoredExpression::Name("x".into()),
                    ))],
                },
            }, AuthoredStatement::Return(AuthoredExpression::Name("x".into()))],
            ScalarCallableKind::Async,
        ).unwrap_err();
        assert_eq!(
            bound.to_string(),
            "closures are admitted only as discarded statements in this increment",
        );
        // The wire spelling of the callback marker is the exact signature
        // spelling, and generic payloads fail closed on decode.
        assert_eq!(ast["body"]["parameters"][0], json!("CallableMut<I64, Bool>"));
        let mut generic = ast.clone();
        generic["body"]["parameters"][0] = json!("CallableMut<Shared<T>, Bool>");
        assert!(serde_json::from_value::<ScalarBody>(generic).is_err());
        let mut nested = ast.clone();
        nested["body"]["parameters"][0] = json!("Callable<Callable<I64, Bool>, Bool>");
        assert!(serde_json::from_value::<ScalarBody>(nested).is_err());
    }

    #[test]
    fn await_and_capture_hash_vectors_match_independent_sha256() {
        // Vector A: an async body awaiting one direct call. Vector B: a
        // synchronous body whose closure captures one binding with the
        // shared role and calls the direct call with it. Both byte-exact
        // vectors were cross-checked with an independent Python
        // canonical-JSON SHA-256 script.
        let vector_a = await_body("x");
        assert_eq!(vector_a.body_hash().unwrap(),
            "2b55e50c99c7c4861c1a9c9b63e3fd793debd8237bde9efa8f004e5c83d95a80");
        let vector_b = capture_body("x", CaptureMode::Shared);
        assert_eq!(vector_b.body_hash().unwrap(),
            "34894a972ec21c91aeebd7a243afab2db6b33ded87c6d443b7cd66fd5aabd19a");
        // Renaming the captured binding leaves the vector's identity.
        assert_eq!(capture_body("y", CaptureMode::Shared).body_hash().unwrap(),
            "34894a972ec21c91aeebd7a243afab2db6b33ded87c6d443b7cd66fd5aabd19a");
    }
}

#[cfg(test)]
mod temporary_binding_tests {
    use super::*;
    use serde_json::json;

    /// The reserved base of the temporary identifier half-space.
    const TEMPORARY: u32 = 1 << 31;

    fn f64() -> BodyType {
        BodyType::Float(FloatType::F64)
    }

    fn word() -> BodyType {
        BodyType::Scalar(ScalarType::I64)
    }

    fn option_bool() -> BodyType {
        BodyType::Option(Box::new(BodyType::boolean()))
    }

    fn name(binding: &str) -> AuthoredExpression {
        AuthoredExpression::Name(binding.to_owned())
    }

    fn envelope(body: &ScalarBody) -> Value {
        serde_json::to_value(AstEnvelope { encoding_version: 1, body: body.clone() }).unwrap()
    }

    fn literal(digits: &str) -> Expression {
        Expression::FloatLiteral { ty: FloatType::F64, bits: encode_literal(FloatType::F64, digits).unwrap() }
    }

    // Float proof IR constructors: the spellings the source lowering emits.
    fn ir(statements: Value, tail: Value) -> Value {
        json!([statements, tail])
    }

    fn let_ir(binding: &str, annotation: Value, initializer: Value) -> Value {
        json!(["let", binding, annotation, initializer])
    }

    fn block_ir(statements: Value, tail: Value) -> Value {
        json!(["block", [statements, tail]])
    }

    fn float_ir(digits: &str) -> Value {
        json!(["float", "F64", digits])
    }

    fn value_if_ir(condition: Value, then: Value, otherwise: Value) -> Value {
        json!(["if", condition, then, otherwise])
    }

    fn value_match_ir(scrutinee: Value, arms: Value) -> Value {
        json!(["match", scrutinee, arms])
    }

    fn arm(pattern: Value, value: Value) -> Value {
        json!([pattern, [[], value]])
    }

    fn less_than_x() -> Value {
        json!(["binary", "<", json!(["name", "x"]), float_ir("1")])
    }

    /// `let <target>: F64 = if x < 1.0 { let <local> = 2.0; <local> + 3.0 }
    /// else { 4.0 }; <target> * 5.0` — the value-position if of a let
    /// initializer, with statements inside the then branch.
    fn value_if_fixture(local: &str, target: &str) -> Result<ScalarBody> {
        project_float_ir(
            &[("x".into(), f64())],
            f64(),
            &ir(
                json!([let_ir(target, json!("F64"), value_if_ir(
                    less_than_x(),
                    block_ir(
                        json!([let_ir(local, Value::Null, float_ir("2"))]),
                        json!(["binary", "+", json!(["name", local]), float_ir("3")]),
                    ),
                    float_ir("4"),
                ))]),
                json!(["binary", "*", json!(["name", target]), float_ir("5")]),
            ),
        )
    }

    /// `let y = if x < 1.0 { <then> } else { <otherwise> }; y` with literal
    /// branch values.
    fn plain_value_if(then: &str, otherwise: &str) -> Result<ScalarBody> {
        project_float_ir(
            &[("x".into(), f64())],
            f64(),
            &ir(
                json!([let_ir("y", Value::Null, value_if_ir(
                    less_than_x(),
                    block_ir(json!([]), float_ir(then)),
                    float_ir(otherwise),
                ))]),
                json!(["name", "y"]),
            ),
        )
    }

    /// The libc entry form: `let entry_present = match entry { Some(_) =>
    /// true, None => false }; entry_present` over `Option<Bool>`.
    fn entry_match_fixture(entry: &str, present: &str) -> Result<ScalarBody> {
        entry_match_with_arms(entry, present, json!([
            arm(json!(["some", ["wildcard"]]), json!(["bool", true])),
            arm(json!(["none"]), json!(["bool", false])),
        ]))
    }

    fn entry_match_with_arms(entry: &str, present: &str, arms: Value) -> Result<ScalarBody> {
        project_float_ir(
            &[(entry.into(), option_bool())],
            BodyType::boolean(),
            &ir(
                json!([let_ir(present, Value::Null, value_match_ir(json!(["name", entry]), arms))]),
                json!(["name", present]),
            ),
        )
    }

    /// The temporary of one branch-ending statement list.
    fn temporary(statements: &[Statement]) -> Option<(u32, BodyType)> {
        match statements.last()? {
            Statement::TempLet { id, ty, .. } => Some((*id, ty.clone())),
            _ => None,
        }
    }

    /// A value-position if lowers into the statement form: the if statement
    /// joins a temporary in the upper identifier half-space, the consuming
    /// let reads that temporary, and the identity is spelling-independent
    /// while branch order stays part of it.
    #[test]
    fn value_if_lowers_to_a_statement_join_over_a_temporary() {
        let body = value_if_fixture("t", "y").unwrap();
        match body.statements.as_slice() {
            [Statement::If { condition, then_branch, else_branch },
             Statement::Let { id, ty, initializer },
             Statement::Return { value }] => {
                assert!(matches!(condition,
                    Expression::FloatCompare { operator: Comparison::Less, .. }));
                assert!(matches!(then_branch.as_slice(),
                    [Statement::Let { id: 1, ty: local_type, initializer: first },
                     Statement::TempLet { id, ty: temp_type, initializer: Expression::FloatArithmetic {
                         operator: FloatOperator::Add, left, .. } }]
                    if *local_type == f64() && *temp_type == f64()
                        && *first == literal("2.0")
                        && *id == TEMPORARY
                        && matches!(left.as_ref(), Expression::Binding { id: 1 })));
                assert!(matches!(else_branch.as_slice(),
                    [Statement::TempLet { id, ty, initializer }]
                    if *id == TEMPORARY && *ty == f64() && *initializer == literal("4.0")));
                assert_eq!((*id, ty.clone(), initializer.clone()),
                    (2, f64(), Expression::Binding { id: TEMPORARY }));
                assert!(matches!(value,
                    Expression::FloatArithmetic { operator: FloatOperator::Multiply, left, .. }
                    if matches!(left.as_ref(), Expression::Binding { id: 2 })));
            }
            other => panic!("expected a hoisted value-if join: {other:?}"),
        }
        let ast = envelope(&body);
        assert_eq!(ast["body"]["statements"][0]["then_branch"][1]["kind"], json!("temp_let"));
        assert_eq!(ast["body"]["statements"][0]["then_branch"][1]["id"], json!(TEMPORARY));
        assert_eq!(ast["body"]["statements"][1]["initializer"]["id"], json!(TEMPORARY));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast,
            "the temporary join round-trips byte-exactly through the strict codec");
        // Renaming the local and the target preserves the identity.
        let hash = body.body_hash().unwrap();
        assert_eq!(value_if_fixture("u", "z").unwrap().body_hash().unwrap(), hash);
        assert_ne!(plain_value_if("1", "2").unwrap().body_hash().unwrap(),
            plain_value_if("2", "1").unwrap().body_hash().unwrap(),
            "swapping the branches changes the identity");
    }

    /// Nested and sequential value forms number their temporaries in
    /// traversal order at the join statements: the outer join comes before
    /// the inner one, sequential joins count up, and two temporaries never
    /// merge. Moving a form to another position changes the identity.
    #[test]
    fn temporaries_are_numbered_deterministically_and_never_merge() {
        let nested = project_float_ir(
            &[],
            f64(),
            &ir(
                json!([let_ir("y", Value::Null, value_if_ir(
                    json!(["bool", true]),
                    block_ir(json!([]), float_ir("1")),
                    value_if_ir(
                        json!(["bool", false]),
                        block_ir(json!([]), float_ir("2")),
                        float_ir("3"),
                    ),
                ))]),
                json!(["name", "y"]),
            ),
        )
        .unwrap();
        let [Statement::If { then_branch, else_branch, .. },
            Statement::Let { id, initializer, .. },
            Statement::Return { .. }] = nested.statements.as_slice() else {
            panic!("expected a hoisted nested value-if: {:?}", nested.statements)
        };
        assert_eq!(temporary(then_branch), Some((TEMPORARY, f64())));
        let [Statement::If { then_branch: inner_then, else_branch: inner_else, .. },
            Statement::TempLet { id: outer, initializer: outer_value, .. }] =
            else_branch.as_slice() else {
            panic!("expected the else-if chain inside the else branch: {else_branch:?}")
        };
        let inner = TEMPORARY + 1;
        assert_eq!(temporary(inner_then), Some((inner, f64())));
        assert_eq!(temporary(inner_else), Some((inner, f64())));
        assert_eq!((*outer, outer_value.clone()),
            (TEMPORARY, Expression::Binding { id: inner }));
        assert_eq!((*id, initializer.clone()), (0, Expression::Binding { id: TEMPORARY }));
        // Sequential value forms count up in statement order.
        let sequential = |first: &str, second: &str| {
            project_float_ir(
                &[("c".into(), BodyType::boolean())],
                f64(),
                &ir(
                    json!([
                        let_ir("a", Value::Null, value_if_ir(
                            json!(["name", "c"]),
                            block_ir(json!([]), float_ir(first)),
                            float_ir("0"),
                        )),
                        let_ir("b", Value::Null, value_if_ir(
                            json!(["name", "c"]),
                            block_ir(json!([]), float_ir(second)),
                            float_ir("0"),
                        )),
                    ]),
                    json!(["binary", "+", json!(["name", "a"]), json!(["name", "b"])]),
                ),
            )
            .unwrap()
        };
        let sequential_body = sequential("1", "2");
        let [Statement::If { then_branch: first_then, .. },
            Statement::Let { initializer: first, .. },
            Statement::If { then_branch: second_then, .. },
            Statement::Let { initializer: second, .. },
            Statement::Return { .. }] = sequential_body.statements.as_slice() else {
            panic!("expected two sequential joins")
        };
        assert_eq!(temporary(first_then), Some((TEMPORARY, f64())));
        assert_eq!(temporary(second_then), Some((TEMPORARY + 1, f64())));
        assert_eq!(first, &Expression::Binding { id: TEMPORARY });
        assert_eq!(second, &Expression::Binding { id: TEMPORARY + 1 });
        assert_ne!(sequential("1", "2").body_hash().unwrap(),
            sequential("2", "1").body_hash().unwrap(),
            "moving a value form to another position changes the identity");
    }

    /// A value-position if in an operand position hoists before the
    /// statement and the operand reads the temporary. A name evaluated
    /// earlier stays in place — reading an immutable binding later is
    /// unobservable — while an earlier operand with effects fails closed
    /// because hoisting would move the control flow in front of it.
    #[test]
    fn operand_position_hoists_and_keeps_the_evaluation_order() {
        let value_if = value_if_ir(
            json!(["bool", true]),
            block_ir(json!([]), float_ir("1")),
            float_ir("2"),
        );
        let leading = project_float_ir(
            &[("x".into(), f64())],
            f64(),
            &ir(json!([]), json!(["binary", "*", value_if.clone(), json!(["name", "x"])])),
        )
        .unwrap();
        assert!(matches!(leading.statements.as_slice(),
            [Statement::If { .. }, Statement::Return { value: Expression::FloatArithmetic {
                operator: FloatOperator::Multiply, left, .. } }]
            if matches!(left.as_ref(), Expression::Binding { id } if *id == TEMPORARY)));
        let trailing = project_float_ir(
            &[("x".into(), f64())],
            f64(),
            &ir(json!([]), json!(["binary", "*", json!(["name", "x"]), value_if])),
        )
        .unwrap();
        assert!(matches!(trailing.statements.as_slice(),
            [Statement::If { .. }, Statement::Return { value: Expression::FloatArithmetic {
                operator: FloatOperator::Multiply, right, .. } }]
            if matches!(right.as_ref(), Expression::Binding { id } if *id == TEMPORARY)));
        // The order rule on the authored tree, independent of the float
        // adapter: the effectful operand may follow the value form but not
        // precede it.
        let effectful = || AuthoredExpression::CheckedArithmetic {
            operator: CheckedArithmetic::Add,
            left: Box::new(AuthoredExpression::I64(1)),
            right: Box::new(AuthoredExpression::I64(2)),
        };
        let value_form = || AuthoredExpression::ValueIf {
            ty: word(),
            condition: Box::new(name("flag")),
            then_statements: Vec::new(),
            then_value: Box::new(name("p")),
            else_statements: Vec::new(),
            else_value: Box::new(AuthoredExpression::I64(0)),
        };
        let parameters = [("flag".to_owned(), BodyType::boolean()), ("p".to_owned(), word())];
        let after = ScalarBody::normalize(
            &parameters,
            word(),
            &[AuthoredStatement::Return(AuthoredExpression::CheckedArithmetic {
                operator: CheckedArithmetic::Add,
                left: Box::new(value_form()),
                right: Box::new(effectful()),
            })],
        )
        .unwrap();
        assert!(matches!(after.statements.as_slice(),
            [Statement::If { .. }, Statement::Return { value: Expression::CheckedArithmetic {
                operator: CheckedArithmetic::Add, left, .. } }]
            if matches!(left.as_ref(), Expression::Binding { id } if *id == TEMPORARY)));
        let before = ScalarBody::normalize(
            &parameters,
            word(),
            &[AuthoredStatement::Return(AuthoredExpression::CheckedArithmetic {
                operator: CheckedArithmetic::Add,
                left: Box::new(effectful()),
                right: Box::new(value_form()),
            })],
        )
        .expect_err("an effectful operand before a value form must fail closed");
        assert!(before.to_string().contains("cannot follow an operand with effects"), "{before}");
        // A value form that only joins a temporary never lets the body exit.
        let unexiting = ScalarBody::normalize(&parameters, word(), &[AuthoredStatement::Discard(value_form())])
            .expect_err("a body that only joins a temporary must fail closed");
        assert!(unexiting.to_string().contains("must exit on every path"), "{unexiting}");
    }

    #[test]
    fn word_if_hoists_only_across_total_bit_operations() {
        use AuthoredExpression as E;
        let ty = BodyType::Scalar(ScalarType::U32);
        let parameters = [("bits".to_owned(), ty.clone()), ("flag".to_owned(), BodyType::boolean())];
        let literal = |n: u32| E::Integer { ty: ScalarType::U32, value: n.to_string() };
        let shift = |count| E::WordShift {
            left_shift: true, operand: Box::new(name("bits")), count,
        };
        let mask = || E::Compare {
            operator: Comparison::NotEqual,
            left: Box::new(E::BitwiseAnd {
                left: Box::new(name("bits")), right: Box::new(literal(3)),
            }),
            right: Box::new(literal(0)),
        };
        let combine = |left, condition, then_statements, then_value| {
            ScalarBody::normalize(
                &parameters, ty.clone(),
                &[AuthoredStatement::Return(E::BitwiseOr {
                    left: Box::new(left),
                    right: Box::new(E::ValueIf {
                        ty: ty.clone(), condition: Box::new(condition),
                        then_statements, then_value: Box::new(then_value),
                        else_statements: vec![], else_value: Box::new(literal(0)),
                    }),
                })],
            )
        };
        for condition in [name("flag"), mask()] {
            let body = combine(shift(1), condition, vec![], literal(1)).unwrap();
            assert!(matches!(body.statements.as_slice(), [
                Statement::If { .. }, Statement::Return { value: Expression::BitwiseOr { left, right } }
            ] if matches!(left.as_ref(), Expression::WordShift { count: 1, .. })
                && **right == Expression::Binding { id: TEMPORARY }));
            assert_eq!(decode_body(&encode_body(&envelope(&body)).unwrap()).unwrap(), envelope(&body));
        }
        let invalid = combine(shift(32), mask(), vec![], literal(1)).unwrap_err();
        assert!(invalid.to_string().contains("literal shift count"), "{invalid}");

        let checked = || E::CheckedArithmetic {
            operator: CheckedArithmetic::Add,
            left: Box::new(name("bits")), right: Box::new(literal(1)),
        };
        let dynamic = E::DynamicWordShift {
            left_shift: false, operand: Box::new(name("bits")), count: Box::new(name("bits")),
        };
        let mutation = AuthoredStatement::Assign {
            place: AuthoredPlace::Local("bits".into()), compound: None, value: literal(7),
        };
        for refused in [
            combine(dynamic, mask(), vec![], literal(1)),
            combine(checked(), mask(), vec![], literal(1)),
            combine(shift(1), mask(), vec![mutation], literal(1)),
            combine(shift(1), mask(), vec![], checked()),
            combine(shift(1), E::Compare {
                operator: Comparison::Equal, left: Box::new(checked()), right: Box::new(literal(0)),
            }, vec![], literal(1)),
        ] {
            let error = refused.unwrap_err();
            assert!(error.to_string().contains("cannot follow an operand with effects"), "{error}");
        }
    }

    #[test]
    fn every_hoist_respects_earlier_residual_reads_and_effects() {
        use AuthoredExpression as E;
        let ty = BodyType::Scalar(ScalarType::U32);
        let literal = |n: u32| E::Integer { ty: ScalarType::U32, value: n.to_string() };
        let choose = |then_statements, n| E::ValueIf {
            ty: ty.clone(), condition: Box::new(name("flag")),
            then_statements, then_value: Box::new(literal(n)),
            else_statements: vec![], else_value: Box::new(literal(0)),
        };
        let write_bits = || choose(vec![AuthoredStatement::Assign {
            place: AuthoredPlace::Local("bits".into()), compound: None, value: literal(7),
        }], 0);
        let or = |left, right| E::BitwiseOr { left: Box::new(left), right: Box::new(right) };
        let xor = |left, right| E::BitwiseXor { left: Box::new(left), right: Box::new(right) };
        let shifted = E::WordShift { left_shift: true, operand: Box::new(name("bits")), count: 1 };
        let checked = E::CheckedArithmetic {
            operator: CheckedArithmetic::Add,
            left: Box::new(choose(vec![], 1)), right: Box::new(name("bits")),
        };
        let normalize = |value| ScalarBody::normalize(
            &[("flag".into(), BodyType::boolean())], ty.clone(),
            &[AuthoredStatement::Let {
                name: "bits".into(), ty: ty.clone(), initializer: literal(1),
            }, AuthoredStatement::Return(value)],
        );

        // With flag=true, moving the second conditional before the shift
        // changes ((1 << 1) | 1) ^ 0 = 3 to ((7 << 1) | 1) ^ 0 = 15.
        for value in [
            xor(or(shifted.clone(), choose(vec![], 1)), write_bits()),
            xor(name("bits"), write_bits()),
            xor(checked, choose(vec![], 2)),
        ] {
            let error = normalize(value).unwrap_err();
            assert!(error.to_string().contains("cannot follow an operand with effects"), "{error}");
        }

        // A completed conditional only leaves its immutable join binding.
        normalize(xor(choose(vec![], 1), write_bits())).unwrap();
        // Left-associated masks contain multiple independent pure joins.
        let masks = (0..15).fold(shifted, |left, i| or(left, choose(vec![], 1 << i)));
        let body = normalize(masks).unwrap();
        assert_eq!(body.statements.iter().filter(|s| matches!(s, Statement::If { .. })).count(), 15);
    }

    #[test]
    fn assignment_hoists_preserve_the_read_of_the_original_place() {
        use AuthoredExpression as E;
        use AuthoredStatement as S;
        let local = || AuthoredPlace::Local("bits".into());
        let select = |statements| E::ValueIf {
            ty: word(), condition: Box::new(name("flag")),
            then_statements: statements, then_value: Box::new(E::I64(1)),
            else_statements: vec![], else_value: Box::new(E::I64(0)),
        };
        let mutation = || select(vec![S::Assign {
            place: local(), compound: None, value: E::I64(7),
        }]);
        let assign = |place, compound, value| S::Assign { place, compound, value };
        let add = Some(CheckedArithmetic::Add);
        let normalize = |rhs| ScalarBody::normalize(
            &[("flag".into(), BodyType::boolean())], word(),
            &[S::Let { name: "bits".into(), ty: word(), initializer: E::I64(1) },
              assign(local(), add, rhs), S::Return(name("bits"))],
        );
        normalize(select(vec![])).unwrap();
        let error = normalize(mutation()).unwrap_err();
        assert!(error.to_string().contains("compound assignment read"), "{error}");

        let element = |index| AuthoredPlace::Element {
            base: Box::new(name("buffer")), index: Box::new(index),
        };
        let bad_index = assign(element(mutation()), None, E::I64(0));
        let bad_value = assign(element(name("bits")), None, mutation());
        assert!(check_value_forms(&[bad_index]).unwrap_err().to_string().contains("assignment base"));
        assert!(check_value_forms(&[bad_value]).unwrap_err().to_string().contains("element assignment"));
    }

    #[test]
    fn short_circuit_right_operands_never_hoist_even_nested_conditionals() {
        use AuthoredExpression as E;
        let right = || Box::new(E::LogicalNot {
            operand: Box::new(E::ValueIf {
                ty: BodyType::boolean(), condition: Box::new(name("flag")),
                then_statements: vec![AuthoredStatement::Discard(E::CheckedArithmetic {
                    operator: CheckedArithmetic::Divide,
                    left: Box::new(E::I64(1)), right: Box::new(E::I64(0)),
                })],
                then_value: Box::new(E::Bool(false)),
                else_statements: vec![], else_value: Box::new(E::Bool(true)),
            }),
        });
        let normalize = |value| ScalarBody::normalize(
            &[("flag".into(), BodyType::boolean())], BodyType::boolean(),
            &[AuthoredStatement::Return(value)],
        );
        for value in [
            E::LogicalAnd { left: Box::new(E::Bool(false)), right: right() },
            E::LogicalOr { left: Box::new(E::Bool(true)), right: right() },
        ] {
            let error = normalize(value).unwrap_err();
            assert!(error.to_string().contains("short-circuit operand"), "{error}");
        }
        // The left side is always evaluated.
        normalize(E::LogicalAnd { left: right(), right: Box::new(E::Bool(true)) }).unwrap();
    }

    /// The libc entry form lowers into a statement match whose arms end
    /// with the same temporary; the identity survives source renames and
    /// tracks the arm order, and pattern bindings keep their identifiers.
    #[test]
    fn initializer_match_lowers_to_a_temporary_join() {
        let body = entry_match_fixture("entry", "entry_present").unwrap();
        match body.statements.as_slice() {
            [Statement::Match { scrutinee, arms, .. },
             Statement::Let { id, ty, initializer },
             Statement::Return { value }] => {
                assert!(matches!(scrutinee, Expression::Binding { id: 0 }));
                assert_eq!(arms.len(), 2);
                assert!(matches!(&arms[0].pattern, Pattern::Some { payload }
                    if matches!(**payload, Pattern::Wildcard)));
                assert!(matches!(&arms[1].pattern, Pattern::None));
                assert!(matches!(arms[0].statements.as_slice(),
                    [Statement::TempLet { id, ty, initializer: Expression::Bool { value: true } }]
                    if *id == TEMPORARY && *ty == BodyType::boolean()));
                assert!(matches!(arms[1].statements.as_slice(),
                    [Statement::TempLet { id, initializer: Expression::Bool { value: false }, .. }]
                    if *id == TEMPORARY));
                assert_eq!((*id, ty.clone(), initializer.clone()),
                    (1, BodyType::boolean(), Expression::Binding { id: TEMPORARY }));
                assert!(matches!(value, Expression::Binding { id: 1 }));
            }
            other => panic!("expected a hoisted match join: {other:?}"),
        }
        let hash = body.body_hash().unwrap();
        assert_eq!(entry_match_fixture("item", "present").unwrap().body_hash().unwrap(), hash,
            "renaming the source bindings preserves the identity");
        let reversed = entry_match_with_arms(
            "entry",
            "entry_present",
            json!([
                arm(json!(["none"]), json!(["bool", false])),
                arm(json!(["some", ["wildcard"]]), json!(["bool", true])),
            ]),
        )
        .unwrap();
        assert_ne!(reversed.body_hash().unwrap(), hash, "arm order stays part of the identity");
        // A binding pattern arm keeps its identifier, numbered in arm order
        // like a statement match.
        let binding = entry_match_with_arms(
            "entry",
            "flag",
            json!([
                arm(json!(["some", ["bind", "value"]]), json!(["name", "value"])),
                arm(json!(["none"]), json!(["bool", false])),
            ]),
        )
        .unwrap();
        let [Statement::Match { arms, .. }, Statement::Let { id, .. }, Statement::Return { .. }] =
            binding.statements.as_slice() else {
            panic!("expected a match join: {:?}", binding.statements)
        };
        assert!(matches!(&arms[0].pattern, Pattern::Some { payload }
            if matches!(**payload, Pattern::Binding { id: 1 })));
        assert!(matches!(arms[0].statements.as_slice(),
            [Statement::TempLet { id, initializer: Expression::Binding { id: value }, .. }]
            if *id == TEMPORARY && *value == 1));
        assert_eq!(*id, 2);
    }

    /// Admission fails closed on every malformed join: a temporary in the
    /// wrong position, a branch or arm without the temporary, mismatched or
    /// noncanonical identifiers, identifiers outside their half-space, reads
    /// outside the live range, a branch of another type, and a non-strict
    /// wire spelling.
    #[test]
    fn temporary_joins_fail_closed() {
        let ast = envelope(&value_if_fixture("t", "y").unwrap());
        let then = ast["body"]["statements"][0]["then_branch"].clone();
        let rejected = |bad: Value, expected: &str| {
            let error = encode_body(&bad).expect_err("the malformed join must fail closed");
            assert!(error.to_string().contains(expected), "{error}");
        };
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["then_branch"] = json!([then[1], then[0], then[1]]);
        rejected(bad, "must be the last statement of its branch");
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["else_branch"] = json!([]);
        rejected(bad, "must end with the same temporary binding");
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["else_branch"][0]["id"] = json!(TEMPORARY + 1);
        rejected(bad, "must end with the same temporary binding");
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["then_branch"][1]["id"] = json!(TEMPORARY + 1);
        bad["body"]["statements"][0]["else_branch"][0]["id"] = json!(TEMPORARY + 1);
        rejected(bad, "noncanonical temporary identifier");
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["then_branch"][1]["id"] = json!(0);
        bad["body"]["statements"][0]["else_branch"][0]["id"] = json!(0);
        rejected(bad, "noncanonical temporary identifier");
        let mut bad = ast.clone();
        bad["body"]["statements"][1]["id"] = json!(TEMPORARY);
        rejected(bad, "noncanonical or mistyped local binding");
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["condition"]["right"] = json!({"kind": "binding", "id": TEMPORARY});
        rejected(bad, "binding outside lexical scope");
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["then_branch"][0]["initializer"] =
            json!({"kind": "binding", "id": TEMPORARY});
        rejected(bad, "binding outside lexical scope");
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["else_branch"] = json!([{
            "kind": "temp_let", "id": TEMPORARY, "ty": "u64",
            "initializer": {"kind": "integer", "ty": "u64", "value": "4"},
        }]);
        rejected(bad, "must end with the same temporary binding");
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["then_branch"] =
            json!([{"kind": "block", "statements": [then[1]]}]);
        bad["body"]["statements"][0]["else_branch"] = json!([{
            "kind": "block",
            "statements": [bad["body"]["statements"][0]["else_branch"][0].clone()],
        }]);
        rejected(bad, "must end a branch of an if or match statement");
        let mut bad = ast.clone();
        bad["body"]["statements"].as_array_mut().unwrap().insert(0, then[1].clone());
        rejected(bad, "must end a branch of an if or match statement");
        // Strict wire spellings.
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["then_branch"][1]["extra"] = json!(true);
        assert!(encode_body(&bad).is_err());
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["then_branch"][1]["kind"] = json!("temporary_let");
        assert!(encode_body(&bad).is_err());
        let mut bad = ast;
        bad["body"]["statements"][0]["then_branch"][1].as_object_mut().unwrap().remove("ty");
        assert!(encode_body(&bad).is_err());
        // The match join: an arm without the temporary, and a second arm
        // binding another identifier.
        let ast = envelope(&entry_match_fixture("entry", "entry_present").unwrap());
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["arms"][1]["statements"] = json!([]);
        rejected(bad, "must end with the same temporary binding");
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["arms"][1]["statements"][0]["id"] = json!(TEMPORARY + 1);
        rejected(bad, "must end with the same temporary binding");
        let mut bad = ast;
        bad["body"]["statements"][0]["arms"][0]["statements"][0]["id"] = json!(TEMPORARY + 1);
        bad["body"]["statements"][0]["arms"][1]["statements"][0]["id"] = json!(TEMPORARY + 1);
        rejected(bad, "noncanonical temporary identifier");
    }

    /// The value-form lowering fails closed where the form has no else
    /// branch, branches or arms without one shared type, a context type the
    /// branches disagree with, and a match that is not a closed sum or is
    /// not exhaustive.
    #[test]
    fn value_forms_fail_closed_without_a_total_join() {
        let error = |result: BodyType, body: Value| {
            project_float_ir(
                &[("x".into(), f64()), ("entry".into(), option_bool())],
                result,
                &body,
            )
            .expect_err("the value form must fail closed")
            .to_string()
        };
        let literal_if = |then: Value, otherwise: Value| {
            value_if_ir(json!(["bool", true]), block_ir(json!([]), then), otherwise)
        };
        // No else branch: a value position has no join without it.
        let without_else = json!(["if", json!(["bool", true]),
            block_ir(json!([]), float_ir("1")), Value::Null]);
        assert!(error(f64(), ir(json!([let_ir("y", Value::Null, without_else)]), json!(["name", "y"])))
            .contains("outside the admitted float fragment"));
        // Branches of different types never share a join type.
        assert!(error(f64(), ir(
            json!([let_ir("y", Value::Null, literal_if(float_ir("1"), json!(["bool", false])))]),
            json!(["name", "y"]),
        ))
        .contains("must share one type"));
        // A branch type that disagrees with the annotated context.
        assert!(error(f64(), ir(
            json!([let_ir("y", json!("F32"), literal_if(float_ir("1"), float_ir("2")))]),
            json!(["name", "y"]),
        ))
        .contains("must share the context type"));
        // Unsuffixed branch literals have no type context in an operand
        // position.
        let unsuffixed = value_if_ir(
            json!(["bool", true]),
            block_ir(json!([]), json!(["float", "", "1"])),
            json!(["float", "", "2"]),
        );
        assert!(error(f64(), ir(json!([]), json!(["binary", "*", unsuffixed, json!(["name", "x"])])))
            .contains("unsuffixed float literal"));
        let boolean = || BodyType::boolean();
        // A match over a non-sum scrutinee and a match with a missing arm.
        assert!(error(f64(), ir(
            json!([let_ir("y", Value::Null, value_match_ir(
                json!(["bool", true]), json!([arm(json!(["wildcard"]), float_ir("1"))])))]),
            json!(["name", "y"]),
        ))
        .contains("match requires an option or result scrutinee"));
        assert!(error(boolean(), ir(
            json!([let_ir("y", Value::Null, value_match_ir(
                json!(["name", "entry"]), json!([arm(json!(["none"]), json!(["bool", false]))])))]),
            json!(["name", "y"]),
        ))
        .contains("non-exhaustive"));
        // Arms of different value types.
        assert!(error(boolean(), ir(
            json!([let_ir("y", Value::Null, value_match_ir(json!(["name", "entry"]), json!([
                arm(json!(["some", ["wildcard"]]), json!(["bool", true])),
                arm(json!(["none"]), float_ir("1")),
            ])))]),
            json!(["name", "y"]),
        ))
        .contains("must share one type"));
        // An arm value that disagrees with the annotated context type.
        assert!(error(f64(), ir(
            json!([let_ir("y", json!("F64"), value_match_ir(json!(["name", "entry"]), json!([
                arm(json!(["some", ["wildcard"]]), float_ir("1")),
                arm(json!(["none"]), json!(["bool", false])),
            ])))]),
            json!(["name", "y"]),
        ))
        .contains("must share one type"));
    }

    /// Byte-exact BodyHash vectors for the two value forms, cross-checked
    /// with an independent Python SHA-256 script over the canonical JSON
    /// structure.
    #[test]
    fn temporary_join_hash_vectors_match_independent_sha256() {
        // The canonical bytes were reconstructed and hashed independently of
        // Rust with the following Python script (canonical JSON with sorted
        // keys over the exact serde structure, domain-separated BodyHash):
        //
        //   import hashlib, json
        //   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
        //   def bh(e): return hashlib.sha256(
        //       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        //   T = 2147483648
        //   bind = lambda i: {"id": i, "kind": "binding"}
        //   ret = lambda v: {"kind": "return", "value": v}
        //   lit = lambda b: {"bits": {"u64": b}, "kind": "float_literal", "ty": "f64"}
        //   tlet = lambda i, ty, v: {"id": i, "initializer": v, "kind": "temp_let", "ty": ty}
        //   e = {"body": {"parameters": ["f64"], "result": "f64", "statements": [
        //       {"condition": {"kind": "float_compare", "left": bind(0), "operator": "less",
        //           "right": lit(4607182418800017408)},
        //        "else_branch": [tlet(T, "f64", lit(4616189618054758400))],
        //        "kind": "if",
        //        "then_branch": [
        //            {"id": 1, "initializer": lit(4611686018427387904), "kind": "let", "ty": "f64"},
        //            tlet(T, "f64", {"kind": "float_arithmetic", "left": bind(1),
        //                "operator": "add", "right": lit(4613937818241073152)})]},
        //       {"id": 2, "initializer": bind(T), "kind": "let", "ty": "f64"},
        //       ret({"kind": "float_arithmetic", "left": bind(2), "operator": "multiply",
        //           "right": lit(4617315517961601024)})]},
        //       "encoding_version": 1}
        //   assert bh(e) == "84509f395b2b0a12686279dd3db8ef8ca9640276dad9487c5e455ef4a8bbe03b"
        //   e = {"body": {"parameters": ["Option<Bool>"], "result": "bool", "statements": [
        //       {"arms": [
        //           {"pattern": {"payload": {"kind": "wildcard"}, "kind": "some"},
        //            "statements": [tlet(T, "bool", {"kind": "bool", "value": True})]},
        //           {"pattern": {"kind": "none"},
        //            "statements": [tlet(T, "bool", {"kind": "bool", "value": False})]}],
        //        "kind": "match", "scrutinee": bind(0)},
        //       {"id": 1, "initializer": bind(T), "kind": "let", "ty": "bool"},
        //       ret(bind(1))]},
        //       "encoding_version": 1}
        //   assert bh(e) == "5e3b4d0cc01daaef3b9a9661c8c4ad97666546fa80b035de30a4e36e3651c050"
        assert_eq!(value_if_fixture("t", "y").unwrap().body_hash().unwrap(),
            "84509f395b2b0a12686279dd3db8ef8ca9640276dad9487c5e455ef4a8bbe03b");
        assert_eq!(entry_match_fixture("entry", "entry_present").unwrap().body_hash().unwrap(),
            "5e3b4d0cc01daaef3b9a9661c8c4ad97666546fa80b035de30a4e36e3651c050");
        // The historical tail forms keep their statement identity: the tail
        // if and the tail match still desugar to a return on every exit and
        // never produce a temporary.
        let tail = project_float_ir(
            &[("x".into(), f64())],
            f64(),
            &ir(
                json!([]),
                value_if_ir(
                    json!(["bool", true]),
                    block_ir(json!([]), float_ir("1")),
                    float_ir("2"),
                ),
            ),
        )
        .unwrap();
        assert!(matches!(tail.statements.as_slice(),
            [Statement::If { then_branch, else_branch, .. }]
            if matches!(then_branch.as_slice(), [Statement::Return { .. }])
                && matches!(else_branch.as_slice(), [Statement::Return { .. }])));
    }
}

#[cfg(test)]
mod guard_let_else_tests {
    use super::*;
    use serde_json::json;

    /// The reserved base of the temporary identifier half-space.
    const TEMPORARY: u32 = 1 << 31;

    fn boolean() -> BodyType {
        BodyType::boolean()
    }

    fn word() -> BodyType {
        BodyType::Scalar(ScalarType::U64)
    }

    fn option(ty: BodyType) -> BodyType {
        BodyType::Option(Box::new(ty))
    }

    fn result(ok: BodyType, err: BodyType) -> BodyType {
        BodyType::Result(Box::new(ok), Box::new(err))
    }

    fn bool_result() -> BodyType {
        result(boolean(), boolean())
    }

    fn envelope(body: &ScalarBody) -> Value {
        serde_json::to_value(AstEnvelope { encoding_version: 1, body: body.clone() }).unwrap()
    }

    // Float proof IR constructors: the spellings the source lowering emits.
    fn ir(statements: Value, tail: Value) -> Value {
        json!([statements, tail])
    }

    fn name_ir(binding: &str) -> Value {
        json!(["name", binding])
    }

    fn boolean_ir(value: bool) -> Value {
        json!(["bool", value])
    }

    fn not_ir(operand: Value) -> Value {
        json!(["not", operand])
    }

    fn ok_ir(value: bool) -> Value {
        json!(["ok", boolean_ir(value)])
    }

    fn err_ir(value: bool) -> Value {
        json!(["err", boolean_ir(value)])
    }

    fn bind_ir(binding: &str) -> Value {
        json!(["bind", binding])
    }

    fn some_ir(payload: Value) -> Value {
        json!(["some", payload])
    }

    fn none_pattern_ir() -> Value {
        json!(["none"])
    }

    fn wildcard_ir() -> Value {
        json!(["wildcard"])
    }

    /// One plain arm of the lowered match form: `[pattern, [[], value]]`.
    fn arm(pattern: Value, value: Value) -> Value {
        json!([pattern, json!([json!([]), value])])
    }

    /// One guarded arm of the lowered match form:
    /// `[pattern, [[], value], guard]`.
    fn guarded(pattern: Value, value: Value, guard: Value) -> Value {
        json!([pattern, json!([json!([]), value]), guard])
    }

    fn match_ir(scrutinee: Value, arms: Value) -> Value {
        json!(["match", scrutinee, arms])
    }

    fn let_ir(binding: &str, initializer: Value) -> Value {
        json!(["let", binding, Value::Null, initializer])
    }

    /// The let-else statement of the lowered IR:
    /// `["let_else", pattern, scrutinee, [[], exit]]`.
    fn let_else_ir(pattern: Value, scrutinee: Value, exit: Value) -> Value {
        json!(["let_else", pattern, scrutinee, json!([json!([]), exit])])
    }

    fn name(binding: &str) -> AuthoredExpression {
        AuthoredExpression::Name(binding.to_owned())
    }

    fn some_binding(binding: &str) -> AuthoredPattern {
        AuthoredPattern::Some(Box::new(AuthoredPattern::Binding(binding.to_owned())))
    }

    fn returns_ok(value: bool) -> AuthoredStatement {
        AuthoredStatement::Return(AuthoredExpression::Ok {
            operand: Box::new(AuthoredExpression::Bool(value)),
        })
    }

    /// The tail match `match input { ... }` over `Option<Bool>` with the
    /// body result `Result<Bool, Bool>`.
    fn tail_match(arms: Value) -> Result<ScalarBody> {
        project_float_ir(
            &[("input".into(), option(boolean()))],
            bool_result(),
            &ir(json!([]), match_ir(name_ir("input"), arms)),
        )
    }

    /// The arms of the fallthrough fixture:
    /// `Some(v) if <guard> => Ok(true), Some(v) => Ok(false), None => Err(false)`.
    fn fallthrough_arms(value: &str, guard: Value) -> Value {
        json!([
            guarded(some_ir(bind_ir(value)), ok_ir(true), guard),
            arm(some_ir(bind_ir(value)), ok_ir(false)),
            arm(none_pattern_ir(), err_ir(false)),
        ])
    }

    /// The fallthrough fixture in the function tail:
    /// `match input { Some(v) if v => Ok(true), Some(v) => Ok(false), None => Err(false) }`.
    fn fallthrough_fixture(input: &str, value: &str) -> Result<ScalarBody> {
        project_float_ir(
            &[(input.into(), option(boolean()))],
            bool_result(),
            &ir(json!([]), match_ir(name_ir(input), fallthrough_arms(value, name_ir(value)))),
        )
    }

    /// The let-else fixture: `let Some(v) = input else { return false; }; v`.
    fn let_else_fixture(input: &str, value: &str) -> Result<ScalarBody> {
        project_float_ir(
            &[(input.into(), option(boolean()))],
            boolean(),
            &ir(
                json!([let_else_ir(some_ir(bind_ir(value)), name_ir(input), boolean_ir(false))]),
                name_ir(value),
            ),
        )
    }

    /// The discard-try fixture: `r?; Ok(true)`.
    fn discard_try_fixture() -> Result<ScalarBody> {
        project_float_ir(
            &[("r".into(), bool_result())],
            bool_result(),
            &ir(
                json!([json!(["discard", json!(["try", name_ir("r")])])]),
                ok_ir(true),
            ),
        )
    }

    /// The guard `if` of one lowered arm: its condition, its then branch
    /// and the fallthrough match on the scrutinee temporary.
    fn guard_parts(arm: &MatchArm) -> (&Expression, &[Statement], &Expression, &[MatchArm]) {
        let [Statement::If { condition, then_branch, else_branch }] = arm.statements.as_slice() else {
            panic!("expected the guarded arm to be the guard if: {:?}", arm.statements)
        };
        let [Statement::Match { scrutinee, arms, temporary: None }] = else_branch.as_slice() else {
            panic!("expected the fallthrough match: {else_branch:?}")
        };
        (condition, then_branch, scrutinee, arms)
    }

    /// A discarded-value closure over no captures.
    fn closure() -> AuthoredExpression {
        AuthoredExpression::Closure {
            captures: Vec::new(),
            parameters: Vec::new(),
            result: boolean(),
            statements: vec![AuthoredStatement::Return(AuthoredExpression::Bool(true))],
        }
    }

    /// A guarded arm becomes the guard `if` in its pattern scope whose else
    /// branch falls through to the remaining arms on the match's scrutinee
    /// temporary: the fallthrough repeats the remaining arms verbatim, the
    /// identity survives renames, and the arm order, the guard and the
    /// presence of the guard are identity. A match without guards keeps the
    /// historical encoding.
    #[test]
    fn guards_fall_through_to_the_next_arm_in_order() {
        let body = fallthrough_fixture("input", "v").unwrap();
        let [Statement::Match { scrutinee, arms, temporary: Some(scrutinee_temporary) }] =
            body.statements.as_slice()
        else {
            panic!("expected one guarded match: {:?}", body.statements)
        };
        assert_eq!(*scrutinee_temporary, TEMPORARY);
        assert!(matches!(scrutinee, Expression::Binding { id: 0 }));
        assert_eq!(arms.len(), 3);
        let (condition, then_branch, fallthrough_scrutinee, repeated) = guard_parts(&arms[0]);
        assert_eq!(*condition, Expression::Binding { id: 1 }, "the guard reads its pattern binding");
        assert!(matches!(then_branch, [Statement::Return { value: Expression::Ok { .. } }]));
        assert_eq!(
            *fallthrough_scrutinee,
            Expression::Binding { id: TEMPORARY },
            "the fallthrough reads the scrutinee temporary instead of re-evaluating the scrutinee"
        );
        assert_eq!(repeated, &arms[1..], "the fallthrough repeats the remaining arms verbatim");
        assert!(matches!(&arms[1].pattern, Pattern::Some { payload }
            if matches!(**payload, Pattern::Binding { id: 2 })));
        assert!(matches!(&arms[2].pattern, Pattern::None));
        let ast = envelope(&body);
        assert_eq!(ast["body"]["statements"][0]["temporary"], json!(TEMPORARY));
        assert_eq!(
            decode_body(&encode_body(&ast).unwrap()).unwrap(),
            ast,
            "the guarded match round-trips byte-exactly through the strict codec"
        );
        // Renaming the scrutinee and the pattern bindings preserves the
        // identity.
        let hash = body.body_hash().unwrap();
        assert_eq!(fallthrough_fixture("item", "flag").unwrap().body_hash().unwrap(), hash);
        // Reordering the arms and changing or dropping the guard are
        // identity.
        let reordered = tail_match(json!([
            arm(none_pattern_ir(), err_ir(false)),
            guarded(some_ir(bind_ir("v")), ok_ir(true), name_ir("v")),
            arm(some_ir(bind_ir("v")), ok_ir(false)),
        ]))
        .unwrap();
        assert_ne!(reordered.body_hash().unwrap(), hash);
        let negated = tail_match(fallthrough_arms("v", not_ir(name_ir("v")))).unwrap();
        assert_ne!(negated.body_hash().unwrap(), hash);
        let unguarded = tail_match(json!([
            arm(some_ir(bind_ir("v")), ok_ir(true)),
            arm(none_pattern_ir(), err_ir(false)),
        ]))
        .unwrap();
        assert_ne!(unguarded.body_hash().unwrap(), hash);
        assert!(
            envelope(&unguarded)["body"]["statements"][0].get("temporary").is_none(),
            "a match without guards keeps the historical encoding"
        );
        // A guard only on the last arm leaves the earlier arms plain and
        // falls through to no arm.
        let last = tail_match(json!([
            arm(some_ir(bind_ir("v")), ok_ir(false)),
            arm(wildcard_ir(), ok_ir(false)),
            guarded(none_pattern_ir(), err_ir(false), boolean_ir(true)),
        ]))
        .unwrap();
        let [Statement::Match { arms, temporary: Some(TEMPORARY), .. }] = last.statements.as_slice() else {
            panic!("expected a guarded match: {:?}", last.statements)
        };
        assert!(
            matches!(arms[0].statements.as_slice(), [Statement::Return { .. }]),
            "an unguarded arm stays plain"
        );
        let (_, _, _, repeated) = guard_parts(&arms[2]);
        assert!(repeated.is_empty(), "the last guarded arm falls through to no arm");
    }

    /// Several guards chain: each fallthrough repeats the remaining lowered
    /// arms, so a false guard moves on to the next arm of any kind.
    #[test]
    fn several_guards_chain_their_fallthroughs() {
        // `match input { Some(v) if v => Ok(true), Some(v) if !v => Ok(false),`
        // `None => Err(false), _ => Err(true) }`.
        let body = tail_match(json!([
            guarded(some_ir(bind_ir("v")), ok_ir(true), name_ir("v")),
            guarded(some_ir(bind_ir("v")), ok_ir(false), not_ir(name_ir("v"))),
            arm(none_pattern_ir(), err_ir(false)),
            arm(wildcard_ir(), err_ir(true)),
        ]))
        .unwrap();
        let [Statement::Match { arms, temporary: Some(TEMPORARY), .. }] = body.statements.as_slice() else {
            panic!("expected a guarded match: {:?}", body.statements)
        };
        assert_eq!(arms.len(), 4);
        let (_, _, first_scrutinee, first_repeated) = guard_parts(&arms[0]);
        assert_eq!(*first_scrutinee, Expression::Binding { id: TEMPORARY });
        assert_eq!(first_repeated, &arms[1..]);
        let (second, _, second_scrutinee, second_repeated) = guard_parts(&arms[1]);
        assert_eq!(*second_scrutinee, Expression::Binding { id: TEMPORARY });
        assert_eq!(second_repeated, &arms[2..]);
        // The copy repeats the same lowered arm, guard and fallthrough
        // included.
        let (copied, _, _, copied_repeated) = guard_parts(&first_repeated[0]);
        assert_eq!(copied, second);
        assert_eq!(copied_repeated, second_repeated);
        // The plain arms stay plain.
        assert!(matches!(arms[2].statements.as_slice(), [Statement::Return { .. }]));
        assert!(matches!(arms[3].statements.as_slice(), [Statement::Return { .. }]));
        assert_eq!(
            decode_body(&encode_body(&envelope(&body)).unwrap()).unwrap(),
            envelope(&body)
        );
    }

    /// A guard on a value-position match joins the temporary like any value
    /// match: the join temporary is numbered first and the scrutinee
    /// temporary follows; the guarded arm ends with the join through its
    /// guard branch and its fallthrough copy ends with it in every arm. A
    /// nested guarded match numbers its temporaries after the outer ones in
    /// traversal order, and the scrutinee temporary lives inside its match
    /// only.
    #[test]
    fn value_position_guards_join_the_temporary() {
        // `let flag = match input { Some(v) if v => true, _ => false }; flag`
        let value_match = |guarded_match: bool| {
            let first = if guarded_match {
                guarded(some_ir(bind_ir("v")), boolean_ir(true), name_ir("v"))
            } else {
                arm(some_ir(bind_ir("v")), boolean_ir(true))
            };
            let arms = json!([first, arm(wildcard_ir(), boolean_ir(false))]);
            project_float_ir(
                &[("input".into(), option(boolean()))],
                boolean(),
                &ir(json!([let_ir("flag", match_ir(name_ir("input"), arms))]), name_ir("flag")),
            )
        };
        let body = value_match(true).unwrap();
        let [Statement::Match { arms, temporary: Some(scrutinee_temporary), .. },
            Statement::Let { id, initializer, .. },
            Statement::Return { value }] = body.statements.as_slice() else {
            panic!("expected a guarded value match join: {:?}", body.statements)
        };
        let join = TEMPORARY;
        assert_eq!(
            *scrutinee_temporary,
            TEMPORARY + 1,
            "the join temporary precedes the scrutinee temporary"
        );
        let (_, then_branch, fallthrough_scrutinee, repeated) = guard_parts(&arms[0]);
        assert!(matches!(then_branch,
            [Statement::TempLet { id, initializer: Expression::Bool { value: true }, .. }] if *id == join));
        assert_eq!(*fallthrough_scrutinee, Expression::Binding { id: TEMPORARY + 1 });
        assert_eq!(repeated, &arms[1..]);
        assert!(matches!(arms[1].statements.as_slice(),
            [Statement::TempLet { id, initializer: Expression::Bool { value: false }, .. }] if *id == join));
        assert_eq!((*id, initializer.clone()), (2, Expression::Binding { id: join }));
        assert!(matches!(value, Expression::Binding { id } if *id == 2));
        let ast = envelope(&body);
        assert_eq!(ast["body"]["statements"][0]["temporary"], json!(TEMPORARY + 1));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // The scrutinee temporary is visible inside the match only.
        let mut bad = ast.clone();
        bad["body"]["statements"][1]["initializer"] = json!({"id": TEMPORARY + 1, "kind": "binding"});
        let error = encode_body(&bad).expect_err("the scrutinee temporary must not outlive its match");
        assert!(error.to_string().contains("binding outside lexical scope"), "{error}");
        // Dropping the guard is identity.
        assert_ne!(value_match(false).unwrap().body_hash().unwrap(), body.body_hash().unwrap());
        // A guarded value match inside the arm of a guarded tail match
        // numbers its join and its scrutinee temporary after the outer
        // scrutinee temporary.
        let nested_arms = json!([
            guarded(some_ir(bind_ir("w")), boolean_ir(true), name_ir("w")),
            arm(wildcard_ir(), boolean_ir(false)),
        ]);
        let nested = tail_match(json!([
            json!([
                some_ir(bind_ir("v")),
                json!([
                    json!([let_ir("y", match_ir(name_ir("input"), nested_arms))]),
                    json!(["ok", name_ir("y")]),
                ]),
                name_ir("v"),
            ]),
            arm(wildcard_ir(), ok_ir(false)),
        ]))
        .unwrap();
        let [Statement::Match { arms, temporary: Some(TEMPORARY), .. }] = nested.statements.as_slice() else {
            panic!("expected a guarded match: {:?}", nested.statements)
        };
        let (_, then_branch, _, repeated) = guard_parts(&arms[0]);
        let [Statement::Match { arms: inner_arms, temporary: Some(inner_scrutinee), .. },
            Statement::Let { id, initializer, .. },
            Statement::Return { .. }] = then_branch else {
            panic!("expected the nested value match, the let and the return: {then_branch:?}")
        };
        assert_eq!(*inner_scrutinee, TEMPORARY + 2);
        let (_, inner_then, inner_fallthrough, inner_repeated) = guard_parts(&inner_arms[0]);
        assert!(matches!(inner_then, [Statement::TempLet { id, .. }] if *id == TEMPORARY + 1));
        assert_eq!(*inner_fallthrough, Expression::Binding { id: TEMPORARY + 2 });
        assert_eq!(inner_repeated, &inner_arms[1..]);
        assert_eq!((*id, initializer.clone()), (3, Expression::Binding { id: TEMPORARY + 1 }));
        assert_eq!(repeated, &arms[1..]);
    }

    /// A guarded arm covers no variant by itself — its guard may be false —
    /// so exactly like rustc the plain arms alone must be exhaustive: a
    /// guarded constructor arm never completes a constructor set and a
    /// guarded catch-all never makes the match total, while a plain
    /// catch-all or a complete plain constructor set admits any number of
    /// guarded arms.
    #[test]
    fn guarded_arms_never_cover_a_variant_by_themselves() {
        let error = |arms: Value| {
            tail_match(arms)
                .expect_err("the guarded match must fail closed")
                .to_string()
        };
        let some_guarded = |guard: Value| guarded(some_ir(bind_ir("v")), ok_ir(true), guard);
        // Only guarded arms cover nothing: a constructor, two constructors
        // of the two variants and catch-alls alike.
        for arms in [
            json!([some_guarded(name_ir("v"))]),
            json!([
                some_guarded(name_ir("v")),
                guarded(none_pattern_ir(), ok_ir(false), boolean_ir(true)),
            ]),
            json!([guarded(wildcard_ir(), ok_ir(true), boolean_ir(false))]),
            json!([
                guarded(wildcard_ir(), ok_ir(true), boolean_ir(false)),
                guarded(wildcard_ir(), ok_ir(true), boolean_ir(true)),
            ]),
        ] {
            assert!(error(arms.clone()).contains("non-exhaustive"), "{arms}");
        }
        // A guarded constructor arm completes no constructor set, before or
        // after the plain arm.
        assert!(error(json!([
            some_guarded(name_ir("v")),
            arm(none_pattern_ir(), ok_ir(false)),
        ]))
        .contains("non-exhaustive"));
        assert!(error(json!([
            arm(none_pattern_ir(), ok_ir(false)),
            some_guarded(name_ir("v")),
        ]))
        .contains("non-exhaustive"));
        // The plain arms cover: one plain catch-all under any number of
        // guarded catch-alls, or a complete plain constructor set.
        tail_match(json!([
            some_guarded(name_ir("v")),
            arm(wildcard_ir(), ok_ir(false)),
        ]))
        .unwrap();
        tail_match(json!([
            guarded(wildcard_ir(), ok_ir(true), boolean_ir(false)),
            guarded(wildcard_ir(), ok_ir(true), boolean_ir(true)),
            arm(wildcard_ir(), ok_ir(false)),
        ]))
        .unwrap();
        tail_match(json!([
            arm(some_ir(bind_ir("v")), ok_ir(false)),
            guarded(none_pattern_ir(), err_ir(false), boolean_ir(true)),
            arm(none_pattern_ir(), err_ir(false)),
        ]))
        .unwrap();
        // The plain arms keep the plain rules: two plain catch-alls fail,
        // and a constructor of another sum form fails at the projection.
        assert!(error(json!([
            some_guarded(name_ir("v")),
            arm(wildcard_ir(), ok_ir(false)),
            arm(wildcard_ir(), ok_ir(false)),
        ]))
        .contains("at most one top-level catch-all"));
        assert!(error(json!([
            guarded(json!(["ok", bind_ir("v")]), ok_ir(true), name_ir("v")),
            arm(wildcard_ir(), ok_ir(false)),
        ]))
        .contains("requires a result scrutinee"));
        // A guarded value match follows the same coverage rule.
        let value_error = |arms: Value| {
            let first = guarded(some_ir(bind_ir("v")), boolean_ir(true), name_ir("v"));
            let arms = if arms.is_null() { json!([first]) } else { json!([first, arms]) };
            project_float_ir(
                &[("input".into(), option(boolean()))],
                boolean(),
                &ir(
                    json!([let_ir("flag", match_ir(name_ir("input"), arms))]),
                    name_ir("flag"),
                ),
            )
            .expect_err("the guarded value match must fail closed")
            .to_string()
        };
        assert!(value_error(Value::Null).contains("non-exhaustive"));
        assert!(value_error(arm(none_pattern_ir(), boolean_ir(false))).contains("non-exhaustive"));
    }

    /// Admission fails closed on every malformed lowered guard: a
    /// noncanonical, unowned or missing scrutinee temporary, a fallthrough
    /// that is not the verbatim remaining arms, a fallthrough on another
    /// binding or with its own temporary, an arm that only looks guarded, a
    /// non-Boolean guard and non-strict wire spellings.
    #[test]
    fn guarded_matches_fail_closed_on_malformed_lowering() {
        let ast = envelope(&fallthrough_fixture("input", "v").unwrap());
        let rejected = |bad: Value, expected: &str| {
            let error = encode_body(&bad).expect_err("the malformed guard must fail closed");
            assert!(error.to_string().contains(expected), "{error}");
        };
        fn fallthrough(bad: &mut Value) -> &mut Value {
            &mut bad["body"]["statements"][0]["arms"][0]["statements"][0]["else_branch"][0]
        }
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["temporary"] = json!(TEMPORARY + 1);
        rejected(bad, "noncanonical temporary identifier");
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["temporary"] = json!(TEMPORARY + 1);
        fallthrough(&mut bad)["scrutinee"] = json!({"id": TEMPORARY + 1, "kind": "binding"});
        rejected(bad, "noncanonical temporary identifier");
        let mut bad = ast.clone();
        bad["body"]["statements"][0].as_object_mut().unwrap().remove("temporary");
        rejected(bad, "binding outside lexical scope");
        // The fallthrough must repeat the remaining arms verbatim: another
        // body, another pattern and a missing arm all fail.
        let mut bad = ast.clone();
        fallthrough(&mut bad)["arms"][0]["statements"][0]["value"]["operand"]["value"] = json!(true);
        rejected(bad, "must fall through to the remaining arms verbatim");
        let mut bad = ast.clone();
        fallthrough(&mut bad)["arms"][1]["pattern"] = json!({"kind": "wildcard"});
        rejected(bad, "must fall through to the remaining arms verbatim");
        let mut bad = ast.clone();
        fallthrough(&mut bad)["arms"][0]["pattern"]["payload"]["id"] = json!(3);
        rejected(bad, "must fall through to the remaining arms verbatim");
        let mut bad = ast.clone();
        fallthrough(&mut bad)["arms"].as_array_mut().unwrap().pop();
        rejected(bad, "must fall through to the remaining arms verbatim");
        // A fallthrough on another binding, or one declaring its own
        // scrutinee temporary, leaves no guarded arm for the temporary.
        let mut bad = ast.clone();
        fallthrough(&mut bad)["scrutinee"] = json!({"id": 0, "kind": "binding"});
        rejected(bad, "requires a guarded arm");
        let mut bad = ast.clone();
        fallthrough(&mut bad)["temporary"] = json!(TEMPORARY);
        rejected(bad, "requires a guarded arm");
        // An arm with a statement before its guard is not a guarded arm.
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["arms"][0]["statements"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"kind": "block", "statements": []}));
        rejected(bad, "requires a guarded arm");
        // The coverage rule reads the plain arms: a verbatim fallthrough
        // whose plain arms do not cover the scrutinee stays non-exhaustive.
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["arms"].as_array_mut().unwrap().pop();
        fallthrough(&mut bad)["arms"].as_array_mut().unwrap().pop();
        rejected(bad, "non-exhaustive");
        // Strict wire spellings: a guard is never a wire field, and the
        // scrutinee temporary is an identifier only.
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["arms"][0]["guard"] = json!({"kind": "bool", "value": true});
        assert!(encode_body(&bad).is_err());
        let mut bad = ast.clone();
        bad["body"]["statements"][0]["temporary"] = json!("temporary");
        assert!(encode_body(&bad).is_err());
        let mut bad = ast;
        bad["body"]["statements"][0]["arms"][0]["statements"][0]["extra"] = json!(true);
        assert!(encode_body(&bad).is_err());
        // A guard must be Boolean.
        let error = tail_match(fallthrough_arms("v", json!(["integer", "U64", "1"])))
            .expect_err("a non-Boolean guard must fail closed");
        assert!(error.to_string().contains("match guard operand type mismatch"), "{error}");
        // A value form inside a guard would hoist a statement in front of
        // the guard `if`: it fails closed on the authored tree.
        let error = ScalarBody::normalize(
            &[("input".into(), option(boolean()))],
            bool_result(),
            &[AuthoredStatement::Match {
                scrutinee: name("input"),
                arms: vec![
                    AuthoredMatchArm {
                        pattern: some_binding("v"),
                        guard: Some(AuthoredExpression::ValueIf {
                            ty: boolean(),
                            condition: Box::new(name("v")),
                            then_statements: Vec::new(),
                            then_value: Box::new(AuthoredExpression::Bool(true)),
                            else_statements: Vec::new(),
                            else_value: Box::new(AuthoredExpression::Bool(false)),
                        }),
                        statements: vec![returns_ok(true)],
                    },
                    AuthoredMatchArm {
                        pattern: AuthoredPattern::Wildcard,
                        guard: None,
                        statements: vec![returns_ok(false)],
                    },
                ],
            }],
        )
        .expect_err("a value form inside a guard must fail closed");
        assert!(
            error.to_string().contains("a match guard cannot contain a value-position if or match"),
            "{error}"
        );
    }

    /// A let-else is the match of its pattern against the scrutinee: the
    /// matching arm binds the pattern binding into the join temporary that
    /// stays visible after the statement, and the catch-all arm is the else
    /// branch with its exit. Nested patterns bind their innermost payload,
    /// a pattern without a binding lowers to a plain match, and a catch-all
    /// pattern, a binding type that disagrees with the pattern and an else
    /// branch that does not exit all fail closed. The join rule admits an
    /// arm that exits instead of binding the temporary and nothing else.
    #[test]
    fn let_else_binds_after_the_statement_and_requires_an_exit() {
        let body = let_else_fixture("input", "v").unwrap();
        let [Statement::Match { scrutinee, arms, temporary: None }, Statement::Return { value }] =
            body.statements.as_slice()
        else {
            panic!("expected the let-else match: {:?}", body.statements)
        };
        assert!(matches!(scrutinee, Expression::Binding { id: 0 }));
        assert_eq!(arms.len(), 2);
        assert!(matches!(&arms[0].pattern, Pattern::Some { payload }
            if matches!(**payload, Pattern::Binding { id: 1 })));
        assert!(matches!(arms[0].statements.as_slice(),
            [Statement::TempLet { id, ty, initializer: Expression::Binding { id: bound } }]
            if *id == TEMPORARY && *bound == 1 && *ty == boolean()));
        assert!(matches!(&arms[1].pattern, Pattern::Wildcard));
        assert!(matches!(arms[1].statements.as_slice(),
            [Statement::Return { value: Expression::Bool { value: false } }]));
        assert_eq!(
            *value,
            Expression::Binding { id: TEMPORARY },
            "the statement after the let-else reads the join temporary"
        );
        let ast = envelope(&body);
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let hash = body.body_hash().unwrap();
        // The authored lowering is exactly this canonical match, and the
        // join rule admits the exiting else arm because it never reaches
        // the join.
        let hand = ScalarBody {
            callable_form: ScalarCallableForm::Ordinary,
            callable_kind: ScalarCallableKind::Synchronous,
            parameters: vec![option(boolean())],
            result: boolean(),
            statements: vec![
                Statement::Match {
                    scrutinee: Expression::Binding { id: 0 },
                    temporary: None,
                    arms: vec![
                        MatchArm {
                            pattern: Pattern::Some { payload: Box::new(Pattern::Binding { id: 1 }) },
                            statements: vec![Statement::TempLet {
                                id: TEMPORARY,
                                ty: boolean(),
                                initializer: Expression::Binding { id: 1 },
                            }],
                        },
                        MatchArm {
                            pattern: Pattern::Wildcard,
                            statements: vec![Statement::Return {
                                value: Expression::Bool { value: false },
                            }],
                        },
                    ],
                },
                Statement::Return { value: Expression::Binding { id: TEMPORARY } },
            ],
        };
        hand.validate().unwrap();
        assert_eq!(hand.body_hash().unwrap(), hash);
        let mut falling = hand.clone();
        let Statement::Match { arms, .. } = &mut falling.statements[0] else {
            unreachable!()
        };
        arms[1].statements.clear();
        let error = falling
            .validate()
            .expect_err("an arm that neither binds nor exits must fail closed");
        assert!(error.to_string().contains("or exit unconditionally"), "{error}");
        // Renames preserve the identity; another exit is identity.
        assert_eq!(let_else_fixture("item", "flag").unwrap().body_hash().unwrap(), hash);
        let other_exit = project_float_ir(
            &[("input".into(), option(boolean()))],
            boolean(),
            &ir(
                json!([let_else_ir(some_ir(bind_ir("v")), name_ir("input"), boolean_ir(true))]),
                name_ir("v"),
            ),
        )
        .unwrap();
        assert_ne!(other_exit.body_hash().unwrap(), hash);
        // A nested pattern binds its innermost payload.
        let nested = project_float_ir(
            &[("r".into(), result(boolean(), option(boolean())))],
            boolean(),
            &ir(
                json!([let_else_ir(
                    json!(["err", some_ir(bind_ir("code"))]),
                    name_ir("r"),
                    boolean_ir(false),
                )]),
                name_ir("code"),
            ),
        )
        .unwrap();
        let [Statement::Match { arms, .. }, Statement::Return { .. }] = nested.statements.as_slice() else {
            panic!("expected a nested let-else match: {:?}", nested.statements)
        };
        let Pattern::Err { payload } = &arms[0].pattern else {
            panic!("expected the nested err pattern: {:?}", arms[0].pattern)
        };
        assert!(matches!(payload.as_ref(), Pattern::Some { payload }
            if matches!(payload.as_ref(), Pattern::Binding { id: 1 })));
        assert!(matches!(arms[0].statements.as_slice(),
            [Statement::TempLet { ty, initializer: Expression::Binding { id: 1 }, .. }]
            if *ty == boolean()));
        // A pattern without a binding lowers to a plain match: the matching
        // arm is empty and no temporary is joined.
        let unbound = project_float_ir(
            &[("input".into(), option(boolean()))],
            boolean(),
            &ir(
                json!([let_else_ir(some_ir(wildcard_ir()), name_ir("input"), boolean_ir(false))]),
                boolean_ir(true),
            ),
        )
        .unwrap();
        let [Statement::Match { arms, temporary: None, .. }, Statement::Return { .. }] =
            unbound.statements.as_slice()
        else {
            panic!("expected a plain let-else match: {:?}", unbound.statements)
        };
        assert!(arms[0].statements.is_empty());
        assert!(matches!(&arms[0].pattern, Pattern::Some { payload }
            if matches!(**payload, Pattern::Wildcard)));
        // A catch-all pattern never reaches its else branch.
        for pattern in [wildcard_ir(), bind_ir("whole")] {
            let error = project_float_ir(
                &[("input".into(), option(boolean()))],
                boolean(),
                &ir(
                    json!([let_else_ir(pattern, name_ir("input"), boolean_ir(false))]),
                    boolean_ir(true),
                ),
            )
            .expect_err("a catch-all let-else pattern must fail closed");
            assert!(
                error.to_string().contains("let-else requires a refutable constructor pattern"),
                "{error}"
            );
        }
        // The authored lowering: the else branch must exit on every path.
        let authored = |else_statements: Vec<AuthoredStatement>, binding: Option<BodyType>| {
            ScalarBody::normalize(
                &[("input".into(), option(boolean()))],
                boolean(),
                &[
                    AuthoredStatement::LetElse {
                        scrutinee: name("input"),
                        pattern: some_binding("v"),
                        binding,
                        else_statements,
                    },
                    AuthoredStatement::Return(name("v")),
                ],
            )
        };
        let without_exit = "let-else requires an else branch that exits on every path";
        for else_statements in [
            Vec::new(),
            vec![AuthoredStatement::Discard(name("input"))],
            vec![AuthoredStatement::If {
                condition: AuthoredExpression::Bool(true),
                then_branch: vec![AuthoredStatement::Return(AuthoredExpression::Bool(false))],
                else_branch: Vec::new(),
            }],
        ] {
            let error = authored(else_statements, Some(boolean()))
                .expect_err("a let-else without an exit must fail closed");
            assert!(error.to_string().contains(without_exit), "{error}");
        }
        // Like in rustc, the pattern binding is not in scope in its own
        // else branch: a reference there fails closed at the projection
        // and on the authored tree.
        let error = project_float_ir(
            &[("input".into(), option(boolean()))],
            boolean(),
            &ir(
                json!([let_else_ir(some_ir(bind_ir("v")), name_ir("input"), name_ir("v"))]),
                name_ir("v"),
            ),
        )
        .expect_err("the let-else binding must not be in scope in its else branch");
        assert!(error.to_string().contains("unresolved local reference"), "{error}");
        let error = authored(
            vec![AuthoredStatement::Return(AuthoredExpression::LogicalNot {
                operand: Box::new(name("v")),
            })],
            Some(boolean()),
        )
        .expect_err("the let-else binding must not be in scope in its else branch");
        assert!(error.to_string().contains("unresolved lexical binding"), "{error}");
        // A block, a fail and an if whose branches both exit are exits.
        for else_statements in [
            vec![AuthoredStatement::Block(vec![AuthoredStatement::Return(
                AuthoredExpression::Bool(false),
            )])],
            vec![AuthoredStatement::Fail(ScalarError::InvalidInput)],
            vec![AuthoredStatement::If {
                condition: AuthoredExpression::Bool(true),
                then_branch: vec![AuthoredStatement::Return(AuthoredExpression::Bool(false))],
                else_branch: vec![AuthoredStatement::Fail(ScalarError::InvalidInput)],
            }],
        ] {
            authored(else_statements, Some(boolean())).unwrap();
        }
        // The binding type must agree with the pattern.
        let error = authored(
            vec![AuthoredStatement::Return(AuthoredExpression::Bool(false))],
            None,
        )
        .expect_err("a binding pattern needs its binding type");
        assert!(
            error.to_string().contains("let-else binding type does not match its pattern"),
            "{error}"
        );
    }

    /// The discard form of `?` is the discard of a try: the failure
    /// propagates the body result exactly like the value form and only the
    /// success payload is dropped, over results and over options and nested
    /// inside a discarded expression. The propagated sum type must equal
    /// the body result, a non-sum operand fails closed, the total and
    /// overflow-option forms reject it like every sum form, and the identity
    /// differs from a plain discard and from a binding of the propagated
    /// payload.
    #[test]
    fn discard_try_propagates_and_drops_the_success_payload() {
        let discard_try = |binding: &str| json!(["discard", json!(["try", name_ir(binding)])]);
        let body = discard_try_fixture().unwrap();
        let [Statement::Discard { value: Expression::Try { operand } }, Statement::Return { .. }] =
            body.statements.as_slice()
        else {
            panic!("expected the discard of a try: {:?}", body.statements)
        };
        assert!(matches!(**operand, Expression::Binding { id: 0 }));
        let ast = envelope(&body);
        assert_eq!(
            ast["body"]["statements"][0],
            json!({
                "kind": "discard",
                "value": {"kind": "try", "operand": {"id": 0, "kind": "binding"}},
            })
        );
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let hash = body.body_hash().unwrap();
        let renamed = project_float_ir(
            &[("res".into(), bool_result())],
            bool_result(),
            &ir(json!([discard_try("res")]), ok_ir(true)),
        )
        .unwrap();
        assert_eq!(
            renamed.body_hash().unwrap(),
            hash,
            "renaming the operand preserves the identity"
        );
        // Options propagate the same way.
        let option_body = project_float_ir(
            &[("x".into(), option(word())), ("n".into(), word())],
            option(word()),
            &ir(json!([discard_try("x")]), json!(["some_integer", name_ir("n")])),
        )
        .unwrap();
        assert!(matches!(option_body.statements.as_slice(),
            [Statement::Discard { value: Expression::Try { .. } },
             Statement::Return { value: Expression::SomeInteger { .. } }]));
        // A try nested inside a discarded expression propagates too.
        let nested = project_float_ir(
            &[("x".into(), option(boolean()))],
            option(boolean()),
            &ir(
                json!([json!(["discard", not_ir(json!(["try", name_ir("x")]))])]),
                name_ir("None"),
            ),
        )
        .unwrap();
        assert!(matches!(nested.statements.as_slice(),
            [Statement::Discard { value: Expression::LogicalNot { operand } },
             Statement::Return { value: Expression::None { .. } }]
            if matches!(operand.as_ref(), Expression::Try { .. })));
        // Identity: the discard-try differs from the plain discard of the
        // same operand and from a binding of the propagated payload.
        let plain_discard = ScalarBody::normalize(
            &[("r".into(), bool_result())],
            bool_result(),
            &[AuthoredStatement::Discard(name("r")), returns_ok(true)],
        )
        .unwrap();
        assert_ne!(plain_discard.body_hash().unwrap(), hash);
        let bound = ScalarBody::normalize(
            &[("r".into(), bool_result())],
            bool_result(),
            &[
                AuthoredStatement::Let {
                    name: "v".into(),
                    ty: boolean(),
                    initializer: AuthoredExpression::Try { operand: Box::new(name("r")) },
                },
                AuthoredStatement::Return(AuthoredExpression::Ok { operand: Box::new(name("v")) }),
            ],
        )
        .unwrap();
        assert_ne!(bound.body_hash().unwrap(), hash);
        // The propagated sum type must equal the body result, and the
        // operand must be a closed sum.
        let error = |parameter: (&str, BodyType), result: BodyType, tail: Value| {
            project_float_ir(
                &[(parameter.0.to_owned(), parameter.1)],
                result,
                &ir(json!([discard_try(parameter.0)]), tail),
            )
            .expect_err("the discard-try must fail closed")
            .to_string()
        };
        assert!(error(("x", option(word())), option(boolean()), name_ir("None"))
            .contains("payload mismatch"));
        assert!(error(("n", word()), boolean(), boolean_ir(true))
            .contains("try requires an option or result operand"));
        // Total and overflow-option forms reject the discard-try like every
        // sum form.
        assert!(body.clone().with_callable_form(ScalarCallableForm::Total).is_err());
        assert!(body.with_callable_form(ScalarCallableForm::OverflowOption).is_err());
    }

    /// Closures stay fail-closed in the new forms: a guard is an `if`
    /// condition, a let-else scrutinee is a value operand, and the operand
    /// of a discarded `try` is not the discarded value itself. The discarded
    /// statement stays the one admitted closure position, inside a guarded
    /// arm like anywhere else.
    #[test]
    fn closures_fail_closed_in_guards_let_else_and_discard_try() {
        let parameters = [("input".to_owned(), option(boolean()))];
        let reject = |statements: &[AuthoredStatement]| {
            let error = ScalarBody::normalize(&parameters, bool_result(), statements)
                .expect_err("the closure must fail closed");
            assert!(
                error.to_string().contains("closures are admitted only as discarded statements"),
                "{error}"
            );
        };
        let catch_all = || AuthoredMatchArm {
            pattern: AuthoredPattern::Wildcard,
            guard: None,
            statements: vec![returns_ok(false)],
        };
        reject(&[AuthoredStatement::Match {
            scrutinee: name("input"),
            arms: vec![
                AuthoredMatchArm {
                    pattern: some_binding("v"),
                    guard: Some(closure()),
                    statements: vec![returns_ok(true)],
                },
                catch_all(),
            ],
        }]);
        reject(&[AuthoredStatement::Match {
            scrutinee: name("input"),
            arms: vec![
                AuthoredMatchArm {
                    pattern: some_binding("v"),
                    guard: Some(name("v")),
                    statements: vec![
                        AuthoredStatement::Let {
                            name: "c".into(),
                            ty: boolean(),
                            initializer: closure(),
                        },
                        returns_ok(true),
                    ],
                },
                catch_all(),
            ],
        }]);
        reject(&[AuthoredStatement::LetElse {
            scrutinee: closure(),
            pattern: some_binding("v"),
            binding: Some(boolean()),
            else_statements: vec![returns_ok(false)],
        }]);
        reject(&[
            AuthoredStatement::Discard(AuthoredExpression::Try { operand: Box::new(closure()) }),
            AuthoredStatement::Return(AuthoredExpression::None { payload: boolean() }),
        ]);
        // A discarded closure inside a guarded arm is admitted.
        ScalarBody::normalize(
            &parameters,
            bool_result(),
            &[AuthoredStatement::Match {
                scrutinee: name("input"),
                arms: vec![
                    AuthoredMatchArm {
                        pattern: some_binding("v"),
                        guard: Some(name("v")),
                        statements: vec![AuthoredStatement::Discard(closure()), returns_ok(true)],
                    },
                    catch_all(),
                ],
            }],
        )
        .unwrap();
    }

    /// Byte-exact BodyHash vectors for the three forms — the guarded match,
    /// the let-else and the discard of a try — cross-checked with an
    /// independent Python SHA-256 script over the canonical JSON structure.
    /// The historical vectors of the unguarded match, the plain binding and
    /// the value-position try stay pinned by their own tests.
    #[test]
    fn guard_let_else_try_discard_hash_vectors_match_independent_sha256() {
        // The canonical bytes were reconstructed and hashed independently of
        // Rust with the following Python script (canonical JSON with sorted
        // keys over the exact serde structure, domain-separated BodyHash):
        //   import hashlib, json
        //
        //
        //   def canon(v):
        //       return json.dumps(v, sort_keys=True, separators=(",", ":"))
        //
        //
        //   def bh(e):
        //       return hashlib.sha256(b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        //
        //
        //   T = 2147483648
        //   bind = lambda i: {"id": i, "kind": "binding"}
        //   ret = lambda v: {"kind": "return", "value": v}
        //   b = lambda v: {"kind": "bool", "value": v}
        //   ok = lambda v: {"kind": "ok", "operand": v}
        //   err = lambda v: {"kind": "err", "operand": v}
        //   some = lambda p: {"kind": "some", "payload": p}
        //   arm = lambda pattern, *statements: {"pattern": pattern, "statements": list(statements)}
        //   match = lambda scrutinee, arms, **extra: {
        //       "kind": "match", "scrutinee": scrutinee, "arms": arms, **extra}
        //   tlet = lambda i, ty, v: {"id": i, "initializer": v, "kind": "temp_let", "ty": ty}
        //
        //   # The guarded match: the fallthrough repeats the two plain arms on the
        //   # scrutinee temporary.
        //   plain = [
        //       arm(some(bind(2)), ret(ok(b(False)))),
        //       arm({"kind": "none"}, ret(err(b(False)))),
        //   ]
        //   guarded = arm(some(bind(1)), {
        //       "kind": "if", "condition": bind(1), "then_branch": [ret(ok(b(True)))],
        //       "else_branch": [match(bind(T), plain)]})
        //   e = {"body": {"parameters": ["Option<Bool>"], "result": "Result<Bool, Bool>",
        //                 "statements": [match(bind(0), [guarded] + plain, temporary=T)]},
        //        "encoding_version": 1}
        //   assert bh(e) == "c995b0682a1d98db79aa6507f18b981a0e185a06c876f6cd058e57d2b4d3c296"
        //
        //   # The let-else: the matching arm binds the pattern binding into the join
        //   # temporary and the catch-all arm exits.
        //   e = {"body": {"parameters": ["Option<Bool>"], "result": "bool", "statements": [
        //       match(bind(0), [
        //           arm(some(bind(1)), tlet(T, "bool", bind(1))),
        //           arm({"kind": "wildcard"}, ret(b(False)))]),
        //       ret(bind(T))]},
        //        "encoding_version": 1}
        //   assert bh(e) == "ca62228304dd82fb52d077f4d420269201384de1aad67efd602bca9106a6f991"
        //
        //   # The discard of a try.
        //   e = {"body": {"parameters": ["Result<Bool, Bool>"], "result": "Result<Bool, Bool>",
        //                 "statements": [
        //                     {"kind": "discard", "value": {"kind": "try", "operand": bind(0)}},
        //                     ret(ok(b(True)))]},
        //        "encoding_version": 1}
        //   assert bh(e) == "7fac6228e155ac41d665c25a4e464171fb35ff606593f0f4561d148d08212a1d"
        assert_eq!(
            fallthrough_fixture("input", "v").unwrap().body_hash().unwrap(),
            "c995b0682a1d98db79aa6507f18b981a0e185a06c876f6cd058e57d2b4d3c296"
        );
        assert_eq!(
            let_else_fixture("input", "v").unwrap().body_hash().unwrap(),
            "ca62228304dd82fb52d077f4d420269201384de1aad67efd602bca9106a6f991"
        );
        assert_eq!(
            discard_try_fixture().unwrap().body_hash().unwrap(),
            "7fac6228e155ac41d665c25a4e464171fb35ff606593f0f4561d148d08212a1d"
        );
    }
    /// The loop family (owner decision, 2026-12-12): counted while loops
    /// with an explicit measure in identity, mutable scalar state through
    /// assignment places, and indexed byte access. The subset is
    /// experimental; every unsupported loop shape fails closed.
    mod loop_family {
        use super::*;

        fn usize_type() -> BodyType { BodyType::Scalar(ScalarType::Usize) }
        fn u8_type() -> BodyType { BodyType::Scalar(ScalarType::U8) }
        fn usize_literal(value: u64) -> AuthoredExpression {
            AuthoredExpression::Integer { ty: ScalarType::Usize, value: value.to_string() }
        }
        fn u8_literal(value: u8) -> AuthoredExpression {
            AuthoredExpression::Integer { ty: ScalarType::U8, value: value.to_string() }
        }
        fn name(binding: &str) -> AuthoredExpression {
            AuthoredExpression::Name(binding.to_owned())
        }
        fn ret(value: AuthoredExpression) -> AuthoredStatement {
            AuthoredStatement::Return(value)
        }
        fn let_binding(name: &str, ty: BodyType, initializer: AuthoredExpression) -> AuthoredStatement {
            AuthoredStatement::Let { name: name.to_owned(), ty, initializer }
        }
        fn increment(place: &str, flipped: bool) -> AuthoredStatement {
            let (left, right) = if flipped {
                (usize_literal(1), name(place))
            } else {
                (name(place), usize_literal(1))
            };
            AuthoredStatement::Assign {
                place: AuthoredPlace::Local(place.to_owned()),
                compound: None,
                value: AuthoredExpression::CheckedArithmetic {
                    operator: CheckedArithmetic::Add,
                    left: Box::new(left),
                    right: Box::new(right),
                },
            }
        }

        /// The first_byte traversal shape: a counted while over a shared
        /// byte slice with an indexed needle comparison and an early some.
        fn traversal(
            counter: &str, slice: &str, needle: &str, length: &str, flipped: bool,
        ) -> Vec<AuthoredStatement> {
            vec![
                let_binding(counter, usize_type(), usize_literal(0)),
                let_binding(length, usize_type(),
                    AuthoredExpression::SliceLen { operand: Box::new(name(slice)) }),
                AuthoredStatement::While {
                    condition: AuthoredExpression::Compare {
                        operator: Comparison::Less,
                        left: Box::new(name(counter)),
                        right: Box::new(name(length)),
                    },
                    body: vec![
                        AuthoredStatement::If {
                            condition: AuthoredExpression::Compare {
                                operator: Comparison::Equal,
                                left: Box::new(AuthoredExpression::Index {
                                    base: Box::new(name(slice)),
                                    index: Box::new(name(counter)),
                                }),
                                right: Box::new(name(needle)),
                            },
                            then_branch: vec![ret(AuthoredExpression::SomeInteger {
                                payload: ScalarType::Usize,
                                operand: Box::new(name(counter)),
                            })],
                            else_branch: Vec::new(),
                        },
                        increment(counter, flipped),
                    ],
                },
                ret(AuthoredExpression::OptionNone { payload: ScalarType::Usize }),
            ]
        }

        #[test]
        fn renames_and_compound_desugaring_preserve_the_loop_identity() {
            let parameters = [
                ("bytes".to_owned(), BodyType::Sequence {
                    element: Box::new(u8_type()), role: BorrowRole::Shared,
                }),
                ("needle".to_owned(), u8_type()),
            ];
            let plain = ScalarBody::normalize(
                &parameters, BodyType::Option(Box::new(usize_type())), &traversal(
                    "index", "bytes", "needle", "length", false,
                ),
            ).unwrap();
            let renamed = ScalarBody::normalize(
                &[
                    ("input".to_owned(), BodyType::Sequence {
                        element: Box::new(u8_type()), role: BorrowRole::Shared,
                    }),
                    ("mark".to_owned(), u8_type()),
                ],
                BodyType::Option(Box::new(usize_type())),
                &traversal("cursor", "input", "mark", "count", false),
            ).unwrap();
            assert_eq!(plain.body_hash().unwrap(), renamed.body_hash().unwrap());
            // The flipped operand order is a different algorithm.
            let flipped = ScalarBody::normalize(
                &parameters, BodyType::Option(Box::new(usize_type())), &traversal(
                    "index", "bytes", "needle", "length", true,
                ),
            ).unwrap();
            assert_ne!(plain.body_hash().unwrap(), flipped.body_hash().unwrap());
            // The compound form desugars exactly into the plain assignment.
            let mut compound_body = traversal("index", "bytes", "needle", "length", false);
            let AuthoredStatement::While { body, .. } = &mut compound_body[2] else {
                unreachable!("the traversal statement list ends with the counted loop")
            };
            let last = body.last_mut().unwrap();
            *last = AuthoredStatement::Assign {
                place: AuthoredPlace::Local("index".to_owned()),
                compound: Some(CheckedArithmetic::Add),
                value: usize_literal(1),
            };
            let compound = ScalarBody::normalize(
                &parameters, BodyType::Option(Box::new(usize_type())), &compound_body,
            ).unwrap();
            assert_eq!(plain.body_hash().unwrap(), compound.body_hash().unwrap());
        }

        /// The assignment place exists before the statement and never
        /// creates a binding; the element surface admits exactly the
        /// exclusive sequence and the own mutable array.
        #[test]
        fn assignment_places_are_existential_and_element_writes_are_exclusive() {
            let shared = [("bytes".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role: BorrowRole::Shared,
            })];
            let exclusive = [("dst".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role: BorrowRole::Exclusive,
            })];
            // A write through a shared borrow fails closed; the same shape
            // over the exclusive role is admitted.
            let write = |target: &str| vec![
                let_binding("index", usize_type(), usize_literal(0)),
                AuthoredStatement::Assign {
                    place: AuthoredPlace::Element {
                        base: Box::new(name(target)),
                        index: Box::new(name("index")),
                    },
                    compound: None,
                    value: u8_literal(48),
                },
                ret(name("index")),
            ];
            let failure = ScalarBody::normalize(
                &shared, usize_type(), &write("bytes"),
            ).expect_err("the shared write must fail closed");
            assert!(
                failure.to_string().contains("a write through a shared sequence borrow fails closed"),
                "{failure}"
            );
            ScalarBody::normalize(&exclusive, usize_type(), &write("dst")).unwrap();
            // Assignment to an undeclared binding fails closed.
            let failure = ScalarBody::normalize(
                &[],
                usize_type(),
                &[AuthoredStatement::Assign {
                    place: AuthoredPlace::Local("missing".to_owned()),
                    compound: None,
                    value: usize_literal(0),
                }, ret(name("missing"))],
            ).expect_err("the undeclared place must fail closed");
            assert!(
                failure.to_string().contains("assignment to an undeclared binding"),
                "{failure}"
            );
        }

        #[test]
        fn midpoint_measure_requires_progress_on_both_continuing_edges() {
            let comparison = |operator, left, right| AuthoredExpression::Compare {
                operator, left: Box::new(left), right: Box::new(right),
            };
            let arithmetic = |operator, left, right| AuthoredExpression::CheckedArithmetic {
                operator, left: Box::new(left), right: Box::new(right),
            };
            let assign = |local: &str, value| AuthoredStatement::Assign {
                place: AuthoredPlace::Local(local.into()), compound: None, value,
            };
            let program = |advance, exit| vec![
                let_binding("low", usize_type(), usize_literal(0)),
                let_binding("high", usize_type(), name("n")),
                AuthoredStatement::While {
                    condition: comparison(Comparison::Less, name("low"), name("high")),
                    body: vec![
                        let_binding("mid", usize_type(), arithmetic(
                            CheckedArithmetic::Add, name("low"), arithmetic(
                                CheckedArithmetic::Divide, arithmetic(
                                    CheckedArithmetic::Subtract, name("high"), name("low"),
                                ), usize_literal(2),
                            ),
                        )),
                        AuthoredStatement::If {
                            condition: comparison(Comparison::Less, name("mid"), name("target")),
                            then_branch: vec![assign("low", advance)],
                            else_branch: vec![AuthoredStatement::If {
                                condition: comparison(Comparison::Less, name("target"), name("mid")),
                                then_branch: vec![assign("high", name("mid"))],
                                else_branch: exit,
                            }],
                        },
                    ],
                },
                ret(name("low")),
            ];
            let normalize = |source: &[AuthoredStatement]| ScalarBody::normalize(
                &[("n".into(), usize_type()), ("target".into(), usize_type())],
                usize_type(), source,
            );
            let step = || arithmetic(CheckedArithmetic::Add, name("mid"), usize_literal(1));
            let mut checked = normalize(&program(step(), vec![ret(name("mid"))])).unwrap();
            let Statement::While { measure, .. } = &mut checked.statements[2] else {
                panic!("expected the measured loop");
            };
            assert_eq!(measure.counter, 2);
            assert_eq!(measure.bound, Expression::Binding { id: 3 });
            assert_eq!(measure.direction, LoopDirection::ShrinkMidpointInterval);
            measure.direction = LoopDirection::IncrementToBound;
            assert!(checked.validate().is_err());
            assert!(normalize(&program(name("mid"), vec![ret(name("mid"))])).is_err());
            let nested_continue = AuthoredStatement::If {
                condition: comparison(Comparison::Equal, name("target"), name("mid")),
                then_branch: vec![AuthoredStatement::Continue],
                else_branch: vec![],
            };
            assert!(normalize(&program(step(), vec![nested_continue, ret(name("mid"))])).is_err());
        }

        /// Every structural measure rule fails closed with its precise
        /// reason, and a nested counted loop is admitted when each counter
        /// increments exactly once at its own top level.
        #[test]
        fn loop_measures_fail_closed_structurally() {
            let usize_parameter = [("n".to_owned(), usize_type())];
            let reject = |statements: &[AuthoredStatement], expected: &str| {
                let failure = ScalarBody::normalize(&usize_parameter, usize_type(), statements)
                    .expect_err(expected);
                assert!(failure.to_string().contains(expected), "{failure}");
            };
            let counted = |body: Vec<AuthoredStatement>| vec![
                let_binding("i", usize_type(), usize_literal(0)),
                AuthoredStatement::While {
                    condition: AuthoredExpression::Compare {
                        operator: Comparison::Less,
                        left: Box::new(name("i")),
                        right: Box::new(name("n")),
                    },
                    body,
                },
                ret(name("i")),
            ];
            // No top-level increment at all.
            reject(&counted(vec![ret(name("i"))]),
                "a counted while requires exactly one `counter = counter + 1` assignment");
            // The increment is nested, not at the top level.
            reject(&counted(vec![AuthoredStatement::If {
                condition: name("n"),
                then_branch: vec![increment("i", false)],
                else_branch: Vec::new(),
            }]), "a counted while requires exactly one `counter = counter + 1` assignment");
            // The increment is not by one.
            let mut not_by_one = counted(vec![increment("i", false)]);
            if let AuthoredStatement::While { body, .. } = &mut not_by_one[1] {
                body.pop();
                body.push(AuthoredStatement::Assign {
                    place: AuthoredPlace::Local("i".to_owned()),
                    compound: None,
                    value: AuthoredExpression::CheckedArithmetic {
                        operator: CheckedArithmetic::Add,
                        left: Box::new(name("i")),
                        right: Box::new(usize_literal(2)),
                    },
                });
            }
            reject(&not_by_one,
                "a counted while requires exactly one `counter = counter + 1` assignment");
            // The comparison operator is not falsified by the increment.
            let mut not_equal = counted(vec![increment("i", false)]);
            if let AuthoredStatement::While { condition, .. } = &mut not_equal[1] {
                *condition = AuthoredExpression::Compare {
                    operator: Comparison::NotEqual,
                    left: Box::new(name("i")),
                    right: Box::new(name("n")),
                };
            }
            reject(&not_equal,
                "compare its counter with the bound under an operator the increment eventually falsifies");
            // The counter is assigned twice in the body.
            let mut twice = counted(vec![increment("i", false)]);
            if let AuthoredStatement::While { body, .. } = &mut twice[1] {
                body.push(increment("i", false));
            }
            reject(&twice,
                "a counted while counter must be assigned only by its top-level increment");
            // The bound is assigned in the body.
            let bound_assigned = vec![
                let_binding("i", usize_type(), usize_literal(0)),
                let_binding("bound", usize_type(), name("n")),
                AuthoredStatement::While {
                    condition: AuthoredExpression::Compare {
                        operator: Comparison::Less,
                        left: Box::new(name("i")),
                        right: Box::new(name("bound")),
                    },
                    body: vec![AuthoredStatement::Assign {
                        place: AuthoredPlace::Local("bound".to_owned()),
                        compound: None,
                        value: usize_literal(0),
                    }, increment("i", false)],
                },
                ret(name("i")),
            ];
            reject(&bound_assigned, "a counted while bound must not be assigned in its body");
            // The nested counted shape is admitted.
            let nested = vec![
                let_binding("outer", usize_type(), usize_literal(0)),
                let_binding("inner", usize_type(), usize_literal(0)),
                AuthoredStatement::While {
                    condition: AuthoredExpression::Compare {
                        operator: Comparison::Less,
                        left: Box::new(name("outer")),
                        right: Box::new(usize_literal(3)),
                    },
                    body: vec![
                        AuthoredStatement::While {
                            condition: AuthoredExpression::Compare {
                                operator: Comparison::Less,
                                left: Box::new(name("inner")),
                                right: Box::new(usize_literal(3)),
                            },
                            body: vec![increment("inner", false)],
                        },
                        increment("outer", false),
                    ],
                },
                ret(name("outer")),
            ];
            ScalarBody::normalize(&[], usize_type(), &nested).unwrap();
        }

        /// `break` and `continue` bind to the nearest enclosing loop: they
        /// are admitted only inside one, leave the block on every path, and
        /// a loop never exits unconditionally. Loops fail closed inside
        /// closures, and a value form in a loop condition fails closed.
        #[test]
        fn loop_control_fails_closed_outside_and_across_boundaries() {
            let usize_parameter = [("n".to_owned(), usize_type())];
            let reject = |statements: &[AuthoredStatement], expected: &str| {
                let failure = ScalarBody::normalize(&usize_parameter, usize_type(), statements)
                    .expect_err(expected);
                assert!(failure.to_string().contains(expected), "{failure}");
            };
            // break and continue outside a loop.
            reject(&[AuthoredStatement::Break, ret(name("n"))],
                "break and continue require an enclosing loop");
            reject(&[AuthoredStatement::Continue, ret(name("n"))],
                "break and continue require an enclosing loop");
            // A statement after the break in the same block.
            reject(&[
                let_binding("i", usize_type(), usize_literal(0)),
                AuthoredStatement::While {
                    condition: AuthoredExpression::Compare {
                        operator: Comparison::Less,
                        left: Box::new(name("i")),
                        right: Box::new(name("n")),
                    },
                    body: vec![AuthoredStatement::Break, increment("i", false)],
                },
                ret(name("i")),
            ], "statement after unconditional exit in scalar subset");
            // A loop is never an unconditional exit: the body must still
            // exit after it.
            let only_loop = vec![
                let_binding("i", usize_type(), usize_literal(0)),
                AuthoredStatement::While {
                    condition: AuthoredExpression::Compare {
                        operator: Comparison::Less,
                        left: Box::new(name("i")),
                        right: Box::new(name("n")),
                    },
                    body: vec![increment("i", false)],
                },
            ];
            let failure = ScalarBody::normalize(&usize_parameter, usize_type(), &only_loop)
                .expect_err("the loop must not exit unconditionally");
            assert!(failure.to_string().contains("must exit on every path"), "{failure}");
            // The counted shape with break and continue inside is admitted:
            // each leaves one branch, and the other falls through to the
            // increment.
            let with_control = |diverge: AuthoredStatement| vec![
                let_binding("i", usize_type(), usize_literal(0)),
                AuthoredStatement::While {
                    condition: AuthoredExpression::Compare {
                        operator: Comparison::Less,
                        left: Box::new(name("i")),
                        right: Box::new(name("n")),
                    },
                    body: vec![
                        AuthoredStatement::If {
                            condition: AuthoredExpression::Compare {
                                operator: Comparison::Equal,
                                left: Box::new(name("i")),
                                right: Box::new(name("n")),
                            },
                            then_branch: vec![diverge],
                            else_branch: Vec::new(),
                        },
                        increment("i", false),
                    ],
                },
                ret(name("i")),
            ];
            ScalarBody::normalize(&usize_parameter, usize_type(),
                &with_control(AuthoredStatement::Break)).unwrap();
            ScalarBody::normalize(&usize_parameter, usize_type(),
                &with_control(AuthoredStatement::Continue)).unwrap();
            // A loop inside a closure fails closed with the boundary rule.
            let closure_loop = vec![
                AuthoredStatement::Discard(AuthoredExpression::Closure {
                    captures: Vec::new(),
                    parameters: Vec::new(),
                    result: usize_type(),
                    statements: vec![
                        AuthoredStatement::While {
                            condition: name("n"),
                            body: vec![AuthoredStatement::Break],
                        },
                        ret(usize_literal(0)),
                    ],
                }),
                ret(name("n")),
            ];
            reject(&closure_loop, "loops are not admitted inside closures");
            // A value form in the loop condition fails closed.
            let value_condition = vec![
                let_binding("i", usize_type(), usize_literal(0)),
                AuthoredStatement::While {
                    condition: AuthoredExpression::ValueIf {
                        ty: BodyType::boolean(),
                        condition: Box::new(name("n")),
                        then_statements: Vec::new(),
                        then_value: Box::new(AuthoredExpression::Bool(true)),
                        else_statements: Vec::new(),
                        else_value: Box::new(AuthoredExpression::Bool(false)),
                    },
                    body: vec![increment("i", false)],
                },
                ret(name("i")),
            ];
            reject(&value_condition,
                "a loop condition cannot contain a value-position if or match");
        }

        /// The sequence and array surfaces collapse the historical byte
        /// slice spellings and stay strict about everything else; the role
        /// is identity; the wire round-trips byte-exactly.
        #[test]
        fn sequence_surfaces_collapse_spellings_and_round_trip() {
            let shared = parse_body_type_annotation("Sequence<U8>").unwrap();
            assert_eq!(parse_body_type_annotation("ByteSlice").unwrap(), shared);
            assert_eq!(parse_body_type_annotation("&[U8]").unwrap(), shared);
            let exclusive = parse_body_type_annotation("MutSequence<U8>").unwrap();
            assert_eq!(parse_body_type_annotation("MutSequence").unwrap(), exclusive);
            assert_eq!(parse_body_type_annotation("BorrowedSlice").unwrap(), exclusive);
            assert_eq!(parse_body_type_annotation("&mut [U8]").unwrap(), exclusive);
            assert_ne!(shared, exclusive);
            let array = parse_body_type_annotation("[U8; 20]").unwrap();
            assert_eq!(array, BodyType::Array { element: Box::new(u8_type()), length: 20 });
            assert_eq!(array.annotation_name(), "[U8; 20]");
            // Generic payloads and non-scalar elements fail closed.
            assert!(parse_body_type_annotation("Sequence<T>").is_err());
            assert!(parse_body_type_annotation("Sequence<Option<U8>>").is_err());
            assert!(parse_body_type_annotation("Sequence<U128>").is_err());
            assert!(parse_body_type_annotation("Sequence<Callable<I64,Bool>>").is_err());
            assert!(parse_body_type_annotation("[U8; 0x20]").is_err());
            assert!(parse_body_type_annotation("[U8; 04]").is_err());
            // The wire spellings round-trip byte-exactly.
            assert_eq!(parse_body_type_annotation("Usize").unwrap(), usize_type());
            for (spelling, expected) in [
                ("Sequence<U8>", shared.clone()),
                ("MutSequence<U8>", exclusive.clone()),
                ("[U8; 20]", array.clone()),
                ("usize", usize_type()),
            ] {
                let wire = serde_json::to_value(&expected).unwrap();
                assert_eq!(wire, json!(spelling), "{spelling}");
                let decoded: BodyType = serde_json::from_value(wire).unwrap();
                assert_eq!(decoded, expected);
            }
            // The role is identity: the same traversal over the exclusive
            // role hashes differently.
            let traversal = || vec![
                let_binding("i", usize_type(), usize_literal(0)),
                let_binding("length", usize_type(),
                    AuthoredExpression::SliceLen { operand: Box::new(name("bytes")) }),
                AuthoredStatement::While {
                    condition: AuthoredExpression::Compare {
                        operator: Comparison::Less,
                        left: Box::new(name("i")),
                        right: Box::new(name("length")),
                    },
                    body: vec![increment("i", false)],
                },
                ret(name("length")),
            ];
            let shared_body = ScalarBody::normalize(
                &[("bytes".to_owned(), shared)], usize_type(), &traversal(),
            ).unwrap();
            let exclusive_body = ScalarBody::normalize(
                &[("bytes".to_owned(), exclusive)], usize_type(), &traversal(),
            ).unwrap();
            assert_ne!(shared_body.body_hash().unwrap(), exclusive_body.body_hash().unwrap());
        }

        /// The strict codec round-trips the loop nodes byte-exactly, and a
        /// measure disconnected from its condition or body fails closed on
        /// the wire.
        #[test]
        fn loop_wire_is_strict_and_byte_exact() {
            let statements = traversal("index", "bytes", "needle", "length", false);
            let parameters = [
                ("bytes".to_owned(), BodyType::Sequence {
                    element: Box::new(u8_type()), role: BorrowRole::Shared,
                }),
                ("needle".to_owned(), u8_type()),
            ];
            let body = ScalarBody::normalize(
                &parameters, BodyType::Option(Box::new(usize_type())), &statements,
            ).unwrap();
            let envelope = serde_json::to_value(
                AstEnvelope { encoding_version: AST_ENCODING_VERSION, body: body.clone() },
            ).unwrap();
            // The while node carries the derived measure explicitly.
            let wire = &envelope["body"]["statements"][2];
            assert_eq!(wire["kind"], json!("while"));
            assert_eq!(wire["measure"]["counter"], json!(2));
            assert_eq!(wire["measure"]["direction"], json!("increment_to_bound"));
            assert_eq!(wire["measure"]["bound"], json!({"id": 3, "kind": "binding"}));
            assert_eq!(envelope["body"]["parameters"], json!(["Sequence<U8>", "u8"]));
            assert_eq!(envelope["body"]["result"], json!("Option<Usize>"));
            // Byte-exact round-trip through the shared codec.
            let bytes = encode_body(&envelope).unwrap();
            assert_eq!(decode_body(&bytes).unwrap(), envelope);
            // A tampered measure fails closed on the wire.
            let mut tampered = envelope.clone();
            tampered["body"]["statements"][2]["measure"]["counter"] = json!(3);
            let failure = encode_body(&tampered).expect_err("the tampered measure must fail");
            assert!(
                failure.to_string().contains("loop measure does not match its condition and body"),
                "{failure}"
            );
            let mut tampered = envelope.clone();
            tampered["body"]["statements"][2]["measure"]["bound"] = json!({"id": 0, "kind": "binding"});
            assert!(encode_body(&tampered).is_err());
        }

        /// Byte-exact BodyHash vectors for the loop family, cross-checked
        /// with an independent Python SHA-256 script over the canonical JSON
        /// structure (canonical JSON with sorted keys, the domain-separated
        /// BodyHash):
        ///   import hashlib, json
        ///
        ///
        ///   def canon(v):
        ///       return json.dumps(v, sort_keys=True, separators=(",", ":"))
        ///
        ///
        ///   def bh(e):
        ///       return hashlib.sha256(b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        ///
        ///
        ///   T = 0
        ///   ret = lambda v: {"kind": "return", "value": v}
        ///   let = lambda i, ty, v: {"id": i, "initializer": v, "kind": "let", "ty": ty}
        ///   bind = lambda i: {"id": i, "kind": "binding"}
        ///   int_lit = lambda ty, v: {"kind": "integer", "ty": ty, "value": v}
        ///   cmp = lambda op, l, r: {"kind": "compare", "operator": op, "left": l, "right": r}
        ///   add = lambda l, r: {"kind": "checked_arithmetic", "operator": "add", "left": l, "right": r}
        ///   index = lambda b, i: {"kind": "index", "base": b, "index": i}
        ///   some_int = lambda p, v: {"kind": "some_integer", "payload": p, "operand": v}
        ///   none_int = lambda p: {"kind": "option_none", "payload": p}
        ///   local = lambda i: {"kind": "local", "id": i}
        ///   assign = lambda place, v: {"kind": "assign", "place": place, "value": v}
        ///   while_node = lambda c, b, counter, bound: {"kind": "while", "condition": c, "body": b,
        ///       "measure": {"counter": counter, "bound": bound, "direction": "increment_to_bound"}}
        ///   slice_len = lambda v: {"kind": "slice_len", "operand": v}
        ///
        ///   # Vector 1: the first_byte traversal over the shared sequence.
        ///   body = [
        ///       let(2, "usize", int_lit("usize", "0")),
        ///       let(3, "usize", slice_len(bind(0))),
        ///       while_node(cmp("less", bind(2), bind(3)), [
        ///           {"kind": "if",
        ///            "condition": cmp("equal", index(bind(0), bind(2)), bind(1)),
        ///            "then_branch": [ret(some_int("usize", bind(2)))],
        ///            "else_branch": []},
        ///           assign(local(2), add(bind(2), int_lit("usize", "1")))],
        ///       2, bind(3)),
        ///       ret(none_int("usize")),
        ///   ]
        ///   e = {"body": {"parameters": ["Sequence<U8>", "u8"], "result": "Option<Usize>",
        ///                 "statements": body}, "encoding_version": 1}
        ///   assert bh(e) == "<VECTOR1>"
        ///
        ///   # Vector 2: the element write over the exclusive sequence.
        ///   body = [
        ///       let(1, "usize", int_lit("usize", "0")),
        ///       while_node(cmp("less", bind(1), int_lit("usize", "20")), [
        ///           assign({"kind": "element", "base": bind(0), "index": bind(1)},
        ///                  int_lit("u8", "48")),
        ///           assign(local(1), add(bind(1), int_lit("usize", "1")))],
        ///       1, int_lit("usize", "20")),
        ///       ret(slice_len(bind(0))),
        ///   ]
        ///   e = {"body": {"parameters": ["MutSequence<U8>"], "result": "usize",
        ///                 "statements": body}, "encoding_version": 1}
        ///   assert bh(e) == "<VECTOR2>"
        ///
        ///   # Vector 3: the own array, the ordered literal and the flipped
        ///   # increment (`1 + i`).
        ///   body = [
        ///       let(0, "[Usize; 3]", {"kind": "array_literal", "length": 3, "elements": [
        ///           int_lit("usize", "1"), int_lit("usize", "2"), int_lit("usize", "3")]}),
        ///       let(1, "usize", int_lit("usize", "0")),
        ///       let(2, "usize", int_lit("usize", "0")),
        ///       while_node(cmp("less", bind(1), int_lit("usize", "3")), [
        ///           assign(local(2), add(bind(2), index(bind(0), bind(1)))),
        ///           assign(local(1), add(int_lit("usize", "1"), bind(1)))],
        ///       1, int_lit("usize", "3")),
        ///       ret(bind(2)),
        ///   ]
        ///   e = {"body": {"parameters": [], "result": "usize", "statements": body},
        ///        "encoding_version": 1}
        ///   assert bh(e) == "<VECTOR3>"
        #[test]
        fn loop_hash_vectors_match_independent_sha256() {
            let vector1 = ScalarBody::normalize(
                &[
                    ("bytes".to_owned(), BodyType::Sequence {
                        element: Box::new(u8_type()), role: BorrowRole::Shared,
                    }),
                    ("needle".to_owned(), u8_type()),
                ],
                BodyType::Option(Box::new(usize_type())),
                &traversal("index", "bytes", "needle", "length", false),
            ).unwrap();
            assert_eq!(
                vector1.body_hash().unwrap(),
                "96b92200ad27ac6a06708ac0a91a45a1edf44c8bf7a55a342b423601b16af670",
            );
            let vector2 = ScalarBody::normalize(
                &[("dst".to_owned(), BodyType::Sequence {
                    element: Box::new(u8_type()), role: BorrowRole::Exclusive,
                })],
                usize_type(),
                &vec![
                    let_binding("i", usize_type(), usize_literal(0)),
                    AuthoredStatement::While {
                        condition: AuthoredExpression::Compare {
                            operator: Comparison::Less,
                            left: Box::new(name("i")),
                            right: Box::new(usize_literal(20)),
                        },
                        body: vec![
                            AuthoredStatement::Assign {
                                place: AuthoredPlace::Element {
                                    base: Box::new(name("dst")),
                                    index: Box::new(name("i")),
                                },
                                compound: None,
                                value: u8_literal(48),
                            },
                            increment("i", false),
                        ],
                    },
                    ret(AuthoredExpression::SliceLen { operand: Box::new(name("dst")) }),
                ],
            ).unwrap();
            assert_eq!(vector2.body_hash().unwrap(),
                "dd8509d2f1bc3c171ef15d348965a44fd09709c6156222aa221401bfc107a501",
            );
            let vector3 = ScalarBody::normalize(
                &[],
                usize_type(),
                &vec![
                    let_binding("values", BodyType::Array {
                        element: Box::new(usize_type()), length: 3,
                    }, AuthoredExpression::ArrayLiteral {
                        elements: vec![usize_literal(1), usize_literal(2), usize_literal(3)],
                    }),
                    let_binding("i", usize_type(), usize_literal(0)),
                    let_binding("sum", usize_type(), usize_literal(0)),
                    AuthoredStatement::While {
                        condition: AuthoredExpression::Compare {
                            operator: Comparison::Less,
                            left: Box::new(name("i")),
                            right: Box::new(usize_literal(3)),
                        },
                        body: vec![
                            AuthoredStatement::Assign {
                                place: AuthoredPlace::Local("sum".to_owned()),
                                compound: None,
                                value: AuthoredExpression::CheckedArithmetic {
                                    operator: CheckedArithmetic::Add,
                                    left: Box::new(name("sum")),
                                    right: Box::new(AuthoredExpression::Index {
                                        base: Box::new(name("values")),
                                        index: Box::new(name("i")),
                                    }),
                                },
                            },
                            increment("i", true),
                        ],
                    },
                    ret(name("sum")),
                ],
            ).unwrap();
            assert_eq!(vector3.body_hash().unwrap(),
                "8b97ccfae2b9ac08c40c54312baf03ee47cfefe6a65dc5a04c7c7c13fc2270c0",
            );
        }
    }

}

#[cfg(test)]
mod for_owner_tests {
    use super::*;
    use serde_json::json;

    fn u8_type() -> BodyType { BodyType::Scalar(ScalarType::U8) }
    fn usize_type() -> BodyType { BodyType::Scalar(ScalarType::Usize) }
    fn usize_literal(value: u64) -> AuthoredExpression {
        AuthoredExpression::Integer { ty: ScalarType::Usize, value: value.to_string() }
    }
    fn u8_literal(value: u8) -> AuthoredExpression {
        AuthoredExpression::Integer { ty: ScalarType::U8, value: value.to_string() }
    }
    fn name(binding: &str) -> AuthoredExpression {
        AuthoredExpression::Name(binding.to_owned())
    }
    fn ret(value: AuthoredExpression) -> AuthoredStatement {
        AuthoredStatement::Return(value)
    }
    fn let_binding(name: &str, ty: BodyType, initializer: AuthoredExpression) -> AuthoredStatement {
        AuthoredStatement::Let { name: name.to_owned(), ty, initializer }
    }

    /// The traversal identity: the element role follows the iterator's
    /// surface, the pull order and the body order are identity, and the
    /// pattern binding is the element itself.
    #[test]
    fn for_traversal_identity_rules() {
        let body = |role: BorrowRole| ScalarBody::normalize(
            &[("bytes".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role,
            }), ("needle".to_owned(), u8_type())],
            BodyType::Option(Box::new(u8_type())),
            &[
                AuthoredStatement::For {
                    iterator: name("bytes"),
                    pattern: AuthoredPattern::Binding("byte".to_owned()),
                    body: vec![AuthoredStatement::If {
                        condition: AuthoredExpression::Compare {
                            operator: Comparison::Equal,
                            left: Box::new(name("byte")),
                            right: Box::new(name("needle")),
                        },
                        then_branch: vec![ret(AuthoredExpression::SomeInteger {
                            payload: ScalarType::U8,
                            operand: Box::new(name("byte")),
                        })],
                        else_branch: Vec::new(),
                    }],
                },
                ret(AuthoredExpression::OptionNone { payload: ScalarType::U8 }),
            ],
        ).unwrap();
        // The same traversal over the shared and the exclusive surface
        // hashes differently: the element role is identity through the
        // iterator's surface.
        let shared = body(BorrowRole::Shared);
        let exclusive = body(BorrowRole::Exclusive);
        assert_ne!(shared.body_hash().unwrap(), exclusive.body_hash().unwrap());
        // Renaming the element binding preserves the hash.
        let renamed = ScalarBody::normalize(
            &[("input".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role: BorrowRole::Shared,
            }), ("mark".to_owned(), u8_type())],
            BodyType::Option(Box::new(u8_type())),
            &[
                AuthoredStatement::For {
                    iterator: name("input"),
                    pattern: AuthoredPattern::Binding("item".to_owned()),
                    body: vec![AuthoredStatement::If {
                        condition: AuthoredExpression::Compare {
                            operator: Comparison::Equal,
                            left: Box::new(name("item")),
                            right: Box::new(name("mark")),
                        },
                        then_branch: vec![ret(AuthoredExpression::SomeInteger {
                            payload: ScalarType::U8,
                            operand: Box::new(name("item")),
                        })],
                        else_branch: Vec::new(),
                    }],
                },
                ret(AuthoredExpression::OptionNone { payload: ScalarType::U8 }),
            ],
        ).unwrap();
        assert_eq!(shared.body_hash().unwrap(), renamed.body_hash().unwrap());
        // The pull/body order is identity: an extra statement inside the
        // body changes the hash, and a wildcard pattern discards the
        // element without binding one.
        let order = ScalarBody::normalize(
            &[("bytes".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role: BorrowRole::Shared,
            }), ("needle".to_owned(), u8_type())],
            BodyType::Option(Box::new(u8_type())),
            &[
                AuthoredStatement::For {
                    iterator: name("bytes"),
                    pattern: AuthoredPattern::Wildcard,
                    body: vec![AuthoredStatement::If {
                        condition: AuthoredExpression::Compare {
                            operator: Comparison::Equal,
                            left: Box::new(name("needle")),
                            right: Box::new(u8_literal(0)),
                        },
                        then_branch: vec![ret(AuthoredExpression::SomeInteger {
                            payload: ScalarType::U8,
                            operand: Box::new(u8_literal(0)),
                        })],
                        else_branch: Vec::new(),
                    }],
                },
                ret(AuthoredExpression::OptionNone { payload: ScalarType::U8 }),
            ],
        ).unwrap();
        assert_ne!(shared.body_hash().unwrap(), order.body_hash().unwrap());
    }

    /// The traversal fail-closed map: constructor patterns, non-iterator
    /// surfaces, borrowed owners and closures carry their reasons.
    #[test]
    fn for_traversal_fails_closed() {
        let fail = |parameters: &[(String, BodyType)], pattern: AuthoredPattern,
                    iterator: AuthoredExpression, fragment: &str| {
            let failure = ScalarBody::normalize(parameters, usize_type(), &[
                AuthoredStatement::For {
                    iterator, pattern, body: Vec::new(),
                },
                ret(usize_literal(0)),
            ]).expect_err(fragment);
            assert!(failure.to_string().contains(fragment), "{failure}");
        };
        // The traversal is not a sum: constructor patterns fail closed.
        fail(
            &[("bytes".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role: BorrowRole::Shared,
            })],
            AuthoredPattern::Some(Box::new(AuthoredPattern::Binding("byte".to_owned()))),
            name("bytes"),
            "a for pattern binds the element or discards it",
        );
        // Scalars do not iterate.
        fail(
            &[("flag".to_owned(), BodyType::boolean())],
            AuthoredPattern::Binding("item".to_owned()),
            name("flag"),
            "a for iterator must be a sequence, an own array or an owned owner",
        );
        // Iterating a borrowed owner is outside the increment.
        fail(
            &[("owner".to_owned(), byte_owner(OwnerKind::Allocation, OwnerBorrow::Shared))],
            AuthoredPattern::Binding("item".to_owned()),
            name("owner"),
            "iterating a borrowed owner is outside this projection",
        );
        // Loops stay fail-closed inside closures.
        let failure = ScalarBody::normalize(
            &[("bytes".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role: BorrowRole::Shared,
            })],
            usize_type(),
            &[
                AuthoredStatement::Discard(AuthoredExpression::Closure {
                    captures: vec![AuthoredCapture { name: "bytes".to_owned(), mode: CaptureMode::Shared }],
                    parameters: Vec::new(),
                    result: usize_type(),
                    statements: vec![AuthoredStatement::For {
                        iterator: name("bytes"),
                        pattern: AuthoredPattern::Wildcard,
                        body: Vec::new(),
                    }],
                }),
                ret(usize_literal(0)),
            ],
        ).expect_err("loops are not admitted inside closures");
        assert!(failure.to_string().contains("loops are not admitted inside closures"), "{failure}");
    }

    /// The owner surfaces: the spellings round-trip, the collapse spelling
    /// stays decode-only, and the wire rejects tampered elements.
    #[test]
    fn owner_surfaces_round_trip_strictly() {
        for (spelling, ty) in [
            ("Allocation<U8>", byte_owner(OwnerKind::Allocation, OwnerBorrow::Owned)),
            ("Vector<U8>", byte_owner(OwnerKind::Vector, OwnerBorrow::Owned)),
            ("&mut Allocation<U8>", byte_owner(OwnerKind::Allocation, OwnerBorrow::Exclusive)),
            ("ByteVec", byte_owner(OwnerKind::Vector, OwnerBorrow::Owned)),
        ] {
            assert_eq!(BodyType::from_annotation(spelling).unwrap(), ty, "{spelling}");
            assert_eq!(BodyType::from_wire_name(&ty.annotation_name()).unwrap(), ty);
        }
        // The canonical spellings re-serialize byte-exactly; the collapse
        // spelling serializes to the canonical form.
        assert_eq!(byte_owner(OwnerKind::Vector, OwnerBorrow::Owned).annotation_name(), "Vector<U8>");
        assert_eq!(
            byte_owner(OwnerKind::Allocation, OwnerBorrow::Exclusive).annotation_name(),
            "&mut Allocation<U8>",
        );
        // Non-byte owner elements fail closed on every surface.
        assert!(BodyType::from_annotation("Allocation<U16>").is_err());
        assert!(BodyType::from_annotation("Vector<Bool>").is_err());
        // A shared owner borrow has no parameter spelling.
        assert!(BodyType::from_annotation("&Allocation<U8>").is_err());
        assert!(BodyType::from_annotation("&Vector<U8>").is_err());
        // The byte owner joins the sequence element surface and stays
        // decode-only for the collapse spelling.
        assert_eq!(
            BodyType::from_annotation("Sequence<ByteVec>").unwrap(),
            BodyType::Sequence {
                element: Box::new(byte_owner(OwnerKind::Vector, OwnerBorrow::Owned)),
                role: BorrowRole::Shared,
            },
        );
        assert_eq!(
            BodyType::from_annotation("Sequence<Vector<U8>>").unwrap(),
            BodyType::Sequence {
                element: Box::new(byte_owner(OwnerKind::Vector, OwnerBorrow::Owned)),
                role: BorrowRole::Shared,
            },
        );
        assert!(BodyType::from_annotation("Sequence<Allocation<U16>>").is_err());
        // The unit surface rides sums and stays off the binding surfaces.
        assert_eq!(
            BodyType::from_annotation("Result<Unit, U8>").unwrap(),
            BodyType::Result(
                Box::new(BodyType::Unit),
                Box::new(u8_type()),
            ),
        );
        assert!(BodyType::from_annotation("Unit").is_err());
    }

    /// The allocation-operation rules: the reservations type by context,
    /// the push result is the unit/element pair, the consumption moves the
    /// allocation into the vector, and the unit payload cannot be
    /// constructed or bound.
    #[test]
    fn allocation_operations_type_strictly() {
        let owner = byte_owner(OwnerKind::Allocation, OwnerBorrow::Owned);
        let push_body = |initializer: AuthoredExpression, ty: BodyType| ScalarBody::normalize(
            &[("owner".to_owned(), owner.clone())],
            usize_type(),
            &[
                let_binding("pushed", ty, initializer),
                ret(AuthoredExpression::Len { owner: Box::new(name("owner")) }),
            ],
        );
        // The push result is the honest sum: a unit ok and the element err.
        let pushed = push_body(
            AuthoredExpression::Push {
                owner: Box::new(name("owner")),
                value: Box::new(u8_literal(7)),
            },
            BodyType::Result(Box::new(BodyType::Unit), Box::new(u8_type())),
        ).unwrap();
        assert!(pushed.body_hash().is_ok());
        // A pushed bool mismatches the element type.
        assert!(push_body(
            AuthoredExpression::Push {
                owner: Box::new(name("owner")),
                value: Box::new(AuthoredExpression::Bool(true)),
            },
            BodyType::Result(Box::new(BodyType::Unit), Box::new(u8_type())),
        ).is_err());
        // The ok constructor cannot produce the unit payload.
        let failure = ScalarBody::normalize(
            &[],
            BodyType::Result(Box::new(BodyType::Unit), Box::new(u8_type())),
            &[ret(AuthoredExpression::Ok { operand: Box::new(u8_literal(1)) })],
        ).expect_err("ok cannot construct a unit payload");
        assert!(failure.to_string().contains("ok cannot construct a unit payload"), "{failure}");
        // The unit surface carries no value: a unit binding fails closed.
        let failure = ScalarBody::normalize(
            &[],
            BodyType::Scalar(ScalarType::Bool),
            &[let_binding("nothing", BodyType::Unit, AuthoredExpression::I64(0))],
        ).expect_err("unit bindings fail closed");
        assert!(failure.to_string().contains("unit surface carries no value"), "{failure}");
        // The reservation types by its binding context.
        let reserved = ScalarBody::normalize(
            &[],
            usize_type(),
            &[
                let_binding("owner", owner.clone(), AuthoredExpression::Values {
                    capacity: Box::new(usize_literal(3)),
                }),
                ret(AuthoredExpression::Len { owner: Box::new(name("owner")) }),
            ],
        ).unwrap();
        assert!(reserved.body_hash().is_ok());
        // A reservation without an owner context fails closed.
        let failure = ScalarBody::normalize(
            &[],
            usize_type(),
            &[
                let_binding("count", usize_type(), AuthoredExpression::Values {
                    capacity: Box::new(usize_literal(3)),
                }),
                ret(name("count")),
            ],
        ).expect_err("values requires an owned owner binding");
        assert!(failure.to_string().contains("values requires an owned owner binding"), "{failure}");
        // The consumption moves an owned allocation into the vector.
        let consumed = ScalarBody::normalize(
            &[],
            byte_owner(OwnerKind::Vector, OwnerBorrow::Owned),
            &[
                let_binding("owner", owner.clone(), AuthoredExpression::Values {
                    capacity: Box::new(usize_literal(3)),
                }),
                ret(AuthoredExpression::IntoValues { owner: Box::new(name("owner")) }),
            ],
        ).unwrap();
        assert!(consumed.body_hash().is_ok());
    }

    /// The range-view rules: the end bound is optional and its presence is
    /// identity, the bounds are Usize, and value forms in bounds fail
    /// closed.
    #[test]
    fn range_view_rules() {
        let view = |end: Option<AuthoredExpression>| ScalarBody::normalize(
            &[("bytes".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role: BorrowRole::Shared,
            })],
            usize_type(),
            &[
                let_binding("view", BodyType::Sequence {
                    element: Box::new(u8_type()), role: BorrowRole::Shared,
                }, AuthoredExpression::RangeSlice {
                    base: Box::new(name("bytes")),
                    start: Box::new(usize_literal(1)),
                    end: end.map(Box::new),
                }),
                ret(AuthoredExpression::SliceLen { operand: Box::new(name("view")) }),
            ],
        ).unwrap();
        // The open view and the bounded view are different identities.
        assert_ne!(view(None).body_hash().unwrap(), view(Some(usize_literal(2))).body_hash().unwrap());
        // An owner base fails closed.
        let failure = ScalarBody::normalize(
            &[("owner".to_owned(), byte_owner(OwnerKind::Allocation, OwnerBorrow::Owned))],
            usize_type(),
            &[
                let_binding("view", BodyType::Sequence {
                    element: Box::new(u8_type()), role: BorrowRole::Shared,
                }, AuthoredExpression::RangeSlice {
                    base: Box::new(name("owner")),
                    start: Box::new(usize_literal(1)),
                    end: None,
                }),
                ret(AuthoredExpression::SliceLen { operand: Box::new(name("view")) }),
            ],
        ).expect_err("owner bases fail closed");
        assert!(failure.to_string().contains("a range view requires a sequence or array base"), "{failure}");
    }

    /// The byte-exact BodyHash vectors of the for-owner family,
    /// cross-checked with an independent Python canonical-JSON SHA-256
    /// script; all pinned historical vectors pass byte-for-byte unchanged
    /// because every addition is a new node or spelling no historical
    /// encoding used.
    ///
    ///   import hashlib, json
    ///   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
    ///   def bh(e): return hashlib.sha256(
    ///       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
    ///   bind = lambda i: {"kind": "binding", "id": i}
    ///   u8 = lambda v: {"kind": "integer", "ty": "u8", "value": str(v)}
    ///   us = lambda v: {"kind": "integer", "ty": "usize", "value": str(v)}
    ///
    ///   # Vector 1: the traversal over a shared byte sequence; the element
    ///   # binding, the comparison and the early some are the identity.
    ///   e = {"body": {"parameters": ["Sequence<U8>", "u8"], "result": "Option<U8>",
    ///                 "statements": [
    ///       {"kind": "for", "iterator": bind(0), "pattern": {"kind": "binding", "id": 2},
    ///        "body": [{"kind": "if",
    ///            "condition": {"kind": "compare", "operator": "equal", "left": bind(2),
    ///                "right": bind(1)},
    ///            "then_branch": [{"kind": "return", "value": {"kind": "some_integer",
    ///                "payload": "u8", "operand": bind(2)}}],
    ///            "else_branch": []}]},
    ///       {"kind": "return", "value": {"kind": "option_none", "payload": "u8"}}]},
    ///        "encoding_version": 1}
    ///   assert bh(e) == "<VECTOR1>"
    ///
    ///   # Vector 2: the owner state — the reservation, the push and the
    ///   # length read.
    ///   e = {"body": {"parameters": [], "result": "usize", "statements": [
    ///       {"kind": "let", "id": 0, "ty": "Allocation<U8>",
    ///        "initializer": {"kind": "allocation_values", "capacity": us(3)}},
    ///       {"kind": "discard", "value": {"kind": "allocation_push", "owner": bind(0),
    ///        "value": u8(7)}},
    ///       {"kind": "return", "value": {"kind": "allocation_len", "owner": bind(0)}}]},
    ///        "encoding_version": 1}
    ///   assert bh(e) == "<VECTOR2>"
    ///
    ///   # Vector 3: the open range view; the bounded view is a different
    ///   # identity (the end field's presence is identity).
    ///   e = {"body": {"parameters": ["Sequence<U8>"], "result": "usize", "statements": [
    ///       {"kind": "let", "id": 1, "ty": "Sequence<U8>",
    ///        "initializer": {"kind": "range_slice", "base": bind(0), "start": us(1)}},
    ///       {"kind": "return", "value": {"kind": "slice_len", "operand": bind(1)}}]},
    ///        "encoding_version": 1}
    ///   assert bh(e) == "<VECTOR3>"
    #[test]
    fn for_owner_hash_vectors_match_independent_sha256() {
        let vector1 = ScalarBody::normalize(
            &[
                ("bytes".to_owned(), BodyType::Sequence {
                    element: Box::new(u8_type()), role: BorrowRole::Shared,
                }),
                ("needle".to_owned(), u8_type()),
            ],
            BodyType::Option(Box::new(u8_type())),
            &[
                AuthoredStatement::For {
                    iterator: name("bytes"),
                    pattern: AuthoredPattern::Binding("byte".to_owned()),
                    body: vec![AuthoredStatement::If {
                        condition: AuthoredExpression::Compare {
                            operator: Comparison::Equal,
                            left: Box::new(name("byte")),
                            right: Box::new(name("needle")),
                        },
                        then_branch: vec![ret(AuthoredExpression::SomeInteger {
                            payload: ScalarType::U8,
                            operand: Box::new(name("byte")),
                        })],
                        else_branch: Vec::new(),
                    }],
                },
                ret(AuthoredExpression::OptionNone { payload: ScalarType::U8 }),
            ],
        ).unwrap();
        assert_eq!(
            vector1.body_hash().unwrap(),
            "0826c9dd5004fd868f565a7fae8f5283ceba5cb95903076a63a678c1e36da8ba",
        );
        let vector2 = ScalarBody::normalize(
            &[],
            usize_type(),
            &[
                let_binding("owner", byte_owner(OwnerKind::Allocation, OwnerBorrow::Owned),
                    AuthoredExpression::Values { capacity: Box::new(usize_literal(3)) }),
                AuthoredStatement::Discard(AuthoredExpression::Push {
                    owner: Box::new(name("owner")),
                    value: Box::new(u8_literal(7)),
                }),
                ret(AuthoredExpression::Len { owner: Box::new(name("owner")) }),
            ],
        ).unwrap();
        assert_eq!(
            vector2.body_hash().unwrap(),
            "0802254bfed3a052dc482710fa3cb0b8755e9e00205d5c07bd4ef23b43ad3258",
        );
        let vector3 = ScalarBody::normalize(
            &[("bytes".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role: BorrowRole::Shared,
            })],
            usize_type(),
            &[
                let_binding("view", BodyType::Sequence {
                    element: Box::new(u8_type()), role: BorrowRole::Shared,
                }, AuthoredExpression::RangeSlice {
                    base: Box::new(name("bytes")),
                    start: Box::new(usize_literal(1)),
                    end: None,
                }),
                ret(AuthoredExpression::SliceLen { operand: Box::new(name("view")) }),
            ],
        ).unwrap();
        assert_eq!(
            vector3.body_hash().unwrap(),
            "9979f31c1f385d66cdc4789e7888afd42a1271e1956106b1c13140793f1db335",
        );
        // The bounded view is a different identity from the open view.
        let bounded = ScalarBody::normalize(
            &[("bytes".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role: BorrowRole::Shared,
            })],
            usize_type(),
            &[
                let_binding("view", BodyType::Sequence {
                    element: Box::new(u8_type()), role: BorrowRole::Shared,
                }, AuthoredExpression::RangeSlice {
                    base: Box::new(name("bytes")),
                    start: Box::new(usize_literal(1)),
                    end: Some(Box::new(usize_literal(2))),
                }),
                ret(AuthoredExpression::SliceLen { operand: Box::new(name("view")) }),
            ],
        ).unwrap();
        assert_ne!(vector3.body_hash().unwrap(), bounded.body_hash().unwrap());
        // The wire round-trip is byte-exact for every new node family.
        for vector in [vector1, vector2, vector3] {
            let ast = serde_json::to_value(AstEnvelope {
                encoding_version: AST_ENCODING_VERSION, body: vector,
            }).unwrap();
            let bytes = encode_body(&ast).unwrap();
            assert_eq!(decode_body(&bytes).unwrap(), ast);
        }
    }
}

#[cfg(test)]
mod loop_iterator_tests {
    use super::*;
    use serde_json::json;

    fn bool_type() -> BodyType { BodyType::Scalar(ScalarType::Bool) }
    fn u8_type() -> BodyType { BodyType::Scalar(ScalarType::U8) }
    fn usize_type() -> BodyType { BodyType::Scalar(ScalarType::Usize) }
    fn usize_literal(value: u64) -> AuthoredExpression {
        AuthoredExpression::Integer { ty: ScalarType::Usize, value: value.to_string() }
    }
    fn u8_literal(value: u8) -> AuthoredExpression {
        AuthoredExpression::Integer { ty: ScalarType::U8, value: value.to_string() }
    }
    fn name(binding: &str) -> AuthoredExpression {
        AuthoredExpression::Name(binding.to_owned())
    }
    fn ret(value: AuthoredExpression) -> AuthoredStatement {
        AuthoredStatement::Return(value)
    }
    fn let_binding(name: &str, ty: BodyType, initializer: AuthoredExpression) -> AuthoredStatement {
        AuthoredStatement::Let { name: name.to_owned(), ty, initializer }
    }
    fn increment(place: &str) -> AuthoredStatement {
        AuthoredStatement::Assign {
            place: AuthoredPlace::Local(place.to_owned()),
            compound: None,
            value: AuthoredExpression::CheckedArithmetic {
                operator: CheckedArithmetic::Add,
                left: Box::new(name(place)),
                right: Box::new(usize_literal(1)),
            },
        }
    }
    fn equal(left: AuthoredExpression, right: AuthoredExpression) -> AuthoredExpression {
        AuthoredExpression::Compare {
            operator: Comparison::Equal,
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    /// The unconditional loop follows the rustc `!` divergence rule
    /// structurally: it diverges exactly when no break belonging to it
    /// occurs in its body, so the statements after a diverging loop fail
    /// closed, a diverging loop is a legal exit path, and a loop with a
    /// break may complete. A break inside a nested loop belongs to that
    /// nested loop, and loops stay fail-closed inside closures.
    #[test]
    fn loop_divergence_follows_rustc_never_semantics() {
        let spin = |with_break: bool, tail: bool| ScalarBody::normalize(
            &[("limit".to_owned(), usize_type())],
            usize_type(),
            &{
                let mut statements = vec![
                    let_binding("count", usize_type(), usize_literal(0)),
                    AuthoredStatement::Loop {
                        body: vec![
                            AuthoredStatement::If {
                                condition: equal(name("count"), name("limit")),
                                then_branch: if with_break {
                                    vec![AuthoredStatement::Break]
                                } else {
                                    Vec::new()
                                },
                                else_branch: Vec::new(),
                            },
                            increment("count"),
                        ],
                    },
                ];
                if !tail { statements.push(ret(name("count"))); }
                statements
            },
        );
        // A loop with a break may complete: the return after it runs.
        spin(true, false).unwrap();
        // Without the break the loop diverges — the rustc `!` rule — so the
        // statements after it fail closed...
        let failure = spin(false, false)
            .expect_err("a diverging loop is an unconditional exit");
        assert!(failure.to_string().contains("statement after unconditional exit"), "{failure}");
        // ...and as the body's exit path it satisfies the all-paths rule.
        spin(false, true).unwrap();
        // A break inside a nested loop binds to that nested loop, so the
        // outer loop still diverges and the statements after it fail.
        let failure = ScalarBody::normalize(
            &[("limit".to_owned(), usize_type())],
            usize_type(),
            &[
                let_binding("count", usize_type(), usize_literal(0)),
                AuthoredStatement::Loop {
                    body: vec![
                        AuthoredStatement::Loop {
                            body: vec![
                                AuthoredStatement::If {
                                    condition: equal(name("count"), name("limit")),
                                    then_branch: vec![AuthoredStatement::Break],
                                    else_branch: Vec::new(),
                                },
                                increment("count"),
                            ],
                        },
                    ],
                },
                ret(name("count")),
            ],
        ).expect_err("the inner break belongs to the inner loop");
        assert!(failure.to_string().contains("statement after unconditional exit"), "{failure}");
        // The same shape with the break moved to the outer body completes:
        // the inner loop keeps its own break, so it completes, and the
        // outer break binds to the outer loop.
        ScalarBody::normalize(
            &[("limit".to_owned(), usize_type())],
            usize_type(),
            &[
                let_binding("count", usize_type(), usize_literal(0)),
                AuthoredStatement::Loop {
                    body: vec![
                        AuthoredStatement::Loop {
                            body: vec![
                                AuthoredStatement::If {
                                    condition: equal(name("count"), name("limit")),
                                    then_branch: vec![AuthoredStatement::Break],
                                    else_branch: Vec::new(),
                                },
                                increment("count"),
                            ],
                        },
                        AuthoredStatement::If {
                            condition: equal(name("limit"), usize_literal(0)),
                            then_branch: vec![AuthoredStatement::Break],
                            else_branch: Vec::new(),
                        },
                    ],
                },
                ret(name("count")),
            ],
        ).unwrap();
        // A loop inside a closure fails closed with the boundary rule.
        let failure = ScalarBody::normalize(
            &[],
            usize_type(),
            &[
                AuthoredStatement::Discard(AuthoredExpression::Closure {
                    captures: Vec::new(),
                    parameters: Vec::new(),
                    result: usize_type(),
                    statements: vec![
                        AuthoredStatement::Loop { body: Vec::new() },
                        ret(usize_literal(0)),
                    ],
                }),
                ret(usize_literal(0)),
            ],
        ).expect_err("loops are not admitted inside closures");
        assert!(failure.to_string().contains("loops are not admitted inside closures"), "{failure}");
    }

    /// The loop and the counted while are distinct identities even when
    /// they compute the same effect: the node kind and the while's measure
    /// are identity, while renames inside the loop body stay
    /// rename-invariant.
    #[test]
    fn loop_and_while_are_distinct_identities() {
        let counted_while = ScalarBody::normalize(
            &[("limit".to_owned(), usize_type())],
            usize_type(),
            &[
                let_binding("count", usize_type(), usize_literal(0)),
                AuthoredStatement::While {
                    condition: AuthoredExpression::Compare {
                        operator: Comparison::Less,
                        left: Box::new(name("count")),
                        right: Box::new(name("limit")),
                    },
                    body: vec![increment("count")],
                },
                ret(name("count")),
            ],
        ).unwrap();
        let loop_break = ScalarBody::normalize(
            &[("limit".to_owned(), usize_type())],
            usize_type(),
            &[
                let_binding("count", usize_type(), usize_literal(0)),
                AuthoredStatement::Loop {
                    body: vec![
                        AuthoredStatement::If {
                            condition: equal(name("count"), name("limit")),
                            then_branch: vec![AuthoredStatement::Break],
                            else_branch: Vec::new(),
                        },
                        increment("count"),
                    ],
                },
                ret(name("count")),
            ],
        ).unwrap();
        assert_ne!(counted_while.body_hash().unwrap(), loop_break.body_hash().unwrap());
        // Renaming the loop's local preserves BodyHash.
        let renamed = ScalarBody::normalize(
            &[("limit".to_owned(), usize_type())],
            usize_type(),
            &[
                let_binding("step", usize_type(), usize_literal(0)),
                AuthoredStatement::Loop {
                    body: vec![
                        AuthoredStatement::If {
                            condition: equal(name("step"), name("limit")),
                            then_branch: vec![AuthoredStatement::Break],
                            else_branch: Vec::new(),
                        },
                        increment("step"),
                    ],
                },
                ret(name("step")),
            ],
        ).unwrap();
        assert_eq!(loop_break.body_hash().unwrap(), renamed.body_hash().unwrap());
    }

    /// The pull-iterator surfaces: the spellings round-trip, the role is
    /// identity, and generic, compound and owner elements fail closed.
    #[test]
    fn iterator_surfaces_round_trip_strictly() {
        let owning = BodyType::Iterator { element: Box::new(u8_type()), role: None };
        let shared = BodyType::Iterator {
            element: Box::new(u8_type()), role: Some(BorrowRole::Shared),
        };
        let exclusive = BodyType::Iterator {
            element: Box::new(usize_type()), role: Some(BorrowRole::Exclusive),
        };
        for (spelling, ty) in [
            ("Iterator<U8>", &owning),
            ("Iterator<Shared<U8>>", &shared),
            ("Iterator<Exclusive<Usize>>", &exclusive),
        ] {
            assert_eq!(&BodyType::from_annotation(spelling).unwrap(), ty, "{spelling}");
            assert_eq!(&BodyType::from_wire_name(spelling).unwrap(), ty, "{spelling}");
            assert_eq!(&ty.annotation_name(), &spelling.to_owned(), "{spelling}");
            assert_eq!(&BodyType::from_wire_name(&ty.annotation_name()).unwrap(), ty);
        }
        // The roles are identity.
        assert_ne!(owning, shared);
        assert_ne!(shared, exclusive);
        // The declared type variables join the element surface (owner
        // decision, 2026-12-12): the real generic cursor surfaces spell
        // `Iterator<T>` and `Iterator<Shared<T>>`, and the wire admits the
        // canonical spellings.
        let variable = BodyType::TypeVar { name: "T".to_owned() };
        assert_eq!(
            BodyType::from_annotation_in("Iterator<T>", &["T".to_owned()]).unwrap(),
            BodyType::Iterator { element: Box::new(variable.clone()), role: None },
        );
        assert_eq!(
            BodyType::from_wire_name("Iterator<Shared<T>>").unwrap(),
            BodyType::Iterator {
                element: Box::new(variable.clone()), role: Some(BorrowRole::Shared),
            },
        );
        // The no-variables annotation parser keeps failing closed on bare
        // variable names, and the wire rejects noncanonical spellings.
        assert!(BodyType::from_annotation("Iterator<T>").is_err());
        assert!(BodyType::from_wire_name("Iterator<Q>").is_err());
        // Compound payloads, owner elements and the word-only U128 fail
        // closed: the pull-iterator fragment yields owned scalar values.
        assert!(BodyType::from_annotation("Iterator<Option<U8>>").is_err());
        assert!(BodyType::from_annotation("Iterator<Shared<Option<U8>>>").is_err());
        assert!(BodyType::from_annotation("Iterator<Vector<U8>>").is_err());
        assert!(BodyType::from_annotation("Iterator<U128>").is_err());
        assert!(BodyType::from_annotation("Iterator<F64>").is_err());
        // Malformed spellings fail closed.
        assert!(BodyType::from_annotation("Iterator<U8").is_err());
        assert!(BodyType::from_annotation("Iterator<Shared<U8>").is_err());
    }

    /// The pull closure as the one admitted typed closure position: the
    /// zero-argument pull types by its iterator binding context, the pull
    /// payload must match the context's element, and nested from_fn
    /// constructors fail closed. The into_iter consumption is typed
    /// bottom-up over owned iterables only.
    #[test]
    fn from_fn_and_into_iter_type_strictly() {
        let shared_bytes = BodyType::Sequence {
            element: Box::new(u8_type()), role: BorrowRole::Shared,
        };
        let pull = |result: BodyType| AuthoredExpression::Closure {
            captures: vec![
                AuthoredCapture { name: "index".to_owned(), mode: CaptureMode::Exclusive },
                AuthoredCapture { name: "bytes".to_owned(), mode: CaptureMode::Shared },
            ],
            parameters: Vec::new(),
            result: result.clone(),
            statements: vec![
                AuthoredStatement::If {
                    condition: equal(
                        name("index"),
                        AuthoredExpression::SliceLen { operand: Box::new(name("bytes")) },
                    ),
                    then_branch: vec![ret(AuthoredExpression::OptionNone {
                        payload: ScalarType::U8,
                    })],
                    else_branch: Vec::new(),
                },
                ret(AuthoredExpression::SomeInteger {
                    payload: ScalarType::U8,
                    operand: Box::new(u8_literal(7)),
                }),
            ],
        };
        let cursor = |element: BodyType, result: BodyType| ScalarBody::normalize(
            &[("bytes".to_owned(), shared_bytes.clone())],
            BodyType::Iterator { element: Box::new(element), role: Some(BorrowRole::Shared) },
            &[
                let_binding("index", usize_type(), usize_literal(0)),
                let_binding(
                    "cursor",
                    BodyType::Iterator {
                        element: Box::new(u8_type()), role: Some(BorrowRole::Shared),
                    },
                    AuthoredExpression::FromFn { pull: Box::new(pull(result)) },
                ),
                ret(name("cursor")),
            ],
        );
        // The admitted cursor: the pull payload matches the context element.
        let admitted = cursor(u8_type(), BodyType::Option(Box::new(u8_type()))).unwrap();
        assert!(admitted.body_hash().is_ok());
        // The context is the identity: a different role is a different
        // body.
        let exclusive_context = ScalarBody::normalize(
            &[("bytes".to_owned(), shared_bytes.clone())],
            BodyType::Iterator { element: Box::new(u8_type()), role: Some(BorrowRole::Exclusive) },
            &[
                let_binding("index", usize_type(), usize_literal(0)),
                let_binding(
                    "cursor",
                    BodyType::Iterator {
                        element: Box::new(u8_type()), role: Some(BorrowRole::Exclusive),
                    },
                    AuthoredExpression::FromFn {
                        pull: Box::new(pull(BodyType::Option(Box::new(u8_type())))),
                    },
                ),
                ret(name("cursor")),
            ],
        ).unwrap();
        assert_ne!(admitted.body_hash().unwrap(), exclusive_context.body_hash().unwrap());
        // A pull payload that mismatches the context element fails closed.
        let failure = cursor(u8_type(), BodyType::Option(Box::new(bool_type())))
            .expect_err("the pull payload must match the iterator element");
        assert!(failure.to_string().contains("pull payload does not match"), "{failure}");
        // A non-iterator context fails closed.
        let failure = ScalarBody::normalize(
            &[("bytes".to_owned(), shared_bytes.clone())],
            usize_type(),
            &[
                let_binding("index", usize_type(), usize_literal(0)),
                let_binding(
                    "count",
                    usize_type(),
                    AuthoredExpression::FromFn {
                        pull: Box::new(pull(BodyType::Option(Box::new(u8_type())))),
                    },
                ),
                ret(name("count")),
            ],
        ).expect_err("from_fn requires an iterator context");
        assert!(failure.to_string().contains("from_fn requires an iterator binding or result"), "{failure}");
        // A pull with a parameter fails closed.
        let parameterized = AuthoredExpression::Closure {
            captures: Vec::new(),
            parameters: vec![AuthoredClosureParameter { name: "seed".to_owned(), ty: usize_type() }],
            result: BodyType::Option(Box::new(u8_type())),
            statements: vec![ret(AuthoredExpression::None { payload: u8_type() })],
        };
        let failure = ScalarBody::normalize(
            &[],
            BodyType::Iterator { element: Box::new(u8_type()), role: None },
            &[
                let_binding(
                    "cursor",
                    BodyType::Iterator { element: Box::new(u8_type()), role: None },
                    AuthoredExpression::FromFn { pull: Box::new(parameterized) },
                ),
                ret(name("cursor")),
            ],
        ).expect_err("the pull must be zero-argument");
        assert!(failure.to_string().contains("zero-argument closure"), "{failure}");
        // A pull that does not return an option fails closed.
        let failure = ScalarBody::normalize(
            &[],
            BodyType::Iterator { element: Box::new(u8_type()), role: None },
            &[
                let_binding(
                    "cursor",
                    BodyType::Iterator { element: Box::new(u8_type()), role: None },
                    AuthoredExpression::FromFn {
                        pull: Box::new(AuthoredExpression::Closure {
                            captures: Vec::new(),
                            parameters: Vec::new(),
                            result: u8_type(),
                            statements: vec![ret(u8_literal(1))],
                        }),
                    },
                ),
                ret(name("cursor")),
            ],
        ).expect_err("the pull must return an option");
        assert!(failure.to_string().contains("must return the element as an option"), "{failure}");
        // A pull that is not a closure fails closed.
        let failure = ScalarBody::normalize(
            &[],
            BodyType::Iterator { element: Box::new(u8_type()), role: None },
            &[
                let_binding(
                    "cursor",
                    BodyType::Iterator { element: Box::new(u8_type()), role: None },
                    AuthoredExpression::FromFn { pull: Box::new(usize_literal(3)) },
                ),
                ret(name("cursor")),
            ],
        ).expect_err("the pull must be a closure");
        assert!(failure.to_string().contains("the from_fn pull must be a closure"), "{failure}");
        // A nested from_fn constructor fails closed inside any closure: a
        // pull-nested iterator and a discard-closure-nested one alike.
        let nested_pull = AuthoredExpression::Closure {
            captures: Vec::new(),
            parameters: Vec::new(),
            result: BodyType::Option(Box::new(u8_type())),
            statements: vec![
                let_binding(
                    "inner",
                    BodyType::Iterator { element: Box::new(u8_type()), role: None },
                    AuthoredExpression::FromFn {
                        pull: Box::new(AuthoredExpression::Closure {
                            captures: Vec::new(),
                            parameters: Vec::new(),
                            result: BodyType::Option(Box::new(u8_type())),
                            statements: vec![ret(AuthoredExpression::None { payload: u8_type() })],
                        }),
                    },
                ),
                ret(AuthoredExpression::None { payload: u8_type() }),
            ],
        };
        let failure = ScalarBody::normalize(
            &[],
            BodyType::Iterator { element: Box::new(u8_type()), role: None },
            &[
                let_binding(
                    "cursor",
                    BodyType::Iterator { element: Box::new(u8_type()), role: None },
                    AuthoredExpression::FromFn { pull: Box::new(nested_pull) },
                ),
                ret(name("cursor")),
            ],
        ).expect_err("a from_fn constructor is not admitted inside a closure");
        assert!(failure.to_string().contains("not admitted inside a closure"), "{failure}");
        // The into_iter consumption is typed bottom-up over owned
        // iterables only.
        let owned = ScalarBody::normalize(
            &[],
            BodyType::Iterator { element: Box::new(u8_type()), role: None },
            &[
                let_binding("items", BodyType::Array {
                    element: Box::new(u8_type()), length: 3,
                }, AuthoredExpression::ArrayLiteral {
                    elements: vec![u8_literal(1), u8_literal(2), u8_literal(3)],
                }),
                let_binding(
                    "iter",
                    BodyType::Iterator { element: Box::new(u8_type()), role: None },
                    AuthoredExpression::IntoIter { operand: Box::new(name("items")) },
                ),
                ret(name("iter")),
            ],
        ).unwrap();
        assert!(owned.body_hash().is_ok());
        let failure = ScalarBody::normalize(
            &[("bytes".to_owned(), shared_bytes.clone())],
            BodyType::Iterator { element: Box::new(u8_type()), role: None },
            &[
                let_binding(
                    "iter",
                    BodyType::Iterator { element: Box::new(u8_type()), role: None },
                    AuthoredExpression::IntoIter { operand: Box::new(name("bytes")) },
                ),
                ret(name("iter")),
            ],
        ).expect_err("a borrowed sequence is not an owned iterable");
        assert!(failure.to_string().contains("into_iter consumes an owned iterable"), "{failure}");
    }

    /// Byte-exact BodyHash vectors for the unconditional loop and the
    /// from_fn cursor, cross-checked with an independent Python SHA-256
    /// script over the canonical JSON structure (canonical JSON with sorted
    /// keys, the domain-separated BodyHash):
    ///   import hashlib, json
    ///
    ///
    ///   def canon(v):
    ///       return json.dumps(v, sort_keys=True, separators=(",", ":"))
    ///
    ///
    ///   def bh(e):
    ///       return hashlib.sha256(b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
    ///
    ///
    ///   ret = lambda v: {"kind": "return", "value": v}
    ///   let = lambda i, ty, v: {"id": i, "initializer": v, "kind": "let", "ty": ty}
    ///   bind = lambda i: {"id": i, "kind": "binding"}
    ///   int_lit = lambda ty, v: {"kind": "integer", "ty": ty, "value": v}
    ///   cmp = lambda op, l, r: {"kind": "compare", "operator": op, "left": l, "right": r}
    ///   add = lambda l, r: {"kind": "checked_arithmetic", "operator": "add", "left": l, "right": r}
    ///   local = lambda i: {"kind": "local", "id": i}
    ///   assign = lambda place, v: {"kind": "assign", "place": place, "value": v}
    ///   sl = lambda v: {"kind": "slice_len", "operand": v}
    ///   index = lambda b, i: {"kind": "index", "base": b, "index": i}
    ///   some_int = lambda p, v: {"kind": "some_integer", "payload": p, "operand": v}
    ///   none_int = lambda p: {"kind": "option_none", "payload": p}
    ///   closure = lambda captures, result, stmts: {"captures": captures,
    ///       "kind": "closure", "parameters": [], "result": result, "statements": stmts}
    ///
    ///   # Vector 1: the unconditional loop with its structural break, and
    ///   # the checked increment at the top level of its body.
    ///   body = [
    ///       let(1, "usize", int_lit("usize", "0")),
    ///       {"body": [
    ///           {"condition": cmp("equal", bind(1), bind(0)), "else_branch": [],
    ///            "kind": "if", "then_branch": [{"kind": "break"}]},
    ///           assign(local(1), add(bind(1), int_lit("usize", "1")))],
    ///        "kind": "loop"},
    ///       ret(bind(1)),
    ///   ]
    ///   e = {"body": {"parameters": ["usize"], "result": "usize",
    ///                 "statements": body}, "encoding_version": 1}
    ///   assert bh(e) == "<VECTOR1>"
    ///
    ///   # Vector 2: the from_fn cursor over a shared sequence: the pull
    ///   # captures the exclusive index state and the shared bytes, and the
    ///   # context carries the iterator surface.
    ///   pull = closure(
    ///       [{"id": 1, "mode": "exclusive"}, {"id": 0, "mode": "shared"}],
    ///       "Option<U8>",
    ///       [
    ///           {"condition": cmp("equal", bind(1), sl(bind(0))), "else_branch": [],
    ///            "kind": "if", "then_branch": [ret(none_int("u8"))]},
    ///           ret(some_int("u8", index(bind(0), bind(1)))),
    ///       ])
    ///   body = [
    ///       let(1, "usize", int_lit("usize", "0")),
    ///       let(2, "Iterator<Shared<U8>>", {"kind": "from_fn", "pull": pull}),
    ///       ret(bind(2)),
    ///   ]
    ///   e = {"body": {"parameters": ["Sequence<U8>"], "result": "Iterator<Shared<U8>>",
    ///                 "statements": body}, "encoding_version": 1}
    ///   assert bh(e) == "<VECTOR2>"
    #[test]
    fn loop_iterator_hash_vectors_match_independent_sha256() {
        let vector1 = ScalarBody::normalize(
            &[("limit".to_owned(), usize_type())],
            usize_type(),
            &[
                let_binding("count", usize_type(), usize_literal(0)),
                AuthoredStatement::Loop {
                    body: vec![
                        AuthoredStatement::If {
                            condition: equal(name("count"), name("limit")),
                            then_branch: vec![AuthoredStatement::Break],
                            else_branch: Vec::new(),
                        },
                        increment("count"),
                    ],
                },
                ret(name("count")),
            ],
        ).unwrap();
        let vector2 = ScalarBody::normalize(
            &[("bytes".to_owned(), BodyType::Sequence {
                element: Box::new(u8_type()), role: BorrowRole::Shared,
            })],
            BodyType::Iterator {
                element: Box::new(u8_type()), role: Some(BorrowRole::Shared),
            },
            &[
                let_binding("index", usize_type(), usize_literal(0)),
                let_binding(
                    "cursor",
                    BodyType::Iterator {
                        element: Box::new(u8_type()), role: Some(BorrowRole::Shared),
                    },
                    AuthoredExpression::FromFn {
                        pull: Box::new(AuthoredExpression::Closure {
                            captures: vec![
                                AuthoredCapture { name: "index".to_owned(), mode: CaptureMode::Exclusive },
                                AuthoredCapture { name: "bytes".to_owned(), mode: CaptureMode::Shared },
                            ],
                            parameters: Vec::new(),
                            result: BodyType::Option(Box::new(u8_type())),
                            statements: vec![
                                AuthoredStatement::If {
                                    condition: equal(
                                        name("index"),
                                        AuthoredExpression::SliceLen {
                                            operand: Box::new(name("bytes")),
                                        },
                                    ),
                                    then_branch: vec![ret(AuthoredExpression::OptionNone {
                                        payload: ScalarType::U8,
                                    })],
                                    else_branch: Vec::new(),
                                },
                                ret(AuthoredExpression::SomeInteger {
                                    payload: ScalarType::U8,
                                    operand: Box::new(AuthoredExpression::Index {
                                        base: Box::new(name("bytes")),
                                        index: Box::new(name("index")),
                                    }),
                                }),
                            ],
                        }),
                    },
                ),
                ret(name("cursor")),
            ],
        ).unwrap();
        assert_eq!(
            vector1.body_hash().unwrap(),
            "3c102cab6337b77e399540fe6bf2af15ecb26eca85d44cd385ac94f0e8766b48",
        );
        assert_eq!(
            vector2.body_hash().unwrap(),
            "44571499c0bf8016351923fe011a0eb68c9cd327a1091357e50b755114fb6ab0",
        );
        // The wire round-trip is byte-exact for both vectors.
        for vector in [vector1, vector2] {
            let ast = serde_json::to_value(AstEnvelope {
                encoding_version: AST_ENCODING_VERSION, body: vector,
            }).unwrap();
            let bytes = encode_body(&ast).unwrap();
            assert_eq!(decode_body(&bytes).unwrap(), ast);
        }
    }
}

#[cfg(test)]
mod simd_family_tests {
    use super::*;
    use serde_json::json;

    fn vector(ty: ScalarType, lanes: u64) -> BodyType {
        BodyType::Vector { element: Box::new(BodyType::Scalar(ty)), length: lanes }
    }

    fn array(ty: ScalarType, lanes: u64) -> BodyType {
        BodyType::Array { element: Box::new(BodyType::Scalar(ty)), length: lanes }
    }

    fn name(binding: &str) -> AuthoredExpression {
        AuthoredExpression::Name(binding.into())
    }

    /// The wire spelling admits exactly the closed shape set with no spaces
    /// between the type arguments; the annotation surface additionally
    /// normalizes the Rust `, ` separator, and every other shape — other
    /// lane types, other lengths, generic variables and spaced wire forms —
    /// fails closed. The single-payload owner spelling stays distinct.
    #[test]
    fn vector_spellings_admit_only_the_closed_set() {
        for (spelling, lane, lanes) in [
            ("Vector<U8,16>", ScalarType::U8, 16),
            ("Vector<I16,8>", ScalarType::I16, 8),
            ("Vector<I32,4>", ScalarType::I32, 4),
        ] {
            let surface = BodyType::from_annotation(spelling).unwrap();
            assert_eq!(surface.simd_vector(), Some((lane, lanes)));
            let wire: BodyType = serde_json::from_value(json!(spelling)).unwrap();
            assert_eq!(wire, surface);
            assert_eq!(serde_json::to_value(&wire).unwrap(), json!(spelling));
        }
        // The annotation surface normalizes the Rust `, ` separator; the
        // wire parser stays strict.
        assert!(BodyType::from_annotation("Vector<U8, 16>").is_ok());
        assert!(serde_json::from_value::<BodyType>(json!("Vector<U8, 16>")).is_err());
        for spelling in ["Vector<U64,16>", "Vector<T,16>", "Vector<U8,32>"] {
            assert!(BodyType::from_annotation(spelling).is_err(), "{spelling}");
            assert!(serde_json::from_value::<BodyType>(json!(spelling)).is_err(), "{spelling}");
        }
        // The single-payload spelling is the owner surface, not a vector.
        let owner = BodyType::from_annotation("Vector<U8>").unwrap();
        assert!(owner.simd_vector().is_none());
        assert_ne!(owner, vector(ScalarType::U8, 16));
        // The vector surface is not a word, a sequence or an iterator
        // element: the compound-element rules fail closed.
        assert!(vector(ScalarType::U8, 16).word().is_none());
        assert!(vector(ScalarType::U8, 16).sequence().is_none());
        assert!(parse_sequence_spelling("Sequence<Vector<U8,16>>", &[]).is_err());
        assert!(parse_iterator_spelling("Iterator<Vector<U8,16>>", &[]).is_err());
    }

    /// The SIMD nodes round-trip the strict codec byte-exactly, and every
    /// mistyped operand fails closed at admission.
    #[test]
    fn simd_nodes_round_trip_and_fail_closed() {
        let block_body = ScalarBody::normalize(
            &[
                ("a".into(), vector(ScalarType::U8, 16)),
                ("b".into(), vector(ScalarType::U8, 16)),
                ("block".into(), array(ScalarType::U8, 16)),
            ],
            vector(ScalarType::U8, 16),
            &[
                AuthoredStatement::Let {
                    name: "sat".into(), ty: vector(ScalarType::U8, 16),
                    initializer: AuthoredExpression::SimdAddSat {
                        ty: vector(ScalarType::U8, 16),
                        left: Box::new(name("a")), right: Box::new(name("b")),
                    },
                },
                AuthoredStatement::Discard(AuthoredExpression::SimdStore {
                    ty: vector(ScalarType::U8, 16),
                    destination: Box::new(name("block")),
                    value: Box::new(name("a")),
                }),
                AuthoredStatement::Let {
                    name: "back".into(), ty: array(ScalarType::U8, 16),
                    initializer: AuthoredExpression::VectorToArray {
                        operand: Box::new(name("sat")),
                    },
                },
                AuthoredStatement::Let {
                    name: "loaded".into(), ty: vector(ScalarType::U8, 16),
                    initializer: AuthoredExpression::SimdLoad {
                        ty: vector(ScalarType::U8, 16),
                        operand: Box::new(name("back")),
                    },
                },
                AuthoredStatement::Return(AuthoredExpression::Name("loaded".into())),
            ],
        ).unwrap();
        let asm_body = ScalarBody::normalize(
            &[
                ("x".into(), BodyType::Scalar(ScalarType::U64)),
                ("y".into(), BodyType::Scalar(ScalarType::U64)),
                ("acc".into(), BodyType::Scalar(ScalarType::U32)),
                ("w".into(), BodyType::Scalar(ScalarType::U32)),
            ],
            BodyType::Scalar(ScalarType::U64),
            &[
                AuthoredStatement::Let {
                    name: "word".into(), ty: BodyType::Scalar(ScalarType::U64),
                    initializer: AuthoredExpression::AsmXmmU64 {
                        template: "pxor {dst}, {src}".into(),
                        dst: Box::new(name("x")), src: Box::new(name("y")),
                    },
                },
                AuthoredStatement::If {
                    condition: AuthoredExpression::CpuSupports { feature: "sse4a".into() },
                    then_branch: vec![AuthoredStatement::Return(AuthoredExpression::AsmXmmU64 {
                        template: "extrq {dst}, {src}".into(),
                        dst: Box::new(name("word")), src: Box::new(name("y")),
                    })],
                    else_branch: Vec::new(),
                },
                AuthoredStatement::Discard(AuthoredExpression::AsmRegU32 {
                    template: "crc32 {dst:e}, {src:e}".into(),
                    dst: Box::new(name("acc")), src: Box::new(name("w")),
                }),
                AuthoredStatement::Return(AuthoredExpression::Name("word".into())),
            ],
        ).unwrap();
        for body in [block_body, asm_body] {
            let ast = serde_json::to_value(AstEnvelope {
                encoding_version: AST_ENCODING_VERSION, body,
            }).unwrap();
            let bytes = encode_body(&ast).unwrap();
            assert_eq!(decode_body(&bytes).unwrap(), ast);
        }
        // Every shape outside the closed lists fails closed.
        let dword_sat = ScalarBody::normalize(
            &[("a".into(), vector(ScalarType::I32, 4)), ("b".into(), vector(ScalarType::I32, 4))],
            vector(ScalarType::I32, 4),
            &[AuthoredStatement::Return(AuthoredExpression::SimdAddSat {
                ty: vector(ScalarType::I32, 4),
                left: Box::new(name("a")), right: Box::new(name("b")),
            })],
        );
        assert!(dword_sat.is_err());
        assert!(dword_sat.unwrap_err().to_string().contains("saturating vector addition"));
        let mistyped_load = ScalarBody::normalize(
            &[("block".into(), array(ScalarType::U8, 20))],
            vector(ScalarType::U8, 16),
            &[AuthoredStatement::Return(AuthoredExpression::SimdLoad {
                ty: vector(ScalarType::U8, 16),
                operand: Box::new(name("block")),
            })],
        );
        assert!(mistyped_load.is_err());
        let unknown_template = ScalarBody::normalize(
            &[("a".into(), vector(ScalarType::U8, 16)), ("b".into(), vector(ScalarType::U8, 16))],
            vector(ScalarType::U8, 16),
            &[AuthoredStatement::Return(AuthoredExpression::AsmXmmV128 {
                template: "paddq {dst}, {src}".into(),
                dst: Box::new(name("a")), src: Box::new(name("b")),
            })],
        );
        assert!(unknown_template.is_err());
        assert!(unknown_template.unwrap_err().to_string().contains("unsupported asm_xmm_v128 template"));
        let unknown_feature = ScalarBody::normalize(
            &[],
            BodyType::Scalar(ScalarType::Bool),
            &[AuthoredStatement::Return(AuthoredExpression::CpuSupports {
                feature: "avx512f".into(),
            })],
        );
        assert!(unknown_feature.is_err());
        let wide_array = ScalarBody::normalize(
            &[("block".into(), array(ScalarType::U8, 20))],
            vector(ScalarType::U8, 20),
            &[AuthoredStatement::Return(AuthoredExpression::VectorFromArray {
                operand: Box::new(name("block")),
            })],
        );
        assert!(wide_array.is_err());
        assert!(wide_array.unwrap_err().to_string().contains("admitted array shape"));
        let non_vector = ScalarBody::normalize(
            &[("block".into(), array(ScalarType::U8, 16))],
            array(ScalarType::U8, 16),
            &[AuthoredStatement::Return(AuthoredExpression::VectorToArray {
                operand: Box::new(name("block")),
            })],
        );
        assert!(non_vector.is_err());
    }

    /// The identity fields of the SIMD family: the literal template, the
    /// vector shape, the CPU feature literal and the ordered operands are
    /// identity, while the authored parameter names stay rename-invariant.
    #[test]
    fn simd_identity_tracks_templates_shapes_features_and_operand_order() {
        let asm = |template: &str, swapped: bool| ScalarBody::normalize(
            &[
                ("x".into(), BodyType::Scalar(ScalarType::U64)),
                ("y".into(), BodyType::Scalar(ScalarType::U64)),
            ],
            BodyType::Scalar(ScalarType::U64),
            &[AuthoredStatement::Return(AuthoredExpression::AsmXmmU64 {
                template: template.into(),
                dst: Box::new(name(if swapped { "y" } else { "x" })),
                src: Box::new(name(if swapped { "x" } else { "y" })),
            })],
        ).unwrap();
        let base = asm("pxor {dst}, {src}", false).body_hash().unwrap();
        // The literal template is identity.
        assert_eq!(asm("pxor {dst}, {src}", false).body_hash().unwrap(), base);
        assert_ne!(asm("extrq {dst}, {src}", false).body_hash().unwrap(), base);
        // The ordered operands are identity.
        assert_ne!(asm("pxor {dst}, {src}", true).body_hash().unwrap(), base);
        // The authored names stay rename-invariant.
        let renamed = ScalarBody::normalize(
            &[
                ("first".into(), BodyType::Scalar(ScalarType::U64)),
                ("second".into(), BodyType::Scalar(ScalarType::U64)),
            ],
            BodyType::Scalar(ScalarType::U64),
            &[AuthoredStatement::Return(AuthoredExpression::AsmXmmU64 {
                template: "pxor {dst}, {src}".into(),
                dst: Box::new(name("first")), src: Box::new(name("second")),
            })],
        ).unwrap();
        assert_eq!(renamed.body_hash().unwrap(), base);
        // The vector shape and the feature literal are identity.
        let shape = |lane: ScalarType, lanes: u64| ScalarBody::normalize(
            &[("block".into(), array(lane, lanes))],
            vector(lane, lanes),
            &[AuthoredStatement::Return(AuthoredExpression::SimdLoad {
                ty: vector(lane, lanes),
                operand: Box::new(name("block")),
            })],
        ).unwrap().body_hash().unwrap();
        assert_ne!(shape(ScalarType::U8, 16), shape(ScalarType::I16, 8));
        let feature = |name: &str| ScalarBody::normalize(
            &[],
            BodyType::Scalar(ScalarType::Bool),
            &[AuthoredStatement::Return(AuthoredExpression::CpuSupports {
                feature: name.into(),
            })],
        ).unwrap().body_hash().unwrap();
        assert_ne!(feature("sse3"), feature("sse4.1"));
    }

    /// Two byte-exact BodyHash vectors for the SIMD family, reconstructed
    /// and hashed independently of Rust with the following Python script
    /// (canonical JSON with sorted keys over the exact serde structure,
    /// domain-separated BodyHash):
    ///
    ///   import hashlib, json
    ///   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
    ///   def bh(e): return hashlib.sha256(
    ///       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
    ///   bind = lambda i: {"id": i, "kind": "binding"}
    ///   e = {"body": {"parameters": ["Vector<U8,16>", "Vector<U8,16>"],
    ///       "result": "Vector<U8,16>", "statements": [{"kind": "return",
    ///       "value": {"dst": bind(0), "kind": "asm_xmm_v128",
    ///       "src": bind(1), "template": "paddusb {dst}, {src}"}}]},
    ///       "encoding_version": 1}
    ///   assert bh(e) == "fcc83271f447c8b57f70e88a8b4aea18d83441c5e37bbeb8c9a5b96980d1ffd5"
    ///   e = {"body": {"parameters": ["u64", "u64", "u32", "u32"],
    ///       "result": "u64", "statements": [
    ///       {"id": 4, "initializer": {"dst": bind(0), "kind": "asm_xmm_u64",
    ///           "src": bind(1), "template": "pxor {dst}, {src}"}, "kind": "let",
    ///           "ty": "u64"},
    ///       {"condition": {"feature": "sse4a", "kind": "cpu_supports"},
    ///           "else_branch": [], "kind": "if", "then_branch": [
    ///           {"kind": "return", "value": {"dst": bind(4),
    ///               "kind": "asm_xmm_u64", "src": bind(1),
    ///               "template": "extrq {dst}, {src}"}}]},
    ///       {"kind": "discard", "value": {"dst": bind(2), "kind": "asm_reg_u32",
    ///           "src": bind(3), "template": "crc32 {dst:e}, {src:e}"}},
    ///       {"kind": "return", "value": bind(4)}]}, "encoding_version": 1}
    ///   assert bh(e) == "abe65e21b38a0659604535ba0f42267d7d1f783277d6ce00f0a158dc41f0bfe8"
    #[test]
    fn simd_body_hash_vectors_match_independent_sha256() {
        let vector_a = ScalarBody::normalize(
            &[
                ("a".into(), vector(ScalarType::U8, 16)),
                ("b".into(), vector(ScalarType::U8, 16)),
            ],
            vector(ScalarType::U8, 16),
            &[AuthoredStatement::Return(AuthoredExpression::AsmXmmV128 {
                template: "paddusb {dst}, {src}".into(),
                dst: Box::new(name("a")), src: Box::new(name("b")),
            })],
        ).unwrap();
        let vector_b = ScalarBody::normalize(
            &[
                ("x".into(), BodyType::Scalar(ScalarType::U64)),
                ("y".into(), BodyType::Scalar(ScalarType::U64)),
                ("acc".into(), BodyType::Scalar(ScalarType::U32)),
                ("w".into(), BodyType::Scalar(ScalarType::U32)),
            ],
            BodyType::Scalar(ScalarType::U64),
            &[
                AuthoredStatement::Let {
                    name: "word".into(), ty: BodyType::Scalar(ScalarType::U64),
                    initializer: AuthoredExpression::AsmXmmU64 {
                        template: "pxor {dst}, {src}".into(),
                        dst: Box::new(name("x")), src: Box::new(name("y")),
                    },
                },
                AuthoredStatement::If {
                    condition: AuthoredExpression::CpuSupports { feature: "sse4a".into() },
                    then_branch: vec![AuthoredStatement::Return(AuthoredExpression::AsmXmmU64 {
                        template: "extrq {dst}, {src}".into(),
                        dst: Box::new(name("word")), src: Box::new(name("y")),
                    })],
                    else_branch: Vec::new(),
                },
                AuthoredStatement::Discard(AuthoredExpression::AsmRegU32 {
                    template: "crc32 {dst:e}, {src:e}".into(),
                    dst: Box::new(name("acc")), src: Box::new(name("w")),
                }),
                AuthoredStatement::Return(AuthoredExpression::Name("word".into())),
            ],
        ).unwrap();
        assert_eq!(
            vector_a.body_hash().unwrap(),
            "fcc83271f447c8b57f70e88a8b4aea18d83441c5e37bbeb8c9a5b96980d1ffd5",
        );
        assert_eq!(
            vector_b.body_hash().unwrap(),
            "abe65e21b38a0659604535ba0f42267d7d1f783277d6ce00f0a158dc41f0bfe8",
        );
        // Historical scalar identities are unchanged by the surface extension.
        let scalar = project_scalar_ir(&[], ScalarType::I64,
            &json!([["return", ["bin", "+", ["i64", 1], ["i64", 2]]]])).unwrap();
        assert_eq!(scalar.body_hash().unwrap(),
            crate::semantic_identity::body_hash(&serde_json::to_value(AstEnvelope {
                encoding_version: 1, body: scalar.clone(),
            }).unwrap()).unwrap());
    }
}
#[cfg(test)]
mod type_variable_tests {
    use super::*;
    use serde_json::json;

    /// One canonical type variable: the wire spelling is the canonical
    /// spelling of the variable's declaration position.
    fn var(name: &str) -> BodyType {
        BodyType::TypeVar { name: name.to_owned() }
    }

    /// The published `ok` body (stdlib implHash 0f467c51):
    /// `<T, E>(value: Result<T,E>) -> Option<T>`
    /// `{ match value { Ok(item) => Some(item), Err(_) => None } }`.
    /// The authored second variable `E` declares at position 1, so the
    /// canonical body spells the canonical sequence name `U` — the authored
    /// spelling never reaches the body.
    fn ok_body() -> ScalarBody {
        ScalarBody::normalize(
            &[("value".into(), BodyType::Result(Box::new(var("T")), Box::new(var("U"))))],
            BodyType::Option(Box::new(var("T"))),
            &[AuthoredStatement::Match {
                scrutinee: AuthoredExpression::Name("value".into()),
                arms: vec![
                    AuthoredMatchArm {
                        pattern: AuthoredPattern::Ok(
                            Box::new(AuthoredPattern::Binding("item".into())),
                        ),
                        guard: None,
                        statements: vec![AuthoredStatement::Return(AuthoredExpression::Some {
                            operand: Box::new(AuthoredExpression::Name("item".into())),
                        })],
                    },
                    AuthoredMatchArm {
                        pattern: AuthoredPattern::Err(Box::new(AuthoredPattern::Wildcard)),
                        guard: None,
                        statements: vec![AuthoredStatement::Return(AuthoredExpression::None {
                            payload: var("T"),
                        })],
                    },
                ],
            }],
        ).expect("the published ok body projects over the type variables")
    }

    /// The published `and_then` body (stdlib implHash c3b1e3b6):
    /// `<T, U>(value: Option<T>, other: Callable<T,Option<U>>) -> Option<U>`
    /// `{ match value { Some(item) => other(item), None => None } }`.
    fn and_then_body() -> ScalarBody {
        ScalarBody::normalize(
            &[
                ("value".into(), BodyType::Option(Box::new(var("T")))),
                ("other".into(), BodyType::Callable {
                    mutable: false,
                    input: Box::new(var("T")),
                    result: Box::new(BodyType::Option(Box::new(var("U")))),
                }),
            ],
            BodyType::Option(Box::new(var("U"))),
            &[AuthoredStatement::Match {
                scrutinee: AuthoredExpression::Name("value".into()),
                arms: vec![
                    AuthoredMatchArm {
                        pattern: AuthoredPattern::Some(
                            Box::new(AuthoredPattern::Binding("item".into())),
                        ),
                        guard: None,
                        statements: vec![AuthoredStatement::Return(
                            AuthoredExpression::CallbackCall {
                                parameter: "other".into(),
                                arguments: vec![AuthoredExpression::Name("item".into())],
                            },
                        )],
                    },
                    AuthoredMatchArm {
                        pattern: AuthoredPattern::None,
                        guard: None,
                        statements: vec![AuthoredStatement::Return(AuthoredExpression::None {
                            payload: var("U"),
                        })],
                    },
                ],
            }],
        ).expect("the published and_then body projects over the type variables")
    }

    /// The real generic stdlib bodies project over the declared type
    /// variables and their wire spellings carry the canonical spellings.
    #[test]
    fn generic_stdlib_bodies_admit_and_hash() {
        let ok = ok_body();
        assert_eq!(ok.parameters, vec![BodyType::Result(
            Box::new(var("T")), Box::new(var("U")),
        )]);
        assert_eq!(ok.result, BodyType::Option(Box::new(var("T"))));
        let _ = ok.body_hash().unwrap();
        let and_then = and_then_body();
        assert_eq!(and_then.parameters[1], BodyType::Callable {
            mutable: false,
            input: Box::new(var("T")),
            result: Box::new(BodyType::Option(Box::new(var("U")))),
        });
        let _ = and_then.body_hash().unwrap();
    }

    /// The type variable names stay outside identity exactly like the bound
    /// local spellings (010): the same body authored over differently named
    /// declarations hashes identically, and a consistent declaration-order
    /// swap preserves the hash because the positions the uses bind to are
    /// unchanged. A use that does not follow the swap binds another position
    /// and changes the hash.
    #[test]
    fn type_variable_names_stay_outside_identity() {
        // The ok body over declarations <T, E> and the same body over
        // declarations <Alpha, Beta>: both canonicalize to the positions
        // (T, U), so the hashes agree.
        let named = parse_body_type_annotation_in("Result<Alpha, Beta>", &[
            "Alpha".into(), "Beta".into(),
        ]).unwrap();
        let spelled = parse_body_type_annotation_in("Result<T, E>", &[
            "T".into(), "E".into(),
        ]).unwrap();
        assert_eq!(named, spelled);
        let renamed = ScalarBody::normalize(
            &[("value".into(), named)],
            parse_body_type_annotation_in("Option<Alpha>", &["Alpha".into()]).unwrap(),
            &[AuthoredStatement::Match {
                scrutinee: AuthoredExpression::Name("value".into()),
                arms: vec![
                    AuthoredMatchArm {
                        pattern: AuthoredPattern::Ok(
                            Box::new(AuthoredPattern::Binding("item".into())),
                        ),
                        guard: None,
                        statements: vec![AuthoredStatement::Return(AuthoredExpression::Some {
                            operand: Box::new(AuthoredExpression::Name("item".into())),
                        })],
                    },
                    AuthoredMatchArm {
                        pattern: AuthoredPattern::Err(Box::new(AuthoredPattern::Wildcard)),
                        guard: None,
                        statements: vec![AuthoredStatement::Return(AuthoredExpression::None {
                            payload:
                                parse_body_type_annotation_in("Alpha", &["Alpha".into()]).unwrap(),
                        })],
                    },
                ],
            }],
        ).unwrap();
        assert_eq!(renamed.body_hash().unwrap(), ok_body().body_hash().unwrap());

        // The declaration order is identity: swapping the declarations and
        // their uses together preserves the hash, an inconsistent swap does
        // not.
        let swapped = parse_body_type_annotation_in("Result<Beta, Alpha>", &[
            "Beta".into(), "Alpha".into(),
        ]).unwrap();
        assert_eq!(swapped, spelled);
        let inconsistent = parse_body_type_annotation_in("Result<Alpha, Beta>", &[
            "Beta".into(), "Alpha".into(),
        ]).unwrap();
        assert_eq!(inconsistent, BodyType::Result(Box::new(var("U")), Box::new(var("T"))));
        assert_ne!(inconsistent, spelled);
    }

    /// The generic bodies round-trip through the strict codec byte exactly,
    /// and the wire spellings carry the canonical variable spellings.
    #[test]
    fn generic_type_codec_round_trips_byte_exactly() {
        let ok = ok_body();
        let bytes = {
            let ast = serde_json::to_value(AstEnvelope {
                encoding_version: AST_ENCODING_VERSION, body: ok.clone(),
            }).unwrap();
            let mut bytes = Vec::new();
            crate::record::canonical_json(&ast, &mut bytes).unwrap();
            bytes
        };
        let decoded = decode_body(&bytes).unwrap();
        let reparsed: ScalarBody = serde_json::from_value(decoded["body"].clone()).unwrap();
        assert_eq!(reparsed, ok);
        // The wire spellings of the variable surfaces.
        assert_eq!(
            serde_json::to_value(ok.result.clone()).unwrap(),
            json!("Option<T>"),
        );
        assert_eq!(
            serde_json::to_value(and_then_body().parameters[1].clone()).unwrap(),
            json!("Callable<T, Option<U>>"),
        );
        // The variable surfaces of the real generic signatures decode from
        // the canonical spellings: sequences, iterators and the callable
        // payloads.
        for (spelling, expected) in [
            ("Sequence<T>", BodyType::Sequence {
                element: Box::new(var("T")), role: BorrowRole::Shared,
            }),
            ("MutSequence<T>", BodyType::Sequence {
                element: Box::new(var("T")), role: BorrowRole::Exclusive,
            }),
            ("Iterator<T>", BodyType::Iterator {
                element: Box::new(var("T")), role: None,
            }),
            ("Iterator<Shared<T>>", BodyType::Iterator {
                element: Box::new(var("T")), role: Some(BorrowRole::Shared),
            }),
            ("Iterator<Exclusive<T>>", BodyType::Iterator {
                element: Box::new(var("T")), role: Some(BorrowRole::Exclusive),
            }),
            ("Callable<T, Option<U>>", BodyType::Callable {
                mutable: false,
                input: Box::new(var("T")),
                result: Box::new(BodyType::Option(Box::new(var("U")))),
            }),
        ] {
            let parsed = parse_body_type_annotation_in(spelling, &[
                "T".into(), "U".into(),
            ]).unwrap();
            assert_eq!(parsed, expected, "{spelling}");
            let wire = serde_json::to_value(parsed.clone()).unwrap();
            assert_eq!(wire, json!(spelling), "{spelling} wire form");
            let decoded: BodyType = serde_json::from_value(wire).unwrap();
            assert_eq!(decoded, parsed, "{spelling} round trip");
        }
    }

    /// The closed surfaces keep their concrete-element rules: generic array
    /// elements, owner elements, SIMD shapes, shared callable inputs,
    /// compound iterator elements and undeclared variables fail closed.
    #[test]
    fn generic_fail_closed_surfaces() {
        let variables = ["T".to_owned(), "U".to_owned()];
        // An array's element list is concrete: a type variable cannot state
        // its runtime element set.
        let error = parse_body_type_annotation_in("[T; 3]", &variables)
            .expect_err("generic array elements fail closed");
        assert!(error.to_string().contains("generic array elements fail closed"), "{error}");
        // Owner elements stay byte-only in this increment.
        let error = parse_body_type_annotation_in("Vector<T>", &variables)
            .expect_err("generic owner elements fail closed");
        assert!(error.to_string().contains("owner elements must be bytes"), "{error}");
        // The SIMD shapes stay closed.
        let error = parse_body_type_annotation_in("Vector<T,16>", &variables)
            .expect_err("generic vector shapes fail closed");
        assert!(error.to_string().contains("unsupported vector shape"), "{error}");
        // A shared callable input is a borrow the fragment cannot state.
        let error = parse_body_type_annotation_in("Callable<Shared<T>, Bool>", &variables)
            .expect_err("shared callable inputs fail closed");
        assert!(
            error.to_string().contains("unsupported sum payload spelling 'Shared<T>'"),
            "{error}",
        );
        // The iterator element stays a value: a compound sequence payload
        // fails closed.
        let error = parse_body_type_annotation_in("Iterator<Sequence<T>>", &variables)
            .expect_err("compound iterator elements fail closed");
        assert!(
            error.to_string().contains("iterator elements must be fixed-width scalar types"),
            "{error}",
        );
        // An undeclared variable fails closed with its own diagnostic, as a
        // bare name and inside a sum payload.
        let error = parse_body_type_annotation_in("Q", &variables)
            .expect_err("undeclared type variables fail closed");
        assert!(error.to_string().contains("undeclared type variable 'Q'"), "{error}");
        let error = parse_body_type_annotation_in("Option<Q>", &variables)
            .expect_err("undeclared type variables fail closed");
        assert!(error.to_string().contains("undeclared type variable 'Q'"), "{error}");
        // A declaration position beyond the canonical sequence fails closed.
        let eight: Vec<String> = ["A", "B", "C", "D", "E", "F", "G", "H"].iter()
            .map(|name| name.to_string()).collect();
        let error = parse_body_type_annotation_in("H", &eight)
            .expect_err("the canonical variable sequence bounds the arity");
        assert!(error.to_string().contains("more than seven type parameters"), "{error}");
        // The historical no-variables parser keeps failing closed on bare
        // variable names.
        assert!(parse_body_type_annotation("T").is_err());
        // The wire decode rejects a noncanonical variable spelling.
        assert!(serde_json::from_value::<BodyType>(json!("Q")).is_err());
        // A hand-built body carrying a noncanonical spelling fails closed
        // at admission, exactly like a wire body would.
        let mut forged = ok_body();
        forged.result = BodyType::Option(Box::new(var("Q")));
        let error = forged.validate().expect_err("noncanonical variable spellings fail closed");
        assert!(
            error.to_string().contains("not a canonical variable spelling"),
            "{error}",
        );
    }

    /// Byte-exact BodyHash vectors for the two real generic stdlib bodies,
    /// cross-checked with an independent Python canonical-JSON SHA-256
    /// script (canonical JSON with sorted keys over the exact serde
    /// structure, domain-separated BodyHash):
    ///
    ///   import hashlib, json
    ///   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
    ///   def bh(e): return hashlib.sha256(
    ///       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
    ///   bind = lambda i: {"id": i, "kind": "binding"}
    ///   e = {"body": {"parameters": ["Result<T, U>"], "result": "Option<T>", "statements": [
    ///       {"arms": [
    ///           {"pattern": {"kind": "ok", "payload": bind(1)},
    ///            "statements": [{"kind": "return",
    ///                "value": {"kind": "some", "operand": bind(1)}}]},
    ///           {"pattern": {"kind": "err", "payload": {"kind": "wildcard"}},
    ///            "statements": [{"kind": "return",
    ///                "value": {"kind": "none", "payload": "T"}}]}],
    ///       "kind": "match", "scrutinee": bind(0)}]}, "encoding_version": 1}
    ///   assert bh(e) == "6dec79c355349146c4145bcefc83e65e4bf2177fb6c38ee584175fbfcf29b227"
    ///
    /// The authored declaration `<T, E>` carries `E` at position 1, so the
    /// canonical body spells the canonical sequence name `U`: the authored
    /// variable spelling stays outside identity, the declaration position is
    /// identity.
    #[test]
    fn generic_hash_vectors_match_independent_sha256() {
        let vector_a = ok_body();
        assert_eq!(vector_a.body_hash().unwrap(),
            "6dec79c355349146c4145bcefc83e65e4bf2177fb6c38ee584175fbfcf29b227");
        //   e = {"body": {"parameters": ["Option<T>", "Callable<T, Option<U>>"],
        //       "result": "Option<U>", "statements": [
        //       {"arms": [
        //           {"pattern": {"kind": "some", "payload": bind(2)},
        //            "statements": [{"kind": "return", "value": {"arguments": [bind(2)],
        //                "kind": "callback_call", "parameter": 1}}]},
        //           {"pattern": {"kind": "none"},
        //            "statements": [{"kind": "return",
        //                "value": {"kind": "none", "payload": "U"}}]}],
        //       "kind": "match", "scrutinee": bind(0)}]}, "encoding_version": 1}
        //   assert bh(e) == "6326f4db6a01940a081e3b67a29c56cf8a2f5fecf1de6d487f782c57489483e1"
        let vector_b = and_then_body();
        assert_eq!(vector_b.body_hash().unwrap(),
            "6326f4db6a01940a081e3b67a29c56cf8a2f5fecf1de6d487f782c57489483e1");
    }

    /// The nodes whose semantics need a concrete type fail closed on a type
    /// variable: checked arithmetic cannot state its overflow behavior over
    /// `T` until a monomorphic instantiation supplies the type.
    #[test]
    fn specialization_requiring_nodes_fail_closed() {
        let error = ScalarBody::normalize(
            &[("value".into(), var("T")), ("other".into(), var("T"))],
            BodyType::Option(Box::new(var("T"))),
            &[AuthoredStatement::Return(AuthoredExpression::CheckedArithmetic {
                operator: CheckedArithmetic::Add,
                left: Box::new(AuthoredExpression::Name("value".into())),
                right: Box::new(AuthoredExpression::Name("other".into())),
            })],
        ).err().expect("checked arithmetic over a type variable fails closed");
        assert!(
            error.to_string().contains("checked arithmetic requires integer operands"),
            "{error}",
        );
    }
}
