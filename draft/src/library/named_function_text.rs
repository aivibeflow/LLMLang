//! Versioned text for bodies with a closed reconstruction rule. The record
//! bypasses the AST wire codec for these bodies and reconstructs their
//! typed semantic projection using the same closed shapes as admission.

use crate::canonical_ast::{
    syscall_adapter::SyscallTail, PackageCall, AstEnvelope, BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode, Expression,
    LoopDirection, LoopMeasure, Place, ScalarBody, ScalarCallableForm, ScalarCallableKind,
    ScalarType, Statement,
};
use crate::{invalid, FunctionSignature, Result};
use proc_macro2::{Group, Ident, TokenStream, TokenTree};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod ordinary_syscall;
mod ordinary_scalar;

/// Expression-only branches for ordinary scalar admission and named replay.
/// Statement-bearing blocks require their own scope and exit analysis.
pub fn scalar_choice(branch: &syn::ExprIf) -> Option<(&syn::Expr, &syn::Expr)> {
    fn tail(block: &syn::Block) -> Option<&syn::Expr> {
        match block.stmts.as_slice() {
            [syn::Stmt::Expr(value, None)] => Some(value),
            _ => None,
        }
    }
    if !branch.attrs.is_empty() { return None; }
    let other = match branch.else_branch.as_ref()?.1.as_ref() {
        syn::Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() => tail(&block.block)?,
        nested @ syn::Expr::If(_) => nested,
        _ => return None,
    };
    Some((tail(&branch.then_branch)?, other))
}
mod computation;
pub mod floating;
pub mod ordinary_validator;
mod file_buffer;
pub mod scoped_read;
mod dispatch;
mod ordinary_run_frame;
mod portable_total;
mod checked_integer;
pub mod sequence_empty;
mod ordinary_project_helper;
mod ordinary_launcher;
mod layout_size;
mod c_str_match;
pub mod bounded_c_str;
mod unit_store;
pub mod simd;
pub mod instruction;
pub use unit_store::parameters as unit_simd_store_parameters;
mod dependent;
pub use ordinary_scalar::{render as render_scalar_ir, ScalarReference};
mod binary_helpers;
mod call_operands;
mod call_projector;
mod shared_order;
mod byte_control;
mod compound;

/// Decode the source operand only. A C literal does not by itself select
/// a parameter ABI, an owned conversion or a call duration.
pub fn c_literal_bytes(value: &syn::LitCStr) -> Result<std::ffi::CString> {
    let spelling = value.token().to_string();
    if !value.suffix().is_empty() || !spelling.bytes().all(|b| (32..=126).contains(&b)) {
        return Err(invalid("expected unsuffixed printable ASCII C-string source"));
    }
    Ok(value.value())
}
pub mod byte_program;
mod byte_copy;
mod byte_reservation;
pub mod fallible_copy;
pub mod owned_cursor;
pub use byte_reservation::signature as byte_reservation_signature;
mod file_acquisition;
mod file_transfer;
mod file_write_all;
mod file_read_exact_candidate;
mod stdio_entry;
mod bootstrap_stdio_forward;
mod file_release;
pub mod foreign_tail;
mod checked_forward;
mod file_close;
mod file_seek;
mod file_open;
mod c_string;
pub use file_close::file_close_signature;
mod owned;
mod range;
mod context;
mod token_guard;
mod token_decimal;
mod offset_emitter;
mod read_emitter;
mod quoted_pin;
mod source_rewrite;
mod link_join;
mod link_validator;
mod row_projector;
mod scoped_command_projector;
mod guard_projector;
mod framing_decimal;
mod literal_choice;
mod framing_utf8;
mod framing_scan;
pub use framing_scan::body as framing_scan_body;
mod command_rewrite;
mod command_dispatch;
mod vector_concat;
mod byte_renderer;
pub(crate) use byte_renderer::check_reserved_record;
mod decimal_write;
mod decimal_text;
mod owned_text;
mod utf8_transfer;
pub use vector_concat::Input as VectorConcatInput;
pub use crate::canonical_ast::row_projector::SIGNATURE as ROW_PROJECTOR_SIGNATURE;
pub use crate::canonical_ast::link_validator::LinkValidator;
pub use crate::canonical_ast::link_join::{LinkJoin, SIGNATURE as LINK_JOIN_SIGNATURE, MARKERS as LINK_JOIN_MARKERS};
pub use crate::canonical_ast::source_rewrite::{AuthenticatedRewrite, SourceRewrite};
pub use read_emitter::tokens as read_emitter_tokens;
pub use offset_emitter::SIGNATURE as OFFSET_EMITTER_SIGNATURE;

mod result_option;
pub use result_option::parameter as result_option_parameter;
use result_option::ResultOption;
mod record_constructor;
pub mod record_mutation;
pub mod managed;
pub mod managed_read;
pub mod transaction;
pub mod nominal;
pub mod parent_record;
pub mod parametric_move;
pub mod iterator_chain;
pub mod owned_event;
pub mod zip_consumer;
pub mod vector_call;
pub mod observation_call;
pub mod parametric_sum;
pub mod sum_call;
pub mod record_call;
pub use record_constructor::returned_literal as record_constructor_literal;
mod record_field;
mod record_suffix;
pub use record_suffix::parameters as record_suffix_parameters;
pub use record_field::{parameter as record_field_parameter, RecordFieldType};
mod record_outcome;
use record_outcome::RecordOutcome;
mod launch_arguments;
pub use launch_arguments::launch_args_parameter;
use launch_arguments::LaunchArguments;
use byte_control::ByteControl;

pub(crate) const TEXT_VERSION: u32 = 1;
const SYSCALL_TAIL: &str = "{ builtin__syscall(number, arg0, arg1, arg2, arg3, arg4, arg5) }";
const SYSCALL: &str = "builtin__syscall";
pub(crate) const PRIMITIVE_TAILS: [(&str, &str, &str); 17] = [
    ("builtin__task_yield", "{ builtin__task_yield() }", "async () -> Unit"),
    ("builtin__task_cancel_new", "{ builtin__task_cancel_new() }", "() -> TaskCancel"),
    ("builtin__task_cancel", "{ builtin__task_cancel(control) }", "(control: TaskCancelRef) -> Bool"),
    ("builtin__task_completion", "{ builtin__task_completion(control) }", "(control: TaskCancelRef) -> Option<TaskCompletion>"),
    ("builtin__task_completion_is_ready", "{ builtin__task_completion_is_ready(completion) }", "(completion: TaskCompletionRef) -> Bool"),
    ("builtin__task_completion_wait", "{ builtin__task_completion_wait(completion) }", "async (completion: TaskCompletionRef) -> Unit"),
    ("builtin__task_completion_wait_for", "{ builtin__task_completion_wait_for(completion, timeout_ms) }", "async (completion: TaskCompletionRef, timeout_ms: U32) -> Bool"),
    ("builtin__task_completion_wait_yield_for", "{ builtin__task_completion_wait_yield_for(completion, timeout_ms) }", "async (completion: TaskCompletionRef, timeout_ms: U32) -> Bool"),
    ("builtin__task_run_cancellable_pair_i64", "{ builtin__task_run_cancellable_pair_i64(first_control, first, second_control, second) }", "(first_control: TaskCancelRef, first: ComputationI64, second_control: TaskCancelRef, second: ComputationI64) -> Option<TaskPairOutcomeI64>"),
    ("builtin__thread_run_scoped_i64", "{ builtin__thread_run_scoped_i64(entry, parent) }", "(entry: ScopedThreadEntryI64, parent: ScopedThreadParent) -> Result<I64,ScopedThreadError>"),
    ("builtin__atomic_new_i64", "{ builtin__atomic_new_i64(value) }", "(value: I64) -> Atomic<I64>"),
    ("builtin__atomic_load_i64", "{ builtin__atomic_load_i64(cell, order) }", "(cell: AtomicRef<I64>, order: AtomicOrder) -> I64"),
    ("builtin__atomic_store_i64", "{ builtin__atomic_store_i64(cell, value, order) }", "(cell: AtomicRef<I64>, value: I64, order: AtomicOrder) -> Unit"),
    (SYSCALL, SYSCALL_TAIL, crate::primitive::SYSCALL_I64_SIGNATURE),
    ("builtin__trap", "{ builtin__trap() }", "() -> Never"),
    ("builtin__libc_task_errno_slot", "{ builtin__libc_task_errno_slot() }", "() -> CMutPtr<I32>"),
    ("builtin__libc_thread_errno_slot", "{ builtin__libc_thread_errno_slot() }", "() -> CMutPtr<I32>"),
];

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct NamedFunctionText {
    pub version: u32,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primitive_reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter_reference: Option<PackageCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector_clone_trap: Option<PackageCall>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub package_references: Vec<PackageCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scalar_signature: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scalar_references: Vec<ScalarReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_field_type: Option<RecordFieldType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_constructor_type_hash: Option<String>,
}

#[derive(Clone, Copy)]
pub(super) enum Form {
    Search,
    Update,
    BorrowedUpdate,
    OwnedUpdate,
    FallibleCopy,
    FalliblePair,
    SignedRead,
    FrameCapacity,
    FrameOffset,
    FrameLayout,
    FieldEnd,
    FramingHeader,
    TokenScan,
    TokenGuard,
    StoredTokenGuard,
    CallOperands,
    CallProjector,
    TokenDecimal,
    QuotedPin,
    BinaryOperator,
    BinaryBody,
    SharedOrder,
    SharedWindowSearch,
    PrefixRewrite,
    OffsetEmitter,
    ReadEmitter,
    RewriteValidator,
    RewriteRenderer,
    AuthenticatedRewrite,
    LinkJoin,
    LinkValidator,
    RowProjector,
    GuardRewrite,
    FramingDecimal,
    LiteralChoice,
    FramingUtf8Scan,
    FramingHexScan,
    FramingIdentifierScan,
    FramingJson,
    CommandMulti,
    CommandLeaf,
    CommandFull,
    CommandCombined,
    CommandScopedProjector,
    GuardDispatch,
    BoundedLiteral,
    VectorExtend,
    VectorPush,
    VectorClone,
}

impl Form {
    fn source(self) -> &'static str {
        match self {
            Self::VectorClone => "{ let mut __output = allocation::values(slice::len(__source)); for __element in __source { if let Err(_) = allocation::push(&mut __output, value::clone(__element)) { builtin::trap(); } } allocation::into_values(__output) }",
            Self::VectorPush => "{ vector::reserve(__output, 1); vector::push(__output, __value); }",
            Self::VectorExtend => "{ vector::reserve(__output, slice::len(__source)); for __element in __source { vector::push(__output, value::clone(__element)); } }",
            Self::FrameLayout => r#"{
    if __count < 1_i32 || __count > 256_i32 { return 0_i32; }
    let mut __index = 0_i32;
    let mut __end = 4_i32;
    while __index < __count {
        let __offset = match call("__frame_stride", "__frame_contract", __index) {
            Ok(__result) => __result,
            Err(_) => return 0_i32,
        };
        if __offset < 0_i32 || __offset > 1279_i32 { return 0_i32; }
        let __last = __offset + 4_i32;
        if call("__frame_read", "__frame_contract", __input, __last) < 0_i32 { return 0_i32; }
        __end = __last + 1_i32;
        __index += 1_i32;
    }
    if call("__frame_read", "__frame_contract", __input, __end) >= 0_i32 { return 0_i32; }
    return 1_i32;
}"#,
            Self::FrameCapacity => "{ if __capacity < __length { return 0_i32; } return 1_i32; }",
            Self::FrameOffset => "{ if __index < 0_i32 { return -1_i32; } if 255_i32 < __index { return -1_i32; } return 4_i32 + __index * 5_i32; }",
            Self::Search => "{ let mut __index: USize = 0; let __length = slice::len(__bytes); while __index < __length { if __bytes[__index] == __needle { return Some(__index); } __index = __index + 1; } None }",
            Self::FramingHeader => r#"{
    if slice::len(__header) != 40 { return 0; }
    let __compressed = (__header[0] as U64) | ((__header[1] as U64) << 8)
        | ((__header[2] as U64) << 16) | ((__header[3] as U64) << 24);
    let __raw = (__header[4] as U64) | ((__header[5] as U64) << 8)
        | ((__header[6] as U64) << 16) | ((__header[7] as U64) << 24);
    if __compressed == 0 || __compressed > 1052704 || __raw == 0 || __raw > 1048576 { return 0; }
    (__raw << 32) | __compressed
}"#,
            Self::FieldEnd => r#"{
    let __length = slice::len(__input);
    if __start > __length || __length - __start < 4 { return __length + 1; }
    let __count = (__input[__start] as USize) + ((__input[__start + 1] as USize) << 8)
        + ((__input[__start + 2] as USize) << 16) + ((__input[__start + 3] as USize) << 24);
    if __count > __length - __start - 4 { return __length + 1; }
    __start + 4 + __count
}"#,
            Self::TokenGuard => token_guard::SOURCE,
            Self::StoredTokenGuard => token_guard::STORED_SOURCE,
            Self::CallOperands => call_operands::SOURCE,
            Self::CallProjector => call_projector::SOURCE,
            Self::TokenDecimal => token_decimal::SOURCE,
            Self::QuotedPin => quoted_pin::SOURCE,
            Self::BinaryOperator => binary_helpers::OPERATOR,
            Self::BinaryBody => binary_helpers::BINARY,
            Self::SharedOrder => shared_order::ORDER,
            Self::SharedWindowSearch => shared_order::SEARCH,
            Self::OffsetEmitter => offset_emitter::SOURCE,
            Self::ReadEmitter => read_emitter::SOURCE,
            Self::RewriteValidator => source_rewrite::VALIDATOR,
            Self::RewriteRenderer => source_rewrite::RENDERER,
            Self::AuthenticatedRewrite => source_rewrite::AUTHENTICATED,
            Self::LinkJoin => link_join::SOURCE,
            Self::LinkValidator => link_validator::SOURCE,
            Self::RowProjector => row_projector::SOURCE,
            Self::FramingDecimal => framing_decimal::SOURCE,
            Self::LiteralChoice => literal_choice::SOURCE,
            Self::FramingUtf8Scan => framing_utf8::SCAN,
            Self::FramingHexScan => framing_scan::HEX,
            Self::FramingIdentifierScan => framing_scan::IDENTIFIER,
            Self::FramingJson => framing_utf8::RENDER,
            Self::CommandMulti => command_rewrite::MULTI,
            Self::CommandLeaf => command_rewrite::LEAF,
            Self::CommandFull => command_dispatch::FULL,
            Self::CommandCombined => command_dispatch::COMBINED,
            Self::CommandScopedProjector => scoped_command_projector::SOURCE,
            Self::GuardRewrite => guard_projector::REWRITE,
            Self::GuardDispatch => guard_projector::DISPATCH,
            Self::PrefixRewrite => r#"{
    let __prefix = b"pub fn scalar";
    let __width = slice::len(__prefix);
    if slice::len(__source) <= __width || &__source[..__width] != __prefix {
        return stdlib::to_vec(b"");
    }
    let mut __output = stdlib::to_vec(b"fn pinned_");
    stdlib::extend_from_slice(__output, __implementation);
    stdlib::extend_from_slice(__output, b"_");
    stdlib::extend_from_slice(__output, __contract);
    stdlib::extend_from_slice(__output, &__source[__width..]);
    __output
}"#,

            Self::TokenScan => r#"{
    let __length = slice::len(__input);
    let mut __at = __start;
    while __at < __length && (__input[__at] == b' ' || __input[__at] == b'\t' || __input[__at] == b'\r' || __input[__at] == b'\n') {
        __at += 1;
    }
    let __count = slice::len(__token);
    if __at > __length || __count > __length - __at || &__input[__at..__at + __count] != __token {
        return __length + 1;
    }
    let __end = __at + __count;
    if __count > 0 && __end < __length {
        let __word_end = match __token[__count - 1] {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => true,
            _ => false,
        };
        if __word_end {
            match __input[__end] {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | 128..=255 => return __length + 1,
                _ => (),
            }
        }
    }
    __end
}"#,
            Self::BoundedLiteral => r#"{ if __start > __end || __end > slice::len(__input) || &__input[__start..__end] != b"__bounded_literal" { return false; } true }"#,
            Self::SignedRead => "{ if __offset < 0_i32 { return -1_i32; } let __index = __offset as USize; if __index >= slice::len(__bytes) { return -1_i32; } return __bytes[__index] as I32; }",
            Self::FallibleCopy => fallible_copy::SOURCE,
            Self::FalliblePair => fallible_copy::PAIR,
            Self::OwnedUpdate => r#"{
                let mut __storage = __owner;
                let __written = call("__writer", "__writer_contract", &mut __storage[..], __index, __value);
                return __storage;
            }"#,
            Self::BorrowedUpdate => r#"{
                let __next = call("__writer", "__writer_contract", &mut __bytes[..], __index, 0u8);
                if __next != __index { __bytes[__index] += __value; }
                __next
            }"#,
            Self::Update => "{ let __length = slice::len(__bytes); if __index < __length { __bytes[__index] = __value; __index + 1 } else { __index } }",
        }
    }

    fn render(self, names: &BTreeMap<String, String>) -> Result<String> {
        if matches!(self, Self::Search | Self::Update | Self::BorrowedUpdate | Self::FallibleCopy | Self::FalliblePair | Self::OwnedUpdate) {
            let tokens = render_bindings(crate::record_checks::grammar(self.source()), names);
            let syntax = syn::parse2(tokens).map_err(|error| invalid(error.to_string()))?;
            return compound::render(&syntax);
        }
        Ok(self.render_other(names))
    }

    fn render_other(self, names: &BTreeMap<String, String>) -> String {
        if matches!(self, Self::CommandScopedProjector)
            && names.contains_key(scoped_command_projector::BOUNDED_MARKER)
        {
            let template = crate::record_checks::grammar(scoped_command_projector::bounded_source());
            return render_bindings(template, names).to_string();
        }
        if matches!(self, Self::LiteralChoice) {
            return render_bindings(crate::record_checks::grammar(self.source()), names).to_string();
        }
        if matches!(self, Self::VectorPush) {
            return format!(
                "{{\n    vector::reserve({output}, 1);\n    vector::push({output}, {value});\n}}",
                output = names["__output"], value = names["__value"],
            );
        }
        if matches!(self, Self::VectorExtend) {
            let output = &names["__output"];
            let source = &names["__source"];
            let element = &names["__element"];
            return format!(
                "{{\n    vector::reserve({output}, slice::len({source}));\n    for {element} in {source} {{\n        vector::push({output}, value::clone({element}));\n    }}\n}}"
            );
        }
        if matches!(self, Self::VectorClone) {
            let output = &names["__output"];
            let source = &names["__source"];
            let element = &names["__element"];
            return format!(
                "{{\n    let mut {output} = allocation::values(slice::len({source}));\n    for {element} in {source} {{\n        if let Err(_) = allocation::push(&mut {output}, value::clone({element})) {{ builtin::trap(); }}\n    }}\n    allocation::into_values({output})\n}}"
            );
        }
        if matches!(self, Self::FieldEnd) {
            let input = &names["__input"];
            let start = &names["__start"];
            let length = &names["__length"];
            let count = &names["__count"];
            return format!(concat!(
                "{{\n    let {length} = slice::len({input});\n",
                "    if {start} > {length} || {length} - {start} < 4 {{ return {length} + 1; }}\n",
                "    let {count} = ({input}[{start}] as USize) + (({input}[{start} + 1] as USize) << 8)\n",
                "        + (({input}[{start} + 2] as USize) << 16) + (({input}[{start} + 3] as USize) << 24);\n",
                "    if {count} > {length} - {start} - 4 {{ return {length} + 1; }}\n",
                "    {start} + 4 + {count}\n}}"
            ), input = input, start = start, length = length, count = count);
        }
        if matches!(self, Self::BoundedLiteral) {
            let input = &names["__input"];
            let start = &names["__start"];
            let end = &names["__end"];
            let literal = &names["__bounded_literal"];
            return format!("{{\n    if {start} > {end} || {end} > slice::len({input}) || &{input}[{start}..{end}] != {literal} {{\n        return false;\n    }}\n    true\n}}");
        }
        if matches!(self, Self::TokenScan | Self::TokenGuard | Self::StoredTokenGuard | Self::CallOperands | Self::TokenDecimal | Self::QuotedPin | Self::BinaryOperator | Self::BinaryBody | Self::SharedOrder | Self::SharedWindowSearch | Self::PrefixRewrite | Self::OffsetEmitter | Self::ReadEmitter | Self::RewriteValidator | Self::RewriteRenderer | Self::AuthenticatedRewrite | Self::LinkJoin | Self::LinkValidator | Self::RowProjector | Self::CallProjector | Self::GuardRewrite | Self::GuardDispatch | Self::FramingDecimal | Self::FramingJson | Self::CommandMulti | Self::CommandLeaf | Self::CommandFull | Self::CommandCombined | Self::CommandScopedProjector) {
            return render_bindings(crate::record_checks::grammar(self.source()), names).to_string();
        }
        if matches!(self, Self::FrameCapacity | Self::FrameOffset | Self::FrameLayout | Self::FramingHeader | Self::FramingUtf8Scan | Self::FramingHexScan | Self::FramingIdentifierScan) {
            return render_bindings(crate::record_checks::grammar(self.source()), names).to_string();
        }
        let bytes = &names["__bytes"];
        let index = &names["__index"];
        match self {
            Self::LiteralChoice => unreachable!("rendered above"),
            Self::FrameCapacity | Self::FrameOffset | Self::FrameLayout | Self::VectorExtend | Self::VectorPush | Self::VectorClone | Self::FieldEnd | Self::FramingHeader | Self::FramingUtf8Scan | Self::FramingHexScan | Self::FramingIdentifierScan | Self::BoundedLiteral | Self::TokenScan | Self::TokenGuard | Self::StoredTokenGuard | Self::CallOperands | Self::TokenDecimal | Self::QuotedPin | Self::BinaryOperator | Self::BinaryBody | Self::SharedOrder | Self::SharedWindowSearch | Self::PrefixRewrite | Self::OffsetEmitter | Self::ReadEmitter | Self::RewriteValidator | Self::RewriteRenderer | Self::AuthenticatedRewrite | Self::LinkJoin | Self::LinkValidator | Self::RowProjector | Self::CallProjector | Self::GuardRewrite | Self::GuardDispatch | Self::FramingDecimal | Self::FramingJson | Self::CommandMulti | Self::CommandLeaf | Self::CommandFull | Self::CommandCombined | Self::CommandScopedProjector => unreachable!("rendered above"),
            Self::Search | Self::Update | Self::BorrowedUpdate | Self::FallibleCopy | Self::FalliblePair | Self::OwnedUpdate => unreachable!("compound renderer"),
            Self::SignedRead => {
                let offset = &names["__offset"];
                format!(
                    concat!(
                        "{{\n",
                        "    if {offset} < 0_i32 {{ return -1_i32; }}\n",
                        "    let {index} = {offset} as USize;\n",
                        "    if {index} >= slice::len({bytes}) {{ return -1_i32; }}\n",
                        "    return {bytes}[{index}] as I32;\n",
                        "}}"
                    ),
                    offset = offset,
                    index = index,
                    bytes = bytes
                )
            }
        }
    }

    fn prototype(self) -> (&'static [(&'static str, &'static str)], &'static str) {
        match self {
            Self::VectorExtend | Self::VectorPush | Self::VectorClone => unreachable!("generic signature checked separately"),
            Self::Search => (
                &[("__bytes", "ByteSlice"), ("__needle", "U8")],
                "Option<USize>",
            ),
            Self::SignedRead => (&[("__bytes", "ByteSlice"), ("__offset", "I32")], "I32"),
            Self::FrameCapacity => (&[("__length", "I32"), ("__capacity", "I32")], "I32"),
            Self::FrameOffset => (&[("__index", "I32")], "I32"),
            Self::FrameLayout => (&[("__input", "ByteSlice"), ("__count", "I32")], "I32"),
            Self::FramingHeader => (&[("__header", "ByteSlice")], "U64"),
            Self::FieldEnd => (&[("__input", "ByteSlice"), ("__start", "USize")], "USize"),
            Self::CommandFull => (&[
                ("__input", "ByteSlice"), ("__implementation", "ByteSlice"), ("__contract", "ByteSlice"),
                ("__signature", "ByteSlice"), ("__links", "ByteSlice"),
            ], "ByteVec"),
            Self::CommandCombined | Self::CommandScopedProjector => (&[
                ("__input", "ByteSlice"), ("__implementation", "ByteSlice"), ("__contract", "ByteSlice"),
                ("__signature", "ByteSlice"), ("__links", "ByteSlice"), ("__full", "Bool"),
            ], "ByteVec"),
            Self::CommandLeaf | Self::CallProjector => (&[("__input", "ByteSlice")], "ByteVec"),
            Self::CommandMulti => (&[
                ("__input", "ByteSlice"), ("__source_signature", "ByteSlice"), ("__implementation", "ByteSlice"),
                ("__signature", "ByteSlice"), ("__links", "ByteSlice"), ("__full", "Bool"),
            ], "ByteVec"),
            Self::FramingUtf8Scan | Self::FramingHexScan => (&[("__input", "ByteSlice")], "Bool"),
            Self::FramingIdentifierScan => (&[("__input", "ByteSlice"), ("__mixed", "Bool")], "Bool"),
            Self::FramingJson => (&[("__input", "ByteSlice"), ("__prefix", "ByteSlice")], "ByteVec"),
            Self::FramingDecimal => (&[("__value", "U64"), ("__signed", "Bool"), ("__prefix", "ByteSlice")], "ByteVec"),
            Self::LiteralChoice => (&[("__condition", "Bool")], "ByteVec"),
            Self::GuardRewrite => (&[
                ("__input", "ByteSlice"), ("__source_signature", "ByteSlice"), ("__implementation", "ByteSlice"),
                ("__signature", "ByteSlice"), ("__links", "ByteSlice"),
            ], "ByteVec"),
            Self::GuardDispatch => (&[
                ("__input", "ByteSlice"), ("__implementation", "ByteSlice"), ("__contract", "ByteSlice"),
                ("__signature", "ByteSlice"), ("__links", "ByteSlice"),
            ], "ByteVec"),
            Self::RowProjector => (&[
                ("__input", "ByteSlice"), ("__implementation", "ByteSlice"), ("__contract", "ByteSlice"),
                ("__signature", "ByteSlice"), ("__source_mode", "U8"), ("__links", "ByteSlice"),
            ], "ByteVec"),
            Self::LinkJoin | Self::LinkValidator | Self::AuthenticatedRewrite => (&[("__input", "ByteSlice"), ("__links", "ByteSlice")], "ByteVec"),
            Self::OffsetEmitter | Self::ReadEmitter | Self::RewriteValidator | Self::RewriteRenderer => (&[("__input", "ByteSlice")], "ByteVec"),
            Self::PrefixRewrite => (&[("__source", "ByteSlice"), ("__implementation", "ByteSlice"), ("__contract", "ByteSlice")], "ByteVec"),
            Self::BinaryOperator => (&[("__input", "ByteSlice"), ("__start", "USize")], "U8"),
            Self::SharedOrder => (&[("__left", "ByteSlice"), ("__right", "ByteSlice")], "I32"),
            Self::SharedWindowSearch => (&[("__signatures", "ByteSlice"), ("__key", "ByteSlice")], "Bool"),
            Self::BinaryBody => (&[("__input", "ByteSlice")], "U8"),
            Self::QuotedPin => (&[("__input", "ByteSlice"), ("__start", "USize"), ("__expected", "ByteSlice")], "USize"),
            Self::TokenDecimal => (&[("__input", "ByteSlice"), ("__start", "USize"), ("__result", "&mut [U8]")], "USize"),
            Self::TokenGuard | Self::StoredTokenGuard => (&[("__input", "ByteSlice"), ("__result", "&mut [U8]")], "Bool"),
            Self::CallOperands => (&[("__input", "ByteSlice"), ("__implementation", "ByteSlice"),
                ("__contract", "ByteSlice"), ("__result", "&mut [U8]")], "Bool"),
            Self::TokenScan => (&[("__input", "ByteSlice"), ("__start", "USize"), ("__token", "ByteSlice")], "USize"),
            Self::BoundedLiteral => (&[("__input", "ByteSlice"), ("__start", "USize"), ("__end", "USize")], "Bool"),
            Self::FalliblePair => (
                &[("__input", "ByteSlice"), ("__suffix", "ByteSlice"), ("__failure", "U8")], "Result<ByteVec, U8>",
            ),
            Self::FallibleCopy => (
                &[("__input", "ByteSlice"), ("__spare", "USize"), ("__failure", "U8")], "Result<ByteVec, U8>",
            ),
            Self::OwnedUpdate => (
                &[("__owner", "ByteVec"), ("__index", "USize"), ("__value", "U8")], "ByteVec",
            ),
            Self::Update | Self::BorrowedUpdate => (
                &[
                    ("__bytes", "&mut [U8]"),
                    ("__index", "USize"),
                    ("__value", "U8"),
                ],
                "USize",
            ),
        }
    }

    fn body(self, names: &BTreeMap<String, String>) -> ScalarBody {
        match self {
            Self::LiteralChoice => unreachable!("package reference projection checked separately"),
            Self::VectorExtend | Self::VectorPush | Self::VectorClone | Self::PrefixRewrite | Self::OffsetEmitter | Self::ReadEmitter | Self::RewriteValidator | Self::RewriteRenderer | Self::AuthenticatedRewrite | Self::LinkJoin | Self::LinkValidator | Self::RowProjector | Self::CallProjector | Self::GuardRewrite | Self::GuardDispatch | Self::FramingDecimal | Self::FramingJson | Self::CommandMulti | Self::CommandLeaf | Self::CommandFull | Self::CommandCombined | Self::CommandScopedProjector => unreachable!("package reference projection checked separately"),
            Self::Search => byte_search_body(),
            Self::Update => byte_update_body(),
            Self::FallibleCopy | Self::FalliblePair => fallible_copy::body(crate::canonical_ast::DirectCall {
                impl_hash: names["__writer"].clone(),
                required_contract_hash: names["__writer_contract"].clone(),
            }, matches!(self, Self::FalliblePair)),
            Self::OwnedUpdate => owned_update_body(crate::canonical_ast::DirectCall {
                impl_hash: names["__writer"].clone(),
                required_contract_hash: names["__writer_contract"].clone(),
            }),
            Self::BorrowedUpdate => borrowed_update_body(crate::canonical_ast::DirectCall {
                impl_hash: names["__writer"].clone(),
                required_contract_hash: names["__writer_contract"].clone(),
            }),
            Self::SignedRead => signed_read_body(),
            Self::FrameLayout => unreachable!("checked call outcome validates exact pins separately"),
            Self::FrameCapacity | Self::FrameOffset => frame_scalar_body(matches!(self, Self::FrameOffset)),
            Self::FieldEnd => field_end_body(),
            Self::FramingHeader => framing_header_body(),
            Self::FramingUtf8Scan => crate::canonical_ast::framing_utf8::scan(),
            Self::FramingHexScan | Self::FramingIdentifierScan => framing_scan_body(matches!(self, Self::FramingIdentifierScan)),
            Self::TokenGuard | Self::StoredTokenGuard => token_guard::body(scanner_reference(names), matches!(self, Self::StoredTokenGuard)),
            Self::CallOperands => call_operands::body(scanner_reference(names),
                crate::canonical_ast::DirectCall { impl_hash: names["__quoted"].clone(),
                    required_contract_hash: names["__scan_contract"].clone() }, binary_operator_reference(names)),
            Self::TokenDecimal => token_decimal::body(scanner_reference(names)),
            Self::QuotedPin => quoted_pin::body(scanner_reference(names)),
            Self::BinaryOperator => binary_helpers::operator(&scanner_reference(names)),
            Self::BinaryBody => binary_helpers::binary(&scanner_reference(names), binary_operator_reference(names)),
            Self::SharedOrder => shared_order::order_body(),
            Self::SharedWindowSearch => shared_order::search_body(byte_order_reference(names)),
            Self::TokenScan => token_scan_body(),
            Self::BoundedLiteral => bounded_literal_body(
                syn::parse_str::<syn::LitByteStr>(&names["__bounded_literal"]).expect("parsed literal").value(),
            ),
        }
    }
}

fn byte_placeholder(literal: &proc_macro2::Literal) -> Option<&'static str> {
    match literal.to_string().as_str() {
        "b\"__true_bytes\"" => Some("__true_bytes"),
        "b\"__false_bytes\"" => Some("__false_bytes"),
        "b\"__row_projector_renderer_links\"" => Some("__row_projector_renderer_links"),
        other => other.strip_prefix("b\"").and_then(|value| value.strip_suffix('"'))
            .and_then(|value| scoped_command_projector::BYTE_MARKERS.iter().copied().find(|marker| *marker == value))
            .or_else(|| source_rewrite::literal_marker(literal)),
    }
}

fn render_bindings(tokens: TokenStream, names: &BTreeMap<String, String>) -> TokenStream {
    tokens.into_iter().map(|token| match token {
        TokenTree::Ident(ident) => match names.get(&ident.to_string()) {
            Some(name) => TokenTree::Ident(match name.strip_prefix("r#") {
                Some(raw) => Ident::new_raw(raw, ident.span()),
                None => Ident::new(name, ident.span()),
            }),
            None => TokenTree::Ident(ident),
        },
        TokenTree::Literal(literal) => {
            if let Some(marker) = byte_placeholder(&literal) {
                names[marker].parse::<TokenStream>().expect("validated literal")
                    .into_iter().next().expect("literal token")
            } else {
                match pin_placeholder(&literal).and_then(|placeholder| names.get(placeholder)) {
                    Some(pin) => TokenTree::Literal(proc_macro2::Literal::string(pin)),
                    None => TokenTree::Literal(literal),
                }
            }
        }
        TokenTree::Group(group) => {
            let tokens = if let Some(marker) = source_rewrite::group_marker(&group) {
                names[marker].parse().expect("validated table")
            } else {
                render_bindings(group.stream(), names)
            };
            TokenTree::Group(Group::new(group.delimiter(), tokens))
        }
        token => token,
    }).collect()
}

fn pin_placeholder(literal: &proc_macro2::Literal) -> Option<&'static str> {
    match literal.to_string().as_str() {
        "\"__writer\"" => Some("__writer"),
        "\"__writer_contract\"" => Some("__writer_contract"),
        "\"__scanner\"" => Some("__scanner"),
        "\"__binary_operator\"" => Some("__binary_operator"),
        "\"__byte_order\"" => Some("__byte_order"),
        "\"__frame_stride\"" => Some("__frame_stride"),
        "\"__frame_read\"" => Some("__frame_read"),
        "\"__frame_contract\"" => Some("__frame_contract"),
        "\"__decimal\"" => Some("__decimal"),
        "\"__quoted\"" => Some("__quoted"),
        "\"__scan_contract\"" => Some("__scan_contract"),
        "\"__utf8_scan\"" => Some("__utf8_scan"),
        "\"__guard_rewrite_provider\"" => Some("__guard_rewrite_provider"),
        "\"__command_leaf_provider\"" => Some("__command_leaf_provider"),
        "\"__command_multi_provider\"" => Some("__command_multi_provider"),
        "\"__command_dispatch_provider\"" => Some("__command_dispatch_provider"),
        other => other.strip_prefix('"').and_then(|value| value.strip_suffix('"'))
            .and_then(|value| row_projector::CALLS.into_iter().chain(call_projector::CALLS).find(|candidate| *candidate == value)),
    }
}

fn scanner_reference(names: &BTreeMap<String, String>) -> crate::canonical_ast::DirectCall {
    crate::canonical_ast::DirectCall {
        impl_hash: names["__scanner"].clone(),
        required_contract_hash: names["__scan_contract"].clone(),
    }
}

fn binary_operator_reference(names: &BTreeMap<String, String>) -> crate::canonical_ast::DirectCall {
    crate::canonical_ast::DirectCall {
        impl_hash: names["__binary_operator"].clone(),
        required_contract_hash: names["__scan_contract"].clone(),
    }
}

fn byte_order_reference(names: &BTreeMap<String, String>) -> crate::canonical_ast::DirectCall {
    crate::canonical_ast::DirectCall {
        impl_hash: names["__byte_order"].clone(),
        required_contract_hash: names["__scan_contract"].clone(),
    }
}

fn emitter_calls(names: &BTreeMap<String, String>) -> [crate::canonical_ast::DirectCall; 2] {
    [scanner_reference(names), crate::canonical_ast::DirectCall {
        impl_hash: names["__decimal"].clone(),
        required_contract_hash: names["__scan_contract"].clone(),
    }]
}

fn quoted_reference(names: &BTreeMap<String, String>) -> crate::canonical_ast::DirectCall {
    crate::canonical_ast::DirectCall {
        impl_hash: names["__quoted"].clone(),
        required_contract_hash: names["__scan_contract"].clone(),
    }
}

fn projector_references(names: &BTreeMap<String, String>) -> [crate::canonical_ast::DirectCall; 8] {
    row_projector::CALLS.map(|name| crate::canonical_ast::DirectCall {
        impl_hash: names[name].clone(),
        required_contract_hash: names["__scan_contract"].clone(),
    })
}

fn call_projector_references(names: &BTreeMap<String, String>) -> [crate::canonical_ast::DirectCall; 3] {
    call_projector::CALLS.map(|name| crate::canonical_ast::DirectCall {
        impl_hash: names[name].clone(),
        required_contract_hash: names["__scan_contract"].clone(),
    })
}

fn match_tokens(
    template: TokenStream,
    input: TokenStream,
    names: &mut BTreeMap<String, String>,
) -> bool {
    let mut input = input.into_iter();
    for token in template {
        let Some(actual) = input.next() else {
            return false;
        };
        match (token, actual) {
            (TokenTree::Group(a), TokenTree::Group(b)) if a.delimiter() == b.delimiter() => {
                if let Some(marker) = source_rewrite::group_marker(&a) {
                    let Ok(values) = source_rewrite::table(b.stream()) else { return false; };
                    names.insert(marker.into(), source_rewrite::render_table(values).to_string());
                } else if !match_tokens(a.stream(), b.stream(), names) {
                    return false;
                }
            }
            (TokenTree::Ident(a), TokenTree::Ident(b)) if a.to_string().starts_with("__") => {
                let name = b.to_string();
                if syn::parse_str::<syn::Ident>(&name).is_err()
                    || names.entry(a.to_string()).or_insert_with(|| name.clone()) != &name
                {
                    return false;
                }
            }
            (TokenTree::Ident(a), TokenTree::Ident(b)) if a == b => {}
            (TokenTree::Punct(a), TokenTree::Punct(b))
                if a.as_char() == b.as_char() && a.spacing() == b.spacing() => {}
            (TokenTree::Literal(a), TokenTree::Literal(b)) if a.to_string() == "b\"__bounded_literal\"" => {
                let Ok(literal) = syn::parse_str::<syn::LitByteStr>(&b.to_string()) else { return false; };
                if !literal.suffix().is_empty() {
                    return false;
                }
                names.insert("__bounded_literal".into(), proc_macro2::Literal::byte_string(&literal.value()).to_string());
            }
            (TokenTree::Literal(a), TokenTree::Literal(b)) => {
                if let Some(marker) = byte_placeholder(&a) {
                    let Ok(bytes) = source_rewrite::bytes(&b.to_string()) else { return false; };
                    let spelling = proc_macro2::Literal::byte_string(&bytes).to_string();
                    if names.entry(marker.into()).or_insert_with(|| spelling.clone()) != &spelling {
                        return false;
                    }
                } else if let Some(placeholder) = pin_placeholder(&a) {
                    let Ok(actual) = syn::parse_str::<syn::LitStr>(&b.to_string()) else { return false; };
                    let pin = actual.value();
                    if !actual.suffix().is_empty() || crate::check_hash(&pin).is_err()
                        || names.entry(placeholder.into()).or_insert_with(|| pin.clone()) != &pin
                    {
                        return false;
                    }
                } else if a.to_string() != b.to_string() {
                    return false;
                }
            }
            _ => return false,
        }
    }
    input.next().is_none()
}

impl NamedFunctionText {
    /// Print the compound syntax of the frame validator candidate for semantic replay.
    /// The caller must still check its complete typed projection and exact references.
    pub fn render_frame_validator_candidate(syntax: &syn::Block) -> Result<String> {
        compound::render(syntax)
    }

    /// Preserve source names in the compiler's checked capacity and offset helpers.
    pub fn from_frame_scalar(tokens: TokenStream, signature: &FunctionSignature) -> Result<Option<Self>> {
        let Ok((form, names)) = Self::parse_tokens(tokens) else { return Ok(None); };
        if !matches!(form, Form::FrameCapacity | Form::FrameOffset) {
            return Ok(None);
        }
        let text = Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text: form.render(&names)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
        };
        Ok(text.check_signature(signature).is_ok().then_some(text))
    }

    /// Use the existing formatter over the name-preserving scalar IR. The
    /// reconstructed body must agree with the semantic AST produced in authoring.
    pub fn from_ordinary_scalar(
        ir: &Value, signature: &FunctionSignature, expected: &Value,
    ) -> Result<Option<Self>> {
        let Ok(signature) = ordinary_scalar::signature_text(signature) else { return Ok(None); };
        let Ok(text) = ordinary_scalar::render_named(ir, expected) else { return Ok(None); };
        let references = ordinary_scalar::references(expected)?;
        let Ok(body) = ordinary_scalar::replay(&signature, &text, &references) else { return Ok(None); };
        if body != *expected {
            return Err(invalid("named ordinary scalar text changes its typed AST"));
        }
        Ok(Some(Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(signature),
            scalar_references: references,
        }))
    }

    /// Use the common compound printer and exact signature context. A
    /// spelling outside this subset needs another reversible renderer.
    pub fn from_typed_compound(
        source: &str, signature: &FunctionSignature, expected: &AstEnvelope,
    ) -> Result<Option<Self>> {
        let signature = crate::function_signature_text(&signature.typed)?;
        let Some(context) = context::Context::parse(&signature)? else { return Ok(None); };
        let syntax = compound::parse(source)?;
        let Ok(text) = compound::render(&syntax) else { return Ok(None); };
        let replay = compound::parse(&text)?;
        let refs = if matches!(context, context::Context::SumTry { .. }) {
            ordinary_scalar::references(&serde_json::to_value(expected)?)?
        } else { Vec::new() };
        let Ok(body) = context.with_references(&replay, &refs) else { return Ok(None); };
        if body != expected.body {
            return Err(invalid("named compound text changes its checked typed AST"));
        }
        Ok(Some(Self {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(signature),
            scalar_references: refs,
            record_field_type: None,
            record_constructor_type_hash: None,
        }))
    }

    /// Recover named append text after checking the preflight and traversal.
    /// The fallback must replay exactly the typed AST supplied by authoring.
    pub fn from_checked_bounded_append(
        source: &str, signature: &FunctionSignature, expected: &AstEnvelope, constant: Option<u8>,
    ) -> Result<Option<Self>> {
        if let Some(text) = Self::from_typed_compound(source, signature, expected)? {
            return Ok(Some(text));
        }
        let prototype = crate::function_signature_text(&signature.typed)?;
        let Some(context::Context::Append { output, input }) = context::Context::parse(&prototype)?
        else { return Ok(None) };
        let syntax = compound::parse(source)?;
        let Some(canonical) = owned::render_checked_append(&syntax, &output, &input, constant)?
        else { return Ok(None) };
        Self::from_typed_compound(&canonical, signature, expected)
    }

    /// Recognize the exact prototype of an already validated bounded append row.
    pub fn is_bounded_byte_append(&self) -> bool {
        self.scalar_signature.as_deref().is_some_and(|signature| {
            matches!(context::Context::parse(signature), Ok(Some(context::Context::Append { .. })))
        })
    }

    /// Render the existing inline comparison form from its checked literal and signature.
    pub fn from_inline_guarded_range(signature: &FunctionSignature, bytes: &[u8]) -> Result<Self> {
        let (parameters, _) = Form::BoundedLiteral.prototype();
        let actual = signature.typed["parameters"].as_array()
            .filter(|values| values.len() == parameters.len())
            .ok_or_else(|| invalid("expected the inline guarded range signature"))?;
        let mut names = parameters.iter().zip(actual).map(|((placeholder, _), parameter)| {
            let name = parameter["name"].as_str().ok_or_else(|| invalid("missing guarded range parameter"))?;
            syn::parse_str::<syn::Ident>(name).map_err(|error| invalid(error.to_string()))?;
            Ok(((*placeholder).to_owned(), name.to_owned()))
        }).collect::<Result<BTreeMap<_, _>>>()?;
        names.insert("__bounded_literal".into(), proc_macro2::Literal::byte_string(bytes).to_string());
        let source = Form::BoundedLiteral.render(&names)?;
        let text = Self::from_source_tokens(source.parse().map_err(|_| invalid("invalid guarded range text"))?)?;
        text.check_signature(signature)?;
        Ok(text)
    }

    /// Identify named text that records an already checked shared-byte window.
    pub fn is_guarded_range(&self) -> bool {
        match self.scalar_signature.as_deref() {
            Some(signature) => matches!(context::Context::parse(signature), Ok(Some(context::Context::Range(_))))
                && !self.is_framing_scan(),
            None => self.parse().is_ok_and(|(form, _)| matches!(form, Form::BoundedLiteral)),
        }
    }

    pub fn from_frame_layout(
        tokens: TokenStream, signature: &FunctionSignature,
    ) -> Result<Option<Self>> {
        let Ok((Form::FrameLayout, names)) = Self::parse_tokens(tokens) else {
            return Ok(None);
        };
        let text = Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text: Form::FrameLayout.render(&names)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
        };
        text.check_signature(signature)?;
        Ok(Some(text))
    }

    /// Store a closed SIMD operation with its exact typed signature.
    pub fn from_simd(
        signature: &FunctionSignature, source: &str,
    ) -> Result<(Self, AstEnvelope)> {
        let (text, body) = simd::project(signature, source)?;
        let named = Self {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        Ok((named, AstEnvelope { encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body }))
    }

    /// Store the closed whole-block SIMD assignment with its exact typed signature.
    pub fn from_unit_simd_store(
        version: &str, signature: &FunctionSignature, source: &str,
    ) -> Result<(Self, AstEnvelope)> {
        let (text, body) = unit_store::project(version, &signature.typed, source)?;
        let named = Self {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        Ok((named, AstEnvelope { encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body }))
    }

    pub(crate) fn frame_layout_signature(&self) -> Result<String> {
        let (Form::FrameLayout, names) = self.parse()? else {
            return Err(invalid("missing named frame layout"));
        };
        Ok(format!("({}: ByteSlice, {}: I32) -> I32", names["__input"], names["__count"]))
    }

    pub fn frame_layout_body(&self) -> Result<Option<(AstEnvelope, [crate::canonical_ast::DirectCall; 2])>> {
        use crate::canonical_ast::{ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE};
        self.frame_layout_projection([ACTIVE_BOOTSTRAP_STRIDE, ACTIVE_BOOTSTRAP_SIGNED_READ])
    }

    /// Project the original frame scan and its archived providers for equivalence comparison.
    pub fn archived_frame_layout_body(&self) -> Result<Option<(AstEnvelope, [crate::canonical_ast::DirectCall; 2])>> {
        use crate::canonical_ast::{ARCHIVED_BOOTSTRAP_SIGNED_READ, ARCHIVED_BOOTSTRAP_STRIDE};
        self.frame_layout_projection([ARCHIVED_BOOTSTRAP_STRIDE, ARCHIVED_BOOTSTRAP_SIGNED_READ])
    }

    fn frame_layout_projection(&self, expected: [&str; 2]) -> Result<Option<(AstEnvelope, [crate::canonical_ast::DirectCall; 2])>> {
        if !self.text.contains("1279_i32") || !self.text.contains("Err") {
            return Ok(None);
        }
        let Ok((Form::FrameLayout, names)) = self.parse() else { return Ok(None); };
        let [stride, read] = ["__frame_stride", "__frame_read"].map(|key| crate::canonical_ast::DirectCall {
            impl_hash: names[key].clone(),
            required_contract_hash: names["__frame_contract"].clone(),
        });
        let [expected_stride, expected_read] = expected;
        if stride.impl_hash != expected_stride {
            return Err(invalid("checked stride must match its exact success and error outcomes in order"));
        }
        if read.impl_hash != expected_read {
            return Err(invalid("signed byte call requires its exact pin and shared byte borrow"));
        }
        let envelope = crate::canonical_ast::frame_layout::project(stride.clone(), read.clone())?;
        Ok(Some((envelope, [stride, read])))
    }

    pub fn from_byte_copy(source: &str, signature: &FunctionSignature) -> Result<Option<Self>> {
        if byte_copy::input(&signature.typed).is_none() || source.len() > 4096 {
            return Ok(None);
        }
        let syntax = compound::parse(source)?;
        let Ok(copy) = byte_copy::ByteCopy::parse(&syntax) else { return Ok(None); };
        copy.check(&signature.typed)?;
        Ok(Some(Self {
            version: TEXT_VERSION,
            text: compound::render(&syntax)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        }))
    }

    /// Recover canonical copy text for alternate spellings of a checked body.
    /// Preserve earlier text when the original reader already accepts it.
    pub fn from_checked_byte_copy(
        source: &str, signature: &FunctionSignature, expected: &AstEnvelope,
    ) -> Result<Option<Self>> {
        let text = if let Some(text) = Self::from_byte_copy(source, signature)? {
            Some(text)
        } else {
            let syntax = compound::parse(source)?;
            let Some(canonical) = byte_copy::ByteCopy::render_checked(&syntax, &signature.typed)? else {
                return Ok(None);
            };
            Self::from_byte_copy(&canonical, signature)?
        };
        if let Some(text) = &text {
            let replayed = text.byte_copy_body()?.ok_or_else(|| invalid("missing named ByteVec copy"))?;
            if replayed != *expected {
                return Err(invalid("named ByteVec copy changes the checked typed AST"));
            }
        }
        Ok(text)
    }

    fn byte_copy_syntax(&self) -> Result<Option<syn::Block>> {
        if self.text.len() > 4096 || !self.text.contains("allocation::into_values(") {
            return Ok(None);
        }
        let syntax = compound::parse(&self.text)?;
        if byte_copy::ByteCopy::parse(&syntax).is_err() {
            return Ok(None);
        }
        if self.version != TEXT_VERSION {
            return Err(invalid("unsupported named ByteVec copy version"));
        }
        compound::check_canonical(&syntax, &self.text)?;
        Ok(Some(syntax))
    }

    pub fn byte_copy_body(&self) -> Result<Option<AstEnvelope>> {
        let Some(syntax) = self.byte_copy_syntax()? else { return Ok(None); };
        Ok(Some(AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: byte_copy::ByteCopy::parse(&syntax)?.body()?,
        }))
    }

    pub fn from_record_projection(
        source: &str, signature: &FunctionSignature, reference: RecordFieldType,
    ) -> Result<Self> {
        if source.len() > 4096 {
            return Err(invalid("named record projection exceeds its text budget"));
        }
        let syntax = compound::parse(source)?;
        let text = Self {
            version: TEXT_VERSION,
            text: compound::render(&syntax)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
            record_field_type: Some(reference),
            record_constructor_type_hash: None,
        };
        text.check_signature(signature)?;
        Ok(text)
    }

    pub fn record_projection_body(&self) -> Result<Option<AstEnvelope>> {
        self.record_field_type.as_ref().map(|reference| {
            let syntax = self.record_projection_syntax()?;
            let body = if syntax.stmts.len() <= 2 {
                record_field::body(&syntax, reference)?
            } else {
                record_suffix::Suffix::parse(&syntax)?.body(reference)?
            };
            Ok(AstEnvelope {
                encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body,
            })
        }).transpose()
    }

    pub fn from_record_constructor(
        source: &str, signature: &FunctionSignature, type_hash: String,
    ) -> Result<(Self, AstEnvelope)> {
        let syntax = record_constructor::syntax(source)?;
        let signature = crate::function_signature_text(&signature.typed)?;
        let text = Self {
            version: TEXT_VERSION,
            text: compound::render(&syntax)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(signature),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: Some(type_hash),
        };
        let body = text.record_constructor_body()?
            .ok_or_else(|| invalid("missing named record constructor"))?;
        Ok((text, body))
    }

    fn record_constructor_body(&self) -> Result<Option<AstEnvelope>> {
        let Some(type_hash) = &self.record_constructor_type_hash else { return Ok(None); };
        if self.version != TEXT_VERSION || self.primitive_reference.is_some() || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some() || self.record_field_type.is_some()
            || !self.package_references.is_empty() || !self.scalar_references.is_empty()
        {
            return Err(invalid("invalid named record constructor metadata"));
        }
        let signature = self.scalar_signature.as_deref()
            .ok_or_else(|| invalid("missing named record constructor signature"))?;
        let syntax = compound::parse(&self.text)?;
        compound::check_canonical(&syntax, &self.text)?;
        Ok(Some(record_constructor::body(&syntax, signature, type_hash)?))
    }

    fn record_projection_syntax(&self) -> Result<syn::Block> {
        if self.version != TEXT_VERSION || self.text.len() > 4096
            || self.primitive_reference.is_some() || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some() || !self.package_references.is_empty()
            || self.scalar_signature.is_some() || !self.scalar_references.is_empty()
        {
            return Err(invalid("invalid named record projection metadata"));
        }
        let syntax = compound::parse(&self.text)?;
        compound::check_canonical(&syntax, &self.text)?;
        Ok(syntax)
    }

    pub fn from_result_option(source: &str, signature: &FunctionSignature) -> Result<Self> {
        if source.len() > 4096 {
            return Err(invalid("named Result projection exceeds its text budget"));
        }
        let syntax = compound::parse(source)?;
        ResultOption::from_block(&syntax)?.check(&signature.typed)?;
        Ok(Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text: compound::render(&syntax)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
        })
    }

    fn result_option(&self) -> Result<Option<ResultOption>> {
        if !self.text.starts_with("{\n    match ") || self.text.len() > 4096 {
            return Ok(None);
        }
        let syntax = compound::parse(&self.text)?;
        let Ok(result) = ResultOption::from_block(&syntax) else { return Ok(None); };
        if self.version != TEXT_VERSION {
            return Err(invalid("unsupported named Result projection text version"));
        }
        compound::check_canonical(&syntax, &self.text)?;
        Ok(Some(result))
    }

    pub fn result_option_body(&self) -> Result<Option<AstEnvelope>> {
        let Some(result) = self.result_option()? else { return Ok(None); };
        Ok(Some(AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: result.body()?,
        }))
    }

    pub fn from_record_outcome(source: &str, signature: &FunctionSignature) -> Result<Self> {
        if source.len() > 4096 {
            return Err(invalid("named structural Result exceeds its text budget"));
        }
        let unsupported = |error| invalid(format!("unsupported structural Result body: {error}"));
        let syntax = compound::parse(source).map_err(unsupported)?;
        let parsed = RecordOutcome::from_block(&syntax).map_err(unsupported)?;
        parsed.check_signature(signature)?;
        Ok(Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text: compound::render(&syntax).map_err(unsupported)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
        })
    }

    fn record_outcome(&self) -> Result<Option<RecordOutcome>> {
        if !self.text.starts_with("{\n    let ") || !self.text.contains(": Record_") {
            return Ok(None);
        }
        let Ok(syntax) = compound::parse(&self.text) else { return Ok(None); };
        let Ok(parsed) = RecordOutcome::from_block(&syntax) else { return Ok(None); };
        if self.version != TEXT_VERSION || self.text.len() > 4096 {
            return Err(invalid("noncanonical named structural Result text"));
        }
        compound::check_canonical(&syntax, &self.text)?;
        Ok(Some(parsed))
    }

    pub fn record_outcome_body(&self) -> Result<Option<AstEnvelope>> {
        let Some(parsed) = self.record_outcome()? else { return Ok(None); };
        let envelope = AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: parsed.body(),
        };
        envelope.validate()?;
        Ok(Some(envelope))
    }

    pub fn record_outcome_signature(&self, signature: &FunctionSignature) -> Result<()> {
        self.record_outcome()?.ok_or_else(|| invalid("missing checked structural Result body"))?
            .check_signature(signature)
    }

    pub fn from_launch_arguments(source: &str, signature: &FunctionSignature) -> Result<Self> {
        if source.len() > crate::MAX_RECORD {
            return Err(invalid("named LaunchArgs dispatch exceeds the record budget"));
        }
        let parsed: LaunchArguments = syn::parse_str(source)
            .map_err(|err| invalid(format!("expected ordered LaunchArgs count and byte dispatch: {err}")))?;
        parsed.check_signature(signature)?;
        let text = parsed.render();
        if text.len() > 4096 {
            return Err(invalid("named LaunchArgs dispatch exceeds its text budget"));
        }
        Ok(Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
        })
    }

    fn launch_arguments(&self) -> Result<Option<LaunchArguments>> {
        // Only attempt a syntax parse for the top-level dispatch head.
        if !self.text.starts_with("{\n    match slice::len(")
            && !(self.text.starts_with("{\n    let ") && self.text.contains(": U8 = match slice::len("))
        {
            return Ok(None);
        }
        if self.version != TEXT_VERSION || self.text.len() > 4096 {
            return Err(invalid("invalid named LaunchArgs dispatch text encoding or size"));
        }
        let parsed: LaunchArguments = syn::parse_str(&self.text)
            .map_err(|err| invalid(format!("invalid LaunchArgs text: {err}")))?;
        if parsed.render() != self.text {
            return Err(invalid("noncanonical named LaunchArgs dispatch text"));
        }
        Ok(Some(parsed))
    }

    pub(crate) fn launch_arguments_signature(&self) -> Result<String> {
        let parsed = self.launch_arguments()?
            .ok_or_else(|| invalid("missing named LaunchArgs dispatch"))?;
        Ok(format!("({}: LaunchArgs) -> ExitStatus", parsed.parameter))
    }

    pub fn launch_arguments_body(&self) -> Result<Option<AstEnvelope>> {
        let Some(parsed) = self.launch_arguments()? else { return Ok(None); };
        let envelope = AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: parsed.dispatch.project()?,
        };
        envelope.validate()?;
        Ok(Some(envelope))
    }

    pub fn from_byte_control(tokens: TokenStream, signature: &FunctionSignature) -> Result<Option<Self>> {
        let Ok(parsed) = syn::parse2::<ByteControl>(tokens) else { return Ok(None); };
        parsed.check_signature(signature)?;
        Ok(Some(Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text: parsed.render(),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
        }))
    }

    fn byte_control(&self) -> Result<Option<ByteControl>> {
        let Ok(parsed) = syn::parse_str::<ByteControl>(&self.text) else { return Ok(None); };
        if self.version != TEXT_VERSION || self.text.len() > 4096 || parsed.render() != self.text {
            return Err(invalid("noncanonical named byte control text"));
        }
        Ok(Some(parsed))
    }

    pub fn byte_control_body(&self) -> Result<Option<AstEnvelope>> {
        let Some(parsed) = self.byte_control()? else { return Ok(None); };
        let envelope = AstEnvelope { encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body: parsed.body() };
        envelope.validate()?;
        Ok(Some(envelope))
    }

    pub fn from_source_tokens(tokens: TokenStream) -> Result<Self> {
        let (form, names) = Self::parse_tokens(tokens)?;
        Ok(Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text: form.render(&names)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
        })
    }

    pub fn fallible_copy(&self, signature: &FunctionSignature) -> Result<ScalarBody> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::FallibleCopy | Form::FalliblePair) || names.values().any(|name|
            name.starts_with("r#") || matches!(name.as_str(), "Some" | "None" | "Ok" | "Err" | "call" | "slice" | "allocation"))
        {
            return Err(invalid("expected guarded reservation and bounded copy into fresh storage"));
        }
        self.check_signature(signature)?;
        Ok(form.body(&names))
    }

    pub fn owned_update(&self, signature: &FunctionSignature) -> Result<ScalarBody> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::OwnedUpdate) {
            return Err(invalid("expected a complete exclusive ByteVec view and one consuming return"));
        }
        self.check_signature(signature)?;
        Ok(form.body(&names))
    }

    pub fn borrowed_update(&self, signature: &FunctionSignature) -> Result<Option<ScalarBody>> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::BorrowedUpdate) { return Ok(None); }
        self.check_signature(signature)?;
        Ok(Some(form.body(&names)))
    }

    pub(crate) fn has_checked_borrowed_shape(&self) -> bool {
        self.parse().is_ok_and(|(form, _)| matches!(form, Form::FallibleCopy | Form::FalliblePair | Form::OwnedUpdate | Form::BorrowedUpdate | Form::TokenGuard | Form::StoredTokenGuard | Form::CallOperands | Form::TokenDecimal | Form::QuotedPin | Form::BinaryOperator | Form::BinaryBody | Form::SharedWindowSearch))
    }

    pub fn is_stored_token_guard(&self) -> bool {
        self.parse().is_ok_and(|(form, _)| matches!(form, Form::StoredTokenGuard))
    }

    pub fn is_quoted_pin(&self) -> bool {
        self.parse().is_ok_and(|(form, _)| matches!(form, Form::QuotedPin))
    }

    pub fn token_consumer(
        &self, signature: &FunctionSignature,
    ) -> Result<(AstEnvelope, crate::canonical_ast::DirectCall)> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::TokenGuard | Form::StoredTokenGuard | Form::TokenDecimal | Form::QuotedPin) {
            return Err(invalid("expected a closed bootstrap token consumer"));
        }
        self.check_signature(signature)?;
        let envelope = AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: form.body(&names),
        };
        Ok((envelope, scanner_reference(&names)))
    }

    /// Restore the bounded three-byte writer and its scanner, quoted-pin and operator requirements.
    pub fn call_operands(&self, signature: &FunctionSignature) -> Result<(AstEnvelope, [crate::canonical_ast::DirectCall; 3])> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::CallOperands) {
            return Err(invalid("expected the closed bootstrap call operand writer"));
        }
        self.check_signature(signature)?;
        let body = AstEnvelope { encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body: form.body(&names) };
        body.validate()?;
        Ok((body, [scanner_reference(&names), crate::canonical_ast::DirectCall {
            impl_hash: names["__quoted"].clone(), required_contract_hash: names["__scan_contract"].clone(),
        }, binary_operator_reference(&names)]))
    }

    pub fn binary_helper(
        &self, signature: &FunctionSignature,
    ) -> Result<(AstEnvelope, crate::canonical_ast::DirectCall, Option<crate::canonical_ast::DirectCall>)> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::BinaryOperator | Form::BinaryBody) {
            return Err(invalid("expected a closed compiler binary helper"));
        }
        self.check_signature(signature)?;
        let body = AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: form.body(&names),
        };
        body.validate()?;
        Ok((body, scanner_reference(&names), matches!(form, Form::BinaryBody)
            .then(|| binary_operator_reference(&names))))
    }

    pub fn shared_order(
        &self, signature: &FunctionSignature,
    ) -> Result<(AstEnvelope, Option<crate::canonical_ast::DirectCall>)> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::SharedOrder | Form::SharedWindowSearch) {
            return Err(invalid("expected the closed shared-byte comparator or window search"));
        }
        self.check_signature(signature)?;
        let body = AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: form.body(&names),
        };
        body.validate()?;
        Ok((body, matches!(form, Form::SharedWindowSearch).then(|| byte_order_reference(&names))))
    }

    pub fn from_prefix_rewrite(
        tokens: TokenStream, signature: &FunctionSignature, clone: PackageCall, append: PackageCall,
    ) -> Result<(Self, AstEnvelope)> {
        let mut text = Self::from_source_tokens(tokens)?;
        text.package_references = vec![clone, append];
        let envelope = text.byte_vector_projection()?;
        text.check_signature(signature)?;
        Ok((text, envelope))
    }

    pub fn from_bootstrap_emitter(
        tokens: TokenStream, signature: &FunctionSignature, clone: PackageCall, append: PackageCall,
    ) -> Result<(Self, AstEnvelope)> {
        let mut text = Self::from_source_tokens(tokens)?;
        text.package_references = vec![clone, append];
        if !text.is_framing_decimal() && !text.is_command_rewrite() && text.guard_rewrite()?.is_none() && text.source_rewrite()?.is_none() && text.authenticated_rewrite()?.is_none() && text.link_join()?.is_none() && text.link_validator()?.is_none() && text.row_projector_calls()?.is_none() && text.call_projector_calls()?.is_none() {
            text.emitter_calls(signature)?;
        } else {
            text.check_signature(signature)?;
        }
        let envelope = text.byte_vector_projection()?;
        Ok((text, envelope))
    }

    pub fn vector_concat_signature(signature: &FunctionSignature) -> bool {
        crate::function_signature_text(&signature.typed)
            .is_ok_and(|text| vector_concat::parameters(&text).is_some())
    }

    /// Check the parameter and result types of the local static byte choice.
    pub fn literal_choice_signature(signature: &FunctionSignature) -> bool {
        let typed = &signature.typed;
        typed["result"] == "ByteVec"
            && ["safety", "callable_kind", "type_parameters"].into_iter().all(|field| typed.get(field).is_none())
            && typed["parameters"].as_array().is_some_and(|parameters| {
                matches!(parameters.as_slice(), [parameter] if parameter["type"] == "Bool")
            })
    }

    /// Reconstruct a lexical choice and its one exact owned vector clone.
    pub fn from_literal_choice(
        tokens: TokenStream, signature: &FunctionSignature, clone: PackageCall,
    ) -> Result<(Self, AstEnvelope)> {
        let mut text = Self::from_source_tokens(tokens)?;
        text.check_signature(signature)?;
        if text.literal_choice()?.is_none() {
            return Err(invalid("expected a shared byte literal choice and one vector clone"));
        }
        text.package_references = vec![clone];
        let body = text.byte_vector_projection()?;
        Ok((text, body))
    }

    /// Read the true and false byte literals in branch order.
    pub fn literal_choice(&self) -> Result<Option<[Vec<u8>; 2]>> {
        if self.scalar_signature.is_some() {
            return Ok(None);
        }
        let (form, names) = self.parse()?;
        if !matches!(form, Form::LiteralChoice) {
            return Ok(None);
        }
        Ok(Some([
            source_rewrite::bytes(&names["__true_bytes"])?,
            source_rewrite::bytes(&names["__false_bytes"])?,
        ]))
    }

    pub fn from_vector_concat(
        source: &str, signature: &FunctionSignature, clone: PackageCall, append: PackageCall,
    ) -> Result<(Self, AstEnvelope)> {
        let syntax = compound::parse(source)?;
        let text = Self {
            version: TEXT_VERSION,
            text: compound::render(&syntax)?,
            record_field_type: None,
            record_constructor_type_hash: None,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![clone, append],
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: Vec::new(),
        };
        let (body, _) = text.vector_concat()?.ok_or_else(|| invalid("missing named vector concatenation"))?;
        Ok((text, body))
    }

    pub fn vector_concat(&self) -> Result<Option<(AstEnvelope, Vec<VectorConcatInput>)>> {
        let Some(signature) = &self.scalar_signature else { return Ok(None); };
        if self.package_references.is_empty() {
            return Ok(None);
        }
        let names = vector_concat::parameters(signature)
            .ok_or_else(|| invalid("invalid vector concatenation signature"))?;
        let [clone, append] = self.package_references.as_slice() else {
            return Err(invalid("vector concatenation requires exactly two ordered references"));
        };
        if self.version != TEXT_VERSION || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some() || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some() || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some() || !self.scalar_references.is_empty()
        {
            return Err(invalid("invalid vector concatenation metadata"));
        }
        let syntax = compound::parse(&self.text)?;
        compound::check_canonical(&syntax, &self.text)?;
        let inputs = vector_concat::parse(&syntax, &names)?;
        let body = AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: vector_concat::project(&inputs, clone, append)?,
        };
        body.validate()?;
        Ok(Some((body, inputs)))
    }

    pub fn has_bootstrap_emitter_shape(&self) -> bool {
        if self.scalar_signature.is_some() && !self.package_references.is_empty() {
            return self.vector_concat().is_ok_and(|body| body.is_some());
        }
        self.parse().is_ok_and(|(form, _)| matches!(form, Form::OffsetEmitter | Form::ReadEmitter | Form::RewriteValidator | Form::RewriteRenderer | Form::AuthenticatedRewrite | Form::LinkJoin | Form::LinkValidator | Form::RowProjector | Form::CallProjector | Form::GuardRewrite | Form::GuardDispatch | Form::FramingDecimal | Form::FramingJson | Form::CommandMulti | Form::CommandLeaf | Form::CommandFull | Form::CommandCombined | Form::CommandScopedProjector | Form::LiteralChoice))
    }

    pub fn from_bootstrap_dispatch(
        tokens: TokenStream, signature: &FunctionSignature, clone: PackageCall,
    ) -> Result<(Self, AstEnvelope)> {
        let mut text = Self::from_source_tokens(tokens)?;
        text.check_signature(signature)?;
        if text.guard_dispatch_calls()?.is_none() && text.command_dispatch_calls()?.is_none()
            && text.scoped_command_projector()?.is_none()
        {
            return Err(invalid("expected an exact checked bootstrap dispatcher"));
        }
        text.package_references = vec![clone];
        let body = text.byte_vector_projection()?;
        Ok((text, body))
    }

    pub fn is_command_rewrite(&self) -> bool {
        self.scalar_signature.is_none() && self.parse().is_ok_and(|(form, _)| matches!(form, Form::CommandMulti | Form::CommandLeaf))
    }

    /// Recognize named guarded scans, including the two original wire forms.
    pub fn is_framing_scan(&self) -> bool {
        if let Some(signature) = &self.scalar_signature {
            return match context::Context::parse(signature) {
                Ok(Some(context::Context::Scan { .. })) => true,
                Ok(Some(context::Context::Range(names))) if names.len() == 1 =>
                    compound::parse(&self.text).is_ok_and(|block| framing_scan::has_loop(&block)),
                _ => false,
            };
        }
        self.parse().is_ok_and(|(form, _)| matches!(form, Form::FramingHexScan | Form::FramingIdentifierScan))
    }

    pub fn framing_utf8_scan(&self) -> bool {
        self.scalar_signature.is_none() && self.parse().is_ok_and(|(form, _)| matches!(form, Form::FramingUtf8Scan))
    }

    pub fn from_framing_json(
        mut self, signature: &FunctionSignature, references: [PackageCall; 3],
    ) -> Result<(Self, AstEnvelope)> {
        self.check_signature(signature)?;
        if self.framing_json_call()?.is_none() {
            return Err(invalid("expected named framing JSON renderer"));
        }
        self.package_references = references.into();
        let body = self.byte_vector_projection()?;
        Ok((self, body))
    }

    pub fn framing_json_call(&self) -> Result<Option<crate::canonical_ast::DirectCall>> {
        if self.scalar_signature.is_some() { return Ok(None); }
        let (form, names) = self.parse()?;
        Ok(matches!(form, Form::FramingJson).then(|| crate::canonical_ast::DirectCall {
            impl_hash: names["__utf8_scan"].clone(),
            required_contract_hash: names["__scan_contract"].clone(),
        }))
    }

    pub fn is_framing_decimal(&self) -> bool {
        self.scalar_signature.is_none() && self.parse().is_ok_and(|(form, _)| matches!(form, Form::FramingDecimal))
    }

    pub fn guard_rewrite(&self) -> Result<Option<crate::canonical_ast::guard_projector::GuardRewrite>> {
        let (form, names) = self.parse()?;
        if matches!(form, Form::GuardRewrite) { guard_projector::rewrite(&names).map(Some) } else { Ok(None) }
    }

    pub fn guard_dispatch_calls(&self) -> Result<Option<[crate::canonical_ast::DirectCall; 2]>> {
        if self.scalar_signature.is_some() {
            return Ok(None);
        }
        let (form, names) = self.parse()?;
        Ok(matches!(form, Form::GuardDispatch).then(|| ["__root_field_reader", "__guard_rewrite_provider"].map(|name| {
            crate::canonical_ast::DirectCall {
                impl_hash: names[name].clone(), required_contract_hash: names["__scan_contract"].clone(),
            }
        })))
    }

    pub fn command_dispatch_calls(&self) -> Result<Option<Vec<crate::canonical_ast::DirectCall>>> {
        if self.scalar_signature.is_some() {
            return Ok(None);
        }
        let (form, names) = self.parse()?;
        let fields: &[_] = match form {
            Form::CommandFull => &["__root_field_reader", "__command_leaf_provider"],
            Form::CommandCombined => &["__command_dispatch_provider", "__root_field_reader", "__command_multi_provider"],
            _ => return Ok(None),
        };
        Ok(Some(fields.iter().map(|field| crate::canonical_ast::DirectCall {
            impl_hash: names[*field].clone(), required_contract_hash: names["__scan_contract"].clone(),
        }).collect()))
    }

    /// Recover the complete scoped source-projection input from the exact named form.
    pub fn scoped_command_projector(&self) -> Result<Option<crate::canonical_ast::scoped_command_projector::ScopedProjector>> {
        if self.scalar_signature.is_some() {
            return Ok(None);
        }
        let (form, names) = self.parse()?;
        if !matches!(form, Form::CommandScopedProjector) {
            return Ok(None);
        }
        scoped_command_projector::read(&names).map(Some)
    }

    /// Return publication-bound links retained by a command or current renderer guard.
    pub fn command_links(&self) -> Result<Option<Vec<u8>>> {
        if self.scalar_signature.is_some() || self.primitive_reference.is_some()
            || self.adapter_reference.is_some() || self.vector_clone_trap.is_some()
        {
            return Ok(None);
        }
        let (form, names) = self.parse()?;
        let marker = match form {
            Form::CommandFull => "__guard_links",
            Form::CommandMulti => "__multi_0",
            Form::RowProjector => {
                let links = source_rewrite::bytes(&names["__row_projector_renderer_links"])?;
                return Ok((links != crate::canonical_ast::row_projector::ARCHIVED_RENDERER_LINKS).then_some(links));
            }
            _ => return Ok(None),
        };
        source_rewrite::bytes(&names[marker]).map(Some)
    }

    pub fn authenticated_rewrite(&self) -> Result<Option<crate::canonical_ast::source_rewrite::AuthenticatedRewrite>> {
        let (form, names) = self.parse()?;
        if matches!(form, Form::AuthenticatedRewrite) {
            source_rewrite::authenticated(&names).map(Some)
        } else {
            Ok(None)
        }
    }

    pub fn source_rewrite(&self) -> Result<Option<SourceRewrite>> {
        let (form, names) = self.parse()?;
        match form {
            Form::RewriteValidator => source_rewrite::data(&names, false).map(Some),
            Form::RewriteRenderer => source_rewrite::data(&names, true).map(Some),
            _ => Ok(None),
        }
    }

    pub fn link_join(&self) -> Result<Option<(LinkJoin, [crate::canonical_ast::DirectCall; 2])>> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::LinkJoin) { return Ok(None); }
        Ok(Some((link_join::data(&names)?, [scanner_reference(&names), quoted_reference(&names)])))
    }

    pub fn link_validator(&self) -> Result<Option<(LinkValidator, [crate::canonical_ast::DirectCall; 2])>> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::LinkValidator) { return Ok(None); }
        Ok(Some((link_validator::data(&names)?, [scanner_reference(&names), quoted_reference(&names)])))
    }

    pub fn row_projector_calls(&self) -> Result<Option<[crate::canonical_ast::DirectCall; 8]>> {
        let (form, names) = self.parse()?;
        Ok(matches!(form, Form::RowProjector).then(|| projector_references(&names)))
    }

    /// Return the exact link bytes consumed by the row projector's mode-three guard.
    pub fn row_projector_renderer_links(&self) -> Result<Option<Vec<u8>>> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::RowProjector) {
            return Ok(None);
        }
        source_rewrite::bytes(&names["__row_projector_renderer_links"]).map(Some)
    }

    /// Return exact field-reader, helper and operand-writer references in source order.
    pub fn call_projector_calls(&self) -> Result<Option<[crate::canonical_ast::DirectCall; 3]>> {
        let (form, names) = self.parse()?;
        Ok(matches!(form, Form::CallProjector).then(|| call_projector_references(&names)))
    }

    pub(crate) fn bootstrap_emitter_signature(&self) -> Result<String> {
        if let Some(signature) = &self.scalar_signature {
            return Ok(signature.clone());
        }
        let (form, names) = self.parse()?;
        if matches!(form, Form::LiteralChoice) {
            return Ok(format!("({}: Bool) -> ByteVec", names["__condition"]));
        }
        Ok(match form {
            Form::LinkJoin | Form::LinkValidator | Form::AuthenticatedRewrite => LINK_JOIN_SIGNATURE,
            Form::RowProjector => ROW_PROJECTOR_SIGNATURE,
            Form::CallProjector => crate::canonical_ast::call_projector::SIGNATURE,
            Form::GuardRewrite => crate::canonical_ast::guard_projector::REWRITE_SIGNATURE,
            Form::FramingDecimal => crate::canonical_ast::framing_decimal::SIGNATURE,
            Form::FramingJson => crate::canonical_ast::framing_utf8::RENDER_SIGNATURE,
            Form::CommandMulti => crate::canonical_ast::command_rewrite::MULTI_SIGNATURE,
            Form::CommandLeaf => crate::canonical_ast::command_rewrite::LEAF_SIGNATURE,
            Form::CommandFull => crate::canonical_ast::guard_projector::DISPATCH_SIGNATURE,
            Form::CommandCombined | Form::CommandScopedProjector => crate::canonical_ast::command_dispatch::SIGNATURE,
            Form::GuardDispatch => crate::canonical_ast::guard_projector::DISPATCH_SIGNATURE,
            _ => OFFSET_EMITTER_SIGNATURE,
        }.into())
    }

    pub fn is_read_emitter(&self) -> bool {
        self.parse().is_ok_and(|(form, _)| matches!(form, Form::ReadEmitter))
    }

    pub fn emitter_calls(&self, signature: &FunctionSignature) -> Result<[crate::canonical_ast::DirectCall; 2]> {
        let (form, names) = self.parse()?;
        if !matches!(form, Form::OffsetEmitter | Form::ReadEmitter) {
            return Err(invalid("expected the exact named bootstrap byte emitter"));
        }
        self.check_signature(signature)?;
        Ok(emitter_calls(&names))
    }

    /// Project the published historical read emitter for exact-body comparison.
    /// Its token table consumes the literal `Usize` in compiler input.
    pub fn archived_read_emitter(
        tokens: TokenStream,
        clone: &PackageCall,
        append: &PackageCall,
    ) -> Result<([crate::canonical_ast::DirectCall; 2], AstEnvelope)> {
        let template = read_emitter::SOURCE.replace("b\"USize\"", "b\"Usize\"");
        let mut names = BTreeMap::new();
        if !match_tokens(template.parse().expect("fixed archived read emitter"), tokens, &mut names)
            || names.values().collect::<BTreeSet<_>>().len() != names.len()
            || clone.qualified_interface != "stdlib.to_vec"
            || append.qualified_interface != "stdlib.extend_from_slice"
        {
            return Err(invalid("expected the exact archived read emitter"));
        }
        let mut table = read_emitter::tokens().to_vec();
        let spelling = table.iter_mut().find(|token| token.as_slice() == b"USize")
            .expect("fixed read-emitter size token");
        *spelling = b"Usize".to_vec();
        let calls = emitter_calls(&names);
        let body = read_emitter::body(&calls[0], &calls[1], clone, append, &table)?;
        let envelope = AstEnvelope { encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body };
        envelope.validate()?;
        Ok((calls, envelope))
    }

    /// Project the archived link validator with its original grammar bytes.
    pub fn archived_link_validator(
        tokens: TokenStream,
        clone: &PackageCall,
        append: &PackageCall,
    ) -> Result<([crate::canonical_ast::DirectCall; 2], AstEnvelope)> {
        let template = link_validator::SOURCE.replace("b\"USize\"", "b\"Usize\"");
        let mut names = BTreeMap::new();
        if !match_tokens(template.parse().expect("fixed archived link validator"), tokens, &mut names)
            || names.values().collect::<BTreeSet<_>>().len() != names.len()
        {
            return Err(invalid("expected the exact archived link validator"));
        }
        let calls = [scanner_reference(&names), quoted_reference(&names)];
        let body = link_validator::data(&names)?.project(&calls[0], &calls[1], clone, append, b"Usize")?;
        let envelope = AstEnvelope { encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body };
        envelope.validate()?;
        Ok((calls, envelope))
    }

    fn byte_vector_projection(&self) -> Result<AstEnvelope> {
        let (form, names) = self.parse()?;
        if self.primitive_reference.is_some() || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
        {
            return Err(invalid("bootstrap vector requirements conflict with the function body metadata"));
        }
        if let Some(literals) = self.literal_choice()? {
            let [clone] = self.package_references.as_slice() else {
                return Err(invalid("literal choice requires exactly one vector reference"));
            };
            let envelope = AstEnvelope {
                encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
                body: literal_choice::project(clone, literals)?,
            };
            envelope.validate()?;
            return Ok(envelope);
        }
        if let Some(calls) = self.guard_dispatch_calls()? {
            let [clone] = self.package_references.as_slice() else {
                return Err(invalid("guard dispatcher requires exactly one vector reference"));
            };
            let envelope = AstEnvelope {
                encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
                body: crate::canonical_ast::guard_projector::dispatch(&calls, clone)?,
            };
            envelope.validate()?;
            return Ok(envelope);
        }
        if matches!(form, Form::CommandScopedProjector) {
            let [clone] = self.package_references.as_slice() else {
                return Err(invalid("scoped command dispatcher requires exactly one vector reference"));
            };
            let envelope = AstEnvelope {
                encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
                body: crate::canonical_ast::scoped_command_projector::project(&scoped_command_projector::read(&names)?, clone)?,
            };
            envelope.validate()?;
            return Ok(envelope);
        }
        if let Some(calls) = self.command_dispatch_calls()? {
            let [clone] = self.package_references.as_slice() else {
                return Err(invalid("command dispatcher requires exactly one vector reference"));
            };
            let links = names.get("__guard_links").map(|token| source_rewrite::bytes(token)).transpose()?;
            let envelope = AstEnvelope {
                encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
                body: crate::canonical_ast::command_dispatch::project(&calls, clone, links.as_deref())?,
            };
            envelope.validate()?;
            return Ok(envelope);
        }
        if let Some(scan) = self.framing_json_call()? {
            let envelope = AstEnvelope {
                encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
                body: crate::canonical_ast::framing_utf8::render(&scan, &self.package_references)?,
            };
            envelope.validate()?;
            return Ok(envelope);
        }
        let [clone, append] = self.package_references.as_slice() else {
            return Err(invalid("expected exactly two bootstrap vector requirements"));
        };
        if matches!(form, Form::FramingDecimal) {
            let envelope = AstEnvelope {
                encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
                body: crate::canonical_ast::framing_decimal::project(clone, append)?,
            };
            envelope.validate()?;
            return Ok(envelope);
        }
        if clone.qualified_interface != "stdlib.to_vec" || append.qualified_interface != "stdlib.extend_from_slice" {
            return Err(invalid("bootstrap body requires its exact vector operations in source order"));
        }
        let body = match form {
            Form::PrefixRewrite => crate::canonical_ast::prefix_rewrite::from_requirements(clone, append)
                .ok_or_else(|| invalid("invalid named prefix rewrite requirements"))?,
            Form::OffsetEmitter => {
                let [scanner, decimal] = emitter_calls(&names);
                offset_emitter::body(&scanner, &decimal, clone, append)?
            }
            Form::ReadEmitter => {
                let [scanner, decimal] = emitter_calls(&names);
                read_emitter::body(&scanner, &decimal, clone, append, read_emitter::tokens())?
            }
            Form::RewriteValidator | Form::RewriteRenderer => {
                source_rewrite::data(&names, matches!(form, Form::RewriteRenderer))?
                    .project(clone, append)?
            }
            Form::LinkJoin => link_join::data(&names)?
                .project(&scanner_reference(&names), &quoted_reference(&names), clone, append)?,
            Form::LinkValidator => link_validator::data(&names)?
                .project(&scanner_reference(&names), &quoted_reference(&names), clone, append, b"USize")?,
            Form::RowProjector => crate::canonical_ast::row_projector::project(
                &projector_references(&names), clone, append,
                &source_rewrite::bytes(&names["__row_projector_renderer_links"])?,
            )?,
            Form::CallProjector => crate::canonical_ast::call_projector::project(&call_projector_references(&names), clone, append)?,
            Form::GuardRewrite => guard_projector::rewrite(&names)?.project(clone, append)?,
            Form::CommandMulti | Form::CommandLeaf => command_rewrite::read(&names, matches!(form, Form::CommandMulti))?.project(clone, append)?,
            Form::AuthenticatedRewrite => source_rewrite::authenticated(&names)?.project(clone, append)?,
            _ => return Err(invalid("unexpected bootstrap vector requirements for named body")),
        };
        let envelope = AstEnvelope { encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body };
        envelope.validate()?;
        Ok(envelope)
    }

    pub fn from_vector_push(tokens: TokenStream, signature: &FunctionSignature) -> Result<Self> {
        let text = Self::from_source_tokens(tokens)?;
        if !matches!(text.parse()?.0, Form::VectorPush) {
            return Err(invalid("expected the generic vector reserve and move body"));
        }
        text.check_signature(signature)?;
        Ok(text)
    }

    pub fn from_vector_extend(tokens: TokenStream, signature: &FunctionSignature) -> Result<Self> {
        let text = Self::from_source_tokens(tokens)?;
        if !matches!(text.parse()?.0, Form::VectorExtend) {
            return Err(invalid("expected the generic vector reserve, clone and push body"));
        }
        text.check_signature(signature)?;
        Ok(text)
    }

    pub fn from_vector_clone(
        tokens: TokenStream, signature: &FunctionSignature, trap: PackageCall,
    ) -> Result<Self> {
        let mut text = Self::from_source_tokens(tokens)?;
        text.vector_clone_trap = Some(trap);
        text.vector_clone_body()?;
        text.check_signature(signature)?;
        Ok(text)
    }

    pub fn vector_clone_body(&self) -> Result<Value> {
        let trap = self.vector_clone_trap.clone().filter(|_| {
            self.primitive_reference.is_none() && self.adapter_reference.is_none()
        }).ok_or_else(|| invalid("missing exact vector clone trap requirement"))?;
        if !matches!(self.parse()?.0, Form::VectorClone) {
            return Err(invalid("expected the generic vector reserve, clone and owned return body"));
        }
        crate::canonical_ast::vector_clone_body(trap)
    }

    fn parse(&self) -> Result<(Form, BTreeMap<String, String>)> {
        if self.version != TEXT_VERSION || self.text.len() > crate::MAX_RECORD {
            return Err(invalid("unsupported named function text encoding or size"));
        }
        crate::record_checks::named_form(&self.text, || Self::parse_form(&self.text))
    }

    fn parse_form(text: &str) -> Result<(Form, BTreeMap<String, String>)> {
        let tokens: TokenStream = text
            .parse()
            .map_err(|_| invalid("invalid named function text"))?;
        let (form, names) = Self::parse_tokens(tokens)?;
        let limit = match form {
            Form::RewriteValidator | Form::RewriteRenderer | Form::AuthenticatedRewrite | Form::LinkJoin | Form::LinkValidator | Form::RowProjector | Form::CallProjector | Form::GuardRewrite | Form::GuardDispatch | Form::FramingDecimal | Form::FramingJson | Form::CommandMulti | Form::CommandLeaf | Form::CommandFull | Form::CommandCombined | Form::CommandScopedProjector => crate::MAX_RECORD,
            Form::CallOperands | Form::OffsetEmitter | Form::ReadEmitter => 8192,
            _ => 4096,
        };
        if text.len() > limit {
            return Err(invalid("unsupported named function text size"));
        }
        if matches!(form, Form::Search | Form::Update | Form::BorrowedUpdate | Form::FallibleCopy | Form::FalliblePair | Form::OwnedUpdate) {
            let syntax = compound::parse(text)?;
            compound::check_canonical(&syntax, text)?;
        } else if form.render(&names)? != text {
            return Err(invalid("noncanonical named function text"));
        }
        Ok((form, names))
    }

    fn parse_tokens(tokens: TokenStream) -> Result<(Form, BTreeMap<String, String>)> {
        let form = Form::LiteralChoice;
        let mut names = BTreeMap::new();
        // The arms may contain equal bytes and the local may shadow the Bool
        // parameter. The token matcher still checks each use of each name.
        if match_tokens(crate::record_checks::grammar(form.source()), tokens.clone(), &mut names) {
            return Ok((form, names));
        }
        let form = Form::BorrowedUpdate;
        let expanded = form.source().replace("+= __value", "= __bytes[__index] + __value");
        for template in [form.source(), expanded.as_str()] {
            let mut names = BTreeMap::new();
            if match_tokens(template.parse().expect("checked byte call syntax"), tokens.clone(), &mut names)
                && names.values().collect::<BTreeSet<_>>().len() == names.len()
            {
                return Ok((form, names));
            }
        }
        for form in [Form::FallibleCopy, Form::FalliblePair, Form::OwnedUpdate, Form::FrameLayout, Form::FrameCapacity, Form::FrameOffset, Form::Search, Form::Update, Form::SignedRead, Form::FieldEnd, Form::FramingHeader, Form::TokenScan, Form::TokenGuard, Form::StoredTokenGuard, Form::CallOperands, Form::TokenDecimal, Form::QuotedPin, Form::BinaryOperator, Form::BinaryBody, Form::SharedOrder, Form::SharedWindowSearch, Form::PrefixRewrite, Form::OffsetEmitter, Form::ReadEmitter, Form::RewriteValidator, Form::RewriteRenderer, Form::AuthenticatedRewrite, Form::LinkJoin, Form::LinkValidator, Form::RowProjector, Form::CallProjector, Form::GuardRewrite, Form::GuardDispatch, Form::FramingDecimal, Form::FramingUtf8Scan, Form::FramingHexScan, Form::FramingIdentifierScan, Form::FramingJson, Form::CommandMulti, Form::CommandLeaf, Form::CommandFull, Form::CommandCombined, Form::CommandScopedProjector, Form::BoundedLiteral, Form::VectorExtend, Form::VectorPush, Form::VectorClone] {
            let bounded = matches!(form, Form::CommandScopedProjector)
                .then(scoped_command_projector::bounded_source);
            for template in std::iter::once(form.source()).chain(bounded) {
                let mut names = BTreeMap::new();
                if match_tokens(
                    crate::record_checks::grammar(template),
                    tokens.clone(),
                    &mut names,
                ) && names.values().collect::<BTreeSet<_>>().len() == names.len()
                {
                    return Ok((form, names));
                }
            }
        }
        Err(invalid("unsupported named byte sequence body"))
    }

    pub fn from_syscall(tokens: TokenStream, contract: &str) -> Result<Self> {
        let expected = SYSCALL_TAIL.parse().expect("fixed syscall tail syntax");
        if !match_tokens(expected, tokens, &mut BTreeMap::new()) {
            return Err(invalid(
                "named syscall text changes the registered tail or operand order",
            ));
        }
        Self::registered_primitive_text(SYSCALL, SYSCALL_TAIL, contract)
    }

    /// Format the complete tail of an existing registered primitive wrapper.
    pub fn from_primitive(tokens: TokenStream, contract: &str) -> Result<Self> {
        let (primitive, tail, _) = PRIMITIVE_TAILS.into_iter().find(|(_, tail, _)| {
            let expected = tail.parse().expect("fixed primitive tail syntax");
            match_tokens(expected, tokens.clone(), &mut BTreeMap::new())
        }).ok_or_else(|| invalid("named primitive text changes the registered tail or operand order"))?;
        Self::registered_primitive_text(primitive, tail, contract)
    }

    /// Store only the canonical text and the reference derived from its registration.
    fn registered_primitive_text(primitive: &str, tail: &str, contract: &str) -> Result<Self> {
        let reference = crate::primitive::reference(primitive, contract)?;
        let text = Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text: tail.to_owned(),
            primitive_reference: Some(reference),
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
        };
        text.project(contract)?;
        Ok(text)
    }

    /// Reconstruct a primitive wrapper using its exact registration and canonical tail.
    fn primitive_body(&self, reference: &str, contract: &str) -> Result<Value> {
        if self.version != TEXT_VERSION || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some() || !self.package_references.is_empty()
            || self.scalar_signature.is_some() || !self.scalar_references.is_empty()
            || self.record_field_type.is_some() || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid named primitive text envelope"));
        }
        let primitive = crate::primitive::resolve(reference, contract)?;
        if !PRIMITIVE_TAILS.iter().any(|(name, tail, _)| *name == primitive && *tail == self.text) {
            return Err(invalid("named primitive text differs from the registered tail"));
        }
        crate::primitive::wrapper_body(primitive, contract)
    }

    pub fn from_foreign(declaration: &crate::unified_imports::ForeignDeclaration) -> Result<Self> {
        declaration.validate()?;
        use proc_macro2::Literal;
        let convention = Literal::string(&declaration.calling_convention);
        let library = Literal::string(&declaration.library);
        let symbol = Literal::string(&declaration.symbol);
        let policy = declaration.kind.as_str();
        Ok(Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text: format!("extern {convention} from {library} using {policy} symbol {symbol};"),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
        })
    }

    /// Read the existing declaration syntax during authoring. Only source
    /// accepts trivia. The stored reader below requires exact printer output.
    pub fn authored_foreign(source: &str) -> Result<Option<crate::unified_imports::ForeignDeclaration>> {
        use crate::unified_imports::{ForeignDeclaration, ImportType};
        // Skip obvious blocks without lexing them twice. For everything
        // else let the source lexer decide the first token, including
        // comments and Pattern_White_Space outside Rust's trim_start.
        if source.trim_start().starts_with('{') {
            return Ok(None);
        }
        if source.len() > crate::MAX_RECORD {
            return Err(invalid("foreign function text exceeds the record limit"));
        }
        let tokens: TokenStream = source.parse()
            .map_err(|_| invalid("invalid foreign function text"))?;
        let mut tokens = tokens.into_iter();
        if !matches!(tokens.next(), Some(TokenTree::Ident(name)) if name == "extern") {
            return Ok(None);
        }
        let items: Vec<_> = tokens.take(9).collect();
        let [convention, from, library, using, policy, symbol_key, symbol, end] = items.as_slice()
        else {
            return Err(invalid("invalid foreign function text fields"));
        };
        let keyword = |actual: &TokenTree, expected| matches!(actual, TokenTree::Ident(name) if name == expected);
        if !keyword(from, "from")
            || !keyword(using, "using")
            || !keyword(symbol_key, "symbol")
            || !matches!(end, TokenTree::Punct(p) if p.as_char() == ';')
        {
            return Err(invalid("invalid foreign function text syntax"));
        }
        let literal = |token: &TokenTree| -> Result<String> {
            let value = syn::parse2::<syn::LitStr>(TokenStream::from(token.clone()))
                .map_err(|_| invalid("invalid foreign function text literal"))?;
            if !value.suffix().is_empty() {
                return Err(invalid("unexpected foreign string suffix"));
            }
            Ok(value.value())
        };
        let declaration = ForeignDeclaration {
            library: literal(library)?,
            kind: ImportType::parse(&policy.to_string())?,
            symbol: literal(symbol)?,
            calling_convention: literal(convention)?,
        };
        declaration.validate()?;
        Ok(Some(declaration))
    }

    fn foreign(&self) -> Result<crate::unified_imports::ForeignDeclaration> {
        let declaration = Self::authored_foreign(&self.text)?
            .ok_or_else(|| invalid("expected foreign declaration"))?;
        if &Self::from_foreign(&declaration)? != self {
            return Err(invalid("noncanonical foreign function text"));
        }
        Ok(declaration)
    }

    pub fn from_syscall_adapter(
        tail: &SyscallTail,
        typed: &Value,
        reference: PackageCall,
    ) -> Result<Self> {
        tail.check_byte_transfer_signature(typed)?;
        Ok(Self {
            version: TEXT_VERSION,
            record_field_type: None,
            record_constructor_type_hash: None,
            text: tail.render_byte_transfer()?,
            primitive_reference: None,
            adapter_reference: Some(reference),
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: None,
            scalar_references: Vec::new(),
        })
    }

    fn syscall_adapter_tail(&self) -> Result<SyscallTail> {
        if self.version != TEXT_VERSION || self.primitive_reference.is_some()
            || self.text.len() > crate::MAX_RECORD
        {
            return Err(invalid("invalid named syscall adapter text metadata"));
        }
        let tail: SyscallTail = syn::parse_str(&self.text)
            .map_err(|error| invalid(format!("invalid syscall adapter tail: {error}")))?;
        if tail.render_byte_transfer()? != self.text {
            return Err(invalid("noncanonical syscall adapter text"));
        }
        Ok(tail)
    }

    pub fn syscall_adapter_body(&self) -> Result<Value> {
        let reference = self.adapter_reference.clone()
            .ok_or_else(|| invalid("missing exact syscall adapter reference"))?;
        self.syscall_adapter_tail()?.byte_transfer(reference)?.canonical_body()
    }

    pub fn decimal_write_signature(signature: &FunctionSignature) -> bool {
        crate::function_signature_text(&signature.typed)
            .is_ok_and(|text| decimal_write::parameters(&text).is_some())
    }

    pub fn from_decimal_write(
        source: &str, signature: &FunctionSignature, references: Vec<ScalarReference>,
    ) -> Result<(Self, AstEnvelope)> {
        let text = Self {
            version: TEXT_VERSION,
            text: compound::render(&compound::parse(source)?)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![],
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: references,
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        let body = text.decimal_write()?.ok_or_else(|| invalid("missing decimal writer references"))?;
        Ok((text, body))
    }

    fn decimal_write(&self) -> Result<Option<AstEnvelope>> {
        if !self.scalar_references.iter().any(|r| matches!(r, ScalarReference::RecordDirect { .. })) {
            return Ok(None);
        }
        let names = self.scalar_signature.as_deref().and_then(decimal_write::parameters)
            .ok_or_else(|| invalid("record references require the exact decimal writer prototype"))?;
        if self.version != TEXT_VERSION || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some() || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some() || !self.package_references.is_empty()
            || self.record_field_type.is_some() || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid decimal writer named metadata"));
        }
        let syntax = compound::parse(&self.text)?;
        compound::check_canonical(&syntax, &self.text)?;
        let envelope = AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: decimal_write::body(&syntax, &names, &self.scalar_references)?,
        };
        envelope.validate()?;
        Ok(Some(envelope))
    }

    /// A guarded window can also parse as a later byte-record program.
    /// The wire version predates that overlap. Reconstruct the original
    /// checked range only when its canonical encoding proves the stored
    /// identity. Never change the meaning of an existing byte record.
    pub(crate) fn project_bound(&self, contract: &str, body_hash: &str) -> Result<Value> {
        if self.scalar_signature.is_some() && self.package_references.is_empty()
            && self.scalar_references.is_empty() && self.is_guarded_range()
            && self.is_byte_program()
        {
            let signature = self.scalar_signature.as_deref().expect("checked range prototype");
            if let Some(context) = context::Context::parse(signature)? {
                let syntax = compound::parse(&self.text)?;
                if let Ok(body) = context.body(&syntax) {
                    let ast = serde_json::to_value(AstEnvelope {
                        encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body,
                    })?;
                    if crate::semantic_identity::body_hash(&ast)? == body_hash {
                        compound::check_canonical(&syntax, &self.text)?;
                        if self.version != TEXT_VERSION || self.primitive_reference.is_some()
                            || self.adapter_reference.is_some() || self.vector_clone_trap.is_some()
                            || self.record_field_type.is_some() || self.record_constructor_type_hash.is_some()
                        {
                            return Err(invalid("unexpected guarded range metadata"));
                        }
                        return Ok(ast);
                    }
                }
            }
        }
        self.project(contract)
    }

    pub(crate) fn project(&self, contract: &str) -> Result<Value> {
        if let Some(body) = scoped_read::replay(self)? {
            if contract != crate::canonical_ast::memory_read::PLAIN { return Err(invalid("unexpected scoped Result contract")); }
            return Ok(body);
        }
        // A declaration has no code references or alternate signature.
        // Reject stray metadata before dispatching on any of those fields.
        if self.text.starts_with("extern ") {
            return self.foreign()?.canonical_body();
        }
        if crate::canonical_ast::hosted::recognizes(self) {
            return crate::canonical_ast::hosted::replay(self);
        }
        if self.package_references.iter().any(|r| r.qualified_interface == crate::canonical_ast::errno_adapter::TASK) {
            let op = self.scalar_signature.as_deref().and_then(|sig| crate::canonical_ast::errno_adapter::Op::recognize(sig, &self.text))
                .ok_or_else(|| invalid("invalid errno prototype"))?;
            let (named, body) = op.project(&self.text, self.package_references.clone())?;
            if *self != named { return Err(invalid("invalid errno metadata")); }
            return Ok(body);
        }
        if let Some(profile) = self.scalar_signature.as_deref().and_then(crate::canonical_ast::borrowed_iterators::Profile::recognize) {
            if profile.named(&self.text)? != *self {
                return Err(invalid("changed sequence provider envelope"));
            }
            return Ok(profile.body());
        }
        if let Some(op) = self.scalar_signature.as_deref().and_then(crate::canonical_ast::byte_output::Operation::recognize) {
            if let Ok(named) = op.named(&self.text) {
                if *self != named {
                    return Err(invalid("changed bounded output envelope"));
                }
                return Ok(op.body());
            }
        }
        if let Some(body) = self.dispatch_body(contract)? {
            return Ok(body);
        }
        if self.checked_forward() { return self.checked_forward_body(contract); }
        if let Some(body) = nominal::replay(self)? { return Ok(body); }
        if let Some(body) = record_call::replay(self)? { return Ok(body); }
        if let Some(body) = observation_call::replay(self)? { return Ok(body); }
        if let Some(body) = vector_call::replay(self)? { return Ok(body); }
        if let Some(body) = zip_consumer::replay(self)? { return Ok(body); }
        if let Some(body) = owned_event::replay(self)? { return Ok(body); }
        if let Some(body) = iterator_chain::replay(self)? { return Ok(body); }
        if let Some(body) = sum_call::replay(self)? { return Ok(body); }
        if let Some(body) = parametric_sum::replay(self)? { return Ok(body); }
        if let Some(body) = parametric_move::replay(self)? { return Ok(body); }
        if let Some(body) = parent_record::replay(self)? { return Ok(body); }
        if let Some(body) = transaction::replay(self)? { return Ok(body); }
        if let Some(body) = managed_read::replay(self)? { return Ok(body); }
        if let Some(body) = managed::replay(self)? { return Ok(body); }
        if let Some(body) = record_mutation::replay(self)? { return Ok(body); }
        if let Some(body) = self.file_buffer_body(contract)? {
            return Ok(body);
        }
        if instruction::recognizes(&self.text) { return instruction::replay(self, contract); }
        if self.is_floating() { return self.floating_body(); }
        if self.is_byte_program() {
            if !crate::canonical_ast::byte_program::refusal::admitted(contract) {
                return Err(invalid("unsupported byte program contract"));
            }
            return self.byte_program_body();
        }
        if let Some(body) = self.foreign_tail_body()? { return Ok(body); }
        if let Some(body) = self.ordinary_run_frame_body(contract)? {
            return Ok(body);
        }
        if let Some(body) = self.ordinary_project_helper_body(contract)? {
            return Ok(body);
        }
        if let Some(body) = self.stdio_entry_body()? {
            return Ok(body);
        }
        if let Some(body) = self.ordinary_launcher_body(contract)? {
            return Ok(body);
        }
        if self.is_ordinary_scoped_syscall() {
            return Ok(serde_json::to_value(ordinary_syscall::wire_body(self)?)?);
        }
        if ordinary_validator::recognizes(self) {
            return Ok(serde_json::to_value(ordinary_validator::wire_body(self, contract)?)?);
        }
        if let Some(body) = self.bootstrap_stdio_forward_body()? {
            return Ok(body);
        }
        if let Some(body) = bounded_c_str::replay(self, contract)? { return Ok(body); }
        if let Some(body) = self.c_str_match()? { return Ok(serde_json::to_value(body)?); }
        if let Some(body) = self.layout_size_body()? {
            return Ok(serde_json::to_value(body)?);
        }
        if self.scalar_signature.as_deref() == Some(crate::canonical_ast::byte_join::SIGNATURE) {
            return crate::canonical_ast::byte_join::replay(self);
        }
        if let Some(body) = self.c_string_body()? {
            return Ok(body);
        }
        if let Some(body) = self.file_acquisition_body()? {
            return Ok(body);
        }
        if let Some(body) = crate::canonical_ast::memory_read::replay(self)? { return Ok(body); }
        if let Some(body) = self.file_transfer_body()? {
            return Ok(body);
        }
        if let Some(body) = self.file_write_all_body()? {
            return Ok(body);
        }
        if let Some(body) = self.file_close_body()? {
            return Ok(body);
        }
        if let Some(body) = self.file_open_body()? {
            return Ok(body);
        }
        if let Some(body) = self.file_seek_body()? {
            return Ok(body);
        }
        if let Some(body) = self.file_release_body()? {
            return Ok(body);
        }
        if let Some(prototype) = self.scalar_signature.as_deref().filter(|text| unit_store::is_signature(text) || simd::recognizes(text, &self.text)) {
            if self.version != TEXT_VERSION || self.primitive_reference.is_some()
                || self.adapter_reference.is_some() || self.vector_clone_trap.is_some()
                || !self.scalar_references.is_empty() || !self.package_references.is_empty()
                || self.record_field_type.is_some() || self.record_constructor_type_hash.is_some()
            {
                return Err(invalid("invalid named SIMD store envelope"));
            }
            return Ok(serde_json::to_value(AstEnvelope {
                encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
                body: if unit_store::is_signature(prototype) { unit_store::replay(prototype, &self.text)? } else { simd::replay(prototype, &self.text)? },
            })?);
        }
        if let Some(reference) = &self.primitive_reference {
            return self.primitive_body(reference, contract);
        }
        if let Some(body) = self.owned_text_body()? { return Ok(body); }
        if let Some(body) = self.decimal_text_body()? { return Ok(body); }
        if let Some(body) = self.decimal_write()? { return Ok(serde_json::to_value(body)?); }
        if let Some((body, _)) = self.reserved_renderer_bodies()? { return Ok(serde_json::to_value(body)?); }
        if let Some(body) = self.counted_renderer_body()? { return Ok(serde_json::to_value(body)?); }
        if let Some((body, _)) = self.vector_concat()? {
            return Ok(serde_json::to_value(body)?);
        }
        if let Some(record) = self.record_constructor_body()? {
            return Ok(serde_json::to_value(record)?);
        }
        if let Some(field) = self.record_projection_body()? {
            return Ok(serde_json::to_value(field)?);
        }
        if let Some(signature) = &self.scalar_signature {
            if self.version != TEXT_VERSION || self.primitive_reference.is_some()
                || self.adapter_reference.is_some() || self.vector_clone_trap.is_some()
                || !self.package_references.is_empty()
            {
                return Err(invalid("invalid ordinary scalar named-text envelope"));
            }
            if signature == sequence_empty::PROTOTYPE {
                return self.empty_sequence(contract);
            }
            if signature == checked_integer::SIGNATURE {
                return self.checked_integer(contract);
            }
            if let Some(context) = context::Context::parse(signature)? {
                let syntax = compound::parse(&self.text)?;
                compound::check_canonical(&syntax, &self.text)?;
                return Ok(serde_json::to_value(AstEnvelope {
                    encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
                    body: context.with_references(&syntax, &self.scalar_references)?,
                })?);
            }
            if let Some(body) = self.portable_total(signature, contract)? {
                return Ok(body);
            }
            if signature.starts_with("async (") { return computation::replay(signature, &self.text, &self.scalar_references); }
            return ordinary_scalar::replay(signature, &self.text, &self.scalar_references);
        }
        if !self.scalar_references.is_empty() {
            return Err(invalid("scalar references require an ordinary scalar signature"));
        }
        if !self.package_references.is_empty() {
            return Ok(serde_json::to_value(self.byte_vector_projection()?)?);
        }
        if self.vector_clone_trap.is_some() {
            return self.vector_clone_body();
        }
        if self.adapter_reference.is_some() {
            return self.syscall_adapter_body();
        }
        if let Some((envelope, _)) = self.frame_layout_body()? {
            return Ok(serde_json::to_value(envelope)?);
        }
        if let Some(envelope) = self.byte_copy_body()? {
            return Ok(serde_json::to_value(envelope)?);
        }
        if let Some(envelope) = self.result_option_body()? {
            return Ok(serde_json::to_value(envelope)?);
        }
        if let Some(envelope) = self.record_outcome_body()? {
            return Ok(serde_json::to_value(envelope)?);
        }
        if let Some(envelope) = self.launch_arguments_body()? {
            return Ok(serde_json::to_value(envelope)?);
        }
        if let Some(envelope) = self.byte_control_body()? {
            return Ok(serde_json::to_value(envelope)?);
        }
        let (form, names) = self.parse()?;
        if matches!(form, Form::VectorPush) {
            return Ok(crate::canonical_ast::vector_push_body());
        }
        if matches!(form, Form::VectorExtend) {
            return Ok(crate::canonical_ast::vector_extend_body());
        }
        if matches!(form, Form::VectorClone) {
            return Err(invalid("missing exact vector clone trap requirement"));
        }
        if matches!(form, Form::PrefixRewrite | Form::OffsetEmitter | Form::ReadEmitter | Form::RewriteValidator | Form::RewriteRenderer | Form::AuthenticatedRewrite | Form::LinkJoin | Form::LinkValidator | Form::RowProjector | Form::CallProjector | Form::GuardRewrite | Form::GuardDispatch | Form::FramingDecimal | Form::FramingJson | Form::CommandMulti | Form::CommandLeaf | Form::CommandFull | Form::CommandCombined | Form::CommandScopedProjector | Form::LiteralChoice) {
            return Err(invalid("missing named bootstrap vector requirements"));
        }
        Ok(serde_json::to_value(AstEnvelope {
            encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
            body: form.body(&names),
        })?)
    }

    pub(crate) fn check_signature(&self, signature: &FunctionSignature) -> Result<()> {
        if crate::canonical_ast::hosted::recognizes(self) {
            if self.scalar_signature.as_deref() != Some(&crate::function_signature_text(&signature.typed)?) {
                return Err(invalid("hosted prototype mismatch"));
            }
            return Ok(());
        }
        if bounded_c_str::recognizes(self) || self.c_str_match()?.is_some() || vector_call::replay(self)?.is_some() || scoped_read::replay(self)?.is_some() || zip_consumer::replay(self)?.is_some() || observation_call::replay(self)?.is_some() || owned_event::replay(self)?.is_some() || iterator_chain::replay(self)?.is_some() || sum_call::replay(self)?.is_some() || parametric_sum::replay(self)?.is_some() {
            if self.scalar_signature.as_deref() != Some(&crate::function_signature_text(&signature.typed)?) {
                return Err(invalid("generic sum named signature mismatch"));
            }
            return Ok(());
        }
        if nominal::replay(self)?.is_some() || parametric_move::replay(self)?.is_some() || transaction::replay(self)?.is_some() || managed_read::replay(self)?.is_some() || managed::replay(self)?.is_some() || record_mutation::replay(self)?.is_some() || parent_record::replay(self)?.is_some() || record_call::replay(self)?.is_some() {
            if self.scalar_signature.as_deref() != Some(&crate::function_signature_text(&signature.typed)?) {
                return Err(invalid("named record mutation signature mismatch"));
            }
            return Ok(());
        }
        if self.is_floating() {
            if self.scalar_signature.as_deref() != Some(&crate::function_signature_text(&signature.typed)?) {
                return Err(invalid("named floating signature mismatch"));
            }
            return Ok(());
        }
        if self.is_ordinary_scoped_syscall() {
            if self.scalar_signature.as_deref() != Some(crate::function_signature_text(&signature.typed)?.as_str()) {
                return Err(invalid("named ordinary syscall disagrees with its exact signature"));
            }
            return Ok(());
        }
        if self.primitive_reference.is_some() {
            let signature = crate::function_signature_text(&signature.typed)?;
            return if PRIMITIVE_TAILS.iter().any(|(_, tail, prototype)| {
                *tail == self.text && *prototype == signature
            }) {
                Ok(())
            } else {
                Err(invalid("named primitive text disagrees with its registered signature"))
            };
        }
        if self.record_constructor_type_hash.is_some() {
            if self.scalar_signature.as_deref() != Some(&crate::function_signature_text(&signature.typed)?) {
                return Err(invalid("named record constructor disagrees with its exact signature"));
            }
            self.record_constructor_body()?;
            return Ok(());
        }
        if let Some(reference) = &self.record_field_type {
            let syntax = self.record_projection_syntax()?;
            if syntax.stmts.len() > 2 {
                return record_suffix::Suffix::parse(&syntax)?.check(&signature.typed, reference);
            }
            let (base, _, _) = record_field::member(&syntax)?;
            if !record_field_parameter(&signature.typed).is_some_and(|(name, _, result)| {
                base == name && result == reference.result
            }) {
                return Err(invalid("named record field disagrees with its exact signature"));
            }
            return Ok(());
        }
        if let Some(expected) = &self.scalar_signature {
            let actual = if expected.starts_with("async (") || self.checked_forward() || self.is_byte_program() || ordinary_validator::recognizes(self)
                || crate::canonical_ast::dispatch::candidate(expected)
                || unit_store::is_signature(expected) || simd::recognizes(expected, &self.text)
                || crate::canonical_ast::byte_output::Operation::recognize(expected).is_some()
                || crate::canonical_ast::borrowed_iterators::Profile::recognize(expected).is_some()
                || expected == sequence_empty::PROTOTYPE
                || expected == checked_integer::SIGNATURE
                || !self.package_references.is_empty()
                || self.owned_text_body()?.is_some()
                || self.decimal_write()?.is_some()
                || crate::canonical_ast::memory_read::replay(self)?.is_some()
                || self.file_write_all_body()?.is_some()
                || context::Context::parse(expected)?.is_some()
            {
                crate::function_signature_text(&signature.typed)?
            } else {
                ordinary_scalar::signature_text(signature)?
            };
            if actual != *expected {
                return Err(invalid("named body disagrees with its exact signature"));
            }
            return Ok(());
        }
        if self.vector_clone_trap.is_some() {
            let (form, names) = self.parse()?;
            return if matches!(form, Form::VectorClone)
                && vector_clone_parameter(&signature.typed).is_some_and(|source| source == names["__source"])
            {
                Ok(())
            } else {
                Err(invalid("named vector clone disagrees with its generic signature"))
            };
        }
        if self.adapter_reference.is_some() {
            return self.syscall_adapter_tail()?.check_byte_transfer_signature(&signature.typed);
        }
        if self.text.starts_with("extern ") {
            self.foreign()?;
            return Ok(());
        }
        if let Some(syntax) = self.byte_copy_syntax()? {
            return byte_copy::ByteCopy::parse(&syntax)?.check(&signature.typed);
        }
        if let Some(parsed) = self.result_option()? {
            return parsed.check(&signature.typed);
        }
        if let Some(parsed) = self.record_outcome()? {
            return parsed.check_signature(signature);
        }
        if let Some(parsed) = self.launch_arguments()? {
            return parsed.check_signature(signature);
        }
        if let Some(parsed) = self.byte_control()? {
            return parsed.check_signature(signature);
        }
        let (form, names) = self.parse()?;
        if matches!(form, Form::VectorPush) {
            return if vector_push_parameters(&signature.typed).is_some_and(|(output, value)| {
                output == names["__output"] && value == names["__value"]
            }) {
                Ok(())
            } else {
                Err(invalid("named vector push disagrees with its generic signature"))
            };
        }
        if matches!(form, Form::VectorExtend) {
            return if vector_extend_parameters(&signature.typed).is_some_and(|(output, source)| {
                output == names["__output"] && source == names["__source"]
            }) {
                Ok(())
            } else {
                Err(invalid("named vector append disagrees with its generic signature"))
            };
        }
        let (parameters, result) = form.prototype();
        let typed = &signature.typed;
        let result = if matches!(form, Form::FallibleCopy | Form::FalliblePair) {
            serde_json::json!({"result":["ByteVec","U8"]})
        } else { Value::from(result) };
        if typed["result"] != result
            || typed.get("safety").is_some()
            || typed.get("callable_kind").is_some()
            || typed.get("type_parameters").is_some()
            || !typed["parameters"].as_array().is_some_and(|actual| {
                actual.len() == parameters.len()
                    && actual.iter().zip(parameters).all(|(param, (name, ty))| {
                        param["type"] == *ty && param["name"] == names[*name]
                    })
            })
        {
            return Err(invalid("named body disagrees with its exact signature"));
        }
        Ok(())
    }
}

/// A shared clone sequence yields an independent owned vector of its item type.
pub fn vector_clone_parameter(typed: &Value) -> Option<&str> {
    let [item] = typed["type_parameters"].as_array()?.as_slice() else { return None };
    let item = item.as_str()?;
    let [source] = typed["parameters"].as_array()?.as_slice() else { return None };
    (source["type"] == format!("CloneSequence<{item}>")
        && typed["result"] == format!("Vector<{item}>")
        && typed.get("callable_kind").is_none()
        && typed.get("safety").is_none())
        .then_some(source["name"].as_str()?)
}

/// The same type variable binds both provider operands. The result is Unit
/// and the exclusive vector owner remains with the caller.
pub fn vector_push_parameters(typed: &Value) -> Option<(&str, &str)> {
    vector_value_parameters(typed, |item, value| value == item)
}

pub fn vector_extend_parameters(typed: &Value) -> Option<(&str, &str)> {
    vector_value_parameters(typed, |item, value| value == format!("CloneSequence<{item}>"))
}

fn vector_value_parameters(typed: &Value, accepts: impl FnOnce(&str, &str) -> bool) -> Option<(&str, &str)> {
    let [item] = typed["type_parameters"].as_array()?.as_slice() else { return None };
    let item = item.as_str()?;
    let [output, source] = typed["parameters"].as_array()?.as_slice() else { return None };
    let output_name = output["name"].as_str()?;
    let source_name = source["name"].as_str()?;
    (output["type"] == format!("MutVector<{item}>")
        && accepts(item, source["type"].as_str()?)
        && typed["result"] == "Unit"
        && typed.get("callable_kind").is_none()
        && typed.get("safety").is_none()
        && output_name != source_name)
        .then_some((output_name, source_name))
}

/// A length-prefixed field in the compiler's input frame. The first
/// short-circuit guard permits the four indexed reads. In the success
/// path the second guard proves the complete field end is within the input.
pub fn field_end_body() -> ScalarBody {
    use Expression as E;
    use Statement as S;
    let size = BodyType::Scalar(ScalarType::Usize);
    let bind = |id| Box::new(E::Binding { id });
    let int = |value: u8| Box::new(E::Integer { ty: ScalarType::Usize, value: value.to_string() });
    let math = |operator, left, right| Box::new(E::CheckedArithmetic { operator, left, right });
    let add = |left, right| math(CheckedArithmetic::Add, left, right);
    let sub = |left, right| math(CheckedArithmetic::Subtract, left, right);
    let cmp = |operator, left, right| Box::new(E::Compare { operator, left, right });
    let byte = |index: u8| {
        let read = E::Index { base: bind(0), index: if index == 0 { bind(1) } else { add(bind(1), int(index)) } };
        let widened = Box::new(E::IntegerConversion {
            source: ScalarType::U8, target: ScalarType::Usize, mode: ConversionMode::Proof, operand: Box::new(read),
        });
        if index == 0 { widened } else {
            Box::new(E::WordShift { left_shift: true, operand: widened, count: u32::from(index) * 8 })
        }
    };
    let sentinel = || S::Return { value: *add(bind(2), int(1)) };
    ScalarBody {
        callable_form: ScalarCallableForm::Ordinary,
        callable_kind: ScalarCallableKind::Synchronous,
        parameters: vec![
            BodyType::Sequence { role: BorrowRole::Shared, element: Box::new(BodyType::Scalar(ScalarType::U8)) },
            size.clone(),
        ],
        result: size.clone(),
        statements: vec![
            S::Let { id: 2, ty: size.clone(), initializer: E::SliceLen { operand: bind(0) } },
            S::If {
                condition: E::LogicalOr {
                    left: cmp(Comparison::Greater, bind(1), bind(2)),
                    right: cmp(Comparison::Less, sub(bind(2), bind(1)), int(4)),
                },
                then_branch: vec![sentinel()], else_branch: vec![],
            },
            S::Let { id: 3, ty: size, initializer: *add(add(add(byte(0), byte(1)), byte(2)), byte(3)) },
            S::If {
                condition: *cmp(Comparison::Greater, bind(3), sub(sub(bind(2), bind(1)), int(4))),
                then_branch: vec![sentinel()], else_branch: vec![],
            },
            S::Return { value: *add(add(bind(1), int(4)), bind(3)) },
        ],
    }
}

/// The length check dominates both fixed-width little-endian loads.
pub fn framing_header_body() -> ScalarBody {
    use crate::canonical_ast::WordType;
    use Expression as E;
    use Statement as S;
    let word = BodyType::Scalar(ScalarType::U64);
    let bind = |id| Box::new(E::Binding { id });
    let int = |value: u64, ty| Box::new(E::Integer { ty, value: value.to_string() });
    let number = |value| int(value, ScalarType::U64);
    let cmp = |operator, left, right| E::Compare { operator, left, right };
    let or = |left, right| E::LogicalOr { left: Box::new(left), right: Box::new(right) };
    let bits = |left, right| E::BitwiseOr { left, right };
    let shift = |operand, count| E::WordShift { left_shift: true, operand, count };
    let read = |offset: u64| {
        let byte = |lane| E::WordCast {
            source: WordType::U8, target: WordType::U64,
            operand: Box::new(E::Index {
                base: bind(0), index: int(offset + lane, ScalarType::Usize),
            }),
        };
        (1..4).fold(byte(0), |value, lane| {
            bits(Box::new(value), Box::new(shift(Box::new(byte(lane)), (lane * 8) as u32)))
        })
    };
    let reject = |condition| S::If {
        condition, then_branch: vec![S::Return { value: *number(0) }], else_branch: vec![],
    };
    let invalid = [
        cmp(Comparison::Greater, bind(1), number(1052704)),
        cmp(Comparison::Equal, bind(2), number(0)),
        cmp(Comparison::Greater, bind(2), number(1048576)),
    ].into_iter().fold(cmp(Comparison::Equal, bind(1), number(0)), or);
    ScalarBody {
        callable_form: ScalarCallableForm::Ordinary,
        callable_kind: ScalarCallableKind::Synchronous,
        parameters: vec![BodyType::Sequence {
            role: BorrowRole::Shared, element: Box::new(BodyType::Scalar(ScalarType::U8)),
        }],
        result: word.clone(),
        statements: vec![
            reject(cmp(Comparison::NotEqual, Box::new(E::SliceLen { operand: bind(0) }),
                int(40, ScalarType::Usize))),
            S::Let { id: 1, ty: word.clone(), initializer: read(0) },
            S::Let { id: 2, ty: word, initializer: read(4) },
            reject(invalid),
            S::Return { value: bits(Box::new(shift(bind(2), 32)), bind(1)) },
        ],
    }
}

pub fn token_scan_body() -> ScalarBody {
    use crate::canonical_ast::{ByteRange, MatchArm, Pattern, TEMPORARY_ID_BASE};
    use Comparison::{Equal, Greater, Less, NotEqual};
    use Expression as E;
    use Statement as S;

    let size = BodyType::Scalar(ScalarType::Usize);
    let boolean = BodyType::Scalar(ScalarType::Bool);
    let slice = BodyType::Sequence {
        role: BorrowRole::Shared, element: Box::new(BodyType::Scalar(ScalarType::U8)),
    };
    let bind = |id| Box::new(E::Binding { id });
    let int = |value: u8, ty| Box::new(E::Integer { ty, value: value.to_string() });
    let word = |value| int(value, ScalarType::Usize);
    let math = |operator, left, right| Box::new(E::CheckedArithmetic { operator, left, right });
    let add = |left, right| math(CheckedArithmetic::Add, left, right);
    let sub = |left, right| math(CheckedArithmetic::Subtract, left, right);
    let cmp = |operator, left, right| Box::new(E::Compare { operator, left, right });
    let len = |id| E::SliceLen { operand: bind(id) };
    let index = |id, index| Box::new(E::Index { base: bind(id), index });
    let or = |left, right| Box::new(E::LogicalOr { left, right });
    let and = |left, right| E::LogicalAnd { left, right };
    let guard = |condition, then_branch| S::If { condition, then_branch, else_branch: Vec::new() };
    let reject = || S::Return { value: *add(bind(3), word(1)) };
    let range = |start, end| ByteRange { start, end };
    let word_ranges = vec![range(b'a', b'z'), range(b'A', b'Z'), range(b'0', b'9'), range(b'_', b'_')];
    let mut source_ranges = word_ranges.clone();
    source_ranges.push(range(128, 255));
    let arm = |pattern, statements| MatchArm { pattern, statements };
    let join = |value| S::TempLet { id: TEMPORARY_ID_BASE, ty: boolean.clone(), initializer: E::Bool { value } };
    let at_end = || add(bind(4), bind(5));
    let tail = Box::new(E::RangeSlice { base: bind(0), start: bind(4), end: Some(at_end()) });
    let space = |byte| cmp(Equal, index(0, bind(4)), int(byte, ScalarType::U8));
    let spaces = or(or(or(space(b' '), space(b'\t')), space(b'\r')), space(b'\n'));

    ScalarBody {
        callable_form: ScalarCallableForm::Ordinary,
        callable_kind: ScalarCallableKind::Synchronous,
        parameters: vec![slice.clone(), size.clone(), slice],
        result: size.clone(),
        statements: vec![
            S::Let { id: 3, ty: size.clone(), initializer: len(0) },
            S::Let { id: 4, ty: size.clone(), initializer: *bind(1) },
            S::While {
                condition: and(cmp(Less, bind(4), bind(3)), spaces),
                body: vec![S::Assign { place: Place::Local { id: 4 }, value: *add(bind(4), word(1)) }],
                measure: LoopMeasure { counter: 4, bound: *bind(3), direction: LoopDirection::IncrementToBound },
            },
            S::Let { id: 5, ty: size.clone(), initializer: len(2) },
            guard(
                *or(or(cmp(Greater, bind(4), bind(3)), cmp(Greater, bind(5), sub(bind(3), bind(4)))),
                    cmp(NotEqual, tail, bind(2))),
                vec![reject()],
            ),
            S::Let { id: 6, ty: size, initializer: *at_end() },
            guard(and(cmp(Greater, bind(5), word(0)), cmp(Less, bind(6), bind(3))), vec![
                S::Match {
                    scrutinee: *index(2, sub(bind(5), word(1))),
                    arms: vec![arm(Pattern::ByteRanges { ranges: word_ranges }, vec![join(true)]),
                               arm(Pattern::Wildcard, vec![join(false)])],
                    temporary: None,
                },
                S::Let { id: 7, ty: boolean, initializer: *bind(TEMPORARY_ID_BASE) },
                guard(*bind(7), vec![S::Match {
                    scrutinee: *index(0, bind(6)),
                    arms: vec![arm(Pattern::ByteRanges { ranges: source_ranges }, vec![reject()]),
                               arm(Pattern::Wildcard, Vec::new())],
                    temporary: None,
                }]),
            ]),
            S::Return { value: *bind(6) },
        ],
    }
}

fn bounded_literal_body(bytes: Vec<u8>) -> ScalarBody {
    use Expression as E;
    let binding = |id| Box::new(E::Binding { id });
    let length = Box::new(E::SliceLen { operand: binding(0) });
    let compare = |operator, left, right| Box::new(E::Compare { operator, left, right });
    let bounds = E::LogicalOr {
        left: compare(Comparison::Greater, binding(1), binding(2)),
        right: compare(Comparison::Greater, binding(2), length),
    };
    let window = Box::new(E::RangeSlice { base: binding(0), start: binding(1), end: Some(binding(2)) });
    let literal = Box::new(E::ByteString { length: bytes.len() as u64, bytes });
    ScalarBody {
        callable_form: ScalarCallableForm::Ordinary,
        callable_kind: ScalarCallableKind::Synchronous,
        parameters: vec![
            BodyType::Sequence { role: BorrowRole::Shared, element: Box::new(BodyType::Scalar(ScalarType::U8)) },
            BodyType::Scalar(ScalarType::Usize), BodyType::Scalar(ScalarType::Usize),
        ],
        result: BodyType::Scalar(ScalarType::Bool),
        statements: vec![
            Statement::If {
                condition: E::LogicalOr {
                    left: Box::new(bounds),
                    right: compare(Comparison::NotEqual, window, literal),
                },
                then_branch: vec![Statement::Return { value: E::Bool { value: false } }],
                else_branch: vec![],
            },
            Statement::Return { value: E::Bool { value: true } },
        ],
    }
}

pub fn byte_search_body() -> ScalarBody {
    use ScalarType::{Usize, U8};
    let word = BodyType::Scalar(Usize);
    let bind = |id| Box::new(Expression::Binding { id });
    let integer = |value: &str| Expression::Integer {
        ty: Usize,
        value: value.into(),
    };
    let statements = vec![
        Statement::Let {
            id: 2,
            ty: word.clone(),
            initializer: integer("0"),
        },
        Statement::Let {
            id: 3,
            ty: word.clone(),
            initializer: Expression::SliceLen { operand: bind(0) },
        },
        Statement::While {
            condition: Expression::Compare {
                operator: Comparison::Less,
                left: bind(2),
                right: bind(3),
            },
            measure: LoopMeasure {
                counter: 2,
                bound: *bind(3),
                direction: LoopDirection::IncrementToBound,
            },
            body: vec![
                Statement::If {
                    condition: Expression::Compare {
                        operator: Comparison::Equal,
                        left: Box::new(Expression::Index {
                            base: bind(0),
                            index: bind(2),
                        }),
                        right: bind(1),
                    },
                    then_branch: vec![Statement::Return {
                        value: Expression::SomeInteger {
                            payload: Usize,
                            operand: bind(2),
                        },
                    }],
                    else_branch: vec![],
                },
                Statement::Assign {
                    place: Place::Local { id: 2 },
                    value: Expression::CheckedArithmetic {
                        operator: CheckedArithmetic::Add,
                        left: bind(2),
                        right: Box::new(integer("1")),
                    },
                },
            ],
        },
        Statement::Return {
            value: Expression::OptionNone { payload: Usize },
        },
    ];
    ScalarBody {
        callable_kind: ScalarCallableKind::Synchronous,
        callable_form: ScalarCallableForm::Ordinary,
        parameters: vec![
            BodyType::Sequence {
                element: Box::new(BodyType::Scalar(U8)),
                role: BorrowRole::Shared,
            },
            BodyType::Scalar(U8),
        ],
        result: BodyType::Option(Box::new(word)),
        statements,
    }
}

/// One move, one complete synchronous loan, one consuming return.
/// The exclusive role is carried by the call, never by a saved view.
fn owned_update_body(reference: crate::canonical_ast::DirectCall) -> ScalarBody {
    use crate::canonical_ast::{DirectCallSignature, OwnerBorrow, OwnerKind};
    let mut body = byte_update_body();
    let signature = DirectCallSignature::borrowed(body.parameters.clone(), body.result.clone())
        .expect("exclusive byte signature");
    let owner = BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned,
    };
    body.parameters[0] = owner.clone();
    body.result = owner.clone();
    let bind = |id| Expression::Binding { id };
    body.statements = vec![
        Statement::Let { id: 3, ty: owner, initializer: bind(0) },
        Statement::Let {
            id: 4, ty: BodyType::Scalar(ScalarType::Usize),
            initializer: Expression::DirectCall {
                reference, signature, arguments: vec![bind(3), bind(1), bind(2)],
            },
        },
        Statement::Return { value: bind(3) },
    ];
    body
}

pub fn owned_update_reference(body: &ScalarBody) -> Option<&crate::canonical_ast::DirectCall> {
    let Statement::Let { initializer: Expression::DirectCall { reference, .. }, .. } =
        body.statements.get(1)? else { return None; };
    (body == &owned_update_body(reference.clone())).then_some(reference)
}

pub fn borrowed_update_body(reference: crate::canonical_ast::DirectCall) -> ScalarBody {
    use ScalarType::{Usize, U8};
    let mut body = byte_update_body();
    let signature = crate::canonical_ast::DirectCallSignature::borrowed(
        body.parameters.clone(), body.result.clone(),
    ).expect("exclusive append signature");
    let bind = |id| Box::new(Expression::Binding { id });
    body.statements = vec![
        Statement::Let {
            id: 3, ty: BodyType::Scalar(Usize),
            initializer: Expression::DirectCall {
                signature, reference,
                arguments: vec![*bind(0), *bind(1), Expression::Integer { ty: U8, value: "0".into() }],
            },
        },
        Statement::If {
            condition: Expression::Compare {
                operator: Comparison::NotEqual, left: bind(3), right: bind(1),
            },
            then_branch: vec![Statement::Assign {
                place: Place::Element { base: bind(0), index: bind(1) },
                value: Expression::CheckedArithmetic {
                    operator: CheckedArithmetic::Add,
                    left: Box::new(Expression::Index { base: bind(0), index: bind(1) }),
                    right: bind(2),
                },
            }],
            else_branch: vec![],
        },
        Statement::Return { value: *bind(3) },
    ];
    body
}

pub fn byte_update_body() -> ScalarBody {
    use ScalarType::{Usize, U8};
    let word = BodyType::Scalar(Usize);
    let bind = |id| Box::new(Expression::Binding { id });
    let statements = vec![
        Statement::Let {
            id: 3,
            ty: word.clone(),
            initializer: Expression::SliceLen { operand: bind(0) },
        },
        Statement::If {
            condition: Expression::Compare {
                operator: Comparison::Less,
                left: bind(1),
                right: bind(3),
            },
            then_branch: vec![
                Statement::Assign {
                    place: Place::Element {
                        base: bind(0),
                        index: bind(1),
                    },
                    value: *bind(2),
                },
                Statement::Return {
                    value: Expression::CheckedArithmetic {
                        operator: CheckedArithmetic::Add,
                        left: bind(1),
                        right: Box::new(Expression::Integer {
                            ty: Usize,
                            value: "1".into(),
                        }),
                    },
                },
            ],
            else_branch: vec![Statement::Return { value: *bind(1) }],
        },
    ];
    ScalarBody {
        callable_kind: ScalarCallableKind::Synchronous,
        callable_form: ScalarCallableForm::Ordinary,
        parameters: vec![
            BodyType::Sequence {
                element: Box::new(BodyType::Scalar(U8)),
                role: BorrowRole::Exclusive,
            },
            word.clone(),
            BodyType::Scalar(U8),
        ],
        result: word,
        statements,
    }
}

fn frame_scalar_body(offset: bool) -> ScalarBody {
    use crate::canonical_ast::CheckedArithmetic;
    use ScalarType::I32;
    let parameter = |id| Box::new(Expression::Binding { id });
    let integer = |value: &str| Expression::Integer { ty: I32, value: value.into() };
    let constant = |value| Box::new(integer(value));
    let guard = |left, right, failure| Statement::If {
        condition: Expression::Compare { operator: Comparison::Less, left, right },
        then_branch: vec![Statement::Return { value: integer(failure) }],
        else_branch: Vec::new(),
    };
    let (parameters, statements) = if offset {
        let stride = Expression::CheckedArithmetic {
            operator: CheckedArithmetic::Multiply, left: parameter(0), right: constant("5"),
        };
        (vec![BodyType::Scalar(I32)], vec![
            guard(parameter(0), constant("0"), "-1"),
            guard(constant("255"), parameter(0), "-1"),
            Statement::Return { value: Expression::CheckedArithmetic {
                operator: CheckedArithmetic::Add, left: constant("4"), right: Box::new(stride),
            } },
        ])
    } else {
        (vec![BodyType::Scalar(I32); 2], vec![
            guard(parameter(1), parameter(0), "0"),
            Statement::Return { value: integer("1") },
        ])
    };
    ScalarBody {
        callable_kind: ScalarCallableKind::Synchronous,
        callable_form: ScalarCallableForm::Ordinary,
        parameters,
        result: BodyType::Scalar(I32),
        statements,
    }
}

pub fn signed_read_body() -> ScalarBody {
    let binding = |id| Box::new(Expression::Binding { id });
    use ScalarType::{Usize, I32, U8};
    let convert = |source, target, operand| Expression::IntegerConversion {
        source,
        target,
        mode: ConversionMode::Proof,
        operand,
    };
    let integer = |value: &str| Expression::Integer {
        ty: I32,
        value: value.into(),
    };
    let guard = |operator, left, right| Statement::If {
        condition: Expression::Compare {
            operator,
            left,
            right,
        },
        then_branch: vec![Statement::Return {
            value: integer("-1"),
        }],
        else_branch: Vec::new(),
    };
    let statements = vec![
        guard(Comparison::Less, binding(1), Box::new(integer("0"))),
        Statement::Let {
            id: 2,
            ty: BodyType::Scalar(Usize),
            initializer: convert(I32, Usize, binding(1)),
        },
        guard(
            Comparison::GreaterOrEqual,
            binding(2),
            Box::new(Expression::SliceLen {
                operand: binding(0),
            }),
        ),
        Statement::Return {
            value: convert(
                U8,
                I32,
                Box::new(Expression::Index {
                    base: binding(0),
                    index: binding(2),
                }),
            ),
        },
    ];
    ScalarBody {
        callable_kind: ScalarCallableKind::Synchronous,
        callable_form: ScalarCallableForm::Ordinary,
        parameters: vec![
            BodyType::Sequence {
                element: Box::new(BodyType::Scalar(U8)),
                role: BorrowRole::Shared,
            },
            BodyType::Scalar(I32),
        ],
        result: BodyType::Scalar(I32),
        statements,
    }
}

#[cfg(test)]
mod grammar_tests {
    use super::*;

    #[test]
    fn shared_grammar_keeps_captures_and_rejections_local() {
        let parse = |source: &str| NamedFunctionText::parse_tokens(source.parse().unwrap());
        let first = "{ if capacity < length { return 0_i32; } return 1_i32; }";
        let second = "{ if available < needed { return 0_i32; } return 1_i32; }";
        let changed = "{ if capacity <= length { return 0_i32; } return 1_i32; }";
        for _ in 0..2 {
            let mut counts = BTreeMap::new();
            crate::with_record_checks(true, || {
                let (form, names) = parse(first).unwrap();
                assert!(matches!(form, Form::FrameCapacity));
                assert_eq!(names["__capacity"], "capacity");
                let (_, other) = parse(second).unwrap();
                assert_eq!(other["__capacity"], "available");
                assert_eq!(other["__length"], "needed");
                assert!(parse(changed).is_err());
                assert_eq!(parse(first).unwrap().1, names);
            }, |name, count, _| { counts.insert(name.to_owned(), count); });
            assert!(counts["parse grammar"] > 0);
            assert!(counts["lookup grammar"] > counts["parse grammar"]);
        }
    }
}
