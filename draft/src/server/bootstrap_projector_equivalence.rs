//! U018 comparison of the shipped row projector and its offset and link-join dependencies.
use super::{
    bootstrap_decimal::DECIMAL,
    bootstrap_path::{self, CONTRACT, EXTEND, PUSH, TO_VEC},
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
const READ_EMITTER: &str = "085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6";
const JOIN: &str = "b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06";
const LINK_VALIDATOR: &str = "460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db";
const GUARD_DISPATCH: &str = "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0";
const GUARD_REWRITE: &str = "b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af";
// Reproduce with tests/bootstrap_projector_reference.py.
const GUARD_DISPATCH_HASH: &str = "3655a41e0e37204b4c532be668ec23b7575023c548fe4fecf8ad82a703143885";
const COMMAND_DISPATCH: &str = "217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac";
const COMBINED: &str = "6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3";
const FULL: &str = "8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b";
const MULTI: &str = "820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1";
const LEAF: &str = "bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238";
pub(super) const DETACHED_REWRITE: &str = "184ee0382ceda231744b3f3fe8e0b4f7876466bf3461b099bec057ba1a61acb9";
pub(super) const DETACHED_REWRITE_PROBE: &str = "bootstrap_rust_compiller.archive_rewrite_probe";
const DETACHED_REWRITE_BODY: &str = "950250e6e50f9b3d74d5bbfd01770cb85dba89a0d529b87d77c385177dab6098";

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
    direct: &'a [(&'a str, usize)],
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
            (PUSH, 2) => {
                let owner = vector_owner(&call.args[0])?;
                let value = &call.args[1];
                Ok(Some(parse_quote!(stdlib::push_value(#owner, #value))))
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
pub(super) fn historical_body(
    item: &syn::ItemFn,
    direct: &[(&str, usize)],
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
    if !bootstrap_path::direct(bootstrap, COMMAND_DISPATCH, PROJECTOR)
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

/// Compare the complete archived guard dispatcher and its source rewriter.
fn compare_guard_components(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<BTreeMap<String, (String, String)>> {
    use llmlang_spg::canonical_ast::guard_projector::{DISPATCH_SIGNATURE, REWRITE_SIGNATURE};
    use super::bootstrap_lengths::LENGTH_FIELD;

    bootstrap_path::check_private(package, bootstrap, OWNER, GUARD_DISPATCH, DISPATCH_SIGNATURE, 1, 3)?;
    bootstrap_path::check_private(package, bootstrap, OWNER, GUARD_REWRITE, REWRITE_SIGNATURE, 1, 2)?;
    if !bootstrap_path::direct(bootstrap, COMMAND_DISPATCH, GUARD_DISPATCH)
        || !bootstrap_path::direct(bootstrap, GUARD_DISPATCH, LENGTH_FIELD)
        || !bootstrap_path::direct(bootstrap, GUARD_DISPATCH, GUARD_REWRITE)
    {
        return Err(validation("missing archived guard-projector call edge"));
    }

    let [dispatch, rewrite] = [GUARD_DISPATCH, GUARD_REWRITE].map(native::source_symbol);
    let dispatch_head: syn::Signature = parse_quote! {
        fn #dispatch(input: &[u8], implementation: &[u8], contract: &[u8],
            signature: &[u8], links: &[u8]) -> Vec<u8>
    };
    let rewrite_head: syn::Signature = parse_quote! {
        fn #rewrite(input: &[u8], source_signature: &[u8], implementation: &[u8],
            signature: &[u8], links: &[u8]) -> Vec<u8>
    };
    let dispatch = emitted(file, dispatch)?;
    let rewrite = emitted(file, rewrite)?;
    for (item, expected) in [(dispatch, dispatch_head), (rewrite, rewrite_head)] {
        if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(validation("changed emitted guard component signature"));
        }
    }

    let imports = super::bootstrap_calls::byte_vectors(package)?;
    let clone = bootstrap_path::requirement(bootstrap, GUARD_DISPATCH, TO_VEC, "stdlib.to_vec",
        "<T>(value: CloneSequence<T>) -> Vector<T>")?;
    let (rewrite_clone, append) = bootstrap_path::byte_vectors(bootstrap, GUARD_REWRITE)?.into_requirements();
    if clone != imports["stdlib.to_vec"] || rewrite_clone != clone || append != imports["stdlib.extend_from_slice"] {
        return Err(validation("changed archived guard-projector vector requirements"));
    }

    let original = |id| package.tables["functions"][id]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived guard component source"));
    let dispatch_sig = package.function_signature(&package.tables["functions"][GUARD_DISPATCH]).map_err(validation)?;
    let rewrite_sig = package.function_signature(&package.tables["functions"][GUARD_REWRITE]).map_err(validation)?;
    let dispatch_hash = |source: &str| -> Result<String> {
        let (text, body) = NamedFunctionText::from_bootstrap_dispatch(translate(source).0, &dispatch_sig, clone.clone())
            .map_err(validation)?;
        let calls = text.guard_dispatch_calls().map_err(validation)?
            .ok_or_else(|| validation("missing archived guard dispatcher call keys"))?;
        for (call, expected) in calls.iter().zip([LENGTH_FIELD, GUARD_REWRITE]) {
            if call.impl_hash != expected || call.required_contract_hash != CONTRACT {
                return Err(validation("changed archived guard dispatcher call keys"));
            }
        }
        body.body.body_hash().map_err(validation)
    };
    let rewrite_hash = |source: &str| -> Result<String> {
        let (text, body) = NamedFunctionText::from_bootstrap_emitter(
            translate(source).0, &rewrite_sig, rewrite_clone.clone(), append.clone(),
        ).map_err(validation)?;
        if text.guard_rewrite().map_err(validation)?.is_none() {
            return Err(validation("missing archived guard rewrite"));
        }
        body.body.body_hash().map_err(validation)
    };
    let old_dispatch = historical_body(dispatch, &[(LENGTH_FIELD, 2), (GUARD_REWRITE, 5)])?;
    let old_dispatch_hash = dispatch_hash(&old_dispatch.into_token_stream().to_string())?;
    if old_dispatch_hash != GUARD_DISPATCH_HASH {
        return Err(validation(format!("changed independent guard dispatcher hash: {old_dispatch_hash}")));
    }
    let old_rewrite = historical_body(rewrite, &[])?;
    Ok(BTreeMap::from([
        (GUARD_DISPATCH.into(), (old_dispatch_hash, dispatch_hash(original(GUARD_DISPATCH)?)?)),
        (GUARD_REWRITE.into(), (rewrite_hash(&old_rewrite.into_token_stream().to_string())?,
            rewrite_hash(original(GUARD_REWRITE)?)?)),
    ]))
}

/// Compare the two archived command dispatchers and both rewrite providers.
fn compare_command_components(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<BTreeMap<String, (String, String)>> {
    use super::bootstrap_lengths::LENGTH_FIELD;
    use llmlang_spg::canonical_ast::{
        command_dispatch::SIGNATURE as COMBINED_SIGNATURE,
        command_rewrite::{LEAF_SIGNATURE, MULTI_SIGNATURE},
        guard_projector::DISPATCH_SIGNATURE,
    };
    let [combined, full, multi, leaf] = [COMBINED, FULL, MULTI, LEAF].map(native::source_symbol);
    let cases: [(_, _, _, syn::Signature, &[_]); 4] = [
        (COMBINED, COMMAND_DISPATCH, COMBINED_SIGNATURE,
            parse_quote!(fn #combined(input: &[u8], implementation: &[u8], contract: &[u8],
                signature: &[u8], links: &[u8], full: bool) -> Vec<u8>),
            &[(FULL, 5), (LENGTH_FIELD, 2), (MULTI, 6)]),
        (FULL, COMBINED, DISPATCH_SIGNATURE,
            parse_quote!(fn #full(input: &[u8], implementation: &[u8], contract: &[u8],
                signature: &[u8], links: &[u8]) -> Vec<u8>),
            &[(LENGTH_FIELD, 2), (LEAF, 1)]),
        (MULTI, COMBINED, MULTI_SIGNATURE,
            parse_quote!(fn #multi(input: &[u8], source_signature: &[u8], implementation: &[u8],
                signature: &[u8], links: &[u8], full: bool) -> Vec<u8>),
            &[]),
        (LEAF, FULL, LEAF_SIGNATURE,
            parse_quote!(fn #leaf(input: &[u8]) -> Vec<u8>), &[]),
    ];
    let imports = super::bootstrap_calls::byte_vectors(package)?;
    cases.into_iter().map(|(id, caller, prototype, expected, edges)| {
        let rewrite = edges.is_empty();
        bootstrap_path::check_private(package, bootstrap, OWNER, id, prototype, 1,
            edges.len() + 1 + usize::from(rewrite))?;
        let append = if rewrite {
            let (clone, append) = bootstrap_path::byte_vectors(bootstrap, id)?.into_requirements();
            if clone != imports["stdlib.to_vec"] || append != imports["stdlib.extend_from_slice"] {
                return Err(validation("changed archived command rewriter vector requirements"));
            }
            Some(append)
        } else {
            let clone = bootstrap_path::requirement(bootstrap, id, TO_VEC, "stdlib.to_vec",
                "<T>(value: CloneSequence<T>) -> Vector<T>")?;
            if clone != imports["stdlib.to_vec"] {
                return Err(validation("changed archived command dispatcher clone requirement"));
            }
            None
        };
        if !bootstrap_path::direct(bootstrap, caller, id)
            || edges.iter().any(|(callee, _)| !bootstrap_path::direct(bootstrap, id, callee))
        {
            return Err(validation("missing archived command-projector call edge"));
        }
        let item = emitted(file, expected.ident.clone())?;
        if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(validation(format!("changed emitted command signature: {id}")));
        }
        let row = &package.tables["functions"][id];
        let signature = package.function_signature(row).map_err(validation)?;
        let hash = |source: &str| -> Result<String> {
            let tokens = translate(source).0;
            let clone = imports["stdlib.to_vec"].clone();
            let body = if let Some(append) = &append {
                let (text, body) = NamedFunctionText::from_bootstrap_emitter(tokens, &signature, clone, append.clone())
                    .map_err(validation)?;
                if !text.is_command_rewrite() {
                    return Err(validation("missing archived command rewriter"));
                }
                body
            } else {
                let (text, body) = NamedFunctionText::from_bootstrap_dispatch(tokens, &signature, clone)
                    .map_err(validation)?;
                let calls = text.command_dispatch_calls().map_err(validation)?
                    .ok_or_else(|| validation("missing archived command dispatch keys"))?;
                if calls.len() != edges.len()
                    || calls.iter().zip(edges).any(|(call, (callee, _))| {
                        call.impl_hash != *callee || call.required_contract_hash != CONTRACT
                    })
                {
                    return Err(validation("changed archived command dispatch keys"));
                }
                body
            };
            body.body.body_hash().map_err(validation)
        };
        let historical = historical_body(item, edges)?.into_token_stream().to_string();
        let source = row["canonical_body"].as_str()
            .ok_or_else(|| validation("missing archived command source"))?;
        Ok((id.into(), (hash(&historical)?, hash(source)?)))
    }).collect()
}

/// Restore the scalar cast types printed in Rust spelling by the old backend.
struct ReadCasts;

impl VisitMut for ReadCasts {
    fn visit_expr_cast_mut(&mut self, cast: &mut syn::ExprCast) {
        if let syn::Type::Path(ty) = cast.ty.as_mut() {
            if let Some(name) = ty.path.get_ident() {
                let prior = match name.to_string().as_str() {
                    "i64" => Some("I64"),
                    "u32" => Some("U32"),
                    "u8" => Some("U8"),
                    _ => None,
                };
                if let Some(prior) = prior {
                    ty.path.segments[0].ident = syn::Ident::new(prior, name.span());
                }
            }
        }
        syn::visit_mut::visit_expr_cast_mut(self, cast);
    }
}

/// Compare an archived emitter with the exact typed grammar and original calls.
fn compare_archived_emitter(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
    id: &str,
) -> Result<(String, String)> {
    let symbol = native::source_symbol(id);
    let (prototype, callee, signature, project): (_, _, syn::Signature, fn(_, _, _) -> _) = match id {
        READ_EMITTER => (
            "(input: ByteSlice) -> ByteVec",
            DECIMAL,
            parse_quote!(fn #symbol(input: &[u8]) -> Vec<u8>),
            NamedFunctionText::archived_read_emitter,
        ),
        LINK_VALIDATOR => (
            "(input: ByteSlice, links: ByteSlice) -> ByteVec",
            EXPECTED,
            parse_quote!(fn #symbol(input: &[u8], links: &[u8]) -> Vec<u8>),
            NamedFunctionText::archived_link_validator,
        ),
        _ => return Err(validation("unknown archived emitter")),
    };
    bootstrap_path::check_private(package, bootstrap, OWNER, id, prototype, 1, 4)?;
    let edges = [(TOKEN, 3), (callee, 3)];
    if !bootstrap_path::direct(bootstrap, PROJECTOR, id)
        || edges.iter().any(|(callee, _)| !bootstrap_path::direct(bootstrap, id, callee))
    {
        return Err(validation(format!("missing original emitter call edge: {id}")));
    }
    let item = emitted(file, symbol)?;
    if item.sig.to_token_stream().to_string() != signature.to_token_stream().to_string() {
        return Err(validation(format!("changed emitted signature: {id}")));
    }
    let (clone, append) = bootstrap_path::byte_vectors(bootstrap, id)?.into_requirements();
    let imports = super::bootstrap_calls::byte_vectors(package)?;
    if clone != imports["stdlib.to_vec"] || append != imports["stdlib.extend_from_slice"] {
        return Err(validation(format!("changed archived emitter vector requirements: {id}")));
    }
    let encode = |source: &str| -> Result<String> {
        let (calls, ast) = project(translate(source).0, &clone, &append).map_err(validation)?;
        if calls.iter().zip(edges).any(|(call, (pin, _))| {
            call.impl_hash != pin || call.required_contract_hash != CONTRACT
        }) {
            return Err(validation(format!("changed original emitter call keys: {id}")));
        }
        ast.body.body_hash().map_err(validation)
    };
    let mut historical = historical_body(item, &edges)?;
    if id == READ_EMITTER {
        ReadCasts.visit_block_mut(&mut historical);
    }
    let historical = historical.into_token_stream().to_string();
    let source = package.tables["functions"][id]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation(format!("missing archived emitter source: {id}")))?;
    Ok((encode(&historical)?, encode(source)?))
}

/// Compare the published archive row whose signature-based rewrite is detached
/// from the compiler's released executable call graph.
fn compare_detached_rewrite(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    bootstrap_path::check_private(
        package, bootstrap, OWNER, DETACHED_REWRITE, "(input: ByteSlice, links: ByteSlice) -> ByteVec", 0, 2,
    )?;
    let symbol = native::source_symbol(DETACHED_REWRITE);
    let item = emitted(file, symbol.clone())?;
    let expected: syn::Signature = parse_quote!(fn #symbol(input: &[u8], links: &[u8]) -> Vec<u8>);
    if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed emitted detached rewrite signature"));
    }
    let row = &package.tables["functions"][DETACHED_REWRITE];
    let signature = package.function_signature(row).map_err(validation)?;
    let (clone, append) =
        bootstrap_path::byte_vectors(bootstrap, DETACHED_REWRITE)?.into_requirements();
    let imports = super::bootstrap_calls::byte_vectors(package)?;
    if clone != imports["stdlib.to_vec"] || append != imports["stdlib.extend_from_slice"] {
        return Err(validation("changed detached rewrite vector requirements"));
    }
    let encode = |source: &str| -> Result<String> {
        let (text, body) = NamedFunctionText::from_bootstrap_emitter(
            translate(source).0, &signature, clone.clone(), append.clone(),
        ).map_err(validation)?;
        if text.authenticated_rewrite().map_err(validation)?.is_none() {
            return Err(validation("missing signature-based source rewrite"));
        }
        body.body.body_hash().map_err(validation)
    };
    let historical = historical_body(item, &[])?.into_token_stream().to_string();
    let source = row["canonical_body"].as_str()
        .ok_or_else(|| validation("missing detached rewrite source"))?;
    let candidate = encode(source)?;
    if candidate != DETACHED_REWRITE_BODY {
        return Err(validation("changed detached rewrite BodyHash observed in native replay"));
    }
    Ok((encode(&historical)?, candidate))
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
    pairs.extend(compare_guard_components(package, bootstrap, file)?);
    pairs.extend(compare_command_components(package, bootstrap, file)?);
    for id in [READ_EMITTER, LINK_VALIDATOR] {
        pairs.insert(id.into(), compare_archived_emitter(package, bootstrap, file, id)?);
    }
    pairs.insert(DETACHED_REWRITE.into(), compare_detached_rewrite(package, bootstrap, file)?);
    Ok(pairs)
}

#[test]
fn projector_comparison_keeps_the_branch_modes_and_emitted_pin_arity() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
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

/// Reject changed dependencies and altered scanner limits in the native guard dispatcher.
#[test]
fn archived_guard_components_preserve_frame_scan_and_rewrite_windows() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let pairs = compare_guard_components(&package, &bootstrap, &file)?;
    assert_eq!(pairs.len(), 2);
    for (id, (expected, actual)) in &pairs {
        assert_eq!(expected, actual, "{id}");
    }
    for (id, before, after) in [
        (GUARD_DISPATCH, "field < 8", "field < 7"),
        (GUARD_DISPATCH, GUARD_REWRITE, OFFSET_EMITTER),
        (GUARD_REWRITE, "first = 1634", "first = 1635"),
        (GUARD_REWRITE, "slot < 6", "slot < 5"),
    ] {
        let original = emitted(&file, native::source_symbol(id))?.to_token_stream().to_string();
        let changed = original.replace(before, after);
        assert_ne!(changed, original);
        let mut mutated = file.clone();
        let replacement = syn::parse_str::<syn::ItemFn>(&changed).map_err(validation)?;
        for item in &mut mutated.items {
            if matches!(item, syn::Item::Fn(function) if function.sig.ident == replacement.sig.ident) {
                *item = syn::Item::Fn(replacement.clone());
            }
        }
        assert!(compare_guard_components(&package, &bootstrap, &mutated).is_err(), "{before}");
    }
    Ok(())
}

/// Detect changes to command routing, provider pins and rewrite bounds.
#[test]
fn archived_command_components_keep_routing_and_rewrite_bounds() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let pairs = compare_command_components(&package, &bootstrap, &file)?;
    assert_eq!(pairs.len(), 4);
    for (id, (historical, candidate)) in &pairs {
        assert_eq!(historical, candidate, "{id}");
    }
    for (id, before, after) in [
        (COMBINED, "full &&", "! full &&"),
        (FULL, LEAF, MULTI),
        (MULTI, "while cursor < limit", "while cursor <= limit"),
        (LEAF, "while slot < count", "while slot <= count"),
    ] {
        let mut changed = file.clone();
        let symbol = native::source_symbol(id);
        let item = changed.items.iter_mut().find_map(|item| match item {
            syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
            _ => None,
        }).expect("emitted command function");
        let original = item.block.to_token_stream().to_string();
        let mutated = original.replacen(before, after, 1);
        assert_ne!(original, mutated, "{id}: {before}");
        item.block = Box::new(syn::parse_str(&mutated).map_err(validation)?);
        if let Ok(mutated_pairs) = compare_command_components(&package, &bootstrap, &changed) {
            let (historical, candidate) = &mutated_pairs[id];
            assert_ne!(historical, candidate, "{id}: {before}");
        }
    }
    Ok(())
}

/// Keep the historical input grammar and the decimal parser's exclusive slice.
#[test]
fn archived_read_emitter_keeps_its_grammar_and_decimal_result_borrow() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (historical, candidate) = compare_archived_emitter(&package, &bootstrap, &file, READ_EMITTER)?;
    assert_eq!(historical, candidate);

    let symbol = native::source_symbol(READ_EMITTER);
    let item = emitted(&file, symbol.clone())?;
    let original = item.block.to_token_stream().to_string();
    for (before, after) in [
        ("b\"Usize\"", "b\"USize\""),
        ("& mut value", "& value"),
        ("fallback != value", "fallback == value"),
    ] {
        let mutated = original.replacen(before, after, 1);
        assert_ne!(original, mutated, "{before}");
        let mut file = file.clone();
        let mut replacement = item.clone();
        replacement.block = Box::new(syn::parse_str(&mutated).map_err(validation)?);
        for item in &mut file.items {
            if matches!(item, syn::Item::Fn(function) if function.sig.ident == symbol) {
                *item = syn::Item::Fn(replacement.clone());
            }
        }
        assert!(compare_archived_emitter(&package, &bootstrap, &file, READ_EMITTER).is_err(), "{before}");
    }
    Ok(())
}

/// Check the validator's grammar data, link windows and provider identity.
#[test]
fn archived_link_validator_keeps_shape_and_link_windows() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (historical, candidate) = compare_archived_emitter(&package, &bootstrap, &file, LINK_VALIDATOR)?;
    assert_eq!(historical, candidate);
    let archive = package.tables["functions"][LINK_VALIDATOR]["canonical_body"].as_str().unwrap();
    assert!(NamedFunctionText::from_source_tokens(translate(archive).0).is_err());

    let symbol = native::source_symbol(LINK_VALIDATOR);
    let original = emitted(&file, symbol.clone())?.block.to_token_stream().to_string();
    for (before, after) in [
        ("b\"Usize\"", "b\"USize\""),
        ("pin + 128", "pin + 129"),
        (EXPECTED, TOKEN),
    ] {
        let mut file = file.clone();
        let mutated = original.replacen(before, after, 1);
        assert_ne!(original, mutated, "{before}");
        let item = file.items.iter_mut().find_map(|item| match item {
            syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
            _ => None,
        }).expect("emitted link validator");
        item.block = Box::new(syn::parse_str(&mutated).map_err(validation)?);
        assert!(compare_archived_emitter(&package, &bootstrap, &file, LINK_VALIDATOR).is_err(), "{before}");
    }
    Ok(())
}

/// Execute the detached archive row and check the probe's graph boundary.
#[test]
fn detached_rewrite_preserves_signature_routes_and_quoted_bytes() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};
    use std::process::Command;

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let regular = framing_projection::lower_entry(OWNER, &package)?;
    let probe = framing_projection::lower_entry_with_probe(
        OWNER, &package, Some((DETACHED_REWRITE_PROBE, DETACHED_REWRITE)),
    )?;
    assert!(!regular.output.calls.contains_key(DETACHED_REWRITE));
    let mut calls = probe.output.calls.clone();
    assert!(calls.remove(DETACHED_REWRITE).is_some());
    assert_eq!(regular.output.calls, calls);
    assert_eq!(regular.root, probe.root);
    let file = syn::parse_file(&probe.output.source).map_err(validation)?;
    let (historical, candidate) = compare_detached_rewrite(&package, &probe, &file)?;
    assert_eq!(historical, candidate);

    let symbol = native::source_symbol(DETACHED_REWRITE);
    let mut changed = file.clone();
    let item = changed.items.iter_mut().find_map(|item| match item {
        syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
        _ => None,
    }).expect("emitted detached rewriter");
    let body = item.block.to_token_stream().to_string();
    let altered = body.replace("byte == 39", "byte == 40");
    assert_ne!(body, altered);
    item.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    assert!(compare_detached_rewrite(&package, &probe, &changed).is_err());

    let harness = quote! {
        #[test]
        fn detached_rewrite_observations() {
            let cases: &[(&[u8], &[u8])] = &[
                (b"(input: ByteSlice, links: ByteSlice) -> ByteVec",
                    b"fn lower_authenticated_source(input: &[u8], links: &[u8]) -> Vec<u8> "),
                (b"(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec",
                    b"fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }\nfn projector_append(out: &mut Vec<u8>, bytes: &[u8]) { out.extend_from_slice(bytes); }\nfn project_command_entry(input: &[u8], implementation: &[u8], contract: &[u8], signature: &[u8], links: &[u8]) -> Vec<u8> "),
                (b"(input: ByteSlice) -> ByteVec",
                    b"fn lower_command_entry(input: &[u8]) -> Vec<u8> "),
            ];
            let edits: &[(&[u8], &[u8])] = &[
                (b"", b""),
                (br#"stdlib::to_vec(U8); "Usize\\\"U8" 'U8'"#,
                    br#"projector_bytes(u8); "Usize\\\"U8" 'U8'"#),
                (b"Usize USize slice::len(", b"usize USize <[_]>::len("),
                (b"\0\xff", b"\0\xff"),
            ];
            for (signature, prefix) in cases {
                for (input, expected) in edits {
                    assert_eq!(#symbol(input, signature), [*prefix, *expected].concat());
                }
                assert!(#symbol(b"\"unterminated", signature).is_empty());
                assert!(#symbol(b"'\\", signature).is_empty());
            }
            assert!(#symbol(b"Usize", b"unknown signature").is_empty());
        }
    };
    let dir = super::tests::private_state_directory();
    let source = dir.path().join("detached_rewrite.rs");
    let binary = dir.path().join("detached_rewrite");
    std::fs::write(&source, format!("{}\n{harness}", probe.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("detached_rewrite_observations").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
