//! Lower a package to a temporary Rust translation unit for Linux x86-64.

use super::{
    invalid,
    obligations::{CallsByCaller, ResolvedCall},
    validation, Package, Path, Result, ServerError, BUILTIN,
};
use proc_macro2::{TokenStream, TokenTree};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    path::PathBuf,
    process::Command,
};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Expr, Item, Type,
};

pub(super) fn referenced_builtin(source: &str) -> Result<Option<String>> {
    find_builtin(source, |name| name.starts_with("builtin__"))
}

pub(super) fn uses_source_primitive(source: &str) -> bool {
    primitive_references(source).is_ok_and(|names| {
        names.iter().any(|name| {
            name.strip_prefix("builtin__")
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
                    if name.starts_with("builtin__") {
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

fn find_builtin(source: &str, matches: impl Fn(&str) -> bool) -> Result<Option<String>> {
    Ok(primitive_references(source)?
        .into_iter()
        .find(|name| matches(name)))
}

#[derive(Clone)]
struct Syscall {
    name: String,
    implementation: String,
    number: u16,
    types: Vec<String>,
}

impl Syscall {
    fn symbol(&self) -> syn::Ident {
        format_ident!(
            "llmlang_syscall_{}__{}",
            self.name,
            self.implementation.trim_start_matches("sha256:")
        )
    }
}

#[derive(Clone)]
enum Call {
    Syscall(Syscall),
    Operation(SourceOperation),
    Source {
        implementation: String,
        arity: usize,
        raw_abi: bool,
    },
}

pub(super) fn source_symbol(implementation: &str) -> syn::Ident {
    format_ident!(
        "llmlang_source_{}",
        implementation.trim_start_matches("sha256:")
    )
}

fn native_call(name: &str, package: &Package, row: &Value) -> Result<Syscall> {
    let body = row["canonical_body"]
        .as_str()
        .ok_or_else(|| invalid("expected native syscall source"))?;
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if !identifier(name) || signature["result"] != "AbiResult" {
        return Err(invalid("unsupported native syscall signature"));
    }
    let mut names = Vec::new();
    let mut types = Vec::new();
    let params = signature["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing native parameters"))?;
    if params.len() > 6 {
        return Err(invalid("unsupported syscall arity"));
    }
    for parameter in params {
        let param = parameter["name"]
            .as_str()
            .filter(|param| identifier(param))
            .ok_or_else(|| invalid("invalid native parameter name"))?;
        let kind = parameter["type"]
            .as_str()
            .ok_or_else(|| invalid("missing native parameter type"))?;
        if names.contains(&param) {
            return Err(invalid("duplicate native parameter"));
        }
        names.push(param);
        types.push(kind.to_owned());
    }
    let args = body
        .trim()
        .strip_prefix('{')
        .and_then(|body| body.strip_suffix('}'))
        .and_then(|body| body.trim().strip_prefix("builtin::syscall("))
        .and_then(|body| body.strip_suffix(')'))
        .ok_or_else(|| invalid("expected builtin::syscall in a body-only block"))?;
    let mut args = args.split(',').map(str::trim);
    let number = args
        .next()
        .and_then(|number| number.parse().ok())
        .ok_or_else(|| invalid("invalid syscall number"))?;
    if matches!(number, 15 | 58 | 335) {
        return Err(invalid(
            "syscall requires its dedicated continuation profile",
        ));
    }
    if args.ne(names) {
        return Err(invalid(format!(
            "{name}: syscall operands disagree with signature"
        )));
    }
    Ok(Syscall {
        name: name.into(),
        implementation: row["impl_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing syscall identity"))?
            .into(),
        number,
        types,
    })
}

pub(super) fn is_syscall_wrapper(package_name: &str, row: &Value) -> bool {
    package_name == "linux.syscalls"
        && row["canonical_body"].as_str().is_some_and(|body| {
            body.trim()
                .strip_prefix('{')
                .is_some_and(|body| body.trim_start().starts_with("builtin::syscall("))
        })
}

pub(super) fn matches_syscall(
    package: &Package, row: &Value, name: &str, number: u16,
) -> Result<bool> {
    Ok(native_call(name, package, row)?.number == number)
}

pub(super) fn requires_platform(owner: &str, row: &Value) -> Result<bool> {
    Ok(is_syscall_wrapper(owner, row)
        || (owner == BUILTIN
            && find_builtin(row["canonical_body"].as_str().unwrap_or_default(), |name| {
                name == "builtin__syscall"
            })?
            .is_some()))
}

fn identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    !name.starts_with("builtin__")
        && bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(super) type Target<'a> = (&'a str, &'a str);
pub(super) const LINUX_X86_64: Target<'static> = ("x86_64", "linux");

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub(super) struct InterfacePin {
    pub name: String,
    pub version_hash: String,
    pub interface_hash: String,
    pub required_contract_hash: String,
}

#[derive(Clone)]
pub(super) struct InterfaceBinding {
    pub pin: InterfacePin,
    pub version: String,
    pub implementations: BTreeMap<String, BTreeMap<String, String>>,
}

impl InterfaceBinding {
    pub fn select(
        &self, target @ (arch, os): Target<'_>, functions: &llmlang_spg::Rows,
    ) -> Result<(Target<'_>, &str)> {
        let lookup = |arch: &str, os: &str| -> Result<_> {
            let Some((arch, rows)) = self.implementations.get_key_value(arch) else { return Ok(None) };
            let Some((os, implementation)) = rows.get_key_value(os) else { return Ok(None) };
            let function = functions.get(implementation)
                .ok_or_else(|| validation("unresolved native implementation"))?;
            let scope = llmlang_spg::target_scope(function).map_err(validation)?;
            Ok(llmlang_spg::target_matches(scope, target)
                .then_some(((arch.as_str(), os.as_str()), implementation.as_str())))
        };

        if let Some(exact) = lookup(arch, os)? {
            return Ok(exact);
        }
        match (lookup(arch, "")?, lookup("", os)?) {
            (Some(_), Some(_)) => Err(ServerError::new(
                "AmbiguousBinding",
                format!(
                    "{} at version {} matches both ({arch:?}, \"\") and (\"\", {os:?})",
                    self.pin.name, self.version,
                ),
            )),
            (Some(binding), None) | (None, Some(binding)) => Ok(binding),
            (None, None) => lookup("", "")?.ok_or_else(|| {
                ServerError::new(
                    "MissingImplementation",
                    format!(
                        "{} at version {} has no binding for ({arch}, {os})",
                        self.pin.name, self.version,
                    ),
                )
            }),
        }
    }
}

fn require_function_target(row: &Value, target: Target<'_>) -> Result<()> {
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    if !llmlang_spg::target_matches(scope, target) {
        return Err(ServerError::new("IncompatibleFunctionTarget", format!(
            "function {} declares ({:?}, {:?}) and cannot build for ({}, {})",
            row["impl_hash"].as_str().unwrap_or_default(), scope.0, scope.1, target.0, target.1,
        )));
    }
    Ok(())
}

pub(super) fn check_direct_target(callee: &Value) -> Result<()> {
    let scope = llmlang_spg::target_scope(callee).map_err(validation)?;
    if scope != ("", "") || is_syscall_wrapper("linux.syscalls", callee)
        || requires_platform(super::BUILTIN, callee)? {
        return Err(validation("platform-dependent calls require a binding"));
    }
    Ok(())
}

pub(super) type Catalog = BTreeMap<String, InterfaceBinding>;
pub(super) type CallBindings = BTreeMap<String, std::sync::Arc<Catalog>>;

fn call_spelling(path: &syn::Path) -> String {
    path.segments
        .iter()
        .map(|part| part.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

#[derive(Default)]
struct SourceCalls<'a> {
    names: BTreeSet<String>,
    arities: BTreeMap<String, BTreeSet<usize>>,
    direct: BTreeSet<ResolvedCall>,
    /// The lowered dispatch pins of dynamic slot calls (C10): exact
    /// (provider, required slot contract) pairs the lowering pass emitted.
    dispatch: BTreeSet<(String, String)>,
    error: Option<ServerError>,
    language_version: &'a str,
    structures: Option<&'a super::records::StructureContext>,
    /// Bound-value local names (C04): calls of these names are ordinary
    /// local closure calls and bypass interface resolution.
    locals: BTreeSet<String>,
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
    arity: usize,
    needs_std: bool,
    pub floating: bool,
}

pub(super) fn source_operation(name: &str) -> Option<SourceOperation> {
    use Receiver::{Mutable, MutableSlice, Shared, Slice, Value};
    if let Some(operation) = super::simd::operation(name) {
        return Some(SourceOperation {
            target: format!("llmlang_simd::{}", operation.name),
            receiver: Value,
            arity: operation.arity(),
            needs_std: false,
            floating: false,
        });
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
        floating: false,
    })
}

fn f80_integer_direction(name: &str) -> Option<&str> {
    let (direction, kind) = name.strip_suffix("_f80")?.rsplit_once('_')?;
    if matches!(direction, "from" | "to" | "try_to")
        && super::scalar_source::rust_integer(kind).is_some()
    {
        Some(direction)
    } else {
        None
    }
}

pub(super) fn uses_native_numeric_source(source: &str) -> bool {
    fn scan(tokens: TokenStream) -> bool {
        let nodes: Vec<_> = tokens.into_iter().collect();
        nodes.iter().any(|token| {
            matches!(token, TokenTree::Group(group) if scan(group.stream()))
                || matches!(token, TokenTree::Literal(value) if value.to_string().ends_with("f80"))
        }) || nodes.windows(4).any(|path| {
            matches!(path, [TokenTree::Ident(owner), TokenTree::Punct(first),
                TokenTree::Punct(second), TokenTree::Ident(name)]
                if first.as_char() == ':' && second.as_char() == ':'
                    && ((owner == BUILTIN && f80_integer_direction(&name.to_string()).is_some())
                        || ((owner == BUILTIN || owner == "stdlib")
                            && super::simd::operation(&name.to_string()).is_some())))
        })
    }
    source.parse::<TokenStream>().is_ok_and(scan)
}

pub(super) fn proof_only_float_conversion(row: &Value) -> Result<bool> {
    let Some(source) = row["canonical_body"].as_str() else {
        return Ok(false);
    };
    Ok(primitive_references(source)?.iter().any(|name| {
        name.strip_prefix("builtin__")
            .and_then(f80_integer_direction) == Some("to")
    }))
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
                floating: direction != "try_to",
            });
        }
        let arity = match method {
            "copysign" => 2,
            "abs" | "trunc" | "floor" | "ceil" | "round_ties_even"
            | "from_f32" | "from_f64" | "from_f16" | "from_e4m3fn" | "from_e5m2"
            | "to_f32" | "to_f64" | "to_f16" | "to_e4m3fn" | "to_e5m2" => 1,
            _ => return None,
        };
        return Some(SourceOperation {
            target: format!("F80::{method}"),
            receiver: Receiver::Value,
            arity,
            needs_std: false,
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
        | (true, "from_f32" | "from_f64" | "to_f32" | "to_f64") => {}
        _ => return None,
    }
    Some(SourceOperation {
        target: format!("{kind}::{method}"),
        receiver: Receiver::Value,
        arity: 1,
        needs_std: false,
        floating: true,
    })
}

fn explicit_f80_truncation(expr: &Expr) -> bool {
    match expr {
        Expr::Paren(group) => explicit_f80_truncation(&group.expr),
        Expr::Call(call) => match call.func.as_ref() {
            Expr::Path(path) => matches!(call_spelling(&path.path).as_str(), "libm::trunc_f80" | "libm::truncl"),
            _ => false,
        },
        _ => false,
    }
}

fn direct_pin(call: &syn::ExprCall) -> Result<ResolvedCall> {
    use syn::spanned::Spanned;
    let mut args = call.args.iter();
    Ok(ResolvedCall {
        callee_impl_hash: super::scalar_source::exact_hash(
            args.next(),
            call.span(),
            "implementation",
        )?,
        required_contract_hash: super::scalar_source::exact_hash(
            args.next(),
            call.span(),
            "contract",
        )?,
        binding: None,
        dispatch: None,
    })
}

/// The lowered dispatch pin of one dynamic slot call (C10):
/// `dispatch(provider, contract, arguments…)`. Only the lowering pass
/// spells this form; resolution admits it because it resolves to an exact
/// slot provider of a staged protocol implementation.
fn dispatch_pin(call: &syn::ExprCall) -> Result<(String, String)> {
    use syn::spanned::Spanned;
    let mut args = call.args.iter();
    let provider = super::scalar_source::exact_hash(args.next(), call.span(), "implementation")?;
    let contract = super::scalar_source::exact_hash(args.next(), call.span(), "contract")?;
    Ok((provider, contract))
}

impl VisitMut for SourceCalls<'_> {
    fn visit_attribute_mut(&mut self, _: &mut syn::Attribute) {
        self.error
            .get_or_insert_with(|| invalid("attributes are unsupported in LLMLang source"));
    }

    fn visit_macro_mut(&mut self, _: &mut syn::Macro) {
        self.error
            .get_or_insert_with(|| invalid("macros are unsupported in LLMLang source"));
    }

    fn visit_item_mut(&mut self, _: &mut Item) {
        self.error
            .get_or_insert_with(|| invalid("nested items are unsupported in LLMLang source"));
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        if !matches!(
            expr,
            Expr::Array(_)
                | Expr::Assign(_)
                | Expr::Binary(_)
                | Expr::Block(_)
                | Expr::Break(_)
                | Expr::Call(_)
                | Expr::Cast(_)
                | Expr::Closure(_)
                | Expr::Continue(_)
                | Expr::Field(_)
                | Expr::ForLoop(_)
                | Expr::Group(_)
                | Expr::If(_)
                | Expr::Index(_)
                | Expr::Let(_)
                | Expr::Lit(_)
                | Expr::Loop(_)
                | Expr::Macro(_)
                | Expr::Match(_)
                | Expr::MethodCall(_)
                | Expr::Paren(_)
                | Expr::Path(_)
                | Expr::Range(_)
                | Expr::Reference(_)
                | Expr::Repeat(_)
                | Expr::Return(_)
                | Expr::Struct(_)
                | Expr::Tuple(_)
                | Expr::Unary(_)
                | Expr::While(_)
        ) {
            self.error.get_or_insert_with(|| {
                invalid("expression is outside the LLMLang native source fragment")
            });
        }
        visit_mut::visit_expr_mut(self, expr);
    }

    fn visit_lit_mut(&mut self, literal: &mut syn::Lit) {
        let result = match literal {
            syn::Lit::Float(value) if value.suffix() == "f80" => {
                if llmlang_spg::float_kind(self.language_version, "F80").is_none() {
                    Err("F80 literals require LLMLang 0.5.5.0.0")
                } else {
                    super::f80_literal::encode(value.base10_digits()).map(|_| ())
                }
            }
            syn::Lit::Int(value) if matches!(value.suffix(), "ui8" | "ui16" | "ui32" | "ui64") => {
                Err("unsigned integer literals use u8, u16, u32, or u64 suffixes")
            }
            syn::Lit::Int(value) if value.suffix() == "f80" => {
                Err("F80 literals require a decimal point or an exponent")
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.error.get_or_insert_with(|| invalid(error));
        }
    }

    fn visit_expr_struct_mut(&mut self, record: &mut syn::ExprStruct) {
        let user_record = record.qself.is_none()
            && record
                .path
                .segments
                .iter()
                .all(|segment| matches!(segment.arguments, syn::PathArguments::None))
            && self
                .structures
                .is_some_and(|structures| {
                    structures
                        .resolve(&call_spelling(&record.path))
                        .is_some()
                });
        if !user_record
            && (record.qself.is_some()
                || !(record.path.is_ident("pollfd") || record.path.is_ident("sockaddr_in")))
        {
            self.error.get_or_insert_with(|| {
                invalid("record is outside the LLMLang native source fragment")
            });
        }
        visit_mut::visit_expr_struct_mut(self, record);
    }

    fn visit_type_mut(&mut self, kind: &mut Type) {
        let supported = match kind {
            Type::Path(path) if path.qself.is_none() && path.path.leading_colon.is_none() => {
                if let Some(part) = path
                    .path
                    .segments
                    .first()
                    .filter(|_| path.path.segments.len() == 1)
                {
                    let name = part.ident.to_string();
                    match &part.arguments {
                        syn::PathArguments::None => {
                            llmlang_spg::float_kind(self.language_version, &name).is_some()
                                || llmlang_spg::scalar_integer_kind(&name).is_some()
                                || matches!(
                                    name.as_str(),
                                    "Bool"
                                        | "bool"
                                        | "char"
                                        | "str"
                                        | "i8"
                                        | "i16"
                                        | "i32"
                                        | "i64"
                                        | "u8"
                                        | "u16"
                                        | "u32"
                                        | "u64"
                                        | "Usize"
                                        | "ExitStatus"
                                        | "AbiResult"
                                        | "IoResult"
                                        | "LaunchArgs"
                                        | "String"
                                        | "CString"
                                        | "pollfd"
                                        | "sockaddr"
                                        | "sockaddr_in"
                                )
                        }
                        syn::PathArguments::AngleBracketed(_)
                            if llmlang_spg::is_simd_constructor(&name) =>
                        {
                            let spelling = kind.to_token_stream().to_string().replace(' ', "");
                            llmlang_spg::simd_type(self.language_version, &spelling).is_some()
                        }
                        syn::PathArguments::AngleBracketed(args) => {
                            let arity = match name.as_str() {
                                "Vec" | "Option" | "MutPtr" => 1,
                                "Result" => 2,
                                _ => 0,
                            };
                            arity != 0
                                && args.args.len() == arity
                                && args
                                    .args
                                    .iter()
                                    .all(|arg| matches!(arg, syn::GenericArgument::Type(_)))
                        }
                        _ => false,
                    }
                } else {
                    false
                }
            }
            Type::Array(_)
            | Type::Group(_)
            | Type::Infer(_)
            | Type::Paren(_)
            | Type::Reference(_)
            | Type::Slice(_)
            | Type::Tuple(_) => true,
            _ => false,
        };
        if !supported {
            self.error.get_or_insert_with(|| {
                invalid("type is outside the LLMLang native source fragment")
            });
        }
        visit_mut::visit_type_mut(self, kind);
    }

    fn visit_expr_method_call_mut(&mut self, call: &mut syn::ExprMethodCall) {
        self.error.get_or_insert_with(|| {
            invalid(format!(
                "unsupported LLMLang method {}. Use a builtin interface",
                call.method
            ))
        });
        visit_mut::visit_expr_method_call_mut(self, call);
    }

    fn visit_expr_path_mut(&mut self, path: &mut syn::ExprPath) {
        let error_variant = path.qself.is_none()
            && path.path.leading_colon.is_none()
            && matches!(
                call_spelling(&path.path).as_str(),
                "LlmlangError::ArithmeticOverflow"
                    | "LlmlangError::DivisionByZero"
                    | "LlmlangError::InvalidInput"
            );
        if (path.qself.is_some()
            || path.path.leading_colon.is_some()
            || path.path.segments.len() > 1)
            && !error_variant
        {
            self.error.get_or_insert_with(|| {
                invalid(format!(
                    "qualified value path is outside LLMLang: {}",
                    call_spelling(&path.path)
                ))
            });
        }
        visit_mut::visit_expr_path_mut(self, path);
    }

    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        if let Expr::Path(path) = call.func.as_ref() {
            let name = call_spelling(&path.path);
            if let Some(direction) = name.strip_prefix("builtin::").and_then(f80_integer_direction)
            {
                if direction != "from" && !call.args.first().is_some_and(explicit_f80_truncation) {
                    self.error.get_or_insert_with(|| invalid(
                        "F80 to integer conversion requires an explicit libm::trunc_f80(value) or libm::truncl(value) argument",
                    ));
                }
            }
            let bound_local = path.qself.is_none()
                && path.path.leading_colon.is_none()
                && path.path.get_ident().is_some_and(|ident| self.locals.contains(&ident.to_string()));
            if path.qself.is_some()
                || path.path.leading_colon.is_some()
                || (name != "builtin__size_of"
                    && path
                        .path
                        .segments
                        .iter()
                        .any(|part| !part.arguments.is_empty()))
            {
                self.error
                    .get_or_insert_with(|| invalid("LLMLang calls require a direct source name"));
            }
            if name == "call" {
                match direct_pin(call) {
                    Ok(pin) => {
                        self.direct.insert(pin);
                    }
                    Err(error) => {
                        self.error.get_or_insert(error);
                    }
                }
            } else if name == super::dispatch::DISPATCH {
                // The reserved lowered dispatch pin of a dynamic slot call
                // (C10). Only the lowering pass spells this form; it never
                // joins the interface resolution or the plain call edges.
                match dispatch_pin(call) {
                    Ok(pin) => {
                        self.dispatch.insert(pin);
                    }
                    Err(error) => {
                        self.error.get_or_insert(error);
                    }
                }
            } else if bound_local {
                // A bound method value invoked in place (C04): the lowering
                // pass produced this local closure call.
            } else if matches!(name.as_str(), "Some" | "Ok" | "Err") {
                if call.args.len() != 1 {
                    self.error
                        .get_or_insert_with(|| invalid(format!("{name} requires one argument")));
                }
            } else {
                self.arities
                    .entry(name.clone())
                    .or_default()
                    .insert(call.args.len());
                self.names.insert(name);
            }
            // The callee path itself is checked by the binding resolver;
            // multi-segment callees resolve as qualified interface names for
            // structure editions (the inline checks above reject the
            // remaining path shapes), and single-segment callees keep the
            // plain path check.
            for attr in &mut call.attrs {
                self.visit_attribute_mut(attr);
            }
            if let Expr::Path(path) = call.func.as_mut() {
                if path.path.segments.len() == 1 {
                    visit_mut::visit_expr_path_mut(self, path);
                }
            }
            for argument in &mut call.args {
                self.visit_expr_mut(argument);
            }
            return;
        }
        self.error
            .get_or_insert_with(|| invalid("LLMLang calls require a direct source name"));
        visit_mut::visit_expr_call_mut(self, call);
    }
}

fn source_calls<'a>(
    owner: &str,
    package: &'a Package,
    row: &Value,
    structures: Option<&'a super::records::StructureContext>,
    source: &str,
    locals: &BTreeSet<String>,
) -> Result<SourceCalls<'a>> {
    let mut calls = SourceCalls {
        language_version: &package.manifest.language_version,
        structures,
        locals: locals.clone(),
        ..SourceCalls::default()
    };
    if is_syscall_wrapper(owner, row) {
        // Some ABI operand names are reserved Rust words.
        calls.names.insert("builtin::syscall".into());
        if source.trim() == "{\n    builtin::syscall(15); builtin::trap()\n}" {
            calls.names.insert("builtin::trap".into());
        }
    } else {
        let mut body: syn::Block = syn::parse_str(source).map_err(validation)?;
        calls.visit_block_mut(&mut body);
    }
    if let Some(error) = calls.error.take() {
        return Err(error);
    }
    Ok(calls)
}

/// The lowered C04 operation forms of one native-path body: the rewritten
/// source text plus the callable bound-value local names. Structure editions
/// rewrite dot calls and bound method values through the resolved operation
/// catalog; earlier editions keep the body byte-for-byte. Syscall wrappers
/// carry no record forms and stay untouched.
fn prepared_body(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
    target: Target<'_>,
    structures: Option<&super::records::StructureContext>,
) -> Result<(String, BTreeSet<String>)> {
    let Some(source) = row["canonical_body"].as_str() else {
        return Err(invalid("native implementation requires plain source"));
    };
    let Some(context) = structures else {
        return Ok((source.to_owned(), BTreeSet::new()));
    };
    if is_syscall_wrapper(owner, row) {
        return Ok((source.to_owned(), BTreeSet::new()));
    }
    let caller = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing implementation identity"))?;
    let signature = package
        .function_signature(row)
        .map_err(validation)?
        .typed;
    super::operations::lower_operations(
        context,
        package,
        bindings,
        caller,
        &signature,
        target,
        source,
    )
}

fn interface_calls<'a>(
    names: BTreeSet<String>,
    catalog: &'a Catalog,
) -> Result<BTreeMap<String, &'a InterfaceBinding>> {
    names
        .into_iter()
        .filter(|name| !name.starts_with("builtin__"))
        // C07: the reserved managed-region primitives are edition-level
        // source forms, not interface bindings.
        .filter(|name| !super::regions::is_primitive(name))
        .map(|name| {
            let mut matches = catalog.values().filter(|binding| {
                let (namespace, symbol) = binding.pin.name.rsplit_once('.').unwrap();
                name == binding.pin.name.replace('.', "::")
                    || (namespace != BUILTIN && name == symbol)
            });
            let binding = matches.next().ok_or_else(|| {
                invalid(format!(
                    "call is outside the native profile or has no interface: {name}"
                ))
            })?;
            if matches.next().is_some() {
                return Err(invalid(format!("ambiguous native interface call {name}")));
            }
            Ok((name, binding))
        })
        .collect()
}

pub(super) fn implementation_identity(
    owner: &str,
    package: &Package,
    row: &Value,
    catalog: &Catalog,
) -> Result<String> {
    let calls = interface_calls(
        source_calls(owner, package, row, None, row["canonical_body"].as_str().unwrap_or_default(), &BTreeSet::new())?.names,
        catalog,
    )?;
    let mut material = json!({
        "typed_signature": package.function_signature(row).map_err(validation)?.typed,
        "canonical_body": row["canonical_body"],
        "provided_contract_hash": row["provided_contract_hash"],
        "interface_calls": calls.iter().map(|(name, binding)| (name, &binding.pin)).collect::<BTreeMap<_, _>>(),
    });
    let (arch, os) = llmlang_spg::target_scope(row).map_err(validation)?;
    if !arch.is_empty() || !os.is_empty() {
        material["arch"] = json!(arch);
        material["os"] = json!(os);
    }
    Ok(format!(
        "sha256:{}",
        super::hash(&("llmlang-native-source-impl/v2", material))?
    ))
}

fn resolve_source(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
    target: Target<'_>,
    structures: Option<&super::records::StructureContext>,
) -> Result<(
    BTreeMap<String, Call>,
    BTreeSet<ResolvedCall>,
    BTreeSet<super::dispatch::DispatchCall>,
)> {
    let catalog = bindings
        .get(row["impl_hash"].as_str().unwrap())
        .ok_or_else(|| validation("missing native interface catalog"))?;
    let mut calls = BTreeMap::new();
    let (rewritten, locals) = prepared_body(owner, package, row, bindings, target, structures)?;
    let source = source_calls(owner, package, row, structures, &rewritten, &locals)?;
    let mut resolved = source.direct;
    for pin in &resolved {
        let callee = package.tables["functions"]
            .get(&pin.callee_impl_hash)
            .ok_or_else(|| validation("missing direct callee"))?;
        if super::primitive_contracts::operation(package, callee, target)?.is_some() {
            return Err(validation("source builtins require an interface binding"));
        }
        check_direct_target(callee)?;
        let required = package.tables["contracts"]
            .get(&pin.required_contract_hash)
            .ok_or_else(|| validation("missing required direct call contract"))?;
        if required["contract_kind"] != "function" {
            return Err(validation("direct call requires a function contract"));
        }
    }
    // The lowered dynamic slot calls (C10): every dispatch pin resolves to
    // the exact slot provider of one staged protocol implementation, and
    // its metadata carries the protocol, slot, implementation identity, and
    // receiver revision the candidate obligations scope to. The selected
    // provider joins the build's callees but not the plain call edges: the
    // candidate obligations cover it per reachable provider.
    let mut dispatch = BTreeSet::new();
    for (provider, contract) in &source.dispatch {
        let function = package.tables["functions"]
            .get(provider)
            .ok_or_else(|| validation("the dispatch pin does not resolve to a provider"))?;
        check_direct_target(function)?;
        let contract_row = package.tables["contracts"]
            .get(contract)
            .ok_or_else(|| validation("the dispatch pin does not resolve to a contract"))?;
        if contract_row["contract_kind"] != "function" {
            return Err(validation("a dispatch pin requires a function contract"));
        }
        let mut matches = BTreeSet::new();
        for impl_row in package
            .tables
            .get("protocol_implementations")
            .map(|rows| rows.values())
            .into_iter()
            .flatten()
        {
            let (Some(protocol_hash), Some(protocol_impl_hash), Some(struct_impl_hash)) = (
                impl_row["protocol_hash"].as_str(),
                impl_row["protocol_impl_hash"].as_str(),
                impl_row["struct_impl_hash"].as_str(),
            ) else {
                continue;
            };
            for slot_provider in impl_row["providers"].as_array().into_iter().flatten() {
                if slot_provider["impl_hash"].as_str() != Some(provider.as_str()) {
                    continue;
                }
                let Some(slot) = slot_provider["slot"].as_str() else {
                    continue;
                };
                let slot_contract =
                    super::dispatch::slot_public_contract(package, protocol_hash, slot)?;
                if slot_contract.trim_start_matches("sha256:")
                    != contract.trim_start_matches("sha256:")
                {
                    return Err(validation(
                        "the dispatch pin's required contract is not the slot's public contract",
                    ));
                }
                matches.insert(super::dispatch::DispatchCall {
                    protocol_hash: protocol_hash.to_owned(),
                    protocol_impl_hash: protocol_impl_hash.to_owned(),
                    struct_impl_hash: struct_impl_hash.to_owned(),
                    slot: slot.to_owned(),
                    provider: provider.clone(),
                    required_contract_hash: slot_contract,
                });
            }
        }
        // One provider may serve the same slot in several implementations
        // (callable compatibility fixes the receiver revision and the slot
        // contract, so every match agrees on the protocol, slot, and
        // receiver); the resolution picks the smallest implementation
        // identity deterministically, and the candidate obligations carry
        // each implementation's own scoping identity.
        let Some(call) = matches.pop_first() else {
            return Err(validation(
                "the dispatch pin does not resolve to an exact slot provider",
            ));
        };
        dispatch.insert(call);
    }
    for (source_name, binding) in interface_calls(source.names, catalog)? {
        let ((binding_arch, binding_os), implementation) = binding.select(target, &package.tables["functions"])?;
        let (namespace, name) = binding.pin.name.rsplit_once('.').unwrap();
        let contract = &binding.pin.required_contract_hash;
        let callee = package.tables["functions"]
            .get(implementation)
            .ok_or_else(|| invalid("unresolved native implementation"))?;
        let signature = package
            .function_signature(callee)
            .map_err(validation)?
            .typed;
        let call = if is_syscall_wrapper(namespace, callee) {
            Call::Syscall(native_call(name, package, callee)?)
        } else if let Some(operation) = super::primitive_contracts::operation(package, callee, target)? {
            if source.arities[&source_name]
                .iter()
                .any(|count| *count != operation.arity)
            {
                return Err(validation(format!(
                    "{source_name}: wrong builtin argument count"
                )));
            }
            Call::Operation(operation)
        } else if callee["canonical_body"]
            .as_str()
            .is_some_and(uses_source_primitive)
        {
            return Err(validation(format!(
                "no registered source operation for {source_name}"
            )));
        } else {
            let params = signature["parameters"]
                .as_array()
                .ok_or_else(|| invalid("missing native parameters"))?;
            Call::Source {
                implementation: implementation.into(),
                arity: params.len(),
                raw_abi: signature["result"] == "AbiResult",
            }
        };
        calls.insert(source_name, call);
        resolved.insert(ResolvedCall {
            callee_impl_hash: implementation.into(),
            required_contract_hash: contract.clone(),
            binding: Some(super::obligations::ResolvedBinding {
                target_arch: target.0.into(),
                target_os: target.1.into(),
                binding_arch: binding_arch.into(),
                binding_os: binding_os.into(),
                interface: binding.pin.clone(),
            }),
            dispatch: None,
        });
    }
    Ok((calls, resolved, dispatch))
}

fn authoring_resolution(
    owner: &str, package: &Package, row: &Value, bindings: &CallBindings,
    structures: Option<&super::records::StructureContext>,
) -> Result<(
    Target<'static>,
    BTreeSet<ResolvedCall>,
    BTreeSet<super::dispatch::DispatchCall>,
)> {
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    let mut missing = None;
    for target in llmlang_spg::BUILD_TARGETS.iter().copied()
        .filter(|&target| llmlang_spg::target_matches(scope, target))
    {
        match resolve_source(owner, package, row, bindings, target, structures) {
            Ok((_, calls, dispatch)) => return Ok((target, calls, dispatch)),
            Err(error) if error.code == "MissingImplementation" => {
                missing.get_or_insert(error);
            }
            Err(error) => return Err(error),
        }
    }
    Err(missing.unwrap_or_else(|| validation("function has no registered target")))
}

/// The resolved calls and the dynamic dispatch metadata of one function
/// body under the authoring resolution (C10). The dispatch calls carry the
/// exact protocol, slot, implementation identity, and required slot
/// contract per lowered slot invocation.
pub(super) fn resolved_calls(
    owner: &str, package: &Package, row: &Value, bindings: &CallBindings,
    structures: Option<&super::records::StructureContext>,
) -> Result<(
    BTreeSet<ResolvedCall>,
    BTreeSet<super::dispatch::DispatchCall>,
)> {
    let (_, calls, dispatch) = authoring_resolution(owner, package, row, bindings, structures)?;
    Ok((calls, dispatch))
}

pub(super) fn proof_call_names(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
) -> Result<BTreeMap<String, (String, String)>> {
    let hash = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing implementation hash"))?;
    let catalog = bindings
        .get(hash)
        .ok_or_else(|| validation("missing native interface catalog"))?;
    let source = source_calls(owner, package, row, None, row["canonical_body"].as_str().unwrap_or_default(), &BTreeSet::new())?;
    let (target, _, _) = authoring_resolution(owner, package, row, bindings, None)?;
    interface_calls(source.names, catalog)?
        .into_iter()
        .map(|(name, binding)| {
            let (_, implementation) = binding.select(target, &package.tables["functions"])?;
            Ok((
                name,
                (
                    implementation.into(),
                    binding.pin.required_contract_hash.clone(),
                ),
            ))
        })
        .collect()
}

#[derive(Default)]
struct RuntimeRequirements {
    builtins: BTreeSet<String>,
    requires_std: bool,
}

impl RuntimeRequirements {
    fn freestanding(&self) -> bool {
        !self.requires_std
            && self.builtins.contains("builtin__syscall")
            && self.builtins.iter().all(|name| {
                matches!(
                    name.as_str(),
                    "builtin__syscall"
                        | "builtin__size_of"
                        | "builtin__sockaddr_in_loopback"
                        | "builtin__write_utf8"
                )
            })
    }
}

struct Lower<'a, 'b, 'c> {
    calls: &'a BTreeMap<String, Call>,
    used: BTreeSet<String>,
    requirements: &'a mut RuntimeRequirements,
    language_version: &'a str,
    emitter: Option<&'b mut StructureEmitter<'c>>,
    /// Bound-value local names (C04): their calls stay ordinary local
    /// closure calls in the emitted Rust.
    locals: BTreeSet<String>,
    error: Option<ServerError>,
}

/// The emitted spelling of a source parameter named `self`: the receiver
/// keyword renames to the compiler-reserved prefix, and the body's `self`
/// expressions rename to the same spelling. The record checker rejects
/// source locals and parameters under the `llmlang_` prefix, so the rename
/// cannot collide.
fn parameter_ident(name: &str) -> Result<syn::Ident> {
    if name == "self" {
        return syn::parse_str("llmlang_self").map_err(validation);
    }
    syn::parse_str(name).map_err(validation)
}

/// Collects the exact structure revisions a translation unit needs: every
/// structure named by a lowered signature or a record literal, transitively
/// through nested members.
struct StructureEmitter<'a> {
    context: &'a super::records::StructureContext,
    reachable: BTreeMap<String, String>,
}

impl StructureEmitter<'_> {
    fn record(&mut self, hash: &str) -> Result<syn::Ident> {
        let declaration = self.context.declaration(hash)?;
        self.reachable
            .entry(hash.to_owned())
            .or_insert_with(|| declaration.name.clone());
        Ok(super::records::structure_symbol(hash))
    }
}

impl Lower<'_, '_, '_> {
    fn reject(&mut self, message: impl Into<String>) {
        if self.error.is_none() {
            self.error = Some(invalid(message));
        }
    }

    fn word(&mut self, kind: &str, arg: &Expr) -> Expr {
        if matches!(arg, Expr::Path(path) if path.path.is_ident("null")) {
            return parse_quote!(0usize);
        }
        let kind = kind
            .strip_prefix("Nullable<")
            .and_then(|s| s.strip_suffix('>'))
            .unwrap_or(kind);
        match kind {
            kind if llmlang_spg::scalar_integer_kind(kind).is_some()
                || kind == "Usize" =>
            {
                parse_quote!((#arg) as usize)
            }
            "CString" => {
                if matches!(arg, Expr::MethodCall(call) if call.method == "as_ptr") {
                    parse_quote!((#arg) as usize)
                } else {
                    parse_quote!((#arg).as_ptr() as usize)
                }
            }
            kind if [
                "ConstPtr<",
                "MutPtr<",
                "NulTerminatedArray<",
                "ReadBuffer<",
                "WriteBuffer<",
            ]
            .iter()
            .any(|prefix| kind.starts_with(prefix)) =>
            {
                parse_quote!((#arg) as *const _ as *const u8 as usize)
            }
            _ => {
                self.reject(format!("unsupported syscall parameter type {kind}"));
                parse_quote!(0usize)
            }
        }
    }
}

impl VisitMut for Lower<'_, '_, '_> {
    fn visit_attribute_mut(&mut self, _: &mut syn::Attribute) {
        self.reject("attributes are unsupported in native source");
    }
    fn visit_macro_mut(&mut self, _: &mut syn::Macro) {
        self.reject("macros are unsupported in native source");
    }
    fn visit_item_mut(&mut self, _: &mut Item) {
        self.reject("nested items are unsupported in native source");
    }

    fn visit_type_mut(&mut self, kind: &mut Type) {
        if let Some(emitter) = self.emitter.as_deref_mut() {
            // Deferred record declarations name their structure in the body;
            // resolve the spelling to the translation-unit symbol.
            if let Type::Path(path) = kind {
                if path.qself.is_none() && path.path.leading_colon.is_none() {
                    let spelling = path
                        .path
                        .segments
                        .iter()
                        .map(|segment| segment.ident.to_string())
                        .collect::<Vec<_>>()
                        .join("::");
                    if let Some(hash) = emitter.context.resolve(&spelling) {
                        match emitter.record(&hash) {
                            Ok(ident) => *kind = parse_quote!(#ident),
                            Err(error) => self.reject(error.to_string()),
                        }
                        return;
                    }
                }
            }
        }
        if let Type::Path(path) = kind {
            if let Some(name) = path.path.get_ident().filter(|_| path.qself.is_none()) {
                let spelling = name.to_string();
                let lowered = llmlang_spg::scalar_integer_kind(&spelling)
                    .and_then(super::scalar_source::rust_integer)
                    .or_else(|| {
                        let lowered = match spelling.as_str() {
                            "Bool" => Some("bool"),
                            name => llmlang_spg::float_kind(self.language_version, name),
                        };
                        lowered.map(|target| syn::Ident::new(target, name.span()))
                    });
                if let Some(lowered) = lowered {
                    *kind = parse_quote!(#lowered);
                }
            }
        }
        visit_mut::visit_type_mut(self, kind);
    }

    fn visit_expr_struct_mut(&mut self, record: &mut syn::ExprStruct) {
        if let Some(emitter) = self.emitter.as_deref_mut() {
            let name = call_spelling(&record.path);
            if let Some(hash) = emitter.context.resolve(&name) {
                match emitter.record(&hash) {
                    Ok(ident) => record.path = parse_quote!(#ident),
                    Err(error) => self.reject(error.to_string()),
                }
            }
        }
        visit_mut::visit_expr_struct_mut(self, record);
    }

    fn visit_path_mut(&mut self, path: &mut syn::Path) {
        if path.segments.first().is_some_and(|segment| {
            matches!(
                segment.ident.to_string().as_str(),
                "std" | "Vec" | "String" | "CString" | "LaunchArgs"
            )
        }) {
            self.requirements.requires_std = true;
        }
        visit_mut::visit_path_mut(self, path);
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        // A receiver parameter named `self` renames to the reserved
        // spelling, which the parameter declaration above spells the same
        // way.
        if let Expr::Path(path) = expr {
            if path.qself.is_none() && path.path.is_ident("self") {
                path.path = parse_quote!(llmlang_self);
                return;
            }
        }
        visit_mut::visit_expr_mut(self, expr);

        if let Expr::Lit(literal) = expr {
            if let syn::Lit::Float(value) = &literal.lit {
                if value.suffix() == "f80" {
                    match super::f80_literal::encode(value.base10_digits()) {
                        Ok((exponent, significand)) => {
                            *expr = parse_quote!(F80::from_words(#exponent, #significand));
                        }
                        Err(error) => self.reject(error),
                    }
                    return;
                }
            }
        }
        if matches!(expr, Expr::Unsafe(_) | Expr::Verbatim(_)) {
            self.reject("unsupported native source expression");
            return;
        }
        if let Expr::Array(array) = expr {
            for value in &mut array.elems {
                if matches!(value, Expr::Path(path) if path.path.is_ident("null")) {
                    *value = parse_quote!(core::ptr::null::<core::ffi::c_char>());
                } else if matches!(value, Expr::Lit(literal) if matches!(literal.lit, syn::Lit::CStr(_)))
                {
                    *value = parse_quote!((#value).as_ptr());
                }
            }
        }
        if let Expr::Cast(cast) = expr {
            if matches!(cast.ty.as_ref(), Type::Path(path) if path.path.segments.last().is_some_and(|segment| segment.ident == "MutPtr"))
            {
                let ty = &cast.ty;
                let value = &cast.expr;
                *expr = parse_quote!((#value as *mut _) as #ty);
            }
        }
        let Expr::Call(call) = expr else { return };
        let Expr::Path(ref callee) = *call.func else {
            self.reject("native source requires direct calls");
            return;
        };
        let name = call_spelling(&callee.path);
        if callee.qself.is_none()
            && callee.path.get_ident().is_some_and(|ident| self.locals.contains(&ident.to_string()))
        {
            // A bound method value call: the local closure is already the
            // ordinary target form.
            return;
        }
        if let Some(Call::Operation(operation)) = self.calls.get(&name) {
            if call.args.len() != operation.arity {
                self.reject(format!("{name}: wrong builtin argument count"));
                return;
            }
            self.used.insert(name);
            self.requirements.requires_std |= operation.needs_std;
            *expr = operation.lower(&call.args);
            return;
        }
        if name == "call" {
            match direct_pin(call) {
                Ok(pin) => {
                    let target = source_symbol(&pin.callee_impl_hash);
                    let arguments = call.args.iter().skip(2);
                    *expr = parse_quote!(#target(#(#arguments),*));
                }
                Err(error) => {
                    self.error.get_or_insert(error);
                }
            }
            return;
        }
        if name == super::dispatch::DISPATCH {
            // The lowered dynamic slot call (C10): the exact provider code
            // and the instance receiver spelled in the arguments. The
            // selection is per handle, so each dispatch site emits a direct
            // call to one provider; no slot table or function pointer
            // exists in the emitted form.
            match dispatch_pin(call) {
                Ok((provider, _contract)) => {
                    let target = source_symbol(&provider);
                    let arguments = call.args.iter().skip(2);
                    *expr = parse_quote!(#target(#(#arguments),*));
                }
                Err(error) => {
                    self.error.get_or_insert(error);
                }
            }
            return;
        }
        if let Some(Call::Source {
            implementation,
            arity,
            raw_abi,
        }) = self.calls.get(&name)
        {
            if call.args.len() != *arity {
                self.reject(format!("{name}: wrong native argument count"));
                return;
            }
            self.used.insert(name);
            let symbol = source_symbol(implementation);
            if *raw_abi {
                let args = &call.args;
                *expr = parse_quote!(unsafe { #symbol(#args) });
            } else {
                call.func = Box::new(parse_quote!(#symbol));
            }
            return;
        }
        if let Some(Call::Syscall(native)) = self.calls.get(&name).cloned() {
            if call.args.len() != native.types.len() {
                self.reject(format!("{name}: wrong native argument count"));
                return;
            }
            self.used.insert(name);
            if native.name == "pipe2" {
                if let Some(Expr::Reference(reference)) = call.args.first_mut() {
                    if let Expr::Index(indexed) = reference.expr.as_ref() {
                        if matches!(indexed.index.as_ref(), Expr::Lit(lit) if matches!(&lit.lit, syn::Lit::Int(n) if n.base10_digits() == "0"))
                        {
                            let base = &indexed.expr;
                            let source: Expr = parse_quote!((#base).as_mut_ptr());
                            call.args[0] = source;
                        }
                    }
                }
            }
            let words: Vec<_> = native
                .types
                .iter()
                .zip(&call.args)
                .map(|(kind, arg)| self.word(kind, arg))
                .collect();
            let func = native.symbol();
            *expr = parse_quote!(unsafe { #func(#(#words),*) });
            return;
        }
        if let Some(operation) = name.strip_prefix("builtin__").and_then(source_operation) {
            if call.args.len() != operation.arity {
                self.reject(format!("{name}: wrong primitive argument count"));
                return;
            }
            self.requirements.requires_std |= operation.needs_std;
            *expr = operation.lower(&call.args);
            return;
        }
        if name.starts_with("builtin__") {
            self.requirements.builtins.insert(name.clone());
        }
        let sqrt_type = match name.as_str() {
            "builtin__sqrt_f80" => Some("F80"),
            "builtin__sqrt_f64" => Some("f64"),
            "builtin__sqrt_f32" => Some("f32"),
            "builtin__sqrt_f16" => Some("F16"),
            "builtin__sqrt_e4m3fn" => Some("F8E4M3FN"),
            "builtin__sqrt_e5m2" => Some("F8E5M2"),
            _ => None,
        };
        if let (Some(kind), 1) = (sqrt_type, call.args.len()) {
            let kind = format_ident!("{kind}");
            call.func = Box::new(parse_quote!(#kind::sqrt));
            return;
        }
        match name.as_str() {
            "Some" | "Ok" | "Err" if call.args.len() == 1 => {}
            "builtin__size_of" if call.args.is_empty() => {
                let generics = &callee.path.segments.last().unwrap().arguments;
                call.func = Box::new(parse_quote!(core::mem::size_of #generics));
            }
            "builtin__trap" if call.args.is_empty() => {
                *expr = parse_quote!(std::process::abort());
            }
            "builtin__cstring_from_bytes" if call.args.len() == 1 => {
                let arg = &call.args[0];
                *expr = parse_quote!(CString::new(#arg));
            }
            "builtin__errno_message" if call.args.len() == 1 => {
                call.func = Box::new(parse_quote!(errno_message));
            }
            "builtin__sockaddr_in_loopback" if call.args.len() == 1 => {
                call.func = Box::new(parse_quote!(sockaddr_in::loopback));
            }
            "builtin__syscall" if call.args.len() == 7 => {
                let mut args = call.args.iter();
                let number = args.next().unwrap();
                *expr = parse_quote!(unsafe { invoke_syscall(#number, [#(#args),*]) });
            }
            "builtin__write_utf8" if call.args.len() == 2 => {
                call.func = Box::new(parse_quote!(write_utf8));
            }
            _ if super::regions::is_primitive(&name) => self.reject(format!(
                "the managed-region primitive {name} has no target lowering in this edition; the scoped mutex of a managed region is a declared runtime boundary (ADR-040 style), so a build of its update protocol is rejected"
            )),
            _ => self.reject(format!(
                "call is outside the native profile or has no pin: {name}"
            )),
        }
    }
}

impl SourceOperation {
    fn lower(&self, args: &syn::punctuated::Punctuated<Expr, syn::Token![,]>) -> Expr {
        if let ("llmlang_simd::simd_shuffle_i32x4" | "llmlang_simd::simd_shufps_bits_i32x4",
                Some(Expr::Lit(control))) = (self.target.as_str(), args.last())
        {
            if let syn::Lit::Int(value) = &control.lit {
                if matches!(value.suffix(), "" | "u8") {
                    if let Ok(control) = value.base10_parse::<u8>() {
                        let control = i32::from(control);
                        let native: Expr = syn::parse_str(&format!("{}_const", self.target)).unwrap();
                        let operands = args.iter().take(args.len() - 1);
                        return parse_quote!(#native::<#control>(#(#operands),*));
                    }
                }
            }
        }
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

pub(super) struct Output {
    pub source: String,
    pub executable: bool,
    freestanding: bool,
    pub exports: Value,
    pub calls: CallsByCaller,
    /// Exact structure revisions the translation unit defines, sorted.
    pub structures: Vec<String>,
    /// The staged layout descriptors of the c-representation structures,
    /// keyed by declared name; empty for the default representation.
    pub structure_layouts: Value,
    /// The dynamic dispatch metadata of the reachable callees, per caller
    /// (C10): the exact protocol, slot, implementation identity, receiver
    /// revision, selected provider, and required slot contract of every
    /// lowered dynamic call. Hash-only identities; no native addresses.
    pub dispatch: BTreeMap<String, BTreeSet<super::dispatch::DispatchCall>>,
    /// The reachable protocol implementations whose slot providers the
    /// artifact retains, keyed by implementation identity. An
    /// implementation no handle selects is absent: its providers are never
    /// emitted (the reachability rule of ADR-054).
    pub protocol_implementations: Value,
}

fn lower_body(
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
    target: Target<'_>,
    syscalls: &mut BTreeMap<syn::Ident, Syscall>,
    pending: &mut BTreeSet<String>,
    requirements: &mut RuntimeRequirements,
    emitter: Option<&mut StructureEmitter<'_>>,
) -> Result<(
    syn::Block,
    BTreeSet<ResolvedCall>,
    BTreeSet<super::dispatch::DispatchCall>,
)> {
    require_function_target(row, target)?;
    if row["canonical_body"].as_str().is_some_and(|source| {
        primitive_references(source).is_ok_and(|names| names.iter().any(|name| {
            name.strip_prefix("builtin__").and_then(super::simd::operation).is_some()
        }))
    }) && super::primitive_contracts::operation(package, row, target)?.is_none()
    {
        return Err(validation("SIMD lowering requires an exact registered primitive wrapper"));
    }
    if super::scalar_source::supported_signature(package, row) {
        let body = super::scalar_source::body(package, row)?;
        let mut resolved = BTreeSet::new();
        super::obligations::collect_pins(&body, &mut resolved);
        for call in &resolved {
            let callee = &package.tables["functions"][&call.callee_impl_hash];
            check_direct_target(callee)?;
            require_function_target(callee, target)?;
        }
        pending.extend(resolved.iter().map(|call| call.callee_impl_hash.clone()));
        return Ok((super::scalar_source::compile(&body)?, resolved, BTreeSet::new()));
    }
    let (calls, resolved, dispatch) = resolve_source("", package, row, bindings, target, emitter.as_ref().map(|emitter| emitter.context))?;
    // The emitter sees the same lowered operation forms the resolution saw:
    // dot calls are already qualified calls and bound values are already
    // local closures, so the whitelist admission and the emitted Rust agree.
    let (source, locals) = prepared_body("", package, row, bindings, target, emitter.as_ref().map(|emitter| emitter.context))?;
    let mut body = syn::parse_str(&source).map_err(validation)?;
    let mut lower = Lower {
        calls: &calls,
        used: BTreeSet::new(),
        requirements,
        language_version: &package.manifest.language_version,
        emitter,
        locals,
        error: None,
    };
    lower.visit_block_mut(&mut body);
    if let Some(error) = lower.error {
        return Err(error);
    }
    if lower.used.len() != calls.len() {
        return Err(invalid("unused pin in native implementation"));
    }
    for call in calls.into_values() {
        match call {
            Call::Operation(_) => {}
            Call::Syscall(call) => {
                syscalls.insert(call.symbol(), call);
            }
            Call::Source { implementation, .. } => {
                pending.insert(implementation);
            }
        }
    }
    pending.extend(
        resolved
            .iter()
            .filter(|call| call.binding.is_none())
            .map(|call| call.callee_impl_hash.clone()),
    );
    // The exact providers of dynamic slot calls join the reachable callees
    // (C10); an implementation no handle selects stays out of the artifact.
    pending.extend(dispatch.iter().map(|call| call.provider.clone()));
    Ok((body, resolved, dispatch))
}

/// The Rust type of one signature type slot, including the record forms:
/// an exact structure reference lowers to the translation-unit struct, and a
/// borrow descriptor lowers to a shared or exclusive reference (parameter
/// positions only).
fn lowered_type(
    emitter: Option<&mut StructureEmitter<'_>>,
    version: &str,
    kind: &Value,
    parameter: bool,
) -> Result<Type> {
    // Borrow descriptors first: a two-key borrow object is not a structure
    // reference, and the reference check rejects it outright.
    if let Some(fields) = kind.as_object().filter(|fields| fields.len() == 2) {
        if let (Some(mode), Some(inner)) =
            (fields.get("borrow").and_then(Value::as_str), fields.get("type"))
        {
            if !parameter {
                return Err(invalid("borrowed record results are outside this slice"));
            }
            let emitter = emitter
                .ok_or_else(|| invalid("record types require the structure context"))?;
            let hash = llmlang_spg::structure_reference_hash(inner)
                .map_err(|error| invalid(error.to_string()))?
                .ok_or_else(|| {
                    invalid("borrow descriptors wrap exact structure references in this slice")
                })?;
            let ident = emitter.record(hash)?;
            return match mode {
                "shared" => Ok(parse_quote!(&#ident)),
                "exclusive" => Ok(parse_quote!(&mut #ident)),
                _ => Err(invalid(format!("unknown borrow mode {mode:?}"))),
            };
        }
    }
    let reference = llmlang_spg::structure_reference_hash(kind)
        .map_err(|error| invalid(error.to_string()))?;
    if let Some(hash) = reference {
        let emitter = emitter
            .ok_or_else(|| invalid("record types require the structure context"))?;
        let ident = emitter.record(hash)?;
        return Ok(parse_quote!(#ident));
    }
    library_type(version, kind, parameter)
}

fn library_type(version: &str, kind: &Value, parameter: bool) -> Result<Type> {
    if let Some((constructor, lane, count)) = kind.as_str()
        .and_then(|kind| llmlang_spg::simd_type(version, kind))
    {
        let lane = format_ident!("{lane}");
        return match (constructor, parameter) {
            (llmlang_spg::SimdType::Vector, _) => Ok(parse_quote!(Vector<#lane, #count>)),
            (llmlang_spg::SimdType::ReadBlock, true) => Ok(parse_quote!(&[#lane; #count])),
            (llmlang_spg::SimdType::WriteBlock, true) => Ok(parse_quote!(&mut [#lane; #count])),
            _ => Err(invalid("SIMD block borrows are parameter types")),
        };
    }
    if kind == "Unit" && !parameter && version == llmlang_spg::SIMD_LANGUAGE_VERSION {
        return Ok(parse_quote!(()));
    }
    if kind == "I32" {
        return Ok(parse_quote!(I32));
    }
    if let Some(integer) = kind
        .as_str()
        .and_then(llmlang_spg::scalar_integer_kind)
        .and_then(super::scalar_source::rust_integer)
    {
        return Ok(parse_quote!(#integer));
    }
    if let Some(float) = kind
        .as_str()
        .and_then(|name| llmlang_spg::float_kind(version, name))
    {
        let float = format_ident!("{float}");
        return Ok(parse_quote!(#float));
    }
    if let Some(integer) = kind.as_str()
        .and_then(|name| name.strip_prefix("Option<")?.strip_suffix('>'))
        .and_then(llmlang_spg::scalar_integer_kind)
        .and_then(super::scalar_source::rust_integer)
    {
        return Ok(parse_quote!(Option<#integer>));
    }
    match (kind.as_str(), parameter) {
        (Some("Bool"), _) => Ok(parse_quote!(bool)),
        (Some("Usize"), _) => Ok(parse_quote!(Usize)),
        (Some("AbiResult"), _) => Ok(parse_quote!(AbiResult)),
        (Some("ByteSlice"), true) => Ok(parse_quote!(&[u8])),
        (Some("ByteVec"), false) => Ok(parse_quote!(Vec<u8>)),
        (Some("CStringResult"), false) => {
            Ok(parse_quote!(std::result::Result<CString, std::ffi::NulError>))
        }
        (Some("Never"), false) => Ok(parse_quote!(!)),
        (Some("sockaddr_in"), false) => Ok(parse_quote!(sockaddr_in)),
        (Some("Utf8"), true) => Ok(parse_quote!(Utf8<'_>)),
        (Some("IoResult"), false) => Ok(parse_quote!(IoResult)),
        _ => Err(invalid("unsupported native library type")),
    }
}

fn syscall_target(
    package: &Package,
    row: &Value,
    bindings: &CallBindings,
    target: Target<'_>,
    structures: Option<&super::records::StructureContext>,
) -> Result<(String, BTreeSet<ResolvedCall>)> {
    let (calls, resolved, _) = resolve_source("linux.syscalls", package, row, bindings, target, structures)?;
    let Some(Call::Source {
        implementation,
        arity: 7,
        raw_abi: true,
    }) = calls.get("builtin::syscall")
    else {
        return Err(invalid("native syscall wrapper must pin builtin.syscall"));
    };
    // The unbound signal restorer traps if the syscall unexpectedly returns.
    let body = row["canonical_body"].as_str().unwrap();
    let restorer = body.trim() == "{\n    builtin::syscall(15); builtin::trap()\n}";
    if restorer {
        let Some(Call::Source {
            arity: 0,
            raw_abi: false,
            ..
        }) = calls.get("builtin::trap")
        else {
            return Err(invalid("signal restorer must pin builtin.trap"));
        };
        if calls.len() != 2 {
            return Err(invalid(
                "signal restorer must pin builtin.syscall and builtin.trap",
            ));
        }
    } else if calls.len() != 1 {
        return Err(invalid(
            "native syscall wrapper must pin only builtin.syscall",
        ));
    }
    Ok((implementation.clone(), resolved))
}

pub(super) fn lower(
    package_name: &str,
    package: &Package,
    exports: &BTreeMap<String, String>,
    bindings: &CallBindings,
    target: Target<'_>,
    structures: Option<&super::records::StructureContext>,
) -> Result<Output> {
    if exports.is_empty() {
        return Err(invalid("package has no public bindings"));
    }
    let main_name = format!("{package_name}.main");
    let main = exports.get(&main_name);
    let mut source = String::new();
    let mut main_wrapper = TokenStream::new();
    let mut requirements = RuntimeRequirements::default();
    let mut reachable = BTreeMap::new();
    let mut pending = BTreeSet::new();
    let mut symbols = BTreeMap::new();
    let mut resolved_calls = BTreeMap::new();
    let mut dispatch_calls = BTreeMap::new();
    let mut emitted = BTreeSet::new();
    let mut public_sources = BTreeSet::new();
    let mut checked_arithmetic = false;
    let mut emitted_syscalls = BTreeSet::new();
    let mut emitter = structures
        .map(|context| StructureEmitter { context, reachable: BTreeMap::new() });
    for (export, implementation) in exports {
        let row = &package.tables["functions"][implementation];
        require_function_target(row, target)?;
        let signature = package.function_signature(row).map_err(validation)?.typed;
        if super::primitive_contracts::operation(package, row, target)?.is_some_and(|model| !model.floating)
        {
            // Source operations are instantiated in LLMLang callers. The
            // native library export table describes ABI-ready symbols.
            continue;
        }
        if export == &main_name {
            let (body, resolved, dispatch) = lower_body(
                package,
                row,
                bindings,
                target,
                &mut reachable,
                &mut pending,
                &mut requirements,
                emitter.as_mut(),
            )?;
            dispatch_calls.insert(implementation.clone(), dispatch);
            resolved_calls.insert(implementation.clone(), resolved);
            let params = signature["parameters"]
                .as_array()
                .ok_or_else(|| invalid("missing main signature"))?;
            if signature["result"] != "ExitStatus" {
                return Err(invalid("expected ordinary main with an ADR-032 signature"));
            }
            let (declaration, arguments) = match params.as_slice() {
                [] => (quote!(), quote!()),
                [param] if param["type"] == "LaunchArgs" => {
                    requirements.requires_std = true;
                    let name: syn::Ident =
                        syn::parse_str(param["name"].as_str().unwrap_or("")).map_err(validation)?;
                    (
                        quote!(#name: LaunchArgs),
                        quote!(std::env::args_os()
                            .skip(1)
                            .map(std::os::unix::ffi::OsStringExt::into_vec)
                            .collect()),
                    )
                }
                _ => return Err(invalid("unsupported ordinary main parameters")),
            };
            source.push_str(
                &quote! {
                    fn llmlang_main(#declaration) -> ExitStatus #body
                }
                .to_string(),
            );
            main_wrapper = quote!(fn main() { std::process::exit(llmlang_main(#arguments)); });
        } else if is_syscall_wrapper(package_name, row) {
            let (_, name) = export
                .rsplit_once('.')
                .ok_or_else(|| invalid("missing native namespace"))?;
            let call = native_call(name, package, row)?;
            let symbol = call.symbol();
            symbols.insert(export, symbol.to_string());
            reachable.insert(symbol, call);
        } else {
            symbols.insert(export, source_symbol(implementation).to_string());
            pending.insert(implementation.clone());
            public_sources.insert(implementation.clone());
        }
    }
    while !reachable.is_empty() || !pending.is_empty() {
        if let Some((name, call)) = reachable.pop_first() {
            if !emitted_syscalls.insert(name.clone()) {
                continue;
            }
            let row = &package.tables["functions"][&call.implementation];
            require_function_target(row, target)?;
            let (implementation, resolved) =
                syscall_target(package, row, bindings, target, structures)?;
            let target = source_symbol(&implementation);
            pending.insert(implementation);
            resolved_calls.insert(call.implementation, resolved);
            let number = call.number;
            let params: Vec<_> = (0..call.types.len())
                .map(|index| format_ident!("word_{index}"))
                .collect();
            let words = (0..6).map(|index| {
                params
                    .get(index)
                    .map_or_else(|| quote!(0), |id| quote!(#id))
            });
            source.push_str(
                &quote! {
                    pub unsafe fn #name(#(#params: usize),*) -> isize {
                        unsafe { #target(#number as usize, #(#words),*) }
                    }
                }
                .to_string(),
            );
            continue;
        }
        let implementation = pending.pop_first().unwrap();
        if !emitted.insert(implementation.clone()) {
            continue;
        }
        let row = &package.tables["functions"][&implementation];
        let (body, resolved, dispatch) = lower_body(
            package,
            row,
            bindings,
            target,
            &mut reachable,
            &mut pending,
            &mut requirements,
            emitter.as_mut(),
        )?;
        dispatch_calls.insert(implementation.clone(), dispatch);
        let signature = package.function_signature(row).map_err(validation)?.typed;
        let parameters = signature["parameters"]
            .as_array()
            .ok_or_else(|| invalid("missing native library parameters"))?
            .iter()
            .map(|parameter| {
                let name = parameter_ident(parameter["name"].as_str().unwrap_or(""))?;
                let kind = lowered_type(
                    emitter.as_mut(),
                    &package.manifest.language_version,
                    &parameter["type"],
                    true,
                )?;
                // An owned record parameter binds as a mutable local: the
                // C10 dispatch reborrows it mutably for exclusive slots
                // through an owning handle, while source-level writes stay
                // authoring-gated (the checker rejects every write path a
                // plain owned parameter cannot supply).
                let owned_record = llmlang_spg::structure_reference_hash(&parameter["type"])
                    .ok()
                    .flatten()
                    .is_some();
                if owned_record {
                    Ok(quote!(mut #name: #kind))
                } else {
                    Ok(quote!(#name: #kind))
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let mut result = lowered_type(
            emitter.as_mut(),
            &package.manifest.language_version,
            &signature["result"],
            false,
        )?;
        if super::scalar_source::supported_signature(package, row) {
            checked_arithmetic = true;
            result = parse_quote!(core::result::Result<#result, LlmlangError>);
        }
        if matches!(
            signature["result"].as_str(),
            Some("ByteVec" | "CStringResult")
        ) {
            requirements.requires_std = true;
        }
        let safety = (signature["result"] == "AbiResult").then(|| quote!(unsafe));
        let symbol = source_symbol(&implementation);
        let visibility = if public_sources.contains(&implementation) {
            quote!(pub)
        } else {
            quote!()
        };
        let inline = resolved.iter().any(|call| call.binding.as_ref().is_some_and(|binding| {
            binding.interface.name.starts_with("builtin.simd_")
        })).then(|| quote!(#[inline]));
        resolved_calls.insert(implementation, resolved);
        source.push_str(
            &quote!(#inline #visibility #safety fn #symbol(#(#parameters),*) -> #result #body).to_string(),
        );
    }
    if let Some(emitter) = &mut emitter {
        // A literal or signature references register structures in any order;
        // nested members must also be emitted for the definitions to compile.
        expand_structure_reach(emitter)?;
        source.push_str(&emit_structures(emitter)?);
    }
    let freestanding = main.is_some() && requirements.freestanding();
    let mut translation_unit = String::new();
    if freestanding {
        translation_unit.push_str("#![no_std]\n#![no_main]\n");
    }
    translation_unit.push_str(include_str!("native_runtime.rs"));
    if package.manifest.language_version == llmlang_spg::SIMD_LANGUAGE_VERSION {
        translation_unit.push_str(include_str!("native_simd.rs"));
    }
    if llmlang_spg::float_kind(&package.manifest.language_version, "F16").is_some() {
        translation_unit.push_str(include_str!("native_small_float.rs"));
    }
    if llmlang_spg::float_kind(&package.manifest.language_version, "F80").is_some() {
        translation_unit.push_str(include_str!("native_f80.rs"));
    }
    if package.manifest.language_version == llmlang_spg::INITIAL_SMALL_FLOAT_LANGUAGE_VERSION {
        translation_unit.push_str("pub use self::{F8E4M3FN as E4M3FN, F8E5M2 as E5M2};\n");
    }
    if freestanding {
        translation_unit.push_str(include_str!("native_start.rs"));
    } else {
        translation_unit.push_str(include_str!("native_runtime_std.rs"));
        translation_unit.push_str(&main_wrapper.to_string());
    }
    if checked_arithmetic {
        translation_unit.push_str(
            &quote! {
                #[derive(Debug, PartialEq, Eq)]
                pub enum LlmlangError { ArithmeticOverflow, DivisionByZero, InvalidInput }
            }
            .to_string(),
        );
    }
    translation_unit.push_str(&source);
    let structures = emitter
        .map(|emitter| emitter.reachable.into_keys().collect())
        .unwrap_or_default();
    // The reachable protocol implementations: every implementation whose
    // slot provider the artifact emits, with its protocol, receiver, and
    // provider metadata (C10 reachability retention).
    let mut reachable_implementations = BTreeMap::new();
    for calls in dispatch_calls.values().flatten() {
        if reachable_implementations.contains_key(&calls.protocol_impl_hash) {
            continue;
        }
        if let Some(row) = package
            .tables
            .get("protocol_implementations")
            .and_then(|rows| rows.get(&calls.protocol_impl_hash))
        {
            reachable_implementations.insert(calls.protocol_impl_hash.clone(), row.clone());
        }
    }
    Ok(Output {
        source: translation_unit,
        executable: main.is_some(),
        freestanding,
        exports: json!(symbols),
        calls: resolved_calls,
        structures,
        structure_layouts: Value::Null,
        dispatch: dispatch_calls,
        protocol_implementations: json!(reachable_implementations),
    })
}

/// Register every nested member revision of the reachable structures so the
/// emitted definitions are complete.
fn expand_structure_reach(emitter: &mut StructureEmitter<'_>) -> Result<()> {
    let mut pending: Vec<String> = emitter.reachable.keys().cloned().collect();
    while let Some(hash) = pending.pop() {
        let declaration = emitter.context.declaration(&hash)?;
        let mut nested = Vec::new();
        for parent in &declaration.parents {
            nested.push(parent.struct_impl_hash.clone());
        }
        for field in &declaration.fields {
            if let Some(child) = llmlang_spg::structure_reference_hash(&field.r#type)
                .map_err(|error| invalid(error.to_string()))?
            {
                nested.push(child.to_owned());
            }
        }
        for child in nested {
            if !emitter.reachable.contains_key(&child) {
                emitter.record(&child)?;
                pending.push(child);
            }
        }
    }
    Ok(())
}

/// The Rust scalar spelling of a registered field kind, or `None` for kinds
/// outside the record lowering (SIMD vectors in this slice).
fn record_scalar_type(version: &str, name: &str) -> Option<Type> {
    if let Some(kind) = llmlang_spg::scalar_integer_kind(name) {
        let ident = super::scalar_source::rust_integer(kind)?;
        return Some(parse_quote!(#ident));
    }
    match name {
        "Bool" => Some(parse_quote!(bool)),
        "Unit" => Some(parse_quote!(())),
        "Usize" => Some(parse_quote!(Usize)),
        name => {
            let spelling = llmlang_spg::float_kind(version, name)?;
            Some(parse_quote!(#spelling))
        }
    }
}

/// Emit the structure definitions of the translation unit: `#[repr(C)]`
/// declarations for the `c` representation with static layout assertions
/// against the derived descriptor, and plain structs for the default
/// representation whose placement stays a compiler decision.
fn emit_structures(emitter: &mut StructureEmitter<'_>) -> Result<String> {
    let version = emitter.context.manifest.language_version.clone();
    let hashes: Vec<String> = emitter.reachable.keys().cloned().collect();
    let layouts = super::records::structure_layouts(emitter.context, &hashes)?;
    let mut source = String::new();
    for (hash, _) in &emitter.reachable {
        let declaration = emitter.context.declaration(hash)?;
        let type_hash = emitter
            .context
            .types
            .get(hash)
            .ok_or_else(|| invalid(format!("structure {hash} has no type row")))?;
        let representation = emitter
            .context
            .representations
            .get(type_hash)
            .cloned()
            .ok_or_else(|| invalid(format!("structure type {type_hash} has no representation")))?;
        let ident = super::records::structure_symbol(hash);
        let copyable = super::records::is_copyable(emitter.context, hash)?;
        let derives = if copyable {
            quote!(#[derive(Clone, Copy)])
        } else {
            quote!()
        };
        // Member fields: parent aliases first, then own fields.
        let mut fields = Vec::new();
        for parent in &declaration.parents {
            let nested = super::records::structure_symbol(&parent.struct_impl_hash);
            let alias = syn::parse_str::<syn::Ident>(&parent.name).map_err(validation)?;
            fields.push(quote!(#alias: #nested));
        }
        for field in &declaration.fields {
            let name: syn::Ident =
                syn::parse_str(&field.name).map_err(validation)?;
            let kind = match llmlang_spg::structure_reference_hash(&field.r#type)
                .map_err(|error| invalid(error.to_string()))?
            {
                Some(child) => {
                    let nested = super::records::structure_symbol(child);
                    parse_quote!(#nested)
                }
                None => {
                    let spelling = field.r#type.as_str().ok_or_else(|| {
                        invalid(format!(
                            "field {} of {}: unsupported composite descriptor",
                            field.name, declaration.name
                        ))
                    })?;
                    record_scalar_type(&version, spelling).ok_or_else(|| {
                        invalid(format!(
                            "field kind {spelling:?} is outside the record lowering in this slice"
                        ))
                    })?
                }
            };
            fields.push(quote!(#name: #kind));
        }
        let derived = llmlang_spg::derive_c_layout(
            &emitter.context.manifest,
            declaration,
            &representation,
            &|child| {
                layouts.get(child).cloned().ok_or_else(|| {
                    llmlang_spg::Error::Invalid(format!(
                        "nested structure {child} has no derived layout"
                    ))
                })
            },
        )
        .map_err(|error| invalid(error.to_string()))?;
        let (attributes, assertions) = match derived {
            Some(layout) => {
                let packed = representation.get("packed").and_then(Value::as_bool) == Some(true);
                let alignment = representation.get("alignment").and_then(Value::as_u64);
                let repr = if packed {
                    quote!(#[repr(C, packed)])
                } else if let Some(alignment) = alignment {
                    quote!(#[repr(C, align(#alignment))])
                } else {
                    quote!(#[repr(C)])
                };
                let size = layout.size as usize;
                let alignment = layout.alignment as usize;
                let name = &declaration.name;
                let mut assertions = vec![
                    quote!(const _: () = assert!(
                        core::mem::size_of::<#ident>() == #size,
                        concat!("size of ", #name)
                    );),
                    quote!(const _: () = assert!(
                        core::mem::align_of::<#ident>() == #alignment,
                        concat!("alignment of ", #name)
                    );),
                ];
                for field in &layout.fields {
                    let member: syn::Ident =
                        syn::parse_str(&field.name).map_err(validation)?;
                    let offset = field.offset as usize;
                    let label = format!("{}.{}", declaration.name, field.name);
                    assertions.push(quote!(const _: () = assert!(
                        core::mem::offset_of!(#ident, #member) == #offset,
                        concat!("offset of ", #label)
                    );));
                }
                (quote!(#repr), assertions)
            }
            None => (quote!(), Vec::new()),
        };
        source.push_str(
            &quote! {
                #attributes
                #derives
                #[allow(dead_code)]
                struct #ident {
                    #(#fields),*
                }
                #(#assertions)*
            }
            .to_string(),
        );
        source.push('\n');
    }
    Ok(source)
}

pub(super) fn compile(output: &Output, artifact: &Path) -> Result<()> {
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("package.rs");
    fs::write(&source, &output.source)?;
    let mut compiler = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    compiler.current_dir(directory.path()).args([
        "--edition=2021",
        "--target",
        "x86_64-unknown-linux-gnu",
        "-C",
        "target-cpu=x86-64",
        "--crate-name",
        "llmlang_native",
        "--crate-type",
        if output.executable { "bin" } else { "rlib" },
        "-C",
        "overflow-checks=yes",
    ]);
    if output.executable {
        compiler.args(["-C", "debuginfo=2"]);
    }
    if output.freestanding {
        compiler.args([
            "-C",
            "panic=abort",
            "-C",
            "opt-level=s",
            "-C",
            "relocation-model=static",
            "-C",
            "link-arg=-nostartfiles",
            "-C",
            "link-arg=-static",
        ]);
    }
    run_build_tool(compiler.arg("-o").arg(artifact).arg(&source))
}

fn run_build_tool(command: &mut Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let result = command
        .output()
        .map_err(|error| ServerError::new("BuildFailed", format!("{program}: {error}")))?;
    if !result.status.success() {
        return Err(ServerError::new(
            "BuildFailed",
            format!(
                "{program}: {}",
                String::from_utf8_lossy(&result.stderr).trim()
            ),
        ));
    }
    Ok(())
}

pub(super) fn split_debug(artifact: &Path, name: &str) -> Result<PathBuf> {
    let objcopy = std::env::var_os("OBJCOPY").unwrap_or_else(|| "objcopy".into());
    let extracted = artifact.with_extension("debug");
    run_build_tool(
        Command::new(&objcopy)
            .arg("--only-keep-debug")
            .arg(artifact)
            .arg(&extracted),
    )?;
    let digest = Sha256::digest(fs::read(&extracted)?);
    let debug = artifact.with_file_name(format!("{name}.{digest:x}.debug"));
    fs::rename(extracted, &debug)?;
    let mut debuglink = OsString::from("--add-gnu-debuglink=");
    debuglink.push(&debug);
    run_build_tool(
        Command::new(&objcopy)
            .arg("--strip-all")
            .arg(debuglink)
            .arg(artifact),
    )?;
    Ok(debug)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_bindings_by_specificity_and_reports_overlapping_partial_matches() {
        let mut binding = InterfaceBinding {
            pin: InterfacePin {
                name: "example.write".into(),
                version_hash: "version".into(),
                interface_hash: "interface".into(),
                required_contract_hash: "contract".into(),
            },
            version: "1".into(),
            implementations: BTreeMap::new(),
        };
        let mut functions = llmlang_spg::Rows::new();
        for (arch, os, implementation) in [
            ("", "", "portable"),
            ("x86_64", "", "architecture-only"),
            ("", "linux", "os-only"),
            ("x86_64", "linux", "exact"),
            ("aarch64", "ios", "device"),
            ("aarch64", "ios-simulator", "simulator"),
        ] {
            functions.insert(implementation.into(), json!({"arch": "", "os": ""}));
            binding
                .implementations
                .entry(arch.into())
                .or_default()
                .insert(os.into(), implementation.into());
        }
        for (target, selected) in [
            (LINUX_X86_64, (LINUX_X86_64, "exact")),
            (("x86_64", "windows"), (("x86_64", ""), "architecture-only")),
            (("i686", "linux"), (("", "linux"), "os-only")),
            (("aarch64", "android"), (("", ""), "portable")),
            (("aarch64", "ios"), (("aarch64", "ios"), "device")),
            (
                ("aarch64", "ios-simulator"),
                (("aarch64", "ios-simulator"), "simulator"),
            ),
        ] {
            assert_eq!(binding.select(target, &functions).unwrap(), selected);
        }
        binding
            .implementations
            .get_mut("x86_64")
            .unwrap()
            .remove("linux");
        let error = binding.select(LINUX_X86_64, &functions).unwrap_err();
        assert_eq!(error.code, "AmbiguousBinding");
        assert!(error
            .message
            .contains(r#"("x86_64", "") and ("", "linux")"#));
        functions.get_mut("architecture-only").unwrap()["os"] = json!("windows");
        assert_eq!(
            binding.select(LINUX_X86_64, &functions).unwrap(),
            (("", "linux"), "os-only"),
        );
    }

    #[test]
    fn builtin_references_ignore_comments_and_literals() {
        assert_eq!(
            referenced_builtin(r#"{ /* builtin__trap() */ let name = "builtin__trap"; }"#).unwrap(),
            None,
        );
        assert_eq!(
            referenced_builtin("{ wrapper::<u32>(qualified::r#builtin__size_of::<u32>()); }")
                .unwrap()
                .as_deref(),
            Some("builtin__size_of"),
        );
    }
}
