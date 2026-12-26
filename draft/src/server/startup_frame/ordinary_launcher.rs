//! Linked Linux launcher with checked receive, link packing and an owned mode-three output.

use super::{launcher_receive, ordinary_output, reserved_output};
use crate::{
    changes,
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
        BOOTSTRAP_LENGTH_CONTRACT,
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
    Block, Expr, Ident, Path, Stmt, TypePath,
};

// Four package calls precede the eight local calls in the resolved list.
const TOTAL_PREFIX_REWRITE: usize = 4 + 5;

pub(crate) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == launch::KIND
}

pub(super) fn selected_catalog(package: &Package) -> Result<frame::Catalog> {
    use llmlang_spg::unified_imports::{from_rows, selected_package_version};
    let imports = from_rows(&package.tables["imports"], false).map_err(validation)?;
    let version = selected_package_version(&imports, "stdlib").map_err(validation)?;
    // The two open publications share a version. The selected local frame
    // disambiguates them for launcher authoring and later native replay.
    if version == frame::OPEN_STDLIB
        && crate::launch_arguments::qualified_frame(package, launch::FRAME_NAME)
            .is_ok_and(|(call, _)| call.impl_hash == launch::DESCRIPTOR_FRAME)
    {
        return Ok(frame::Catalog::Descriptor);
    }
    frame::Catalog::for_version(version).map_err(validation)
}

pub(crate) fn author(
    package: &Package,
    signature: &FunctionSignature,
    body: &Block,
    provided: &str,
) -> Result<(NamedFunctionText, Value)> {
    if provided != BOOTSTRAP_LENGTH_CONTRACT {
        return Err(validation(
            "ordinary launcher requires its exact empty provided contract",
        ));
    }
    let window = bootstrap_launcher::ordinary_launch_window(body).map_err(validation)?;
    let mut stock = body.clone();
    bootstrap_callable::take(&mut stock).map_err(validation)?;
    bootstrap_source_tokens::take(&mut stock).map_err(validation)?;
    launcher_receive::check_with_window(&stock, &parse_quote!(args), provided, window)?;
    let stdio = frame::IO.map(|name| changes::pinned_package_requirement(package, "stdlib", name));
    let [stdin, read, stdout, write] = stdio;
    NamedFunctionText::from_ordinary_launcher(
        &body.to_token_stream().to_string(),
        signature,
        [stdin?, read?, stdout?, write?],
        selected_catalog(package)?,
    )
    .map_err(validation)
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
    if target != native::LINUX_X86_64 || row["provided_contract_hash"] != BOOTSTRAP_LENGTH_CONTRACT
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
    let io = launch::requirements(&row["canonical_body"]).map_err(validation)?;
    let selection = launch::catalog(&row["canonical_body"]).map_err(validation)?;
    let mut calls = ordinary_output::selected_io(package, id, &io, bindings, target, selection)?.to_vec();
    let direct = launch::selected_direct_calls(&row["canonical_body"]).map_err(validation)?;
    for (index, ((name, _), reference)) in launch::sites(selection).into_iter().zip(direct).enumerate() {
        let pin = reference.impl_hash.as_str();
        let selected = catalog
            .get(name)
            .ok_or_else(|| validation(format!("missing exact launcher binding {name}")))?;
        let (scope, actual) = selected.select(target, &package.tables["functions"])?;
        let provider = &package.tables["functions"][actual];
        if scope != target
            || actual != pin
            || selected.pin.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
            || provider["provided_contract_hash"] != BOOTSTRAP_LENGTH_CONTRACT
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
            required_contract_hash: BOOTSTRAP_LENGTH_CONTRACT.into(),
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

fn paths() -> [Path; 12] {
    let items = frame::IO
        .into_iter()
        .chain(launch::SITES.map(|(name, _)| name))
        .map(|name| syn::parse_str(&name.replace('.', "::")).expect("registered launcher path"))
        .collect::<Vec<_>>();
    items
        .try_into()
        .ok()
        .expect("registered launcher call order")
}

fn constants() -> [(Ident, Ident); 2] {
    [frame::READ_OUTCOME, frame::IO_ERROR].map(|hash| {
        (
            quote::format_ident!("Constant_{hash}"),
            crate::native_constant::symbol(hash),
        )
    })
}

struct Lowering {
    paths: [String; 12],
    symbols: [Ident; 12],
    checked_prefix: bool,
}

impl Lowering {
    fn new(calls: &[ResolvedCall; 12], checked_prefix: bool) -> Self {
        Self {
            paths: paths().map(|path| path.to_token_stream().to_string()),
            symbols: calls.each_ref().map(|call| native::source_symbol(&call.callee_impl_hash)),
            checked_prefix,
        }
    }
}

impl VisitMut for Lowering {
    fn visit_path_mut(&mut self, path: &mut Path) {
        for (named, rust) in constants() {
            if let Some(first) = path
                .segments
                .first_mut()
                .filter(|first| first.ident == named)
            {
                first.ident = rust;
            }
        }
        visit_mut::visit_path_mut(self, path);
    }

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
    let checked_prefix = launch::uses_hosted_abi(&row["canonical_body"]).map_err(validation)?;
    Lowering::new(&calls, checked_prefix).visit_block_mut(&mut body);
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
    fn visit_path_mut(&mut self, path: &mut Path) {
        for (named, rust) in constants() {
            if let Some(first) = path
                .segments
                .first_mut()
                .filter(|first| first.ident == rust)
            {
                first.ident = named;
            }
        }
        visit_mut::visit_path_mut(self, path);
    }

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
            (calls[2].clone(), parse_quote!(stdlib::io::stdout)),
            (calls[3].clone(), parse_quote!(stdlib::io::write_all)),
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
        if let Some(hosted) = source.hosted {
            checked_prefix = true;
            check_callable_branch(&mut stock_rust, hosted, calls, 16)?;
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
        Lowering::new(calls, checked_prefix).visit_block_mut(&mut expected);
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
    let bindings: [(ResolvedCall, Path); 12] = calls
        .clone()
        .into_iter()
        .zip(paths())
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| invalid())?;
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

fn check_owned_projection(
    server: &Server, program: &Program, package: &Package, file: &syn::File,
    projection: &owned_linux_projection::Projection,
) -> Result<Value> {
    let fields = projection.fields().map_err(validation)?;
    let field = |i: usize| &projection.frame[fields[i].clone()];
    let implementation = std::str::from_utf8(field(0)).map_err(validation)?;
    let catalog = Server::native_catalog(program)?;
    let interface = projection.interface().map_err(validation)?;
    let binding = catalog.get(interface)
        .ok_or_else(|| validation("missing selected owned Linux projection binding"))?;
    let (scope, selected) = binding.select(native::LINUX_X86_64, &program.tables["functions"])?;
    let row = &program.tables["functions"][selected];
    let named: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let signature = package.function_signature(row).map_err(validation)?;
    if scope != native::LINUX_X86_64 || selected != implementation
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
    Ok(json!({
        "interface": interface, "implementation_hash": implementation, "frame_bytes": projection.frame.len(),
        "copied_source_bytes": projection.source_bytes().map_err(validation)?,
        "output_bytes": source.len(), "rust_sha256": format!("{:x}", Sha256::digest(&source)),
        "target": ["x86_64", "linux"], "allocation_denial": 2,
    }))
}

fn check_helper_capacity(helper: &Value) -> Result<Value> {
    use llmlang_spg::canonical_ast::{
        byte_renderer_source::reserved::MAX_ADDITIONAL, ordinary_project_helper::FIXED_BYTES,
    };
    let base = MAX_ADDITIONAL + FIXED_BYTES;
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
        || helper["subject"]["capacity"]["fixed"] != FIXED_BYTES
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
        if program.name != frame::OWNER
            || program.selection.entry_point.as_ref() != Some(id)
            || !output.executable
        {
            return Err(validation(
                "ordinary launcher must be its compiler's selected executable main",
            ));
        }
        let row = &program.tables["functions"][id];
        if launch::catalog(&row["canonical_body"]).map_err(validation)? != selected_catalog(&program.package())? {
            return Err(validation("launcher projectors do not match the selected stdlib"));
        }
        let function = NamedFunctionText::reopen_ordinary_run_frame(id, row).map_err(validation)?;
        let named = function
            .named_text
            .ok_or_else(|| validation("missing ordinary launcher named source"))?;
        let original: Block = syn::parse_str(&named.text).map_err(validation)?;
        let window = bootstrap_launcher::ordinary_launch_window(&original).map_err(validation)?;
        if window != launch::receive_window(&row["canonical_body"]).map_err(validation)? {
            return Err(validation("ordinary launcher receive window differs from its canonical body"));
        }
        let mut stock = original.clone();
        let callable = bootstrap_callable::take(&mut stock).map_err(validation)?.map(|branch| branch.version());
        let profile = bootstrap_source_tokens::take(&mut stock).map_err(validation)?;
        let receive = launcher_receive::check_with_window(
            &stock, &parse_quote!(args), BOOTSTRAP_LENGTH_CONTRACT, window,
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
            .get(launch::HELPER_PIN)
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
            "helper_capacity": check_helper_capacity(helper)?,
            "file_exit_order": {"before_stdout": ["input"], "write_exit": ["stdout", "input"]},
        });
        if let Some(version) = callable {
            let typed = version == bootstrap_callable::TYPED_VERSION;
            let flow = version == bootstrap_callable::FLOW_VERSION;
            let hosted = version == bootstrap_callable::HOSTED_VERSION;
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
                checked.insert(projection.interface().map_err(validation)?.to_owned(),
                    check_owned_projection(server, program, package, &file, &projection)?);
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
        Lowering { paths: paths().map(|path| path.to_token_stream().to_string()),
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
