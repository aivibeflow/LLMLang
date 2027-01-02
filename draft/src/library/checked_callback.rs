//! Closed, unary ADR-077 applications. Each application binds one exact
//! receiver-free callback. The finite target set is the union of reached
//! applications, never a search for functions with similar prototypes.
use crate::canonical_ast::{AstEnvelope, DirectCall, PackageCall, AST_ENCODING_VERSION};
use crate::semantic_identity::SemanticFunction;
use crate::{invalid, FunctionSignature, Graph, Manifest, Package, Relation, Result, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{btree_map::Entry, BTreeMap};
use syn::{
    parenthesized,
    parse::{ParseStream, Parser},
    Ident, LitStr, Token,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub signature_hash: String,
    pub required_contract_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "reference",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Target {
    DirectCall(DirectCall),
    PackageCall(PackageCall),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    pub consumer: DirectCall,
    pub target: Target,
}

impl Application {
    /// The sole value argument is the wrapper's first parameter. The second
    /// argument is a noncapturing unary forwarding closure.
    pub fn canonical_body(&self) -> Result<Value> {
        self.consumer.validate()?;
        match &self.target {
            Target::DirectCall(call) => call.validate()?,
            Target::PackageCall(call) => call.validate()?,
        }
        Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
            "kind":"checked_apply","consumer":Target::DirectCall(self.consumer.clone()),
            "argument":{"kind":"binding","id":0},"callback":self.target
        }}))
    }

    /// Decode an exact application and reject any uncommitted override.
    pub fn from_body(ast: &Value) -> Result<Option<Self>> {
        if ast["body"]["kind"] != "checked_apply" {
            return Ok(None);
        }
        let Target::DirectCall(consumer) = serde_json::from_value(ast["body"]["consumer"].clone())?
        else {
            return Err(invalid(
                "a checked application requires an exact local consumer",
            ));
        };
        let result = Self {
            consumer,
            target: serde_json::from_value(ast["body"]["callback"].clone())?,
        };
        if result.canonical_body()? != *ast {
            return Err(invalid("noncanonical checked callback application"));
        }
        Ok(Some(result))
    }
}

/// Read only the two identity-bearing fields. No selector or ABI belongs here.
pub fn requirement(kind: &Value) -> Result<Option<Requirement>> {
    let Some(inner) = kind.get("callable") else {
        return Ok(None);
    };
    if kind.as_object().is_none_or(|o| o.len() != 1) {
        return Err(invalid("unexpected checked callable type field"));
    }
    let pin: Requirement = serde_json::from_value(inner.clone())?;
    crate::check_hash(&pin.signature_hash)?;
    crate::check_hash(&pin.required_contract_hash)?;
    Ok(Some(pin))
}

/// The pointer fragment forwards a nullable data pointer without observing
/// its address or touching memory. Both signatures are explicitly unsafe.
pub fn pointer_shape(typed: &Value) -> bool {
    let input = &typed["parameters"][0]["type"];
    typed["safety"] == "unsafe" && typed.as_object().is_some_and(|o| o.len() == 3)
        && input == &typed["result"]
        && input.as_str().and_then(|s| crate::c_pointer_type(crate::CALLABLE_EFFECTS_LANGUAGE_VERSION, s)).is_some()
}

/// Explicit unsafe forwarding of one owned record. Borrow and cleanup
/// permissions cannot be supplied by a callable signature.
pub fn record_operand(typed: &Value) -> Option<&str> {
    let input = &typed["parameters"][0]["type"];
    let hash = input.get("struct_impl_hash")?.as_str()?;
    (typed["safety"] == "unsafe" && typed.as_object()?.len() == 3
        && input.as_object()?.len() == 1 && input == &typed["result"]
        && crate::structure::exact_digest(hash)).then_some(hash)
}

pub fn identity_shape(typed: &Value) -> bool {
    pointer_shape(typed) || record_operand(typed).is_some()
}

/// Use distinct node kinds so a pointer proof cannot authorize an aggregate.
pub fn identity_body(record: bool, consumer: bool) -> Value {
    let mut body = pointer_body(consumer);
    if record {
        body["body"]["kind"] = json!(if consumer { "unsafe_record_consumer" } else { "record_callback_identity" });
    }
    body
}

pub fn identity_leaf(ast: &Value) -> bool {
    pointer_identity(ast) || ast["body"]["kind"] == "record_callback_identity"
}

pub fn pointer_body(consumer: bool) -> Value {
    let value = json!({"kind":"binding","id":0});
    if consumer {
        json!({"encoding_version":AST_ENCODING_VERSION,"body":{"kind":"unsafe_pointer_consumer",
            "value":{"kind":"callback_call","parameter":1,"arguments":[value]}}})
    } else {
        json!({"encoding_version":AST_ENCODING_VERSION,"body":{"kind":"pointer_identity","value":value}})
    }
}

pub fn pointer_identity(ast: &Value) -> bool {
    ast["body"]["kind"] == "pointer_identity"
}

fn operand(input: ParseStream) -> syn::Result<String> {
    // One pointer constructor, with the additional CMutPtr<Void> level
    // supported by the existing C pointer registry.
    let outer: Ident = input.parse()?;
    if !input.peek(Token![<]) { return Ok(outer.to_string()); }
    input.parse::<Token![<]>()?;
    let mut inner = input.parse::<Ident>()?.to_string();
    if input.peek(Token![<]) {
        input.parse::<Token![<]>()?;
        let name: Ident = input.parse()?;
        input.parse::<Token![>]>()?;
        inner = format!("{inner}<{name}>");
    }
    input.parse::<Token![>]>()?;
    Ok(format!("{outer}<{inner}>"))
}

/// A parsed unary callback whose inline contract must be resolved before staging.
pub struct Authored {
    value: Ident,
    callback: Ident,
    parameter: Ident,
    scalar: String,
    result: String,
    pointer: bool,
    contract: String,
}
impl Authored {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let pointer = input.parse::<Option<Token![unsafe]>>()?.is_some();
        let args;
        parenthesized!(args in input);
        let value = args.parse()?;
        args.parse::<Token![:]>()?;
        let scalar = operand(&args)?;
        args.parse::<Token![,]>()?;
        let callback = args.parse()?;
        args.parse::<Token![:]>()?;
        if args.parse::<Ident>()? != "Callable" {
            return Err(args.error("expected checked Callable"));
        }
        args.parse::<Token![<]>()?;
        if pointer { args.parse::<Token![unsafe]>()?; }
        let inner;
        parenthesized!(inner in args);
        let parameter = inner.parse()?;
        inner.parse::<Token![:]>()?;
        if operand(&inner)? != scalar || !inner.is_empty() {
            return Err(inner.error("expected matching unary input"));
        }
        args.parse::<Token![->]>()?;
        let result = operand(&args)?;
        args.parse::<Token![,]>()?;
        let literal: LitStr = args.parse()?;
        let contract = literal.value();
        if literal.token().to_string() != format!("\"{contract}\"") {
            return Err(args.error("nonliteral callable digest"));
        }
        args.parse::<Token![>]>()?;
        input.parse::<Token![->]>()?;
        if !args.is_empty() || operand(input)? != result || !input.is_empty() {
            return Err(input.error("invalid callback consumer shape"));
        }
        Ok(Self {
            value,
            callback,
            parameter,
            scalar,
            result,
            pointer,
            contract,
        })
    }

    pub fn from_source(source: &str) -> Result<Self> {
        let signature = Self::parse.parse_str(source)
            .map_err(|e| invalid(format!("invalid checked callable: {e}")))?;
        crate::check_hash(&signature.contract)?;
        Ok(signature)
    }

    pub fn required_contract_hash(&self) -> &str {
        &self.contract
    }
}

pub fn elaborate(package: &mut Package, source: &str) -> Result<FunctionSignature> {
    stage(package, Authored::from_source(source)?)
}

/// Intern the nested signature only after resolving the exact contract.
pub fn stage(package: &mut Package, a: Authored) -> Result<FunctionSignature> {
    if !package.is_unified_profile()
        || package.manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(invalid(
            "checked callable requires the unified callable-effects profile",
        ));
    }
    if package.tables["contracts"]
        .get(&a.contract)
        .is_none_or(|c| c["contract_kind"] != "function")
    {
        return Err(invalid(
            "checked callback requires a resolved function contract",
        ));
    }
    let resolve = |operand: &str| crate::structure::source_record_pin(operand)
        .map_or_else(|| json!(operand), |pin| json!({"struct_impl_hash":pin}));
    let result = resolve(&a.result);
    let scalar = resolve(&a.scalar);
    let mut shape =
        json!({"parameters":[{"name":a.parameter.to_string(),"type":scalar}],"result":result});
    if a.pointer {
        shape["safety"] = json!("unsafe");
        if !identity_shape(&shape) || pointer_shape(&shape) && a.contract != crate::canonical_ast::bootstrap_stdio_forward::stdio_contract() {
            return Err(invalid("unsafe callback requires an exact identity shape and empty contract"));
        }
    } else {
        check_scalar(&a.result)?;
        check_scalar(&a.scalar)?;
    }
    let inner = crate::function_signature_text(&shape)?;
    let hash = crate::signature::digest(&package.manifest, &inner);
    let mut typed = json!({"parameters":[{"name":a.value.to_string(),"type":scalar},
        {"name":a.callback.to_string(),"type":{"callable":{"signature_hash":hash,"required_contract_hash":a.contract}}}],"result":result});
    if a.pointer { typed["safety"] = json!("unsafe"); }
    let parsed = crate::parse_function_signature(
        &package.manifest,
        &crate::function_signature_text(&typed)?,
    )?;
    package.stage_function_signature(&shape)?;
    Ok(parsed)
}

fn check_scalar(kind: &str) -> Result<()> {
    if !matches!(
        kind,
        "Bool" | "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64"
    ) {
        return Err(invalid("unsupported checked callback scalar"));
    }
    Ok(())
}

/// Reject misplaced operands, unadopted editions and unsupported effects.
pub(crate) fn check_signature(manifest: &Manifest, typed: &Value) -> Result<Option<Requirement>> {
    fn contains(v: &Value) -> bool {
        match v {
            Value::Object(_) if matches!(crate::managed_read_type(v), Ok(Some(_))) => false,
            Value::Object(m) => m.contains_key("callable") || m.values().any(contains),
            Value::Array(a) => a.iter().any(contains),
            _ => false,
        }
    }
    if !contains(typed) {
        return Ok(None);
    }
    let pin = requirement(&typed["parameters"][1]["type"])?
        .ok_or_else(|| invalid("checked callable must be the second parameter"))?;
    if manifest.language_version == crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        && identity_shape(typed) && typed["parameters"].as_array().map(Vec::len) == Some(2)
        && (record_operand(typed).is_some() || pin.required_contract_hash == crate::canonical_ast::bootstrap_stdio_forward::stdio_contract())
    {
        return Ok(Some(pin));
    }
    if manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || typed.as_object().map(|o| o.len()) != Some(2)
        || typed["parameters"].as_array().map(Vec::len) != Some(2)
    {
        return Err(invalid("unsupported checked callable signature"));
    }
    check_scalar(typed["parameters"][0]["type"].as_str().unwrap_or_default())?;
    check_scalar(typed["result"].as_str().unwrap_or_default())?;
    Ok(Some(pin))
}

/// Exact canonical consumer for the authored expression cb(x).
pub fn consumer_body(typed: &Value) -> Result<Value> {
    if identity_shape(typed) { return Ok(identity_body(record_operand(typed).is_some(), true)); }
    let ty = typed["result"].as_str().unwrap_or_default();
    let input = typed["parameters"][0]["type"].as_str().unwrap_or_default();
    check_scalar(input)?;
    check_scalar(ty)?;
    Ok(
        json!({"encoding_version":AST_ENCODING_VERSION,"body":{"parameters":[input.to_ascii_lowercase(),format!("Callable<{input}, {ty}>")],
        "result":ty.to_ascii_lowercase(),"statements":[{"kind":"return","value":{"kind":"callback_call","parameter":1,
        "arguments":[{"kind":"binding","id":0}]}}]}}),
    )
}

pub fn invokes_callback(ast: &Value) -> bool {
    match ast {
        Value::Object(m) => {
            m.get("kind").is_some_and(|k| k == "callback_call") || m.values().any(invokes_callback)
        }
        Value::Array(a) => a.iter().any(invokes_callback),
        _ => false,
    }
}

fn signature(graph: &Graph, hash: &str) -> Result<Value> {
    let node = graph
        .get("function_signatures", &[hash])
        .ok_or_else(|| invalid(format!("missing callback signature {hash}")))?;
    let Row::SignatureRow(row) = &node.object().row else {
        return Err(invalid("invalid callback signature row"));
    };
    Ok(
        crate::resolve_function_signature(&graph.manifest, hash, &row.function_signature_content)?
            .typed,
    )
}

fn unary(typed: &Value, shape: &Value) -> bool {
    (typed.as_object().is_some_and(|o| o.len() == 2) || identity_shape(typed))
        && typed["safety"] == shape["safety"]
        && typed["parameters"].as_array().is_some_and(|a| a.len() == 1)
        && typed["parameters"][0]["type"] == shape["parameters"][0]["type"]
        && typed["result"] == shape["result"]
}

/// Verify the callback target's exact closed shape and provider commitment.
pub fn check_provider(
    graph: &Graph,
    function: &SemanticFunction,
    typed: &Value,
    pin: &Requirement,
) -> Result<()> {
    if function.function_signature_hash != pin.signature_hash || !unary(typed, typed) {
        return Err(invalid("callback provider signature or contract mismatch"));
    }
    if crate::checked_record_transform::covers(&function.canonical_body) {
        if record_operand(typed).is_none() || pin.required_contract_hash != function.provided_contract_hash {
            return Err(invalid("record transformation must match its selected public contract"));
        }
        scalar_rules(graph, &function.provided_contract_hash, false)?;
        return Ok(());
    }
    if identity_shape(typed) {
        if function.canonical_body != identity_body(record_operand(typed).is_some(), false)
            || function.provided_contract_hash != crate::canonical_ast::bootstrap_stdio_forward::stdio_contract()
            || pin.required_contract_hash != function.provided_contract_hash
            || scalar_rules(graph, &pin.required_contract_hash, false)?
        {
            return Err(invalid("identity target must return exactly its argument without effects"));
        }
        return Ok(());
    }
    let ty = typed["result"].as_str().unwrap_or_default();
    let input = typed["parameters"][0]["type"].as_str().unwrap_or_default();
    check_scalar(input)?;
    check_scalar(ty)?;
    // A graph can establish the shape of the obligation, never implication.
    // Distinct empty rule sets cannot have different canonical contract IDs.
    let required = scalar_rules(graph, &pin.required_contract_hash, true)?;
    let provided = scalar_rules(graph, &function.provided_contract_hash, true)?;
    if pin.required_contract_hash != function.provided_contract_hash && !required && !provided {
        return Err(invalid(
            "callback implementation contract or target mismatch",
        ));
    }
    let ast = &function.canonical_body;
    let envelope: AstEnvelope = serde_json::from_value(ast.clone())
        .map_err(|_| invalid("callback provider requires an ordinary scalar body"))?;
    envelope.validate()?;
    if ast["body"]["parameters"] != json!([input.to_ascii_lowercase()])
        || ast["body"]["result"] != ty.to_ascii_lowercase()
        || ast["body"].get("callable_kind").is_some()
        || ast["body"].get("callable_form").is_some()
    {
        return Err(invalid(
            "callback provider body differs from its exact shape",
        ));
    }
    Ok(())
}

/// Reject unsupported effects and state clauses before they could be
/// silently erased by the scalar verifier. The server checks the predicates
/// against the exact nested signature and proves both directions of variance.
fn scalar_rules(graph: &Graph, hash: &str, scheduling: bool) -> Result<bool> {
    let contract = graph
        .get("contracts", &[hash])
        .ok_or_else(|| invalid("missing callback contract"))?;
    let mut present = false;
    for (relation, source) in contract.incoming() {
        if relation != Relation::OwningContract {
            continue;
        }
        let Row::ContractRule(rule) = &source.object().row else {
            return Err(invalid("invalid callback rule"));
        };
        if (rule.kind == "scheduling_effects" && !scheduling) || !matches!(
            rule.kind.as_str(),
            "requires" | "ensures" | "error_declaration" | "error_guard" | "only_features" | "scheduling_effects"
        ) || rule.check_boundary.is_some()
        {
            return Err(invalid("unsupported callback effect or state rule"));
        }
        present = true;
    }
    Ok(present)
}

/// Resolve only exact local references whose scope covers the binding site.
fn local<'a>(
    graph: &'a Graph,
    site: &SemanticFunction,
    reference: &DirectCall,
) -> Result<&'a SemanticFunction> {
    let node = graph
        .get("functions", &[&reference.impl_hash])
        .ok_or_else(|| invalid("missing callback implementation"))?;
    let Row::UnifiedFunction(f) = &node.object().row else {
        return Err(invalid("invalid callback implementation"));
    };
    if !crate::target_matches((&f.arch, &f.os), (&site.arch, &site.os)) {
        return Err(invalid(
            "callback implementation contract or target mismatch",
        ));
    }
    Ok(f)
}

pub(crate) fn check_graph(
    graph: &Graph, source: crate::abi_contract::LayoutSource<'_>,
    layouts: &BTreeMap<String, crate::structure_layout::ExactLayout>,
) -> Result<BTreeMap<String, String>> {
    let tables = source.tables();
    let mut records = BTreeMap::new();
    let mut requirements = BTreeMap::new();
    for node in graph.objects() {
        match &node.object().row {
            Row::SignatureRow(row)
                if node
                    .outgoing()
                    .any(|(relation, _)| relation == Relation::Signature) =>
            {
                let typed = signature(graph, &row.function_signature_hash)?;
                if let Some(pin) = check_signature(&graph.manifest, &typed)? {
                    let shape = signature(graph, &pin.signature_hash)?;
                    if !unary(&shape, &typed) {
                        return Err(invalid("incompatible nested callback signature"));
                    }
                    scalar_rules(graph, &pin.required_contract_hash, !identity_shape(&typed))?;
                }
            }
            Row::UnifiedFunction(f) => {
                let ast = &f.canonical_body;
                let invokes = invokes_callback(ast);
                let transform = crate::checked_record_transform::covers(ast);
                if transform || identity_leaf(ast) || invokes || ast["body"]["kind"] == "checked_apply" {
                    let shape = signature(graph, &f.function_signature_hash)?;
                    if let Some(record) = record_operand(&shape) {
                        // The structural proof is only for owned, copyable host
                        // POD values. Recheck even for an uncalled identity leaf.
                        let layout = match records.entry(record.to_owned()) {
                            Entry::Occupied(entry) => entry.into_mut(),
                            Entry::Vacant(entry) => {
                                let admitted = crate::abi_contract::admitted_foreign_layouts(
                                    source, layouts, crate::LINUX_X86_64_C_ABI, std::iter::once(record),
                                )?;
                                let exact = admitted.exact.get(record)
                                    .ok_or_else(|| invalid("missing checked callback layout"))?;
                                entry.insert(exact.layout_hash().to_owned())
                            }
                        };
                        requirements.insert(f.impl_hash.clone(), layout.clone());
                    }
                    if identity_leaf(ast) && (graph.manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
                        || !identity_shape(&shape) || !unary(&shape, &shape)
                        || ast != &identity_body(record_operand(&shape).is_some(), false))
                    {
                        return Err(invalid("invalid forwarding identity target"));
                    }
                    if transform {
                        let record = record_operand(&shape).ok_or_else(||invalid("expected record transform signature"))?;
                        if !unary(&shape,&shape) || !f.arch.is_empty() || !f.os.is_empty()
                            || graph.manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
                            || !scalar_rules(graph,&f.provided_contract_hash, false)? {
                            return Err(invalid("expected portable contracted record transformation"));
                        }
                        crate::checked_record_transform::validate(tables,record,ast)?;
                    } else if identity_shape(&shape) && (f.provided_contract_hash != crate::canonical_ast::bootstrap_stdio_forward::stdio_contract()
                        || scalar_rules(graph, &f.provided_contract_hash, false)? || !f.arch.is_empty() || !f.os.is_empty())
                    {
                        return Err(invalid("checked identity forwarding requires a portable rule-free implementation"));
                    }
                }
                let sig = graph
                    .get("function_signatures", &[&f.function_signature_hash])
                    .ok_or_else(|| invalid("missing callback signature"))?;
                if invokes
                    || sig
                        .outgoing()
                        .any(|(relation, _)| relation == Relation::Signature)
                {
                    let typed = signature(graph, &f.function_signature_hash)?;
                    if check_signature(&graph.manifest, &typed)?.is_none()
                        || consumer_body(&typed)? != *ast
                    {
                        return Err(invalid(format!("unresolved callback_call parameter {}: expected a checked callable operand",ast["body"]["statements"][0]["value"]["parameter"])));
                    }
                    for (relation, source) in node.incoming() {
                        if matches!(relation, Relation::Caller | Relation::Callee)
                            && matches!(source.object().row, Row::VerificationObligation(_))
                        {
                            continue;
                        }
                        let Row::UnifiedFunction(caller) = &source.object().row else {
                            return Err(invalid("unbounded callback entry or binding"));
                        };
                        if Application::from_body(&caller.canonical_body)?
                            .is_none_or(|a| a.consumer.impl_hash != f.impl_hash)
                        {
                            return Err(invalid("unchecked callback invocation"));
                        }
                    }
                }
                if let Some(app) = Application::from_body(ast)? {
                    let consumer = local(graph, f, &app.consumer)?;
                    if consumer.provided_contract_hash != app.consumer.required_contract_hash {
                        return Err(invalid("callback consumer contract mismatch"));
                    }
                    let typed = signature(graph, &consumer.function_signature_hash)?;
                    let pin = check_signature(&graph.manifest, &typed)?
                        .ok_or_else(|| invalid("missing checked callback parameter"))?;
                    if !unary(&signature(graph, &f.function_signature_hash)?, &typed) {
                        return Err(invalid("application input does not match callback"));
                    }
                    match &app.target {
                        Target::DirectCall(call)
                            if call.required_contract_hash == pin.required_contract_hash =>
                        {
                            check_provider(
                                graph,
                                local(graph, f, call)?,
                                &signature(graph, &pin.signature_hash)?,
                                &pin,
                            )?
                        }
                        Target::PackageCall(call)
                            if call.function_signature_hash == pin.signature_hash
                                && call.required_contract_hash == pin.required_contract_hash =>
                        {
                            let key = format!("{}:native_package", call.package_slot);
                            if !graph.get("imports", &[&key]).is_some_and(|node| matches!(
                                &node.object().row, Row::UnifiedImport(import) if import.version.is_some()
                            )) {
                                return Err(invalid("callback requires an exact package version"));
                            }
                        }
                        _ => return Err(invalid("package callback requirement mismatch")),
                    }
                }
            }
            _ => {}
        }
    }
    Ok(requirements)
}
