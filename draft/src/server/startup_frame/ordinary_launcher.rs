//! Linked Linux launcher with checked receive, link packing and an owned mode-three output.

use super::{launcher_receive, ordinary_output, reserved_output};
use crate::{
    frame_validator::ordinary_output::CheckedOutput,
    hash,
    linear_certificate::{implies, Inequality},
    native,
    obligations::{ResolvedBinding, ResolvedCall},
    unified_source, validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_callable, bootstrap_launcher, bootstrap_source_tokens, ordinary_launcher as launch, ordinary_run_frame as frame, owned_linux_projection,
        empty_length_contract, DirectCall,
    },
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Block, Expr, Ident, Stmt, TypePath,
};

// Four package calls precede the eight local calls in the resolved list.
const TOTAL_PREFIX_REWRITE: usize = 4 + 5;

pub(crate) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == launch::KIND
}

/// Bind the source paths to typed providers in the caller's own namespace.
/// Each direct site must be implemented by the corresponding checked form.
fn local_graph(package: &Package, owner: &str, paths: &[String; 8]) -> Result<[DirectCall; 8]> {
    let mut calls = Vec::new();
    for (index, (name, signature)) in paths.iter().zip(launch::PROTOTYPES).enumerate() {
        let role = name.rsplit_once('.').filter(|(scope, _)| *scope == owner)
            .map(|(_, member)| member).ok_or_else(|| validation("foreign launcher member"))?;
        let call = super::local_reference(package, owner, role, signature)?;
        let row = &package.tables["functions"][&call.impl_hash];
        let valid = match index {
            0 => ordinary_output::covers(row),
            1 => crate::frame_validator::ordinary_covers(row),
            5 => unified_source::prefix_rewrite(package, row)?.is_some(),
            6 => super::project_helper::covers(row),
            _ => {
                let named: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
                match index {
                    2 => named.command_dispatch_calls().map_err(validation)?.is_some(),
                    3 => named.guard_dispatch_calls().map_err(validation)?.is_some(),
                    4 => named.row_projector_calls().map_err(validation)?.is_some(),
                    7 => named.call_projector_calls().map_err(validation)?.is_some(),
                    _ => false,
                }
            }
        };
        if !valid {
            return Err(validation(format!("unexpected launcher provider for {role}")));
        }
        calls.push(call);
    }
    calls.try_into().map_err(|_| validation("incomplete launcher graph"))
}

fn validate_reservation(package: &Package, direct: &[DirectCall; 8], ast: &Value) -> Result<()> {
    let mut consumers = direct.iter()
        .filter_map(|call| package.tables["functions"].get(&call.impl_hash))
        .filter(|row| super::project_helper::covers(row));
    let row = consumers.next().filter(|_| consumers.next().is_none())
        .ok_or_else(|| validation("expected one selected projection for reservation"))?;
    let fixed = super::project_helper::literal_spans(row)?.fixed;
    check_reservation(fixed, launch::reservation_base(ast).map_err(validation)?)
}

fn check_reservation(fixed: u64, base: u64) -> Result<()> {
    use llmlang_spg::canonical_ast::byte_renderer_source::reserved::MAX_ADDITIONAL;
    if MAX_ADDITIONAL.checked_add(fixed) != Some(base) || base > i64::MAX as u64 {
        return Err(validation("launcher reservation differs from the checked literal writes"));
    }
    Ok(())
}

pub(crate) fn check_owner(package: &Package, owner: &str, row: &Value) -> Result<()> {
    let ast = &row["canonical_body"];
    let text = row["named_text"]["text"].as_str().ok_or_else(|| validation("missing launcher source"))?;
    let block = syn::parse_str(text).map_err(validation)?;
    let paths = launch::authored_paths(&block).map_err(validation)?;
    let direct = local_graph(package, owner, &paths)?;
    if launch::namespace(ast).map_err(validation)? != owner
        || paths != launch::retained_paths(ast).map_err(validation)?
        || launch::selected_direct_calls(ast).map_err(validation)? != direct
    {
        return Err(validation("launcher differs from its local provider graph"));
    }
    validate_reservation(package, &direct, ast)
}

pub(crate) fn author(
    package: &Package,
    signature: &FunctionSignature,
    body: &Block,
    provided: &str,
) -> Result<(NamedFunctionText, Value)> {
    if provided != empty_length_contract() {
        return Err(validation(
            "ordinary launcher requires its exact empty provided contract",
        ));
    }
    let owner = frame::source_owner(body).map_err(validation)?;
    let direct = local_graph(package, &owner, &launch::authored_paths(body).map_err(validation)?)?;
    let window = bootstrap_launcher::ordinary_launch_window(body).map_err(validation)?;
    let mut stock = body.clone();
    bootstrap_callable::take(&mut stock).map_err(validation)?;
    bootstrap_source_tokens::take(&mut stock).map_err(validation)?;
    launcher_receive::check_with_window(&stock, &parse_quote!(args), &owner, window)?;
    let paths = bootstrap_launcher::source_io(&stock).map_err(validation)?;
    let (named, ast) = NamedFunctionText::from_ordinary_launcher(
        &body.to_token_stream().to_string(),
        signature,
        super::frame_requirements(package, paths)?,
        frame::Acquisition::Signatures(&package.tables["function_signatures"]),
        &direct,
    )
    .map_err(validation)?;
    validate_reservation(package, &direct, &ast)?;
    Ok((named, ast))
}

pub(crate) fn reference_ir(row: &Value) -> Result<Value> {
    let io = launch::requirements(&row["canonical_body"]).map_err(validation)?;
    let mut refs = io
        .iter()
        .map(|call| json!({"package_call": call}))
        .collect::<Vec<_>>();
    refs.extend(launch::selected_direct_calls(&row["canonical_body"]).map_err(validation)?.map(|call| json!({
        "callee_impl_hash": call.impl_hash, "required_contract_hash": call.required_contract_hash,
    })));
    Ok(json!(refs))
}

pub(crate) fn selected_calls(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<[ResolvedCall; 12]> {
    if target != native::LINUX_X86_64 || row["provided_contract_hash"] != empty_length_contract()
    {
        return Err(validation("changed ordinary launcher scope"));
    }
    let id = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing ordinary launcher identity"))?;
    let catalog = bindings
        .interfaces
        .get(id)
        .ok_or_else(|| validation("missing ordinary launcher catalog"))?;
    if ![
        "slice::len",
        "allocation::try_values",
        "allocation::into_values",
    ]
    .into_iter()
    .all(|name| {
        native::collection_operation_is_intrinsic(name, &package.manifest.language_version, catalog)
    }) {
        return Err(validation(
            "ordinary launcher requires its unshadowed collection operations",
        ));
    }
    let uses_push = launch::token_profile(&row["canonical_body"]).map_err(validation)?.is_some()
        || !launch::projections(&row["canonical_body"]).map_err(validation)?.is_empty();
    if uses_push && !native::collection_operation_is_intrinsic("allocation::push", &package.manifest.language_version, catalog)
    {
        return Err(validation("bootstrap projection requires checked allocation push"));
    }
    let frame = launch::selected_frame(row).map_err(validation)?;
    let mut calls = ordinary_output::selected_io(package,id,&frame,bindings,target)?.to_vec();
    let direct = launch::selected_direct_calls(&row["canonical_body"]).map_err(validation)?;
    let paths = launch::retained_paths(&row["canonical_body"]).map_err(validation)?;
    for (index, (name, reference)) in paths.into_iter().zip(direct).enumerate() {
        let pin = reference.impl_hash.as_str();
        let selected = catalog
            .get(&name)
            .ok_or_else(|| validation(format!("missing exact launcher binding {name}")))?;
        let (scope, actual) = selected.select(target, &package.tables["functions"])?;
        let provider = &package.tables["functions"][actual];
        if scope != target
            || actual != pin
            || selected.pin.name != name
            || selected.pin.interface_hash != llmlang_spg::semantic_identity::interface_hash(
                &name, &reference.required_contract_hash,
                provider["function_signature_hash"].as_str().ok_or_else(|| validation("missing launcher provider signature"))?,
            ).map_err(validation)?
            || selected.pin.required_contract_hash != empty_length_contract()
            || provider["provided_contract_hash"] != empty_length_contract()
            || provider["named_text"].is_null()
            || if index + 4 == TOTAL_PREFIX_REWRITE {
                unified_source::prefix_rewrite(package, provider)?.is_none()
            } else {
                unified_source::is_total_row(package, provider)?
            }
        {
            return Err(validation(format!(
                "ordinary launcher changed its exact checked provider {name}"
            )));
        }
        calls.push(ResolvedCall {
            callee_impl_hash: pin.into(),
            required_contract_hash: empty_length_contract().into(),
            binding: Some(ResolvedBinding {
                target_arch: target.0.into(),
                target_os: target.1.into(),
                binding_arch: scope.0.into(),
                binding_os: scope.1.into(),
                provider_inputs_hash: None,
                interface: selected.pin.clone(),
            }),
        });
    }
    calls
        .try_into()
        .map_err(|_| validation("ordinary launcher requires twelve exact calls"))
}

struct Lowering {
    paths: [String; 12],
    symbols: [Ident; 12],
    checked_prefix: bool,
}

impl Lowering {
    fn new(calls: &[ResolvedCall; 12], checked_prefix: bool) -> Result<Self> {
        let bindings = ordinary_output::inverse::bound_calls(calls)?;
        Ok(Self {
            paths: bindings.map(|(_, path)| path.to_token_stream().to_string()),
            symbols: calls.each_ref().map(|call| native::source_symbol(&call.callee_impl_hash)),
            checked_prefix,
        })
    }
}

impl VisitMut for Lowering {
    fn visit_type_path_mut(&mut self, ty: &mut TypePath) {
        if ty.qself.is_none() && ty.path.is_ident("I32") {
            ty.path = parse_quote!(i32);
        } else if ty.qself.is_none() && ty.path.is_ident("U8") {
            ty.path = parse_quote!(u8);
        } else if ty.qself.is_none() && ty.path.is_ident("USize") {
            ty.path = parse_quote!(usize);
        } else {
            visit_mut::visit_type_path_mut(self, ty);
        }
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        visit_mut::visit_expr_mut(self, expr);
        match expr {
            Expr::Return(status) => {
                if let Some(value) = &mut status.expr {
                    **value = parse_quote!(Ok(#value));
                }
            }
            Expr::Call(call) => {
                let name = call.func.to_token_stream().to_string();
                if let Some(index) = self.paths.iter().position(|path| *path == name) {
                    let symbol = &self.symbols[index];
                    let args = &call.args;
                    *expr = if index == TOTAL_PREFIX_REWRITE && !self.checked_prefix {
                        parse_quote!(#symbol(#args))
                    } else {
                        parse_quote!(#symbol(#args)?)
                    };
                } else if name == quote!(slice::len).to_string() {
                    let arg = &call.args[0];
                    if arg.to_token_stream().to_string() == "args" {
                        *expr = parse_quote!(<[_]>::len(&args[..]));
                    } else {
                        *expr = parse_quote!(<[_]>::len(#arg));
                    }
                } else if name == quote!(allocation::try_values).to_string() {
                    call.func = Box::new(parse_quote!(llmlang_allocate_values));
                } else if name == quote!(allocation::into_values).to_string() {
                    call.func = Box::new(parse_quote!(llmlang_allocation_into_values));
                } else if name == quote!(allocation::push).to_string() {
                    call.func = Box::new(parse_quote!(llmlang_allocation_push));
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<(Block, BTreeSet<ResolvedCall>)> {
    let calls = selected_calls(package, row, bindings, target)?;
    let key = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing ordinary launcher identity"))?;
    let function = NamedFunctionText::reopen_ordinary_run_frame(key, row).map_err(validation)?;
    let named = function
        .named_text
        .ok_or_else(|| validation("missing ordinary launcher source"))?;
    let mut body: Block = syn::parse_str(&named.text).map_err(validation)?;
    bootstrap_callable::canonicalize_prefix(&mut body).map_err(validation)?;
    let checked_prefix = launch::uses_hosted_abi(&row["canonical_body"]).map_err(validation)?;
    Lowering::new(&calls, checked_prefix)?.visit_block_mut(&mut body);
    let Some(Stmt::Expr(Expr::Match(exit), None)) = body.stmts.last_mut() else {
        return Err(validation("ordinary launcher lost its final write match"));
    };
    for arm in &mut exit.arms {
        let value = &arm.body;
        arm.body = Box::new(parse_quote!(Ok(#value)));
    }
    Ok((
        parse_quote!({
            (|| -> core::result::Result<i32, LlmlangError> #body)().unwrap_or(2)
        }),
        calls.into_iter().collect(),
    ))
}

struct Restore;

impl VisitMut for Restore {
    fn visit_type_path_mut(&mut self, ty: &mut TypePath) {
        if ty.qself.is_none() && ty.path.is_ident("i32") {
            ty.path = parse_quote!(I32);
        } else {
            visit_mut::visit_type_path_mut(self, ty);
        }
    }

    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        if call.func.to_token_stream().to_string() == quote!(slice::len).to_string()
            && call.args.len() == 1
            && call.args[0].to_token_stream().to_string() == quote!(&args[..]).to_string()
        {
            call.args[0] = parse_quote!(args);
        }
        visit_mut::visit_expr_call_mut(self, call);
    }
}

fn check_callable_branch(
    rust: &mut Block, source: syn::ExprIf, calls: &[ResolvedCall; 12], slice_calls: usize,
) -> Result<()> {
    let Some(Stmt::Expr(Expr::If(actual), None)) = rust.stmts.first() else {
        return Err(validation("missing linked bootstrap callable lowering"));
    };
    let actual: Block = parse_quote!({ #actual });
    let mut restored = ordinary_output::inverse::restore(
        &actual,
        &[
            (calls[2].clone(), ordinary_output::inverse::bound_path(&calls[2])?),
            (calls[3].clone(), ordinary_output::inverse::bound_path(&calls[3])?),
        ],
        [1, 1],
        None,
        [
            ("llmlang_allocate_values".into(), parse_quote!(allocation::try_values)),
            ("llmlang_allocation_into_values".into(), parse_quote!(allocation::into_values)),
            ("llmlang_allocation_push".into(), parse_quote!(allocation::push)),
            (quote!(<[_]>::len).to_string(), parse_quote!(slice::len)),
        ],
        [1, 1, 1, slice_calls],
    )?;
    Restore.visit_block_mut(&mut restored);
    let expected: Block = parse_quote!({ #source });
    if restored.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("bootstrap callable Rust changed its checked source"));
    }
    rust.stmts.remove(0);
    Ok(())
}

fn check_token_branch(rust: &mut Block, original: &Block) -> Result<()> {
    let mut original = original.clone();
    let source = owned_linux_projection::split_rust(&mut original).map_err(validation)?;
    let actual = owned_linux_projection::split_rust(rust).map_err(validation)?;
    bootstrap_source_tokens::remove_selectors(rust).map_err(validation)?;
    check_emitted_token_branch(&source, &actual)
}

fn check_emitted_token_branch(source: &syn::ExprIf, actual: &syn::ExprIf) -> Result<()> {
    let restored = ordinary_output::inverse::restore(
        &actual.then_branch,
        &[],
        [],
        None,
        [
            ("llmlang_allocate_values".into(), parse_quote!(allocation::try_values)),
            ("llmlang_allocation_into_values".into(), parse_quote!(allocation::into_values)),
            ("llmlang_allocation_push".into(), parse_quote!(allocation::push)),
            (quote!(<[_]>::len).to_string(), parse_quote!(slice::len)),
        ],
        [1, 1, 2, 4],
    )?;
    if actual.cond.to_token_stream().to_string() != source.cond.to_token_stream().to_string()
        || restored.to_token_stream().to_string() != source.then_branch.to_token_stream().to_string()
    {
        return Err(validation("bootstrap token Rust changed its checked source"));
    }
    Ok(())
}

pub(crate) fn native_main(callable: bool) -> syn::ItemFn {
    if callable {
        let marker = std::str::from_utf8(bootstrap_callable::INTERNAL).expect("ASCII internal route");
        parse_quote! {
            fn main() {
                use std::os::unix::ffi::OsStringExt;
                let mut args = std::env::args_os().skip(1).peekable();
                if args.peek().is_some_and(|first| first == std::ffi::OsStr::new(#marker)) {
                    std::process::exit(1);
                }
                std::process::exit(llmlang_main(args.map(OsStringExt::into_vec).collect()));
            }
        }
    } else {
        parse_quote! {
            fn main() {
                std::process::exit(llmlang_main(std::env::args_os().skip(1)
                    .map(std::os::unix::ffi::OsStringExt::into_vec).collect()));
            }
        }
    }
}

fn check_rust(file: &syn::File, original: &Block, calls: &[ResolvedCall; 12]) -> Result<()> {
    let invalid = || {
        validation("ordinary launcher Rust changed its arguments, scopes, checked calls or status")
    };
    let item = reserved_output::linked_item(file, &quote::format_ident!("llmlang_main"))?;
    let expected: syn::Signature = parse_quote!(fn llmlang_main(args: LaunchArgs) -> ExitStatus);
    if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
        || !matches!(item.vis, syn::Visibility::Inherited)
    {
        return Err(invalid());
    }
    let wrappers = file
        .items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Fn(item) if item.sig.ident == "main" => Some(item),
            _ => None,
        })
        .collect::<Vec<_>>();
    let callable = bootstrap_callable::take(&mut original.clone()).map_err(validation)?.is_some();
    let expected_main = native_main(callable);
    if !matches!(wrappers.as_slice(), [main] if main.to_token_stream().to_string() == expected_main.to_token_stream().to_string())
    {
        return Err(invalid());
    }
    let [Stmt::Expr(Expr::MethodCall(method), None)] = item.block.stmts.as_slice() else {
        return Err(invalid());
    };
    let Expr::Call(invoke) = method.receiver.as_ref() else {
        return Err(invalid());
    };
    let Expr::Paren(paren) = invoke.func.as_ref() else {
        return Err(invalid());
    };
    let Expr::Closure(closure) = paren.expr.as_ref() else {
        return Err(invalid());
    };
    let Expr::Block(body) = closure.body.as_ref() else {
        return Err(invalid());
    };
    let body = &body.block;
    let expected_body: Block =
        parse_quote!({ (|| -> core::result::Result<i32, LlmlangError> #body)().unwrap_or(2) });
    if item.block.to_token_stream().to_string() != expected_body.to_token_stream().to_string() {
        return Err(invalid());
    }
    let mut stock_source = original.clone();
    let mut stock_rust = body.clone();
    let mut checked_prefix = false;
    if let Some(source) = bootstrap_callable::take(&mut stock_source).map_err(validation)? {
        let ticketed = source.version() == bootstrap_callable::TICKET_VERSION;
        if let Some(hosted) = source.hosted {
            checked_prefix = true;
            check_callable_branch(&mut stock_rust, hosted, calls, if ticketed { 17 } else { 16 })?;
        }
        if let Some(owner) = source.owner {
            check_callable_branch(&mut stock_rust, owner, calls, 16)?;
        }
        if let Some(vector) = source.vector {
            check_callable_branch(&mut stock_rust, vector, calls, 16)?;
        }
        if let Some(flow) = source.flow {
            check_callable_branch(&mut stock_rust, flow, calls, 14)?;
        }
        if let Some(typed) = source.typed {
            check_callable_branch(&mut stock_rust, typed, calls, 8)?;
        }
        check_callable_branch(&mut stock_rust, source.legacy, calls, 10)?;
    }
    let original_stock = stock_source.clone();
    let profile = bootstrap_source_tokens::take(&mut stock_source).map_err(validation)?;
    let projections = owned_linux_projection::split(&mut stock_source).map_err(validation)?;
    if profile.is_some() || !projections.is_empty() {
        let mut expected = original_stock.clone();
        Lowering::new(calls, checked_prefix)?.visit_block_mut(&mut expected);
        if profile.is_some() {
            check_token_branch(&mut stock_rust, &original_stock)?;
            bootstrap_source_tokens::remove_selectors(&mut expected).map_err(validation)?;
            owned_linux_projection::split_rust(&mut expected).map_err(validation)?;
        }
        for _ in &projections {
            let actual = owned_linux_projection::split_rust(&mut stock_rust).map_err(validation)?;
            let expected = owned_linux_projection::split_rust(&mut expected).map_err(validation)?;
            if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
                return Err(validation("owned Linux projection differs from its checked source"));
            }
        }
    }
    let bindings = ordinary_output::inverse::bound_calls(calls)?;
    let mut restored = ordinary_output::inverse::restore(
        &stock_rust,
        &bindings,
        [1, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1],
        (!checked_prefix).then_some(TOTAL_PREFIX_REWRITE),
        [
            (
                "llmlang_allocate_values".into(),
                parse_quote!(allocation::try_values),
            ),
            (
                "llmlang_allocation_into_values".into(),
                parse_quote!(allocation::into_values),
            ),
            (quote!(<[_]>::len).to_string(), parse_quote!(slice::len)),
        ],
        [1, 1, 8],
    )?;
    Restore.visit_block_mut(&mut restored);
    let Some(Stmt::Expr(Expr::Match(exit), None)) = restored.stmts.last_mut() else {
        return Err(invalid());
    };
    for arm in &mut exit.arms {
        arm.body = Box::new(ordinary_output::inverse::status_value(&arm.body).ok_or_else(invalid)?);
    }
    if restored.to_token_stream().to_string() != stock_source.to_token_stream().to_string() {
        return Err(invalid());
    }
    Ok(())
}

/// The frame pins a function, not an export spelling. Keep every exact target
/// alias in the evidence and never substitute a portable or partial binding.
fn projection_interfaces<'a>(
    catalog: &'a native::Catalog, functions: &llmlang_spg::Rows, implementation: &str,
) -> Result<Vec<&'a str>> {
    let target @ (arch, os) = native::LINUX_X86_64;
    let mut names = Vec::new();
    for (name, binding) in catalog {
        let exact = binding.implementations.get(arch).and_then(|rows| rows.get(os));
        if exact.map(String::as_str) != Some(implementation) {
            continue;
        }
        let (scope, selected) = binding.select(target, functions)?;
        if scope != target || selected != implementation || name != &binding.pin.name {
            return Err(validation("inconsistent owned Linux projection binding"));
        }
        names.push(name.as_str());
    }
    if names.is_empty() {
        return Err(validation("missing selected owned Linux projection binding"));
    }
    Ok(names)
}

fn check_owned_projection(
    server: &Server, program: &Program, package: &Package, file: &syn::File,
    projection: &owned_linux_projection::Projection,
) -> Result<Vec<(String, Value)>> {
    let fields = projection.fields().map_err(validation)?;
    let field = |i: usize| &projection.frame[fields[i].clone()];
    let implementation = std::str::from_utf8(field(0)).map_err(validation)?;
    let catalog = Server::native_catalog(program)?;
    let functions = &program.tables["functions"];
    let interfaces = projection_interfaces(&catalog, functions, implementation)?;
    let row = &functions[implementation];
    let named: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let signature = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || named.text.as_bytes() != field(1)
        || row["provided_contract_hash"].as_str().map(str::as_bytes) != Some(field(2))
        || row["function_signature_hash"].as_str().map(str::as_bytes) != Some(field(3))
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?.as_bytes() != field(7)
    {
        return Err(validation("owned Linux projection differs from the selected named row"));
    }
    crate::bootstrap_command_lowering::check_links(&server.dependency_packages(program)?, &projection.links)?;
    let source = projection.rust().map_err(validation)?;
    let projected: syn::ItemFn = syn::parse_str(std::str::from_utf8(&source).map_err(validation)?)
        .map_err(validation)?;
    let ordinary = reserved_output::linked_item(file, &native::source_symbol(implementation))?;
    if projected.to_token_stream().to_string() != ordinary.to_token_stream().to_string() {
        return Err(validation("owned Linux projection differs from independent row lowering"));
    }
    let copied = projection.source_bytes().map_err(validation)?;
    let digest = format!("{:x}", Sha256::digest(&source));
    Ok(interfaces.into_iter().map(|interface| (interface.to_owned(), json!({
        "interface": interface, "implementation_hash": implementation, "frame_bytes": projection.frame.len(),
        "copied_source_bytes": copied, "output_bytes": source.len(), "rust_sha256": digest,
        "target": ["x86_64", "linux"], "allocation_denial": 2,
    }))).collect())
}

fn check_helper_capacity(helper: &Value, base: u64) -> Result<Value> {
    let fixed = helper["subject"]["capacity"]["fixed"].as_u64()
        .ok_or_else(|| validation("missing linked literal capacity"))?;
    check_reservation(fixed, base)?;
    let limit = i128::from(i64::MAX);
    let bound = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    // Each length is checked against limit minus the current size before
    // addition. The second step starts with the first step's conclusion.
    let checked_add = [
        bound([1, 1, 0], limit),
        bound([-1, -1, 1], 0),
        bound([1, 1, -1], 0),
        bound([0, -1, 0], 0),
    ];
    if i128::from(base) > limit
        || !implies(&checked_add, &[0, 1], bound([0, 0, 1], limit))
        || !implies(&checked_add, &[2, 3], bound([1, 0, -1], 0))
    {
        return Err(validation(
            "ordinary launcher lacks its checked helper reservation bound",
        ));
    }
    Ok(json!({
        "fixed": base, "dynamic": ["implementation", "contract"], "limit": i64::MAX,
        "guarded_add": checked_add, "on_denial": 2, "published_only_after_zero_status": true,
    }))
}

fn token_reservation(window: u64) -> Result<Value> {
    // Variables are body bytes, received initialized bytes and requested capacity.
    let header = bootstrap_source_tokens::HEADER.len() as i128;
    let bound = |coefficients, upper| Inequality { coefficients, upper };
    let premises = [
        bound([1, -1, 0], 0),
        bound([0, 1, 0], i128::from(window) - 1),
        bound([-1, 0, 1], header),
    ];
    let max_capacity = i128::from(window) - 1 + header;
    if max_capacity > i128::from(i64::MAX)
        || !implies(&premises, &[0, 1, 2], bound([0, 0, 1], max_capacity))
    {
        return Err(validation("bootstrap source-token reservation exceeds its target bound"));
    }
    Ok(json!({
        "header_bytes": header, "max_capacity": max_capacity, "inequalities": premises,
        "writes": "one_per_header_and_body_byte", "consumed_after_complete_body": true,
    }))
}

pub(crate) fn check_program(
    server: &Server,
    program: &Program,
    package: &Package,
    bindings: &native::CallBindings,
    output: &native::Output,
    target: native::Target<'_>,
) -> Result<CheckedOutput> {
    let mut checked = CheckedOutput::default();
    for id in output
        .calls
        .keys()
        .filter(|id| covers(&package.tables["functions"][*id]))
    {
        if program.selection.entry_point.as_ref() != Some(id)
            || !output.executable
        {
            return Err(validation(
                "ordinary launcher must be its compiler's selected executable main",
            ));
        }
        let row = &program.tables["functions"][id];
        check_owner(package, &program.name, row)?;
        let function = NamedFunctionText::reopen_ordinary_run_frame(id, row).map_err(validation)?;
        let named = function
            .named_text
            .ok_or_else(|| validation("missing ordinary launcher named source"))?;
        let original: Block = syn::parse_str(&named.text).map_err(validation)?;
        let selected = launch::selected_frame(row).map_err(validation)?;
        frame::Catalog::selected(&program.tables["imports"], &selected.io[0].package_slot)
            .map_err(validation)?;
        let window = bootstrap_launcher::ordinary_launch_window(&original).map_err(validation)?;
        if window != launch::receive_window(&row["canonical_body"]).map_err(validation)? {
            return Err(validation("ordinary launcher receive window differs from its canonical body"));
        }
        let mut stock = original.clone();
        let callable = bootstrap_callable::take(&mut stock).map_err(validation)?.map(|branch| branch.version());
        let profile = bootstrap_source_tokens::take(&mut stock).map_err(validation)?;
        let receive = launcher_receive::check_with_window(
            &stock, &parse_quote!(args), &program.name, window,
        )?;
        let modes = json!(launcher_receive::command::check_modes()?);
        let links = launcher_receive::command::check_link_storage(&modes)?;
        let calls = selected_calls(package, row, bindings, target)?;
        if output.calls[id] != calls.iter().cloned().collect() {
            return Err(validation(
                "ordinary launcher changed the linked call closure",
            ));
        }
        let frame = output
            .ordinary_frames
            .subjects
            .get(&calls[4].callee_impl_hash)
            .ok_or_else(|| validation("ordinary launcher requires its checked run_frame"))?;
        let helper = output
            .ordinary_helpers
            .subjects
            .get(&calls[10].callee_impl_hash)
            .ok_or_else(|| validation("ordinary launcher requires its checked project_helper"))?;
        if frame["subject"]["providers"]["calls"] != serde_json::to_value(&calls[..4])? {
            return Err(validation(
                "ordinary launcher File providers differ from checked run_frame",
            ));
        }
        let file = syn::parse_file(&output.source).map_err(validation)?;
        crate::frame_validator::ordinary_output::check_error_context(&file)?;
        check_rust(&file, &original, &calls)?;
        let sha = format!("{:x}", Sha256::digest(output.source.as_bytes()));
        let mut subject = json!({
            "implementation_hash": id, "body_hash": function.body_hash, "named_record_digest": hash(&named)?,
            "rust_sha256": sha, "calls": calls, "receive": receive, "links": links,
            "frame_receipt": frame["digest"], "helper_receipt": helper["digest"],
            "helper_capacity": check_helper_capacity(helper, launch::reservation_base(&row["canonical_body"]).map_err(validation)?)?,
            "file_exit_order": {"before_stdout": ["input"], "write_exit": ["stdout", "input"]},
        });
        if let Some(version) = callable {
            let typed = version == bootstrap_callable::TYPED_VERSION;
            let flow = version == bootstrap_callable::FLOW_VERSION;
            let hosted = matches!(version, bootstrap_callable::HOSTED_VERSION | bootstrap_callable::TICKET_VERSION);
            let owner = hosted || version == bootstrap_callable::OWNER_VERSION;
            let vector = owner || version == bootstrap_callable::VECTOR_VERSION;
            subject["bootstrap_callable"] = json!({
                "version": version,
                "inputs": "authenticated_named_body_signature_and_implementation",
                "grammar": if hosted {
                    vec!["typed_callable_flow", "exact_checked_provider_tickets", "verified_hosted_abi", "sealed_named_body"]
                } else if owner {
                    vec!["typed_flow_and_borrowed_views", "exact_checked_provider_tickets",
                         "fallible_vector_copy_and_append", "owned_byte_allocation_transfer",
                         "borrowed_reserved_allocation_and_status"]
                } else if vector {
                    vec!["typed_flow_and_borrowed_views", "exact_checked_provider_tickets",
                         "fallible_vector_copy_and_append", "owned_byte_allocation_transfer"]
                } else if flow {
                    vec!["typed_locals_and_ranked_loops", "ordered_guard_returns", "checked_arithmetic",
                         "borrowed_byte_index", "exact_direct_call_result_and_recovery", "owned_byte_allocation_transfer"]
                } else if typed {
                    vec!["typed_immutable_bindings", "ordered_guard_returns", "checked_arithmetic",
                         "borrowed_byte_index", "owned_byte_allocation_transfer"]
                } else {
                    vec!["i32_guards_and_returns", "owned_byte_allocation_transfer"]
                },
                "max_input_field": if vector { 262144 } else if flow { 8192 } else if typed { 2048 } else { 512 },
                "max_tokens_per_field": if hosted { 24576 } else if vector { 4096 } else if flow { 1024 } else if typed { 256 } else { 96 },
                "max_output_bytes": if hosted { 393216 } else if vector { 262144 } else if typed || flow { 16384 } else { 4096 },
                "no_write_before_complete": true,
            });
        }
        if let Some(profile) = profile {
            let links = profile.links().map_err(validation)?;
            crate::bootstrap_command_lowering::check_links(&server.dependency_packages(program)?, links.as_bytes())?;
            subject["bootstrap_source_token_profile"] = json!({
                "links": profile, "version": bootstrap_source_tokens::VERSION,
                "result": "scalar_token_body_only", "source_length_effect": "unchanged",
                "admission": false, "malformed": 1, "allocation_denial": 2,
                "reservation": token_reservation(window)?,
            });
        }
        let projections = launch::projections(&row["canonical_body"]).map_err(validation)?;
        if !projections.is_empty() {
            let mut checked = serde_json::Map::new();
            for projection in projections {
                for (name, evidence) in check_owned_projection(server, program, package, &file, &projection)? {
                    if checked.insert(name, evidence).is_some() {
                        return Err(validation("duplicate owned Linux projection evidence"));
                    }
                }
            }
            subject["owned_linux_projections"] = Value::Object(checked);
        }
        checked.subjects.insert(id.clone(), json!({
            "status": "CHECKED_LINKED_RUST", "digest": hash(&("llmlang-ordinary-launcher/v1", &subject))?,
            "subject": subject,
        }));
        checked.source_sha256 = Some(sha);
    }
    Ok(checked)
}

#[cfg(test)]
mod source_token_tests {
    use super::*;

    #[test]
    fn token_rust_inverse_refuses_mutated_bound_write_selector_and_exit() {
        let source: syn::ExprIf = parse_quote! {
            if mode == 11 {
                let n = slice::len(input) + slice::len(tag) + slice::len(&[]) + slice::len(&[]);
                let reservation: Option<Allocation<U8>> = allocation::try_values(n);
                let mut output = match reservation { Some(owner) => owner, None => return 2 };
                let _ = allocation::push(&mut output, tag[0]);
                let _ = allocation::push(&mut output, input[0]);
                allocation::into_values(output)
            } else { fallback }
        };
        let mut emitted = Expr::If(source.clone());
        Lowering { paths: std::array::from_fn(|index| format!("test :: provider_{index}")),
            symbols: std::array::from_fn(|index| quote::format_ident!("test_provider_{index}")),
            checked_prefix: false,
        }.visit_expr_mut(&mut emitted);
        let Expr::If(emitted) = emitted else { unreachable!() };
        assert!(check_emitted_token_branch(&source, &emitted).is_ok());
        let emitted = emitted.to_token_stream().to_string();
        for (old, new) in [
            ("mode == 11", "mode == 12"),
            ("llmlang_allocate_values (n)", "llmlang_allocate_values (n + 1)"),
            ("input [0]", "tag [0]"),
            ("return Ok (2)", "return Ok (1)"),
        ] {
            assert!(emitted.contains(old), "{old}");
            let altered = syn::parse_str(&emitted.replace(old, new)).unwrap();
            assert!(check_emitted_token_branch(&source, &altered).is_err(), "{new}");
        }
    }
}

#[test]
fn launcher_capacity_requires_the_selected_literal_total() {
    use llmlang_spg::canonical_ast::byte_renderer_source::reserved::MAX_ADDITIONAL;
    for fixed in [0, 4, 39] {
        let base = MAX_ADDITIONAL + fixed;
        assert!(check_reservation(fixed, base).is_ok());
        assert!(check_reservation(fixed, base - 1).is_err());
        assert!(check_reservation(fixed, base + 1).is_err());
    }
    assert!(check_reservation(u64::MAX, 0).is_err());
    assert!(check_reservation(i64::MAX as u64, i64::MAX as u64 + MAX_ADDITIONAL).is_err());
}

#[test]
fn projection_follows_exact_target_exports_after_renaming() -> Result<()> {
    let (arch, os) = native::LINUX_X86_64;
    let pin = "a".repeat(64);
    let functions = llmlang_spg::Rows::from([(pin.clone(), json!({"arch":arch, "os":os}))]);
    let mut catalog = native::Catalog::new();
    for name in ["other.encode", "other.alias"] {
        catalog.insert(name.into(), native::InterfaceBinding {
            associated: false,
            version: "b".repeat(64),
            pin: native::InterfacePin {
                name: name.into(), version_hash: "b".repeat(64), interface_hash: hash(&name)?,
                required_contract_hash: "c".repeat(64),
            },
            implementations: [(arch.into(), [(os.into(), pin.clone())].into())].into(),
        });
    }
    assert_eq!(projection_interfaces(&catalog, &functions, &pin)?, ["other.alias", "other.encode"]);
    assert!(projection_interfaces(&catalog, &functions, &"d".repeat(64)).is_err());
    let stale = llmlang_spg::Rows::from([(pin.clone(), json!({"arch":arch, "os":"darwin"}))]);
    assert!(projection_interfaces(&catalog, &stale, &pin).is_err());
    for binding in catalog.values_mut() {
        binding.implementations = [(arch.into(), [(String::new(), pin.clone())].into())].into();
    }
    assert!(projection_interfaces(&catalog, &functions, &pin).is_err());
    Ok(())
}
