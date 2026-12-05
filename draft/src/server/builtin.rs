//! Compiler declarations and lowering for LLMLang builtin operations.

use super::{invalid, native, validation, Package, Result, Value};
use proc_macro2::{TokenStream, TokenTree};
use quote::{format_ident, quote};
use std::collections::BTreeSet;
use syn::{parse_quote, punctuated::Punctuated, Expr, Token, Type};

pub(super) const PACKAGE: &str = "builtin";
pub(super) const PREFIX: &str = "builtin__";
pub(super) const FAIL: &str = "builtin__fail";
pub(super) const SYSCALL: &str = "builtin__syscall";

pub(super) fn referenced_builtin(source: &str) -> Result<Option<String>> {
    find_builtin(source, |name| name.starts_with(PREFIX))
}

pub(super) fn uses_source_primitive(source: &str) -> bool {
    primitive_references(source).is_ok_and(|names| {
        names.iter().any(|name| {
            name.starts_with(atomic::PREFIX)
                || host_thread::raw_name(name)
                || name.starts_with(errno::PREFIX)
                || name
                    .strip_prefix(PREFIX)
                    .and_then(source_operation)
                    .is_some()
        })
    })
}

pub(super) fn primitive_references(source: &str) -> Result<BTreeSet<String>> {
    fn collect(tokens: TokenStream, names: &mut BTreeSet<String>) {
        for token in tokens {
            match token {
                TokenTree::Ident(identifier) => {
                    let spelling = identifier.to_string();
                    let name = spelling.strip_prefix("r#").unwrap_or(&spelling);
                    if name.starts_with(PREFIX) {
                        names.insert(name.to_owned());
                    }
                }
                TokenTree::Group(group) => collect(group.stream(), names),
                _ => {}
            }
        }
    }
    let mut names = BTreeSet::new();
    collect(source.parse().map_err(validation)?, &mut names);
    Ok(names)
}

pub(super) fn find_builtin(source: &str, matches: impl Fn(&str) -> bool) -> Result<Option<String>> {
    Ok(primitive_references(source)?
        .into_iter()
        .find(|name| matches(name)))
}

#[derive(Clone, Copy, Debug)]
enum Receiver {
    Value,
    Shared,
    Mutable,
    Slice,
    MutableSlice,
}

#[derive(Clone, Debug)]
pub(super) struct SourceOperation {
    target: String,
    receiver: Receiver,
    pub(super) arity: usize,
    pub(super) needs_std: bool,
    pub(super) needs_io: bool,
    pub floating: bool,
}

fn io_source_operation(name: &str) -> Option<SourceOperation> {
    let (operation, arity) = match name {
        "file_open" => ("open", 2),
        "file_read" => ("read", 2),
        "file_write" => ("write", 2),
        "file_seek" => ("seek", 2),
        "file_close" => ("close", 1),
        _ => return None,
    };
    Some(SourceOperation {
        target: format!("llmlang_io::{operation}"),
        receiver: Receiver::Value,
        arity,
        needs_std: true,
        needs_io: true,
        floating: false,
    })
}

pub(super) fn source_operation(name: &str) -> Option<SourceOperation> {
    use Receiver::{Mutable, MutableSlice, Shared, Slice, Value};
    if let Some(operation) = io_source_operation(name) {
        return Some(operation);
    }
    let (target, receiver, arity, needs_std) = match name {
        "len" => ("<[_]>::len", Slice, 0, false),
        "is_empty" => ("<[_]>::is_empty", Slice, 0, false),
        "iter" => ("<[_]>::iter", Slice, 0, false),
        "iter_mut" => ("<[_]>::iter_mut", MutableSlice, 0, false),
        "to_vec" => ("<[_]>::to_vec", Slice, 0, true),
        "split" => ("<[u8]>::split", Slice, 1, false),
        "zip" => ("core::iter::Iterator::zip", Value, 1, false),
        "filter" => ("core::iter::Iterator::filter", Value, 1, false),
        "position" => ("core::iter::Iterator::position", Mutable, 1, false),
        "next" => ("core::iter::Iterator::next", Mutable, 0, false),
        "join" => ("llmlang_join_args", Shared, 1, true),
        "extend_from_slice" => ("Vec::extend_from_slice", Mutable, 1, true),
        "push" => ("LlmlangPush::push", Mutable, 1, true),
        "push_str" => ("String::push_str", Mutable, 1, true),
        "to_owned" => ("llmlang_owned_text", Shared, 0, true),
        "to_string" => ("llmlang_decimal", Value, 0, true),
        "is_ascii_digit" => ("u8::is_ascii_digit", Shared, 0, false),
        "unsigned_abs" => ("i64::unsigned_abs", Value, 0, false),
        "checked_add" => ("LlmlangChecked::checked_add", Shared, 1, false),
        "checked_sub" => ("LlmlangChecked::checked_sub", Shared, 1, false),
        "checked_mul" => ("LlmlangChecked::checked_mul", Shared, 1, false),
        "and_then" => ("Option::and_then", Value, 1, false),
        "ok" => ("Result::ok", Value, 0, false),
        _ => return floating_source_operation(name),
    };
    Some(SourceOperation {
        target: target.into(),
        receiver,
        arity: arity + 1,
        needs_std,
        needs_io: false,
        floating: false,
    })
}

pub(super) fn f80_integer_direction(name: &str) -> Option<&str> {
    let (direction, kind) = name.strip_suffix("_f80")?.rsplit_once('_')?;
    if matches!(direction, "from" | "to" | "try_to")
        && super::scalar_source::rust_integer(kind).is_some()
    {
        Some(direction)
    } else {
        None
    }
}

pub(super) fn proof_only_float_conversion(row: &Value) -> Result<bool> {
    let Some(source) = row["canonical_body"].as_str() else {
        return Ok(false);
    };
    Ok(primitive_references(source)?
        .iter()
        .any(|name| name.strip_prefix(PREFIX).and_then(f80_integer_direction) == Some("to")))
}

fn floating_source_operation(name: &str) -> Option<SourceOperation> {
    let (method, suffix) = name.rsplit_once('_')?;
    if suffix == "f80" {
        if let Some(direction) = f80_integer_direction(name) {
            return Some(SourceOperation {
                target: format!("F80::{method}"),
                receiver: Receiver::Value,
                arity: 1,
                needs_std: false,
                needs_io: false,
                floating: direction != "try_to",
            });
        }
        let arity = match method {
            "copysign" => 2,
            "trunc" | "floor" | "ceil" | "round_ties_even" | "from_f32" | "from_f64"
            | "from_f16" | "from_e4m3fn" | "from_e5m2" | "to_f32" | "to_f64" | "to_f16"
            | "to_e4m3fn" | "to_e5m2" => 1,
            _ => return None,
        };
        return Some(SourceOperation {
            target: format!("F80::{method}"),
            receiver: Receiver::Value,
            arity,
            needs_std: false,
            needs_io: false,
            floating: true,
        });
    }
    let (kind, small) = match suffix {
        "f32" => ("f32", false),
        "f64" => ("f64", false),
        "f16" => ("F16", true),
        "e4m3fn" => ("F8E4M3FN", true),
        "e5m2" => ("F8E5M2", true),
        _ => return None,
    };
    match (small, method) {
        (_, "from_bits" | "to_bits" | "abs")
        | (false, "is_finite" | "is_nan")
        | (true, "from_f64" | "to_f64") => {}
        _ => return None,
    }
    Some(SourceOperation {
        target: format!("{kind}::{method}"),
        receiver: Receiver::Value,
        arity: 1,
        needs_std: false,
        needs_io: false,
        floating: true,
    })
}

impl SourceOperation {
    pub(super) fn lower(&self, args: &syn::punctuated::Punctuated<Expr, syn::Token![,]>) -> Expr {
        let target: Expr = syn::parse_str(&self.target).expect("valid compiler operation");
        let mut args = args.iter();
        let receiver = args.next().expect("primitive arity was checked");
        let receiver = match self.receiver {
            Receiver::Value => quote!(#receiver),
            Receiver::Shared => quote!(&(#receiver)),
            Receiver::Mutable => quote!(&mut (#receiver)),
            Receiver::Slice => quote!(&(#receiver)[..]),
            Receiver::MutableSlice => quote!(&mut (#receiver)[..]),
        };
        parse_quote!(#target(#receiver #(, #args)*))
    }
}

// Keep the hosted ABI signatures exact at the registered builtin boundary.
pub(super) fn validate_io_primitive(package: &Package, row: &Value, operation: &str) -> Result<()> {
    let (signature, arguments) = match operation {
        "file_open" => (
            r#"(path: "&Path", options: OpenOptions) -> Result<File,IoError>"#,
            "path, options",
        ),
        "file_read" => (
            r#"(file: "&mut File", dst: "&mut [U8]") -> Result<ReadOutcome,IoError>"#,
            "file, dst",
        ),
        "file_write" => (
            r#"(file: "&mut File", src: "&[U8]") -> Result<U64,IoError>"#,
            "file, src",
        ),
        "file_seek" => (
            r#"(file: "&mut File", from: SeekFrom) -> Result<U64,IoError>"#,
            "file, from",
        ),
        "file_close" => ("(file: File) -> Result<Unit,IoError>", "file"),
        _ => return Ok(()),
    };
    let source = format!("{{ builtin__{operation}({arguments}) }}");
    let typed = package.function_signature(row).map_err(validation)?.typed;
    if row["canonical_body"] != source
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || llmlang_spg::function_signature_text(&typed).map_err(validation)? != signature
    {
        return Err(validation(
            "hosted I/O builtin requires its exact wrapper and Linux x86-64 scope",
        ));
    }
    Ok(())
}

pub(super) fn lower_core(
    name: &str,
    path: &syn::Path,
    args: &Punctuated<Expr, Token![,]>,
) -> Option<Expr> {
    let name = name.strip_prefix(PREFIX)?;
    let arity = args.len();
    Some(match (name, arity) {
        ("size_of", 0) => {
            let generics = &path.segments.last().unwrap().arguments;
            parse_quote!(core::mem::size_of #generics ())
        }
        ("trap", 0) => parse_quote!(std::process::abort()),
        ("cstring_from_bytes", 1) => parse_quote!(CString::new(#args)),
        ("errno_message", 1) => parse_quote!(errno_message(#args)),
        ("sockaddr_in_loopback", 1) => parse_quote!(sockaddr_in::loopback(#args)),
        ("syscall", 7) => {
            let mut args = args.iter();
            let number = args.next().expect("the syscall arity was checked");
            parse_quote!(unsafe { invoke_syscall(#number, [#(#args),*]) })
        }
        ("write_utf8", 2) => parse_quote!(write_utf8(#args)),
        (_, 1) => {
            let kind = match name {
                "sqrt_f80" => "F80",
                "sqrt_f64" => "f64",
                "sqrt_f32" => "f32",
                "sqrt_f16" => "F16",
                "sqrt_e4m3fn" => "F8E4M3FN",
                "sqrt_e5m2" => "F8E5M2",
                _ => return None,
            };
            let kind = format_ident!("{kind}");
            parse_quote!(#kind::sqrt(#args))
        }
        _ => return None,
    })
}

pub(super) fn permits_freestanding(name: &str) -> bool {
    matches!(
        name,
        SYSCALL | "builtin__size_of" | "builtin__sockaddr_in_loopback" | "builtin__write_utf8"
    )
}

pub(super) fn c_pointer_intrinsic(name: &str) -> Option<usize> {
    match name {
        "c_null" | "c_null_mut" => Some(0),
        "c_is_null" => Some(1),
        "c_offset" => Some(2),
        _ => None,
    }
}

pub(super) fn lower_c_pointer(name: &str, call: &syn::ExprCall) -> Option<Expr> {
    Some(match (name, call.args.first()) {
        ("c_null", None) => parse_quote!(core::ptr::null()),
        ("c_null_mut", None) => parse_quote!(core::ptr::null_mut()),
        ("c_is_null", Some(pointer)) => parse_quote!((#pointer).is_null()),
        ("c_invoke", Some(function)) => {
            let args: Vec<_> = call.args.iter().skip(1).collect();
            let slots: Vec<_> = (0..args.len())
                .map(|index| format_ident!("arg_{index}"))
                .collect();
            let types: Vec<Type> = slots.iter().map(|_| parse_quote!(_)).collect();
            parse_quote!({
                let (function, #(#slots,)*): (Option<unsafe extern "C" fn(#(#types),*) -> _>, #(#types,)*) =
                    (#function, #(#args,)*);
                function.map(|entry| unsafe { entry(#(#slots),*) })
            })
        }
        ("c_offset", Some(pointer)) => {
            let offset = &call.args[1];
            parse_quote!({
                let (address, distance): (_, i64) = (#pointer, #offset);
                address.offset(distance as isize)
            })
        }
        _ => return None,
    })
}

const REGISTER_ASM_F16C: &str = "asm_xmm_f16c";
const REGISTER_ASM_U32: &str = "asm_reg_u32";
const REGISTER_ASM_U64: &str = "asm_xmm_u64";
const REGISTER_ASM_V128: &str = "asm_xmm_v128";

pub(super) fn register_asm_name(name: &str) -> bool {
    matches!(
        name,
        REGISTER_ASM_F16C | REGISTER_ASM_U32 | REGISTER_ASM_U64 | REGISTER_ASM_V128
    )
}

fn register_asm_vector_type(template: &str) -> Option<Type> {
    Some(match template {
        "paddb {dst}, {src}" | "paddusb {dst}, {src}" | "pshufb {dst}, {src}" => {
            parse_quote!(Vector<u8, 16>)
        }
        "paddw {dst}, {src}" | "paddsw {dst}, {src}" => parse_quote!(Vector<i16, 8>),
        "paddd {dst}, {src}"
        | "pmulld {dst}, {src}"
        | "unpcklpd {dst}, {src}"
        | "unpckhpd {dst}, {src}"
        | "haddpd {dst}, {src}"
        | "addpd {dst}, {src}" => parse_quote!(Vector<i32, 4>),
        _ => return None,
    })
}

fn uses_named_call(source: &str, spelling: fn(&str) -> bool) -> bool {
    fn scan(tokens: TokenStream, spelling: fn(&str) -> bool) -> bool {
        let tokens: Vec<_> = tokens.into_iter().collect();
        tokens.iter().any(|token| matches!(token, TokenTree::Group(group) if scan(group.stream(), spelling)))
            || tokens.windows(2).any(|pair| matches!(pair, [TokenTree::Ident(name), TokenTree::Group(args)]
                if spelling(&name.to_string()) && args.delimiter() == proc_macro2::Delimiter::Parenthesis))
    }
    source.parse().is_ok_and(|tokens| scan(tokens, spelling))
}

pub(super) fn uses_register_asm(source: &str) -> bool {
    (source.contains("asm_xmm_") || source.contains(REGISTER_ASM_U32))
        && uses_named_call(source, register_asm_name)
}

pub(super) fn uses_cpu_supports(source: &str) -> bool {
    source.contains("cpu_supports") && uses_named_call(source, |name| name == "cpu_supports")
}

pub(super) fn vector_conversion(name: &str) -> Option<syn::Ident> {
    let method = match name {
        "vector_from_array" => "from_array",
        "vector_to_array" => "to_array",
        _ => return None,
    };
    Some(format_ident!("{method}"))
}

pub(super) fn uses_vector_conversion(source: &str) -> bool {
    source.contains("vector_") && uses_named_call(source, |name| vector_conversion(name).is_some())
}

pub(super) fn cpu_feature(call: &syn::ExprCall, version: &str) -> Result<Option<syn::Ident>> {
    if !llmlang_spg::supports_simd(version) || call.args.len() != 1 {
        return Err(invalid(
            "cpu_supports requires a SIMD edition and one feature name",
        ));
    }
    let Some(Expr::Lit(syn::ExprLit {
        lit: syn::Lit::Str(feature),
        ..
    })) = call.args.first()
    else {
        return Err(invalid("cpu_supports requires a literal feature name"));
    };
    let flag = match feature.value().as_str() {
        "sse2" => return Ok(None),
        "sse3" => "SSE3",
        "ssse3" => "SSSE3",
        "sse4.1" => "SSE41",
        "sse4.2" => "SSE42",
        "sse4a" => "SSE4A",
        "f16c" => "F16C",
        _ => {
            return Err(invalid(format!(
                "unknown CPU feature {:?}",
                feature.value()
            )))
        }
    };
    Ok(Some(syn::Ident::new(flag, feature.span())))
}

pub(super) fn register_asm_template(
    call: &syn::ExprCall,
    name: &str,
    version: &str,
) -> Result<syn::LitStr> {
    let arity = if name == REGISTER_ASM_F16C { 2 } else { 3 };
    if !llmlang_spg::supports_simd(version) || call.args.len() != arity {
        return Err(invalid(format!(
            "{name} requires a SIMD edition, a template and {} operand(s)",
            arity - 1
        )));
    }
    let Some(Expr::Lit(syn::ExprLit {
        lit: syn::Lit::Str(template),
        ..
    })) = call.args.first()
    else {
        return Err(invalid(format!("{name} requires a literal template")));
    };
    let template_text = template.value();
    let supported = if name == REGISTER_ASM_V128 {
        register_asm_vector_type(&template_text).is_some()
    } else if name == REGISTER_ASM_F16C {
        matches!(
            template_text.as_str(),
            "vcvtph2ps" | "vcvtps2ph" | "vcvtph2ps; sqrtss; vcvtps2ph"
        )
    } else if name == REGISTER_ASM_U32 {
        template_text == "crc32 {dst:e}, {src:e}"
    } else {
        matches!(
            template_text.as_str(),
            "extrq {dst}, {src}" | "pxor {dst}, {src}"
        )
    };
    if !supported {
        return Err(invalid(format!("unsupported {name} template")));
    }
    Ok(template.clone())
}

pub(super) fn lower_simd(name: &str, call: &syn::ExprCall, version: &str) -> Option<Result<Expr>> {
    if let Some(method) = vector_conversion(name) {
        let value = &call.args[0];
        return Some(Ok(parse_quote!(Vector::#method(#value))));
    }
    if name == "cpu_supports" {
        return Some(cpu_feature(call, version).map(|feature| match feature {
            Some(flag) => parse_quote!(llmlang_simd::cpu_supports(llmlang_simd::#flag)),
            None => parse_quote!(true),
        }));
    }
    register_asm_name(name).then(|| lower_register_asm(name, call, version))
}

fn lower_register_asm(name: &str, call: &syn::ExprCall, version: &str) -> Result<Expr> {
    let template = register_asm_template(call, name, version)?;
    let left = &call.args[1];
    if name == REGISTER_ASM_F16C {
        return Ok(lower_f16c(&template.value(), left));
    }
    let right = &call.args[2];
    if name == REGISTER_ASM_U32 {
        return Ok(parse_quote!({
            let (mut dst, src): (u32, u32) = (#left, #right);
            unsafe {
                core::arch::asm!(
                    #template,
                    dst = inout(reg) dst,
                    src = in(reg) src,
                    options(pure, nomem, nostack, preserves_flags),
                );
            }
            dst
        }));
    }
    let instruction = if matches!(
        template.value().as_str(),
        "haddpd {dst}, {src}" | "addpd {dst}, {src}"
    ) {
        quote!(
            let mut saved = 0u32;
            let control = 0x1f80u32;
            core::arch::asm!(
                "stmxcsr [{saved}]",
                "ldmxcsr [{control}]",
                #template,
                "ldmxcsr [{saved}]",
                dst = inout(xmm_reg) dst,
                src = in(xmm_reg) src,
                saved = in(reg) &mut saved,
                control = in(reg) &control,
                options(nostack, preserves_flags),
            );
        )
    } else {
        quote!(core::arch::asm!(
            #template,
            dst = inout(xmm_reg) dst,
            src = in(xmm_reg) src,
            options(nomem, nostack, preserves_flags),
        );)
    };
    if let Some(vector) = register_asm_vector_type(&template.value()) {
        Ok(parse_quote!({
            let (left, right): (#vector, #vector) = (#left, #right);
            unsafe {
                let mut dst: core::arch::x86_64::__m128i = core::mem::transmute(left);
                let src: core::arch::x86_64::__m128i = core::mem::transmute(right);
                #instruction
                core::mem::transmute::<core::arch::x86_64::__m128i, #vector>(dst)
            }
        }))
    } else {
        Ok(parse_quote!({
            let (left, right): (u64, u64) = (#left, #right);
            unsafe {
                let mut dst: core::arch::x86_64::__m128i = core::mem::transmute([left, 0u64]);
                let src: core::arch::x86_64::__m128i = core::mem::transmute([right, 0u64]);
                #instruction
                let words: [u64; 2] = core::mem::transmute(dst);
                words[0]
            }
        }))
    }
}

// The LLMLang callers handle NaNs by bits before entering these templates.
fn lower_f16c(template: &str, operand: &Expr) -> Expr {
    if template == "vcvtph2ps" {
        return parse_quote!({
            let operand: F16 = #operand;
            let bits = u32::from(operand.to_bits());
            let result: f32;
            unsafe {
                core::arch::asm!(
                    "vmovd {result}, {bits:e}",
                    "vcvtph2ps {result}, {result}",
                    result = out(xmm_reg) result,
                    bits = in(reg) bits,
                    options(nomem, nostack, preserves_flags),
                );
            }
            result
        });
    }
    let (setup, operation) = if template == "vcvtps2ph" {
        (
            quote!(let input: f32 = #operand;),
            quote!("vcvtps2ph {input}, {input}, 0",),
        )
    } else {
        (
            quote!(let input = f32::from_bits(u32::from(F16::to_bits(#operand)));),
            quote!(
                "vcvtph2ps {input}, {input}",
                "sqrtss {input}, {input}",
                "vcvtps2ph {input}, {input}, 0",
            ),
        )
    };
    parse_quote!({
        #setup
        let mut saved = 0u32;
        let control = 0x1f80u32;
        let result: u32;
        unsafe {
            core::arch::asm!(
                "stmxcsr [{saved}]",
                "ldmxcsr [{control}]",
                #operation
                "vmovd {result:e}, {input}",
                "ldmxcsr [{saved}]",
                input = inout(xmm_reg) input => _,
                result = out(reg) result,
                saved = in(reg) &mut saved,
                control = in(reg) &control,
                options(nostack, preserves_flags),
            );
        }
        F16::from_bits(result as u16)
    })
}

pub(super) fn region_intrinsic(name: &str) -> bool {
    matches!(
        name,
        "region_admit" | "region_read" | "region_update" | "region_update_shared"
    )
}

pub(super) fn bound_method_intrinsic(call: &syn::ExprCall) -> Option<&'static str> {
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    if path.qself.is_some() {
        return None;
    }
    if path.path.is_ident("bind_method") {
        Some("bind_method")
    } else if path.path.is_ident("call_bound") {
        Some("call_bound")
    } else {
        None
    }
}

pub(super) fn lower_bound_method(name: &str, call: &syn::ExprCall) -> Option<Expr> {
    Some(match (name, call.args.first()) {
        ("bind_method", Some(receiver)) => {
            let Expr::Closure(closure) = &call.args[1] else {
                unreachable!("validated bound method");
            };
            let mut inputs = closure.inputs.iter();
            let capture = inputs.next().expect("bound receiver parameter");
            let body = &closure.body;
            parse_quote!(match #receiver { #capture => move |#(#inputs),*| #body })
        }
        ("call_bound", Some(method)) => {
            let args = call.args.iter().skip(1);
            parse_quote!((#method)(#(#args),*))
        }
        _ => return None,
    })
}

pub(super) fn resource_intrinsic(name: &str) -> Option<super::native_resource::Operation> {
    use super::native_resource::Operation;
    match name {
        "resource::acquire" => Some(Operation::Acquire),
        "resource::get" => Some(Operation::Get),
        "resource::release" => Some(Operation::Release),
        _ => None,
    }
}

pub(super) mod atomic {
    //! Exact source wrappers and native lowering for the Linux x86-64 atomic profile.

    use super::{primitive_references, PREFIX as BUILTIN_PREFIX};
    use crate::{changes, native, validation, Package, Result, Value};
    use llmlang_spg::{AtomicLane, AtomicType};
    use quote::format_ident;
    use serde_json::json;
    use syn::{parse_quote, punctuated::Punctuated, Expr, Token, Type};

    pub(crate) const PREFIX: &str = "builtin__atomic_";

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Order {
        Relaxed,
        Acquire,
        Release,
        AcqRel,
        SeqCst,
    }

    impl Order {
        fn named(name: &str) -> Option<Self> {
            Some(match name {
                "Relaxed" => Self::Relaxed,
                "Acquire" => Self::Acquire,
                "Release" => Self::Release,
                "AcqRel" => Self::AcqRel,
                "SeqCst" => Self::SeqCst,
                _ => return None,
            })
        }

        fn failure_allowed(self, failure: Self) -> bool {
            matches!(failure, Self::Relaxed)
                || failure == Self::Acquire
                    && matches!(self, Self::Acquire | Self::AcqRel | Self::SeqCst)
                || self == Self::SeqCst && failure == Self::SeqCst
        }
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Kind {
        New,
        Load,
        Store,
        Exchange,
        FetchAdd,
        FetchSub,
        FetchAnd,
        FetchOr,
        FetchXor,
        FetchNand,
        FetchMin,
        FetchMax,
        CompareExchange,
        CompareExchangeWeak,
        Fence,
    }

    #[derive(Clone, Debug)]
    pub(crate) struct Primitive {
        pub name: String,
        kind: Kind,
        lane: Option<AtomicLane>,
    }

    impl Primitive {
        fn named(name: &str) -> Option<Self> {
            use Kind::*;
            if name == "atomic_fence" {
                return Some(Self {
                    name: name.into(),
                    kind: Fence,
                    lane: None,
                });
            }
            let (operation, lane) = name.strip_prefix("atomic_")?.rsplit_once('_')?;
            let lane = match lane {
                "bool" => llmlang_spg::atomic_lane("Bool")?,
                lane => llmlang_spg::atomic_lane(&lane.to_ascii_uppercase())?,
            };
            let kind = match operation {
                "new" => New,
                "load" => Load,
                "store" => Store,
                "exchange" => Exchange,
                "fetch_add" if lane.language != "Bool" => FetchAdd,
                "fetch_sub" if lane.language != "Bool" => FetchSub,
                "fetch_and" => FetchAnd,
                "fetch_or" => FetchOr,
                "fetch_xor" => FetchXor,
                "fetch_nand" => FetchNand,
                "fetch_min" if lane.language != "Bool" => FetchMin,
                "fetch_max" if lane.language != "Bool" => FetchMax,
                "compare_exchange" => CompareExchange,
                "compare_exchange_weak" => CompareExchangeWeak,
                _ => return None,
            };
            if name.rsplit_once('_')?.1 != lane.rust {
                return None;
            }
            Some(Self {
                name: name.into(),
                kind,
                lane: Some(lane),
            })
        }

        fn signature(&self) -> (&'static [&'static str], String) {
            use Kind::*;
            if self.kind == Fence {
                return (&["order"], "(order: AtomicOrder) -> Unit".into());
            }
            let lane = self.lane.expect("typed atomic").language;
            match self.kind {
                New => (&["value"], format!("(value: {lane}) -> Atomic<{lane}>")),
                Load => (&["cell", "order"], format!("(cell: AtomicRef<{lane}>, order: AtomicOrder) -> {lane}")),
                CompareExchange | CompareExchangeWeak => (&["cell", "expected", "desired", "success", "failure"], format!(
                    "(cell: AtomicRef<{lane}>, expected: {lane}, desired: {lane}, success: AtomicOrder, failure: AtomicOrder) -> AtomicCompare<{lane}>"
                )),
                _ => {
                    let result = if self.kind == Store { "Unit" } else { lane };
                    (&["cell", "value", "order"], format!("(cell: AtomicRef<{lane}>, value: {lane}, order: AtomicOrder) -> {result}"))
                }
            }
        }

        fn validate(&self, package: &Package, row: &Value) -> Result<()> {
            let (parameters, expected) = self.signature();
            let body = format!("{{ builtin__{}({}) }}", self.name, parameters.join(", "));
            let signature = package.function_signature(row).map_err(validation)?.typed;
            let expected = llmlang_spg::parse_function_signature(&package.manifest, &expected)
                .map_err(validation)?;
            let contract = changes::contract_identity(
                &package.manifest,
                "function",
                &Value::Null,
                std::iter::empty(),
            )?;
            let identity = changes::function_identity(
                &expected.typed,
                &json!(body),
                &contract,
                native::LINUX_X86_64,
            )?;
            if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
                || signature != expected.typed
                || row["canonical_body"] != body
                || row["provided_contract_hash"] != contract
                || row["impl_hash"] != identity
            {
                return Err(validation(format!(
                    "atomic wrapper {} requires its exact registered Linux x86-64 declaration",
                    self.name
                )));
            }
            Ok(())
        }

        pub fn check_arguments(&self, arguments: &[Option<String>]) -> Result<()> {
            use Kind::*;
            if arguments.len() != self.signature().0.len() {
                return Err(validation(format!(
                    "{}: wrong atomic argument count",
                    self.name
                )));
            }
            let order = |index: usize| {
                arguments[index]
                    .as_deref()
                    .and_then(Order::named)
                    .ok_or_else(|| {
                        validation(format!(
                            "{}: expected a literal atomic memory order",
                            self.name
                        ))
                    })
            };
            let allowed = match self.kind {
                New => true,
                Load => matches!(order(1)?, Order::Relaxed | Order::Acquire | Order::SeqCst),
                Store => matches!(order(2)?, Order::Relaxed | Order::Release | Order::SeqCst),
                Fence => order(0)? != Order::Relaxed,
                CompareExchange | CompareExchangeWeak => order(3)?.failure_allowed(order(4)?),
                _ => {
                    order(2)?;
                    true
                }
            };
            if !allowed {
                return Err(validation(format!(
                    "{}: invalid atomic memory order or comparison order pair",
                    self.name
                )));
            }
            Ok(())
        }

        pub fn lower(&self, arguments: &Punctuated<Expr, Token![,]>) -> Result<Expr> {
            use Kind::*;
            let names = argument_names(arguments);
            self.check_arguments(&names)?;
            let mut args: Vec<Expr> = arguments.iter().cloned().collect();
            let indices: &[usize] = match self.kind {
                New => &[],
                Load => &[1],
                Fence => &[0],
                CompareExchange | CompareExchangeWeak => &[3, 4],
                _ => &[2],
            };
            for &index in indices {
                let order =
                    format_ident!("{}", names[index].as_deref().expect("checked atomic order"));
                args[index] = parse_quote!(core::sync::atomic::Ordering::#order);
            }
            if self.kind == Fence {
                return Ok(parse_quote!(core::sync::atomic::fence(#(#args),*)));
            }
            let ty = format_ident!("{}", self.lane.expect("typed atomic").backend);
            let method = match self.kind {
                New => "new",
                Exchange => "swap",
                _ => {
                    self.name
                        .strip_prefix("atomic_")
                        .unwrap()
                        .rsplit_once('_')
                        .unwrap()
                        .0
                }
            };
            let method = format_ident!("{method}");
            let mut call = parse_quote!(core::sync::atomic::#ty::#method(#(#args),*));
            if matches!(self.kind, CompareExchange | CompareExchangeWeak) {
                call = parse_quote!(llmlang_atomic_comparison(#call));
            }
            Ok(call)
        }

        pub fn evidence(&self) -> Value {
            use Kind::*;
            let (semantics, orders, width) = match self.kind {
                New => ("initialize", vec![], self.lane.map(|lane| lane.bits)),
                Load => (
                    "load",
                    vec!["relaxed", "acquire", "seq_cst"],
                    self.lane.map(|lane| lane.bits),
                ),
                Store => (
                    "store",
                    vec!["relaxed", "release", "seq_cst"],
                    self.lane.map(|lane| lane.bits),
                ),
                Fence => (
                    "fence",
                    vec!["acquire", "release", "acq_rel", "seq_cst"],
                    None,
                ),
                CompareExchange => (
                    "compare_exchange",
                    rmw_orders(),
                    self.lane.map(|lane| lane.bits),
                ),
                CompareExchangeWeak => (
                    "compare_exchange_permits_spurious_failure",
                    rmw_orders(),
                    self.lane.map(|lane| lane.bits),
                ),
                _ => (
                    self.name
                        .strip_prefix("atomic_")
                        .unwrap()
                        .rsplit_once('_')
                        .unwrap()
                        .0,
                    rmw_orders(),
                    self.lane.map(|lane| lane.bits),
                ),
            };
            json!({
                "profile": "llmlang.adr-052.bounded.v1",
                "operation": semantics,
                "operand_type": self.lane.map(|lane| lane.language),
                "width_bits": width,
                "orders": orders,
                "result": match self.kind {
                    New => "owned_cell",
                    Store | Fence => "unit",
                    CompareExchange | CompareExchangeWeak => "observed_value_and_success",
                    _ => "observed_value",
                },
                "modification": match self.kind {
                    New => "initialize",
                    Load | Fence => "none",
                    CompareExchange | CompareExchangeWeak => "on_success",
                    _ => "always",
                },
                "failure_orders": matches!(self.kind, CompareExchange | CompareExchangeWeak).then(|| json!({
                    "returns": ["observed", "success"], "failed_comparison_writes": false,
                    "relaxed": rmw_orders(), "acquire": ["acquire", "acq_rel", "seq_cst"], "seq_cst": ["seq_cst"]
                })),
                "arithmetic_wraps": matches!(self.kind, FetchAdd | FetchSub),
                "storage": "naturally aligned native cell constructed by LLMLang",
            })
        }
    }

    fn rmw_orders() -> Vec<&'static str> {
        vec!["relaxed", "acquire", "release", "acq_rel", "seq_cst"]
    }

    pub(crate) fn argument_names(arguments: &Punctuated<Expr, Token![,]>) -> Vec<Option<String>> {
        arguments
            .iter()
            .map(|argument| {
                let Expr::Path(path) = argument else {
                    return None;
                };
                if path.qself.is_none() && path.attrs.is_empty() {
                    path.path.get_ident().map(ToString::to_string)
                } else {
                    None
                }
            })
            .collect()
    }

    pub(crate) fn primitive(
        package: &Package,
        row: &Value,
        target: native::Target<'_>,
    ) -> Result<Option<Primitive>> {
        let source = row["canonical_body"].as_str().unwrap_or_default();
        if !source.contains(PREFIX) {
            return Ok(None);
        }
        let names = primitive_references(source)?;
        let Some(name) = names.iter().find(|name| name.starts_with(PREFIX)) else {
            return Ok(None);
        };
        let operation = Primitive::named(name.strip_prefix(BUILTIN_PREFIX).expect("atomic prefix"))
            .ok_or_else(|| validation(format!("unsupported native atomic primitive {name}")))?;
        operation.validate(package, row)?;
        if target != native::LINUX_X86_64 {
            return Err(validation("native atomics require Linux x86-64"));
        }
        Ok(Some(operation))
    }

    pub(crate) fn rust_type(
        version: &str,
        spelling: &str,
        parameter: bool,
    ) -> Result<Option<Type>> {
        let Some((kind, lane)) = llmlang_spg::atomic_type(version, spelling) else {
            return Ok(None);
        };
        let backend = format_ident!("{}", lane.backend);
        let scalar = format_ident!("{}", lane.rust);
        Ok(Some(match (kind, parameter) {
            (AtomicType::Cell, _) => parse_quote!(core::sync::atomic::#backend),
            (AtomicType::Borrow, true) => parse_quote!(&core::sync::atomic::#backend),
            (AtomicType::Borrow, false) => {
                return Err(validation(
                    "an AtomicRef is only supported as a parameter type",
                ))
            }
            (AtomicType::Comparison, _) => parse_quote!(LlmlangAtomicComparison<#scalar>),
        }))
    }
}

pub(super) mod host_thread {
    //! Exact source wrappers for the hosted Linux x86-64 thread interface.

    use super::{primitive_references, PREFIX as BUILTIN_PREFIX};
    use crate::{changes, native, validation, Package, Result, Value};
    use quote::format_ident;
    use serde_json::json;
    use syn::{
        parse_quote,
        punctuated::Punctuated,
        visit_mut::{self, VisitMut},
        Expr, Token, Type,
    };

    pub(crate) fn raw_name(name: &str) -> bool {
        name.strip_prefix(BUILTIN_PREFIX)
            .is_some_and(interface_name)
    }

    pub(crate) fn interface_name(name: &str) -> bool {
        name.starts_with("thread_") || name.starts_with("task_")
    }

    pub(crate) fn local_task_type(version: &str, spelling: &str) -> Option<Type> {
        if version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
            return None;
        }
        Some(match spelling {
            "FiberLocalError" => parse_quote!(__llmlang_local_tasks::FiberLocalError),
            "TaskChannelI64" => parse_quote!(__llmlang_local_tasks::TaskChannelI64),
            "TaskChannelSenderI64" => parse_quote!(__llmlang_local_tasks::TaskChannelSenderI64),
            "TaskChannelReceiverI64" => parse_quote!(__llmlang_local_tasks::TaskChannelReceiverI64),
            "TaskChannelSenderI64Mut" => {
                parse_quote!(&mut __llmlang_local_tasks::TaskChannelSenderI64)
            }
            "TaskChannelReceiverI64Mut" => {
                parse_quote!(&mut __llmlang_local_tasks::TaskChannelReceiverI64)
            }
            "TaskChannelReceiveOutcomeI64" => {
                parse_quote!(__llmlang_local_tasks::TaskChannelReceiveOutcomeI64)
            }
            "TaskChannelSendErrorI64" => {
                parse_quote!(__llmlang_local_tasks::TaskChannelSendErrorI64)
            }
            "Result<Unit,TaskChannelSendErrorI64>" => {
                parse_quote!(Result<(), __llmlang_local_tasks::TaskChannelSendErrorI64>)
            }
            "TaskChannelCancelToken" => parse_quote!(__llmlang_local_tasks::TaskChannelCancelToken),
            "TaskChannelSenderCancelToken" => {
                parse_quote!(__llmlang_local_tasks::TaskChannelSenderCancelToken)
            }
            "TaskChannelReceiverCancelToken" => {
                parse_quote!(__llmlang_local_tasks::TaskChannelReceiverCancelToken)
            }
            "TaskChannelSenderCancelTokenMut" => {
                parse_quote!(&mut __llmlang_local_tasks::TaskChannelSenderCancelToken)
            }
            "TaskChannelReceiverCancelTokenMut" => {
                parse_quote!(&mut __llmlang_local_tasks::TaskChannelReceiverCancelToken)
            }
            "TaskChannelSendErrorCancelToken" => {
                parse_quote!(__llmlang_local_tasks::TaskChannelSendErrorCancelToken)
            }
            "Result<Unit,TaskChannelSendErrorCancelToken>" => {
                parse_quote!(Result<(), __llmlang_local_tasks::TaskChannelSendErrorCancelToken>)
            }
            "TaskChannelTrySendErrorCancelToken" => {
                parse_quote!(__llmlang_local_tasks::TaskChannelTrySendErrorCancelToken)
            }
            "Result<Unit,TaskChannelTrySendErrorCancelToken>" => {
                parse_quote!(Result<(), __llmlang_local_tasks::TaskChannelTrySendErrorCancelToken>)
            }
            "TaskMutexI64" => parse_quote!(__llmlang_local_tasks::TaskMutexI64),
            "TaskMutexI64Ref" => parse_quote!(&__llmlang_local_tasks::TaskMutexI64),
            "TaskConditionI64" => parse_quote!(__llmlang_local_tasks::TaskConditionI64),
            "TaskConditionI64Ref" => parse_quote!(&__llmlang_local_tasks::TaskConditionI64),
            "TaskPairI64" => parse_quote!(__llmlang_local_tasks::TaskPairI64),
            "BlockingResultI64" => parse_quote!(__llmlang_local_tasks::BlockingResultI64),
            "Option<BlockingResultI64>" => {
                parse_quote!(Option<__llmlang_local_tasks::BlockingResultI64>)
            }
            "TaskCancel" => parse_quote!(__llmlang_local_tasks::TaskCancel),
            "TaskCancelRef" => parse_quote!(&__llmlang_local_tasks::TaskCancel),
            "Option<TaskCancel>" => parse_quote!(Option<__llmlang_local_tasks::TaskCancel>),
            "TaskCompletion" => parse_quote!(__llmlang_local_tasks::TaskCompletion),
            "TaskCompletionRef" => parse_quote!(&__llmlang_local_tasks::TaskCompletion),
            "MovableFiberCancelRequestRef" => {
                parse_quote!(&__llmlang_local_tasks::MovableFiberCancelRequest)
            }
            "Option<TaskCompletion>" => parse_quote!(Option<__llmlang_local_tasks::TaskCompletion>),
            "MovableScopeRef" => parse_quote!(&__llmlang_local_tasks::MovableScope<'_>),
            "MovableChildI64" => parse_quote!(__llmlang_local_tasks::MovableChildI64<'_>),
            "Option<MovableChildI64>" => {
                parse_quote!(Option<__llmlang_local_tasks::MovableChildI64<'_>>)
            }
            "MovableChildI64Ref" => parse_quote!(&__llmlang_local_tasks::MovableChildI64<'_>),
            "MovableChildI64Mut" => parse_quote!(&mut __llmlang_local_tasks::MovableChildI64<'_>),
            "Result<Option<Option<I64>>,TaskAlreadyJoined>" => {
                parse_quote!(Result<Option<Option<i64>>, __llmlang_local_tasks::TaskAlreadyJoined>)
            }
            "TaskPairOutcomeI64" => parse_quote!(__llmlang_local_tasks::TaskPairOutcomeI64),
            "Option<TaskPairOutcomeI64>" => {
                parse_quote!(Option<__llmlang_local_tasks::TaskPairOutcomeI64>)
            }
            "Option<TaskPairI64>" => parse_quote!(Option<__llmlang_local_tasks::TaskPairI64>),
            _ => return None,
        })
    }

    pub(crate) type ArgumentShape = Option<(usize, bool)>;

    pub(crate) fn rust_type(version: &str, spelling: &str) -> Option<Type> {
        if version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
            return None;
        }
        Some(match spelling {
            "Thread<I64>" => parse_quote!(__llmlang_host_thread::ThreadI64),
            "Result<Thread<I64>,ThreadSpawnError>" => {
                parse_quote!(Result<__llmlang_host_thread::ThreadI64, __llmlang_host_thread::ThreadSpawnError>)
            }
            "Result<I64,ThreadJoinError>" => {
                parse_quote!(Result<i64, __llmlang_host_thread::ThreadJoinError>)
            }
            "Result<I64,ScopedThreadError>" => {
                parse_quote!(Result<i64, __llmlang_host_thread::ScopedThreadError>)
            }
            "Result<I64,ThreadLocalError>" => {
                parse_quote!(Result<i64, __llmlang_host_thread::ThreadLocalError>)
            }
            "ThreadSpawnError" => parse_quote!(__llmlang_host_thread::ThreadSpawnError),
            "ThreadJoinError" => parse_quote!(__llmlang_host_thread::ThreadJoinError),
            "ScopedThreadError" => parse_quote!(__llmlang_host_thread::ScopedThreadError),
            "ThreadLocalError" => parse_quote!(__llmlang_host_thread::ThreadLocalError),
            _ => return None,
        })
    }

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Primitive {
        pub name: &'static str,
        parameters: &'static [&'static str],
        signature: &'static str,
        semantics: &'static str,
    }

    impl Primitive {
        fn named(name: &str) -> Option<Self> {
            let (name, parameters, signature, semantics): (_, &[_], _, _) = match name {
                "task_run_fiber_pair_i64" => (
                    "task_run_fiber_pair_i64", &["first", "second"],
                    "(first: FiberEntryI64, second: ComputationI64) -> Option<TaskPairI64>",
                    "drive_a_pinned_fiber_and_stackless_task_to_settlement",
                ),
                "task_run_cancellable_fiber_pair_i64" => (
                    "task_run_cancellable_fiber_pair_i64", &["first_control", "first", "second_control", "second"],
                    "(first_control: TaskCancelRef, first: FiberEntryI64, second_control: TaskCancelRef, second: ComputationI64) -> Option<TaskPairOutcomeI64>",
                    "drive_a_cancellable_pinned_fiber_and_stackless_task_to_settlement",
                ),
                "task_fiber_wait_cancel" => (
                    "task_fiber_wait_cancel", &[],
                    "() -> Bool effects(suspends)",
                    "park_the_active_controlled_fiber_until_a_cancellation_request",
                ),
                "task_fiber_wait_cancel_forced" => (
                    "task_fiber_wait_cancel_forced", &[],
                    "() -> Bool effects(suspends)",
                    "wait_for_fiber_cancellation_and_yield_once_if_already_ready",
                ),
                "task_fiber_cancel_current" => (
                    "task_fiber_cancel_current", &[],
                    "() -> Bool effects(suspends)",
                    "exit_the_active_fiber_through_checked_source_frames_when_cancellation_is_requested",
                ),
                "task_fiber_yield" => (
                    "task_fiber_yield", &[],
                    "() -> Bool effects(suspends)",
                    "yield_once_and_resume_on_the_owning_os_thread",
                ),
                "task_fiber_switch_worker" => (
                    "task_fiber_switch_worker", &[],
                    "() -> Bool effects(suspends, movable)",
                    "handoff_the_current_movable_fiber_to_one_checked_destination_worker",
                ),
                "task_fiber_return_worker" => (
                    "task_fiber_return_worker", &[],
                    "() -> Bool effects(suspends, movable)",
                    "return_the_current_movable_fiber_to_its_original_worker_once",
                ),
                "task_run_movable_fiber_i64" => (
                    "task_run_movable_fiber_i64", &["entry"],
                    "(entry: FiberEntryI64) -> Option<I64>",
                    "drive_one_checked_movable_fiber",
                ),
                "task_run_cancellable_movable_fiber_pair_i64" => (
                    "task_run_cancellable_movable_fiber_pair_i64", &["entry", "requester"],
                    "(entry: FiberEntryI64, requester: MovableFiberCancelRequesterI64) -> Option<TaskPairOutcomeI64>",
                    "drive_one_checked_movable_fiber_and_join_its_scoped_cancellation_requester",
                ),
                "task_request_movable_fiber_cancel" => (
                    "task_request_movable_fiber_cancel", &["request"],
                    "(request: MovableFiberCancelRequestRef) -> Bool",
                    "wait_for_handoff_and_request_cancellation_of_one_admitted_fiber",
                ),
                "task_request_movable_fiber_cancel_after_return" => (
                    "task_request_movable_fiber_cancel_after_return", &["request"],
                    "(request: MovableFiberCancelRequestRef) -> Bool",
                    "wait_for_return_to_the_original_worker_and_request_cancellation_of_one_admitted_fiber",
                ),
                "task_run_pair_i64" => (
                    "task_run_pair_i64", &["first", "second"],
                    "(first: ComputationI64, second: ComputationI64) -> Option<TaskPairI64>",
                    "drive_two_one_shot_computations_on_the_local_executor",
                ),
                "task_cancel_new" => (
                    "task_cancel_new", &[],
                    "() -> TaskCancel",
                    "create_a_fresh_local_cancellation_control",
                ),
                "task_cancel" => (
                    "task_cancel", &["control"],
                    "(control: TaskCancelRef) -> Bool",
                    "request_cancellation_and_wake_a_parked_task",
                ),
                "task_cancel_requested" => (
                    "task_cancel_requested", &["control"],
                    "(control: TaskCancelRef) -> Bool",
                    "observe_the_monotonic_cancellation_request",
                ),
                "task_current_cancel_requested" => (
                    "task_current_cancel_requested", &[],
                    "() -> Option<Bool>",
                    "observe_the_current_tasks_monotonic_cancellation_request_without_settlement",
                ),
                "task_cancel_checkpoint" => (
                    "task_cancel_checkpoint", &[],
                    "async () -> Bool",
                    "suspend_for_cancellation_cleanup_if_the_current_task_has_a_request",
                ),
                "task_completion" => (
                    "task_completion", &["control"],
                    "(control: TaskCancelRef) -> Option<TaskCompletion>",
                    "obtain_readiness_view_of_admitted_task",
                ),
                "task_completion_is_ready" => (
                    "task_completion_is_ready", &["completion"],
                    "(completion: TaskCompletionRef) -> Bool",
                    "observe_terminal_publication_after_cleanup",
                ),
                "task_completion_wait" => (
                    "task_completion_wait", &["completion"],
                    "async (completion: TaskCompletionRef) -> Unit",
                    "await_terminal_publication_without_taking_result",
                ),
                "task_channel_i64" => (
                    "task_channel_i64", &[],
                    "() -> TaskChannelI64",
                    "create_one_local_channel_slot_with_two_owned_endpoints",
                ),
                "task_channel_send_i64" => (
                    "task_channel_send_i64", &["sender", "value", "timeout_ms"],
                    "async (sender: TaskChannelSenderI64Mut, value: I64, timeout_ms: U32) -> Result<Unit,TaskChannelSendErrorI64>",
                    "await_capacity_and_return_undelivered_value_on_timeout_or_closure",
                ),
                "task_channel_receive_i64" => (
                    "task_channel_receive_i64", &["receiver"],
                    "async (receiver: TaskChannelReceiverI64Mut) -> Option<I64>",
                    "await_a_buffered_value_or_end_of_stream",
                ),
                "task_channel_receive_for_i64" => (
                    "task_channel_receive_for_i64", &["receiver", "timeout_ms"],
                    "async (receiver: TaskChannelReceiverI64Mut, timeout_ms: U32) -> TaskChannelReceiveOutcomeI64",
                    "await_a_buffered_value_closure_or_monotonic_deadline",
                ),
                "task_channel_close_i64" => (
                    "task_channel_close_i64", &["receiver"],
                    "(receiver: TaskChannelReceiverI64Mut) -> Option<I64>",
                    "close_the_receiver_and_reclaim_the_buffered_value",
                ),
                "task_channel_cancel_token" => (
                    "task_channel_cancel_token", &[],
                    "() -> TaskChannelCancelToken",
                    "create_one_local_channel_slot_for_owned_task_cancellation_controls",
                ),
                "task_channel_send_cancel_token" => (
                    "task_channel_send_cancel_token", &["sender", "value", "timeout_ms"],
                    "async (sender: TaskChannelSenderCancelTokenMut, value: TaskCancel, timeout_ms: U32) -> Result<Unit,TaskChannelSendErrorCancelToken>",
                    "await_capacity_and_return_the_original_owned_control_on_timeout_or_closure",
                ),
                "task_channel_try_send_cancel_token" => (
                    "task_channel_try_send_cancel_token", &["sender", "value"],
                    "(sender: TaskChannelSenderCancelTokenMut, value: TaskCancel) -> Result<Unit,TaskChannelTrySendErrorCancelToken>",
                    "deliver_without_waiting_or_return_the_original_control_on_full_or_closure",
                ),
                "task_channel_receive_cancel_token" => (
                    "task_channel_receive_cancel_token", &["receiver"],
                    "async (receiver: TaskChannelReceiverCancelTokenMut) -> Option<TaskCancel>",
                    "await_an_owned_task_cancellation_control_or_end_of_stream",
                ),
                "task_channel_close_cancel_token" => (
                    "task_channel_close_cancel_token", &["receiver"],
                    "(receiver: TaskChannelReceiverCancelTokenMut) -> Option<TaskCancel>",
                    "close_the_receiver_and_reclaim_the_buffered_control",
                ),
                "task_mutex_i64" => (
                    "task_mutex_i64", &["value"],
                    "(value: I64) -> TaskMutexI64",
                    "create_a_fresh_local_mutex_with_one_i64_payload",
                ),
                "task_mutex_with_i64" => (
                    "task_mutex_with_i64", &["mutex", "callback"],
                    "async (mutex: TaskMutexI64Ref, callback: TaskMutexAccessI64) -> I64",
                    "await_exclusive_access_and_run_one_synchronous_scoped_callback",
                ),
                "task_condition_i64" => (
                    "task_condition_i64", &["value"],
                    "(value: I64) -> TaskConditionI64",
                    "create_a_fresh_local_condition_bound_to_one_i64_mutex",
                ),
                "task_condition_with_i64" => (
                    "task_condition_with_i64", &["condition", "callback"],
                    "async (condition: TaskConditionI64Ref, callback: TaskConditionAccessI64) -> I64",
                    "await_exclusive_access_to_the_condition_payload_and_run_one_scoped_callback",
                ),
                "task_condition_wait_while_i64" => (
                    "task_condition_wait_while_i64", &["condition", "predicate", "consume"],
                    "async (condition: TaskConditionI64Ref, predicate: TaskConditionPredicateI64, consume: TaskConditionAccessI64) -> I64",
                    "park_while_the_read_only_predicate_holds_then_run_one_scoped_callback",
                ),
                "task_condition_notify_all_i64" => (
                    "task_condition_notify_all_i64", &["condition"],
                    "(condition: TaskConditionI64Ref) -> Unit",
                    "notify_registered_condition_waiters_to_recheck_their_predicates",
                ),
                "task_condition_notify_one_i64" => (
                    "task_condition_notify_one_i64", &["condition"],
                    "(condition: TaskConditionI64Ref) -> Unit",
                    "notify_one_registered_condition_waiter_and_pass_on_an_unclaimed_notification",
                ),
                "task_sleep_for" => (
                    "task_sleep_for", &["duration_ms"],
                    "async (duration_ms: U32) -> Unit",
                    "park_the_current_task_until_a_monotonic_deadline",
                ),
                "task_completion_wait_for" => (
                    "task_completion_wait_for", &["completion", "timeout_ms"],
                    "async (completion: TaskCompletionRef, timeout_ms: U32) -> Bool",
                    "await_terminal_publication_until_monotonic_deadline_without_taking_result",
                ),
                "task_completion_wait_yield_for" => (
                    "task_completion_wait_yield_for", &["completion", "timeout_ms"],
                    "async (completion: TaskCompletionRef, timeout_ms: U32) -> Bool",
                    "yield_once_after_observing_terminal_readiness_before_delivering_it",
                ),
                "task_completion_block_for" => (
                    "task_completion_block_for", &["completion", "timeout_ms"],
                    "(completion: TaskCompletionRef, timeout_ms: U32) -> Option<Bool>",
                    "block_an_os_thread_until_terminal_publication_or_monotonic_deadline",
                ),
                "task_run_cancellable_pair_i64" => (
                    "task_run_cancellable_pair_i64", &["first_control", "first", "second_control", "second"],
                    "(first_control: TaskCancelRef, first: ComputationI64, second_control: TaskCancelRef, second: ComputationI64) -> Option<TaskPairOutcomeI64>",
                    "drive_and_settle_two_cancellable_one_shot_computations",
                ),
                "task_yield" => (
                    "task_yield", &[],
                    "async () -> Unit",
                    "yield_once_and_resume_in_the_same_task",
                ),
                "task_run_movable_i64" => (
                    "task_run_movable_i64", &["task"],
                    "(task: ComputationI64) -> Option<I64>",
                    "drive_one_transferable_computation_with_an_explicit_worker_handoff",
                ),
                "task_run_movable_pair_i64" => (
                    "task_run_movable_pair_i64", &["first", "second"],
                    "(first: ComputationI64, second: ComputationI64) -> Option<TaskPairI64>",
                    "admit_two_transferable_computations_and_drain_both_workers",
                ),
                "task_run_movable_scope_i64" => (
                    "task_run_movable_scope_i64", &["body"],
                    "(body: MovableScopeEntryI64) -> Option<I64>",
                    "run_scoped_admission_then_drain_and_join_both_workers",
                ),
                "task_submit_movable_i64" => (
                    "task_submit_movable_i64", &["scope", "task"],
                    "(scope: MovableScopeRef, task: ComputationI64) -> Bool",
                    "accept_owned_computation_while_scope_admission_is_open",
                ),
                "task_submit_movable_child_i64" => (
                    "task_submit_movable_child_i64", &["scope", "task"],
                    "(scope: MovableScopeRef, task: ComputationI64) -> Option<MovableChildI64>",
                    "admit_a_movable_child_and_return_one_scoped_result_handle",
                ),
                "task_movable_child_completion" => (
                    "task_movable_child_completion", &["child"],
                    "(child: MovableChildI64Ref) -> TaskCompletion",
                    "observe_movable_child_readiness_without_the_result",
                ),
                "task_cancel_movable_child_i64" => (
                    "task_cancel_movable_child_i64", &["child"],
                    "(child: MovableChildI64Ref) -> Bool",
                    "request_cancellation_of_one_admitted_movable_child_without_claiming_result",
                ),
                "task_take_movable_result_i64" => (
                    "task_take_movable_result_i64", &["child"],
                    "(child: MovableChildI64Mut) -> Result<Option<Option<I64>>,TaskAlreadyJoined>",
                    "take_the_terminal_movable_child_result_once",
                ),
                "task_close_movable_admission" => (
                    "task_close_movable_admission", &["scope"],
                    "(scope: MovableScopeRef) -> Bool",
                    "close_admission_without_discarding_accepted_work",
                ),
                "task_cancel_movable_scope" => (
                    "task_cancel_movable_scope", &["scope"],
                    "(scope: MovableScopeRef) -> Bool",
                    "close_movable_admission_and_request_child_cancellation",
                ),
                "task_switch_worker" => (
                    "task_switch_worker", &[],
                    "async () -> Bool",
                    "park_and_resume_on_the_destination_worker_in_a_movable_scope",
                ),
                "task_local_with_i64" => (
                    "task_local_with_i64", &["callback"],
                    "(callback: FiberLocalAccessI64) -> Result<I64,FiberLocalError>",
                    "borrow_the_active_task_i64_slot_for_one_synchronous_callback",
                ),
                "task_local_with_secondary_i64" => (
                    "task_local_with_secondary_i64", &["callback"],
                    "(callback: FiberLocalAccessI64) -> Result<I64,FiberLocalError>",
                    "borrow_the_active_task_secondary_i64_slot_for_one_synchronous_callback",
                ),
                "task_offload_i64" => (
                    "task_offload_i64", &["entry"],
                    "async (entry: ThreadEntryI64) -> Option<BlockingResultI64>",
                    "run_owned_call_on_blocking_worker_and_return_host_errno_receipt",
                ),
                "task_offload_libc_i64" => (
                    "task_offload_libc_i64", &["entry"],
                    "async (entry: ThreadEntryI64) -> Option<BlockingResultI64>",
                    "run_owned_call_on_blocking_worker_and_return_llmlang_libc_errno_receipt",
                ),
                "thread_spawn_i64" => (
                    "thread_spawn_i64", &["entry"],
                    "(entry: ThreadEntryI64) -> Result<Thread<I64>,ThreadSpawnError>",
                    "publish_owned_entry_and_spawn",
                ),
                "thread_join_i64" => (
                    "thread_join_i64", &["handle"],
                    "(handle: Thread<I64>) -> Result<I64,ThreadJoinError>",
                    "consume_handle_and_acquire_terminal_result",
                ),
                "thread_run_scoped_i64" => (
                    "thread_run_scoped_i64", &["entry", "parent"],
                    "(entry: ScopedThreadEntryI64, parent: ScopedThreadParent) -> Result<I64,ScopedThreadError>",
                    "publish_borrowed_entry_and_join_before_scope_exit",
                ),
                "thread_pthread_create" => (
                    "thread_pthread_create", &["handle", "attributes", "entry", "context"],
                    "(handle: CMutPtr<U64>, attributes: CConstPtr<Void>, entry: CFunction<CMutPtr<Void>,CMutPtr<Void>>, context: CMutPtr<Void>) -> I32",
                    "posix_create_and_publish_join_token",
                ),
                "thread_pthread_join" => (
                    "thread_pthread_join", &["handle", "result"],
                    "(handle: U64, result: CMutPtr<CMutPtr<Void>>) -> I32",
                    "posix_join_and_publish_result",
                ),
                "thread_local_with_i64" => (
                    "thread_local_with_i64", &["initialize", "callback"],
                    "(initialize: ThreadLocalInitI64, callback: ThreadLocalReadI64) -> Result<I64,ThreadLocalError>",
                    "borrow_one_lazy_native_thread_slot",
                ),
                _ => return None,
            };
            Some(Self {
                name,
                parameters,
                signature,
                semantics,
            })
        }

        pub fn blocks_current_thread(self) -> bool {
            matches!(
                self.name,
                "thread_join_i64"
                    | "task_completion_block_for"
                    | "thread_run_scoped_i64"
                    | "thread_pthread_join"
                    | "task_run_pair_i64"
                    | "task_run_fiber_pair_i64"
                    | "task_run_cancellable_fiber_pair_i64"
                    | "task_run_movable_fiber_i64"
                    | "task_run_cancellable_movable_fiber_pair_i64"
                    | "task_request_movable_fiber_cancel"
                    | "task_request_movable_fiber_cancel_after_return"
                    | "task_run_cancellable_pair_i64"
                    | "task_run_movable_i64"
                    | "task_run_movable_pair_i64"
                    | "task_run_movable_scope_i64"
            )
        }

        pub fn is_stackful(self) -> bool {
            self.name.starts_with("task_fiber_")
                || matches!(
                    self.name,
                    "task_run_fiber_pair_i64"
                        | "task_run_cancellable_fiber_pair_i64"
                        | "task_run_movable_fiber_i64"
                        | "task_run_cancellable_movable_fiber_pair_i64"
                        | "task_request_movable_fiber_cancel"
                        | "task_request_movable_fiber_cancel_after_return"
                )
        }

        pub fn is_local_task(self) -> bool {
            self.name.starts_with("task_")
        }

        pub fn check_arguments(self, arguments: &[ArgumentShape]) -> Result<()> {
            if arguments.len() != self.parameters.len() {
                return Err(validation(format!(
                    "{}: wrong thread argument count",
                    self.name
                )));
            }
            match self.name {
                "task_run_movable_scope_i64" if !matches!(arguments, [Some((1, _))]) => {
                    return Err(validation(
                        "movable scope requires a one-argument admission closure",
                    ));
                }
                "task_local_with_i64" | "task_local_with_secondary_i64"
                    if !matches!(arguments, [Some((1, _))]) =>
                {
                    return Err(validation(
                        "task-local access requires a one-argument scoped callback",
                    ));
                }
                "task_mutex_with_i64" if !matches!(arguments, [None, Some((1, _))]) => {
                    return Err(validation(
                        "task mutex access requires a one-argument scoped callback",
                    ));
                }
                "task_condition_with_i64" if !matches!(arguments, [None, Some((1, _))]) => {
                    return Err(validation(
                        "task condition access requires a one-argument scoped callback",
                    ));
                }
                "task_condition_wait_while_i64"
                    if !matches!(arguments, [None, Some((1, _)), Some((1, _))]) =>
                {
                    return Err(validation(
                        "task condition wait requires a one-argument predicate and consumer",
                    ));
                }
                "task_offload_i64" | "task_offload_libc_i64" if arguments[0] != Some((0, true)) => {
                    return Err(validation(
                        "task offload requires a zero-argument move closure making one direct call",
                    ));
                }
                "thread_spawn_i64" if arguments[0] != Some((0, true)) => {
                    return Err(validation(
                        "thread spawn requires a zero-argument move closure",
                    ));
                }
                "thread_run_scoped_i64" if !matches!(arguments, [Some((0, _)), Some((0, _))]) => {
                    return Err(validation(
                        "scoped thread requires zero-argument entry and parent closures",
                    ));
                }
                "task_run_cancellable_movable_fiber_pair_i64"
                    if !matches!(arguments, [Some((0, _)), Some((1, _))]) =>
                {
                    return Err(validation("movable fiber cancellation requires a one-argument scoped requester closure"));
                }
                "thread_local_with_i64" if !matches!(arguments, [Some((0, _)), Some((1, _))]) => {
                    return Err(validation("thread-local access requires an initializer and a one-argument scoped callback"));
                }
                _ => {}
            }
            Ok(())
        }

        pub fn is_pthread(self) -> bool {
            matches!(self.name, "thread_pthread_create" | "thread_pthread_join")
        }

        pub fn uses_libc_errno(self) -> bool {
            self.name == "task_offload_libc_i64"
        }

        pub fn lower(self, arguments: &Punctuated<Expr, Token![,]>) -> Expr {
            let operation = format_ident!("{}", self.name);
            let args = arguments.iter();
            if self.name == "task_fiber_cancel_current" {
                parse_quote!({
                    if __llmlang_local_tasks::task_fiber_cancel_current() {
                        return core::option::Option::None;
                    }
                    false
                })
            } else if self.uses_libc_errno() {
                parse_quote!(__llmlang_local_tasks::task_offload_with_errno_i64(
                    #(#args),*, crate::__llmlang_errno_location
                ))
            } else if matches!(
                self.name,
                "task_run_movable_fiber_i64" | "task_run_cancellable_movable_fiber_pair_i64"
            ) {
                parse_quote!(unsafe { __llmlang_local_tasks::#operation(#(#args),*) })
            } else if self.is_local_task() {
                parse_quote!(__llmlang_local_tasks::#operation(#(#args),*))
            } else if self.is_pthread() {
                parse_quote!(unsafe { __llmlang_pthread::#operation(#(#args),*) })
            } else {
                parse_quote!(__llmlang_host_thread::#operation(#(#args),*))
            }
        }

        pub fn evidence(self) -> Value {
            json!({
                "profile": if self.is_local_task() { "llmlang.hosted-local-task/v1" } else { "llmlang.hosted-linux-thread/v1" },
                "operation": self.semantics,
                "backend": if self.is_stackful() {
                    "Linux x86-64 System V guarded stack and locked readiness queue"
                } else if self.is_local_task() {
                    "locked readiness queue and Rust Future polling"
                } else {
                    "Rust standard library and host POSIX runtime"
                },
                "blocks_current_thread": self.blocks_current_thread(),
            })
        }
    }

    pub(crate) fn check_scoped_i64_callback(
        argument: Option<&mut Expr>,
        operation: &str,
    ) -> Result<()> {
        let Some(Expr::Closure(callback)) = argument else {
            return Err(validation(format!(
                "{operation} access requires a one-argument scoped callback"
            )));
        };
        let Some(syn::Pat::Ident(parameter)) = callback
            .inputs
            .first()
            .filter(|_| callback.inputs.len() == 1)
        else {
            return Err(validation(format!(
                "{operation} access requires one scoped parameter name"
            )));
        };
        if parameter.by_ref.is_some()
            || parameter.mutability.is_some()
            || parameter.subpat.is_some()
        {
            return Err(validation(format!(
                "{operation} access requires one scoped parameter name"
            )));
        }

        struct ScopedBorrow<'a> {
            parameter: &'a syn::Ident,
            valid: bool,
        }

        impl VisitMut for ScopedBorrow<'_> {
            fn visit_expr_mut(&mut self, expr: &mut Expr) {
                match expr {
                    Expr::Unary(value)
                        if matches!(value.op, syn::UnOp::Deref(_))
                            && matches!(value.expr.as_ref(), Expr::Path(path)
                            if path.qself.is_none() && path.path.is_ident(self.parameter)) =>
                    {
                        return
                    }
                    Expr::Path(path) if path.path.is_ident(self.parameter) => self.valid = false,
                    Expr::Reference(_) | Expr::RawAddr(_) | Expr::Closure(_) => self.valid = false,
                    _ => visit_mut::visit_expr_mut(self, expr),
                }
            }

            fn visit_pat_ident_mut(&mut self, pattern: &mut syn::PatIdent) {
                if pattern.by_ref.is_some() || &pattern.ident == self.parameter {
                    self.valid = false;
                }
                visit_mut::visit_pat_ident_mut(self, pattern);
            }
        }

        let mut scoped = ScopedBorrow {
            parameter: &parameter.ident,
            valid: true,
        };
        scoped.visit_expr_mut(&mut callback.body);
        if !scoped.valid {
            return Err(validation(format!(
                "{operation} callback must use the scoped parameter only as a dereferenced I64"
            )));
        }
        Ok(())
    }

    pub(crate) fn argument_shapes(arguments: &Punctuated<Expr, Token![,]>) -> Vec<ArgumentShape> {
        arguments
            .iter()
            .map(|argument| match argument {
                Expr::Closure(closure) => Some((closure.inputs.len(), closure.capture.is_some())),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn primitive(
        package: &Package,
        row: &Value,
        target: native::Target<'_>,
    ) -> Result<Option<Primitive>> {
        let source = row["canonical_body"].as_str().unwrap_or_default();
        if !source.contains("builtin__thread_") && !source.contains("builtin__task_") {
            return Ok(None);
        }
        let references = primitive_references(source)?;
        let Some(name) = references.iter().find(|name| raw_name(name)) else {
            return Ok(None);
        };
        let operation = Primitive::named(name.strip_prefix(BUILTIN_PREFIX).expect("thread prefix"))
            .ok_or_else(|| validation(format!("unsupported hosted thread primitive {name}")))?;
        let body = format!("{{ {name}({}) }}", operation.parameters.join(", "));
        let signature = package.function_signature(row).map_err(validation)?.typed;
        let expected =
            llmlang_spg::parse_function_signature(&package.manifest, operation.signature)
                .map_err(validation)?;
        let contract = changes::contract_identity(
            &package.manifest,
            "function",
            &Value::Null,
            std::iter::empty(),
        )?;
        let identity = changes::function_identity(
            &expected.typed,
            &json!(body),
            &contract,
            native::LINUX_X86_64,
        )?;
        if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
            || signature != expected.typed
            || source != body
            || row["provided_contract_hash"] != contract
            || row["impl_hash"] != identity
        {
            return Err(validation(format!(
                "thread wrapper {} requires its exact registered Linux x86-64 declaration",
                operation.name
            )));
        }
        if target != native::LINUX_X86_64 {
            return Err(validation("hosted threads require Linux x86-64"));
        }
        Ok(Some(operation))
    }
}

pub(super) mod errno {
    //! Exact Linux x86-64 errno boundary declarations.

    use super::{primitive_references, PREFIX as BUILTIN_PREFIX};
    use crate::{changes, native, validation, Package, Result, Value};
    use serde_json::json;
    use syn::{parse_quote, punctuated::Punctuated, Expr, Token};

    pub(crate) const PREFIX: &str = "builtin__libc_";

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Primitive {
        pub name: &'static str,
        operands: &'static str,
        signature: &'static str,
    }

    impl Primitive {
        fn named(name: &str) -> Option<Self> {
            let (name, operands, signature) = match name {
                "libc_errno_location" => ("libc_errno_location", "", "() -> CMutPtr<I32>"),
                "libc_errno_get" => ("libc_errno_get", "", "() -> I32"),
                "libc_errno_set" => ("libc_errno_set", "value", "(value: I32) -> Unit"),
                _ => return None,
            };
            Some(Self {
                name,
                operands,
                signature,
            })
        }

        pub fn arity(self) -> usize {
            usize::from(self.name == "libc_errno_set")
        }

        pub fn lower(self, args: &Punctuated<Expr, Token![,]>) -> Expr {
            match self.name {
                "libc_errno_get" => parse_quote!(unsafe { *__llmlang_errno_location() }),
                "libc_errno_set" => {
                    let value = &args[0];
                    // Evaluate the source operand before accessing its current context.
                    parse_quote!({ let value: i32 = #value; unsafe { *__llmlang_errno_location() = value; } })
                }
                _ => parse_quote!(__llmlang_errno_location()),
            }
        }

        pub fn evidence(self) -> Value {
            json!({
                "operation": self.name, "slot_type": "C int",
                "storage": "zero-initialized, address-stable current task slot or OS thread fallback",
            })
        }
    }

    pub(crate) fn primitive(
        package: &Package,
        row: &Value,
        target: native::Target<'_>,
    ) -> Result<Option<Primitive>> {
        let source = row["canonical_body"].as_str().unwrap_or_default();
        if !source.contains(PREFIX) {
            return Ok(None);
        }
        let references = primitive_references(source)?;
        let Some(name) = references.iter().find(|name| name.starts_with(PREFIX)) else {
            return Ok(None);
        };
        let operation = Primitive::named(
            name.strip_prefix(BUILTIN_PREFIX)
                .expect("libc primitive prefix"),
        )
        .ok_or_else(|| validation(format!("unsupported libc primitive {name}")))?;
        let expected_body = format!("{{ {name}({}) }}", operation.operands);
        let expected_signature =
            llmlang_spg::parse_function_signature(&package.manifest, operation.signature)
                .map_err(validation)?
                .typed;
        let provided = changes::contract_identity(
            &package.manifest,
            "function",
            &Value::Null,
            std::iter::empty(),
        )?;
        let identity = changes::function_identity(
            &expected_signature,
            &json!(expected_body),
            &provided,
            native::LINUX_X86_64,
        )?;
        if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
            || package.function_signature(row).map_err(validation)?.typed != expected_signature
            || source != expected_body
            || row["provided_contract_hash"] != provided
            || row["impl_hash"] != identity
        {
            return Err(validation(format!(
                "libc primitive {} requires its exact registered Linux x86-64 declaration",
                operation.name
            )));
        }
        if target != native::LINUX_X86_64 {
            return Err(validation("libc primitives require Linux x86-64"));
        }
        Ok(Some(operation))
    }
}
