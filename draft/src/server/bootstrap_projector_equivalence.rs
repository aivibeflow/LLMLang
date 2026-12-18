//! U018 comparison of the shipped row projector and its offset and link-join dependencies.
use super::{
    bootstrap_decimal::DECIMAL,
    bootstrap_path::{self, CONTRACT, EXTEND, TO_VEC},
    bootstrap_size_boundary::{translate, PROJECTOR},
    bootstrap_tokens::{EXPECTED, OWNER, TOKEN},
    callable_source,
    framing_projection::{emitted, Bootstrap},
    native, validation, Package, Result,
};
use llmlang_spg::{named_function_text::NamedFunctionText, FunctionSignature};
use quote::{quote, ToTokens};
use std::collections::BTreeMap;
use syn::{parse_quote, visit_mut::VisitMut, Expr, ExprCall, ExprLit, ExprRange, Lit, RangeLimits};

const OFFSET_EMITTER: &str = "e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de";
const JOIN: &str = "b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06";

fn vector_argument(arg: &Expr) -> Result<&Expr> {
    let Expr::Reference(reference) = arg else {
        return Err(validation("missing historical vector view"));
    };
    let Expr::Index(index) = reference.expr.as_ref() else {
        return Err(validation("missing historical whole slice"));
    };
    if reference.mutability.is_some()
        || !matches!(
            index.index.as_ref(),
            Expr::Range(ExprRange {
                start: None,
                end: None,
                limits: RangeLimits::HalfOpen(_),
                ..
            })
        )
    {
        return Err(validation("changed historical vector slice mode or extent"));
    }
    let Expr::Paren(base) = index.expr.as_ref() else {
        return Err(validation("missing historical vector slice base"));
    };
    Ok(&base.expr)
}

fn vector_owner(arg: &Expr) -> Result<&Expr> {
    if let Expr::Reference(reference) = arg {
        if reference.mutability.is_some() {
            if let Expr::Paren(owner) = reference.expr.as_ref() {
                if matches!(owner.expr.as_ref(), Expr::Path(path) if path.path.get_ident().is_some())
                {
                    return Ok(&owner.expr);
                }
            }
        }
    }
    Err(validation(
        "changed historical vector append owner or exclusive borrow",
    ))
}

/// Invert only the emitted call veneers. The checked named grammar sees
/// every original statement, branch, table entry and operand in order.
struct HistoricalCalls<'a> {
    direct: &'a [(&'static str, usize)],
    failure: Option<super::ServerError>,
}

impl HistoricalCalls<'_> {
    fn source_call(&self, call: &ExprCall) -> Result<Option<Expr>> {
        let path = call.func.to_token_stream().to_string();
        if path == quote!(<[_]>::len).to_string() && call.args.len() == 1 {
            let input = vector_argument(&call.args[0])?;
            return Ok(Some(parse_quote!(slice::len(#input))));
        }
        let Some(pin) = path.strip_prefix("llmlang_source_") else {
            return Ok(None);
        };
        match (pin, call.args.len()) {
            (TO_VEC, 1) => {
                let input = vector_argument(&call.args[0])?;
                Ok(Some(parse_quote!(stdlib::to_vec(#input))))
            }
            (EXTEND, 2) => {
                let owner = vector_owner(&call.args[0])?;
                let input = vector_argument(&call.args[1])?;
                Ok(Some(
                    parse_quote!(stdlib::extend_from_slice(#owner, #input)),
                ))
            }
            (callee, arity) if self.direct.contains(&(callee, arity)) => {
                let args = &call.args;
                Ok(Some(parse_quote!(call(#callee, #CONTRACT, #args))))
            }
            _ => Err(validation(
                "unexpected historical projector dependency call",
            )),
        }
    }
}

impl VisitMut for HistoricalCalls<'_> {
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        syn::visit_mut::visit_expr_mut(self, expr);
        if self.failure.is_none() {
            if let Expr::Call(call) = expr {
                match self.source_call(call) {
                    Ok(Some(source)) => *expr = source,
                    Ok(None) => {}
                    Err(error) => self.failure = Some(error),
                }
            }
        }
    }
}

struct ActiveCalls<'a>(&'a [(&'static str, &'static str)]);

impl VisitMut for ActiveCalls<'_> {
    fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
        if matches!(call.func.as_ref(), Expr::Path(path) if path.path.is_ident("call")) {
            let Some(Expr::Lit(ExprLit {
                lit: Lit::Str(pin), ..
            })) = call.args.first_mut()
            else {
                panic!("missing exact projector dependency pin");
            };
            let (_, current) = self
                .0
                .iter()
                .find(|(original, _)| *original == pin.value())
                .expect("exact active mapping for historical dependency");
            *pin = syn::LitStr::new(current, pin.span());
        }
        syn::visit_mut::visit_expr_call_mut(self, call);
    }
}

const ACTIVE_SCANNER: &str = "9cad208e72c24b3c3f4f225d6a89d492cfd88b096e3877885673b70c7bcd1e78";
const ACTIVE_DECIMAL: &str = "d9fa7126b614d19e3bf11508cafcb56627b77d4baa24424a0c55d046b42c61ca";
const ACTIVE_QUOTED: &str = "eae53721b60e18058289ae7fb3f1688c64593750f5352b76f70faed67d0e752b";

/// Recover the original call syntax while retaining the entire emitted body.
fn historical_body(
    item: &syn::ItemFn,
    direct: &[(&'static str, usize)],
) -> Result<syn::Block> {
    let mut source = item.block.as_ref().clone();
    let mut inverse = HistoricalCalls { direct, failure: None };
    inverse.visit_block_mut(&mut source);
    match inverse.failure {
        Some(error) => Err(error),
        None => Ok(source),
    }
}

/// Compare the complete archived projector with its original call identities.
fn compare_projector(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    use super::bootstrap_lengths::LENGTH_FIELD;
    const DISPATCH: &str = "217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac";
    let required = [
        (LENGTH_FIELD, 2),
        ("d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26", 1),
        ("abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338", 1),
        ("460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db", 2),
        (JOIN, 2),
        (OFFSET_EMITTER, 1),
        ("085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6", 1),
        ("dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9", 2),
    ];
    bootstrap_path::check_private(
        package, bootstrap, OWNER, PROJECTOR,
        "(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, source_mode: U8, links: ByteSlice) -> ByteVec",
        1, required.len() + 2,
    )?;
    if !bootstrap_path::direct(bootstrap, DISPATCH, PROJECTOR)
        || required.iter().any(|(callee, _)| !bootstrap_path::direct(bootstrap, PROJECTOR, callee))
    {
        return Err(validation("missing original projector call edge"));
    }
    bootstrap_path::byte_vectors(bootstrap, PROJECTOR)?;
    let symbol = native::source_symbol(PROJECTOR);
    let item = emitted(file, symbol.clone())?;
    let head: syn::Signature = parse_quote! {
        fn #symbol(input: &[u8], implementation: &[u8], contract: &[u8], signature: &[u8],
            source_mode: u8, links: &[u8]) -> Vec<u8>
    };
    if item.sig.to_token_stream().to_string() != head.to_token_stream().to_string() {
        return Err(validation(format!("changed emitted projector signature: {}", item.sig.to_token_stream())));
    }
    let row = &package.tables["functions"][PROJECTOR];
    let signature = package.function_signature(row).map_err(validation)?;
    let imports = super::bootstrap_calls::byte_vectors(package)?;
    let project = |source: &str| {
        callable_source::project_with_imports(package, signature.clone(), source, &imports)?
            .body_hash().map_err(validation)
    };
    let old = historical_body(item, &required)?.into_token_stream().to_string();
    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing historical projector source"))?;
    Ok((project(&old)?, project(source)?))
}

pub(super) fn compare(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<BTreeMap<String, (String, String)>> {
    let cases = [
        (
            OFFSET_EMITTER,
            "(input: ByteSlice) -> ByteVec",
            ["input"].as_slice(),
            [(TOKEN, ACTIVE_SCANNER), (DECIMAL, ACTIVE_DECIMAL)],
            "8a45544dce49d224e05919c14c77b4923aeb18bb4d195f724b9959dff458fc1c",
        ),
        (
            JOIN,
            "(input: ByteSlice, links: ByteSlice) -> ByteVec",
            ["input", "links"].as_slice(),
            [(TOKEN, ACTIVE_SCANNER), (EXPECTED, ACTIVE_QUOTED)],
            "a2bcbb51647b1b99cc25a956151a9708851b23cf4afcc816a203411cbe58aac4",
        ),
    ];
    let mut pairs: BTreeMap<_, _> = cases
        .into_iter()
        .map(|(id, prototype, parameters, pins, active_hash)| {
            bootstrap_path::check_private(package, bootstrap, OWNER, id, prototype, 1, 4)?;
            if !bootstrap_path::direct(bootstrap, PROJECTOR, id)
                || pins
                    .iter()
                    .any(|(old, _)| !bootstrap_path::direct(bootstrap, id, old))
            {
                return Err(validation("missing exact historical projector call key"));
            }
            let item = emitted(file, native::source_symbol(id))?;
            let arguments: Vec<_> = parameters
                .iter()
                .map(|name| syn::Ident::new(name, proc_macro2::Span::call_site()))
                .collect();
            let symbol = native::source_symbol(id);
            let head: syn::Signature = parse_quote!(fn #symbol(#(#arguments: &[u8]),*) -> Vec<u8>);
            assert_eq!(
                item.sig.to_token_stream().to_string(),
                head.to_token_stream().to_string()
            );
            let row = &package.tables["functions"][id];
            let signature = package.function_signature(row).map_err(validation)?;
            let (clone, append) = bootstrap_path::byte_vectors(bootstrap, id)?.into_requirements();
            let encode = |tokens, signature: &FunctionSignature| {
                let (_, canonical) = NamedFunctionText::from_bootstrap_emitter(
                    tokens,
                    signature,
                    clone.clone(),
                    append.clone(),
                )
                .map_err(validation)?;
                canonical.body.body_hash().map_err(validation)
            };
            let old_source = historical_body(item, &[(pins[0].0, 3), (pins[1].0, 3)])?;
            let old = encode(
                translate(&old_source.to_token_stream().to_string()).0,
                &signature,
            )?;
            let source = row["canonical_body"]
                .as_str()
                .ok_or_else(|| validation("missing archived projector dependency"))?;
            let (tokens, _) = translate(source);
            let new = encode(tokens.clone(), &signature)?;

            // A separate checked projection maps the explicit old call keys to
            // the exact active providers. This hash is never used for equality.
            let mut current: syn::Block = syn::parse2(tokens).map_err(validation)?;
            ActiveCalls(&pins).visit_block_mut(&mut current);
            assert_eq!(
                encode(current.into_token_stream(), &signature)?,
                active_hash,
                "{id}: active MCP BodyHash"
            );
            Ok((id.into(), (old, new)))
        })
        .collect::<Result<_>>()?;
    pairs.insert(PROJECTOR.into(), compare_projector(package, bootstrap, file)?);
    Ok(pairs)
}

#[test]
fn projector_comparison_keeps_the_branch_modes_and_emitted_pin_arity() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(OWNER))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (historical, candidate) = compare_projector(&package, &bootstrap, &file)?;
    assert_eq!(historical, candidate);

    let mut changed = file.clone();
    let symbol = native::source_symbol(PROJECTOR);
    let item = changed.items.iter_mut().find_map(|item| match item {
        syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
        _ => None,
    }).expect("emitted projector");
    let body = item.block.to_token_stream().to_string();
    let branch = body.replace("source_mode == 4", "source_mode == 5");
    assert_ne!(body, branch);
    item.block = Box::new(syn::parse_str(&branch).map_err(validation)?);
    let (historical, candidate) = compare_projector(&package, &bootstrap, &changed)?;
    assert_ne!(historical, candidate);

    let field = super::bootstrap_lengths::LENGTH_FIELD;
    let callee = native::source_symbol(field);
    let inverse = HistoricalCalls { direct: &[(field, 2)], failure: None };
    let valid: ExprCall = parse_quote!(#callee(input, offset));
    let missing_count: ExprCall = parse_quote!(#callee(input));
    assert!(inverse.source_call(&valid)?.is_some());
    assert!(inverse.source_call(&missing_count).is_err());
    Ok(())
}
