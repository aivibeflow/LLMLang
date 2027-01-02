//! Source-level observations for the synchronous, initialized U8 update leaf.
//! The exclusive parameter is a callee precondition, not evidence for a caller.
use super::*;
use crate::{
    byte_update,
    changes::{contract_identity, rule_identity},
};
use llmlang_spg::{
    canonical_ast::{AstEnvelope, BodyType, BorrowRole, ScalarType, AST_ENCODING_VERSION},
    named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction,
};
use quote::ToTokens;

/// Read the selected prototype, its one postcondition and the named body together.
pub(crate) fn stdlib_byte(name: &str) -> (Value, Value, &'static str) {
    use std::sync::OnceLock;
    static STDLIB: OnceLock<llmlang_spg::Package> = OnceLock::new();
    let package = STDLIB.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
        llmlang_spg::load(&root, llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS, Default::default()).unwrap()
    });
    let tables = &package.tables;
    let mut selected = tables["bindings"].values().filter(|binding| {
        let interface = binding["interface_hash"].as_str().unwrap();
        tables["interfaces"][interface]["name"] == name
    });
    let binding = selected.next().unwrap();
    assert!(selected.next().is_none(), "ambiguous binding for {name}");
    let row = &tables["functions"][binding["impl_hash"].as_str().unwrap()];
    let mut rules = tables["contract_rules"].values().filter(|rule| {
        rule["contract_hash"] == row["provided_contract_hash"]
    });
    let stored = rules.next().unwrap();
    assert!(rules.next().is_none(), "unexpected additional rule for {name}");
    let rule = json!({"kind": stored["kind"], "predicate": stored["predicate"]});
    assert_eq!(rule["kind"], "ensures");
    assert_eq!(stored["rule_hash"], rule_identity(&rule).unwrap());
    let signature = package.function_signature(row).unwrap().typed;
    (signature, rule, row["named_text"]["text"].as_str().unwrap())
}

pub(crate) struct Trace {
    pub writer: llmlang_spg::canonical_ast::DirectCall,
    pub body_query: String,
    pub access_failures: Vec<String>,
    pub write_guard: String,
    pub write_index: String,
}

// Replay the parsed text against the exact typed leaf before extracting any
// event. This excludes element loads, hidden calls, escaping loans and other
// stores. SliceLen observes the extent, not an entry byte.
pub(crate) fn trace(
    manifest: &llmlang_spg::Manifest,
    sig: &Value,
    rule: &Value,
    source: &str,
) -> Result<Trace> {
    if source.len() > MAX_SOURCE_BYTES
        || !byte_update::covers(sig)
        || !byte_update::matches_rule(sig, rule)
        || sig.get("callable_kind").is_some()
        || sig.get("safety").is_some()
        || sig.get("type_parameters").is_some()
    {
        return Err(unsupported());
    }
    let syntax: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let named = NamedFunctionText::from_source_tokens(syntax.to_token_stream()).map_err(|_| unsupported())?;
    let mut package = llmlang_spg::Package::empty(manifest.clone())
        .as_unified_profile()
        .map_err(|_| unsupported())?;
    let signature = package.stage_function_signature(sig).map_err(|_| unsupported())?;
    let hash = rule_identity(rule)?;
    let contract = contract_identity(manifest, "function", &Value::Null, std::iter::once(&hash))?;
    let leaf = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: named.guarded_write().map_err(|_| unsupported())?,
    };
    leaf.validate().map_err(|_| unsupported())?;
    let function = SemanticFunction::from_projection(
        &signature,
        serde_json::to_value(leaf)?,
        &contract,
        "",
        "",
        Some(named),
    )
    .map_err(|_| unsupported())?;
    let resolved = package
        .function_signature(&function.to_row().map_err(|_| unsupported())?)
        .map_err(|_| unsupported())?;
    let ast: AstEnvelope = serde_json::from_value(function.canonical_body)?;
    let Some(BodyType::Sequence {
        element,
        role: BorrowRole::Exclusive,
    }) = ast.body.parameters.first()
    else {
        return Err(unsupported());
    };
    if &resolved.typed != sig || **element != BodyType::Scalar(ScalarType::U8) {
        return Err(unsupported());
    }
    let param = |i: usize| sig["parameters"][i]["name"].as_str().ok_or_else(unsupported);
    let (slice, cursor, value) = (param(0)?, param(1)?, param(2)?);
    // Reuse the source VCG for the return, byte value and checked arithmetic.
    let body_query = byte_update_conditions(source, slice, cursor, value)?;
    let [len, Stmt::Expr(Expr::If(branch), None)] = syntax.stmts.as_slice() else {
        return Err(unsupported());
    };
    let [Stmt::Expr(Expr::Assign(write), Some(_)), Stmt::Expr(_, None)] = branch.then_branch.stmts.as_slice()
    else {
        return Err(unsupported());
    };
    let length = binding(len, false)?.0.to_string();
    let bindings = Bindings {
        input: Input::Slice {
            name: slice,
            length: &length,
        },
        observation: Observation::Callback(""),
        cursor,
    };
    let mut path = Path {
        cursor: "cursor".into(),
        calls: String::new(),
        indices: String::new(),
        assumptions: vec![],
    };
    let mut vcs = Conditions::default();
    let write_guard = bindings.condition(&branch.cond, &mut path, &mut vcs)?;
    path.assumptions.push(write_guard.clone());
    let write_index = bindings.slice_element_index(&write.left, slice, &path, &mut vcs)?;
    // The actual address is unknown. For any representable input extent
    // prove that the accessed byte address and relative endpoint fit.
    vcs.require(
        &path,
        &format!(
            "(and (<= (+ {write_index} 1) max_usize)
        (=> (and (<= 0 base max_usize) (<= (+ base len) (+ max_usize 1)))
            (<= 0 (+ base {write_index}) max_usize)))"
        ),
    );
    Ok(Trace {
        writer: llmlang_spg::canonical_ast::DirectCall {
            impl_hash: function.impl_hash,
            required_contract_hash: function.provided_contract_hash,
        },
        access_failures: vcs.failed_claims,
        body_query,
        write_guard,
        write_index,
    })
}
