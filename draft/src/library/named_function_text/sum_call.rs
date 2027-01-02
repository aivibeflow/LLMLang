//! ADR-046. One explicit closed or binder-relative application of a sum declaration.
//! Persist the abstract signature with the reference. Replay never infers
//! an argument from either the parameter slots or the expected result.
use super::{
    compound, parametric_sum, record_call::Reference, NamedFunctionText, ScalarReference,
    TEXT_VERSION,
};
use crate::{
    canonical_ast::{
        byte_expression_source::unparenthesized, parse_body_type_annotation_in, BodyType,
        DirectCall, RecordCallSignature, ScalarType, CANONICAL_TYPE_VARIABLES,
    },
    invalid, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{Expr, GenericArgument, PathArguments, Stmt, Type};

pub const KIND: &str = "parametric_sum_call";

pub fn scalar(t: &str) -> bool {
    matches!(t, "Bool" | "ByteVec") || crate::scalar_integer_kind(t).is_some()
}

/// Closed sequence specializations retain the exact surface spelling.
/// ByteVec is the only owning leaf; target-sized words remain excluded.
pub(super) const SEQUENCE_ELEMENTS: [&str; 10] = [
    "U8", "I8", "U16", "I16", "U32", "I32", "U64", "I64", "Bool", "ByteVec",
];

pub(super) fn sequence_element(t: &str) -> Option<&'static str> {
    SEQUENCE_ELEMENTS.into_iter().find(|&item| item == t)
}

/// Closed instantiation keys use the compact signature spelling. Check the
/// budget again on the *substituted* signature, including provider wrappers.
pub fn concrete_type(text: &str) -> Result<BodyType> {
    if text
        .split(['<', '>', ','])
        .any(|t| !t.is_empty() && !scalar(t) && !matches!(t, "Option" | "Result"))
    {
        return Err(invalid("unsupported sum specialization leaf"));
    }
    let ty = parse_body_type_annotation_in(&text.replace(',', ", "), &[])?;
    if ty
        .unified_annotation()?
        .replace("Vector<U8>", "ByteVec")
        .replace(", ", ",")
        != text
    {
        return Err(invalid("noncanonical sum specialization"));
    }
    Ok(ty)
}

fn explicit_type(arg: &GenericArgument, depth: usize, vars: Option<&[Value]>) -> Result<String> {
    let bad = || invalid("expected an explicit sum type argument");
    if matches!(arg, GenericArgument::Type(Type::Infer(_))) {
        return Err(invalid("generic sum calls do not infer type arguments"));
    }
    let GenericArgument::Type(Type::Path(t)) = arg else {
        return Err(bad());
    };
    if t.qself.is_some() || t.path.leading_colon.is_some() || t.path.segments.len() != 1 {
        return Err(bad());
    }
    let seg = &t.path.segments[0];
    let name = seg.ident.to_string();
    match &seg.arguments {
        PathArguments::None
            if vars.map_or_else(|| scalar(&name), |vs| {
                vs.iter().any(|v| v == &name) || name != "ByteVec" && scalar(&name)
            }) =>
        {
            Ok(name)
        }
        PathArguments::None => Err(invalid(format!("unresolved or unsupported sum type argument {name}"))),
        PathArguments::AngleBracketed(a)
            if depth > 0
                && a.colon2_token.is_none()
                && !a.args.trailing_punct()
                && matches!((name.as_str(), a.args.len()), ("Option", 1) | ("Result", 2)) =>
        {
            let inner = a
                .args
                .iter()
                .map(|p| explicit_type(p, depth - 1, vars))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("{name}<{}>", inner.join(",")))
        }
        _ => Err(bad()),
    }
}

pub fn prototype(sig: &Value) -> Result<RecordCallSignature> {
    let signature = parametric_sum::header(sig)?;
    if identity(&signature) && super::parametric_move::parameter(sig).is_none() {
        return Err(invalid("expected a by-value move provider"));
    }
    let count = arity(&signature)?;
    if sig["type_parameters"]
        .as_array()
        .is_none_or(|vars| vars.len() != count)
    {
        return Err(invalid("unused generic sum type binder"));
    }
    Ok(signature)
}

fn fixed(ty: &BodyType) -> bool {
    matches!(ty, BodyType::Scalar(kind)
        if *kind == ScalarType::Bool || *kind != ScalarType::Usize && kind.is_integer())
}

pub fn observer_call(ast: &Value) -> bool {
    serde_json::from_value::<RecordCallSignature>(ast["body"]["call"]["signature"].clone())
        .is_ok_and(|sig| fixed(&sig.result) && arity(&sig).is_ok())
}

fn identity(sig: &RecordCallSignature) -> bool {
    matches!(sig.parameters.as_slice(), [value] if value == &sig.result
        && matches!(value, BodyType::TypeVar {name} if name=="T"))
}

pub(crate) fn arity(sig: &RecordCallSignature) -> Result<usize> {
    if identity(sig) {
        return Ok(1);
    }
    let used = sum_binders(sig)?;
    let count = used.iter().filter(|&&used| used).count();
    // The call wire records the abstract types, without a separate
    // declaration list. Every position up to the last one must be present.
    if used[..count].contains(&false) {
        return Err(invalid("missing generic sum type binder"));
    }
    Ok(count)
}

// Moving a sum requires no capability from its binders. A declared fixed
// scalar occupies a payload position without introducing another binder.
fn bind(ty: &BodyType, moving: bool, used: &mut [bool]) -> Result<()> {
    match ty {
        BodyType::TypeVar { name } => used[index(name)?] = true,
        BodyType::Option(item) if moving => bind(item, true, used)?,
        BodyType::Result(ok, err) if moving => {
            bind(ok, true, used)?;
            bind(err, true, used)?;
        }
        _ if moving && fixed(ty) => (),
        _ => return Err(invalid("expected an abstract sum type variable")),
    }
    Ok(())
}

pub(super) fn abstract_move(result: &BodyType, input: &BodyType) -> bool {
    let mut used = [false; CANONICAL_TYPE_VARIABLES.len()];
    bind(result, true, &mut used).is_ok()
        && used.contains(&true)
        && bind(input, true, &mut used).is_ok()
}

pub(super) fn sum_binders(
    sig: &RecordCallSignature,
) -> Result<[bool; CANONICAL_TYPE_VARIABLES.len()]> {
    let mut used = [false; CANONICAL_TYPE_VARIABLES.len()];
    if crate::canonical_ast::shared_sum_slot(&sig.parameters, &sig.result).is_some() {
        used[0] = true;
        return Ok(used);
    }
    let observer = fixed(&sig.result);
    if observer && !sig.parameters.iter().any(fixed) {
        return Err(invalid("missing fixed observer input"));
    }
    let mut sum = false;
    // An observer still projects only its directly declared scalar inputs.
    let mut payload = |t: &BodyType| bind(t, !observer, &mut used);
    for t in sig.parameters.iter().chain([&sig.result]) {
        match t {
            BodyType::Option(inner) => {
                sum = true;
                payload(inner)?;
            }
            BodyType::Result(ok, err) => {
                sum = true;
                if observer && fixed(err) {
                    payload(ok)?;
                } else if observer && fixed(ok) {
                    payload(err)?;
                } else {
                    payload(ok)?;
                    payload(err)?;
                }
            }
            _ if observer && fixed(t) => (),
            _ if observer => return Err(invalid("abstract observer payload must be inside a sum")),
            _ => payload(t)?,
        }
    }
    if !sum || !used.contains(&true) {
        return Err(invalid("invalid abstract sum signature"));
    }
    Ok(used)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    kind: String,
    reference: Reference,
    signature: RecordCallSignature,
    type_arguments: Vec<String>,
    arguments: Vec<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    interface: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    kind: String,
    parameters: Vec<String>,
    result: String,
    call: Call,
}

fn identifier(id: &str) -> bool {
    id.is_ascii()
        && !id.starts_with("r#")
        && syn::parse_str::<syn::Ident>(id).is_ok()
        && !matches!(id, "self" | "Some" | "None" | "Ok" | "Err")
}

// The call key uses binder positions, never their authored spelling.
fn index(s: &str) -> Result<usize> {
    CANONICAL_TYPE_VARIABLES
        .iter()
        .position(|&name| name == s)
        .ok_or_else(|| invalid("unresolved sum binder"))
}

fn substitute(t: &BodyType, args: &[String]) -> Result<String> {
    Ok(match t {
        BodyType::TypeVar { name } => args
            .get(index(name)?)
            .ok_or_else(|| invalid("missing sum binder"))?
            .clone(),
        BodyType::SharedInput => format!(
            "Shared<{}>",
            args.first()
                .ok_or_else(|| invalid("missing shared binder"))?
        ),
        BodyType::Option(v) => format!("Option<{}>", substitute(v, args)?),
        BodyType::Result(a, b) => {
            format!("Result<{},{}>", substitute(a, args)?, substitute(b, args)?)
        }
        _ if fixed(t) => t.unified_annotation()?,
        _ => return Err(invalid("expected an abstract sum payload")),
    })
}

fn has_binder(types: &[String], variable: impl Fn(&str) -> bool) -> bool {
    types.iter().flat_map(|arg| arg.split(['<', '>', ','])).any(variable)
}

impl Body {
    fn relative(&self) -> bool {
        has_binder(&self.call.type_arguments, |part| index(part).is_ok())
    }

    fn abstract_signature(&self) -> Result<RecordCallSignature> {
        let vars = CANONICAL_TYPE_VARIABLES.map(str::to_owned);
        let parse = |v: &String| {
            if v == "Shared<T>" {
                Ok(BodyType::SharedInput)
            } else {
                parse_body_type_annotation_in(&v.replace(',', ", "), &vars)
            }
        };
        let sig = RecordCallSignature {
            parameters: self.parameters.iter().map(parse).collect::<Result<_>>()?,
            result: parse(&self.result)?,
        };
        let count = arity(&sig)?;
        for arg in &self.call.type_arguments {
            let ty = parse_body_type_annotation_in(&arg.replace(',', ", "), &vars)?;
            bind(&ty, true, &mut [false; CANONICAL_TYPE_VARIABLES.len()])?;
            if substitute(&ty, &vars[..count])? != *arg {
                return Err(invalid("noncanonical enclosing binder"));
            }
        }
        Ok(sig)
    }

    fn ast(&self) -> Result<Value> {
        let c = &self.call;
        if self.relative() {
            self.abstract_signature()?;
        }
        // The exact move provider also serves nominal record callers.
        // Only sums use this application codec.
        if identity(&c.signature)
            && !self.result.starts_with("Option<")
            && !self.result.starts_with("Result<")
        {
            return Err(invalid("sum move requires a by-value sum instance"));
        }
        if self.kind != KIND
            || arity(&c.signature)? != c.type_arguments.len()
            || !self.relative()
                && c.type_arguments
                    .iter()
                    .map(String::as_str)
                    .chain(self.parameters.iter().map(|p| {
                        p.strip_prefix("Shared<")
                            .and_then(|inner| inner.strip_suffix('>'))
                            .unwrap_or(p)
                    }))
                    .chain([self.result.as_str()])
                    .any(|a| concrete_type(a).is_err())
        {
            return Err(invalid(
                "explicit sum type arguments must be complete and concrete",
            ));
        }
        match (&c.reference, c.kind.as_str(), &c.interface) {
            (Reference::Direct(r), "direct_call", None) => r.validate()?,
            (Reference::Direct(r), "interface_call", Some(name))
                if name.contains('.') && name.split('.').all(identifier) =>
            {
                r.validate()?
            }
            (Reference::Package(r), "package_call", None) => r.validate()?,
            _ => return Err(invalid("inconsistent generic sum call reference")),
        }
        let specialize = |t: &BodyType| substitute(t, &c.type_arguments);
        if c.arguments.len() != c.signature.parameters.len()
            || self.parameters.len() != c.arguments.len()
        {
            return Err(invalid("explicit sum call requires one slot per parameter"));
        }
        // Injective slot assignment excludes a loan/move alias. A loan
        // can only be forwarded from a shared parameter of the exact
        // specialized type. No address-taking coercion or result loan.
        let mut supplied = std::collections::BTreeSet::new();
        for (index, t) in c.arguments.iter().zip(&c.signature.parameters) {
            if !supplied.insert(*index) {
                if c.signature.parameters.contains(&BodyType::SharedInput) {
                    return Err(invalid("shared loan and moved sum require distinct slots"));
                }
                return Err(invalid("sum call cannot move a slot twice"));
            }
            if self.parameters.get(*index) != Some(&specialize(t)?) {
                return Err(invalid("sum argument disagrees with explicit substitution"));
            }
        }
        if self.result != specialize(&c.signature.result)? {
            return Err(invalid("sum result disagrees with explicit substitution"));
        }
        Ok(json!({"encoding_version":1,"body":self}))
    }
}
/// Compose one checked forwarding edge with a concrete outer instance.
/// Replay the full specialized signature and slot moves at the inner edge.
pub fn instantiate(ast: &Value, outer: &[String]) -> Result<Vec<String>> {
    if outer.iter().any(|s| concrete_type(s).is_err()) {
        return Err(invalid("expected a closed outer instance"));
    }
    compose(ast, outer)
}

/// Compose already checked ordered arguments. An abstract incoming edge
/// keeps the original enclosing binder positions through every hop.
pub fn compose(ast: &Value, outer: &[String]) -> Result<Vec<String>> {
    let mut body: Body = serde_json::from_value(ast["body"].clone())?;
    body.ast()?;
    let sig = body.abstract_signature()?;
    if arity(&sig)? != outer.len() {
        return Err(invalid("wrong forwarder arity"));
    }
    body.parameters = sig
        .parameters
        .iter()
        .map(|t| substitute(t, outer))
        .collect::<Result<_>>()?;
    body.result = substitute(&sig.result, outer)?;
    let vars = CANONICAL_TYPE_VARIABLES.map(str::to_owned);
    for arg in &mut body.call.type_arguments {
        let ty = parse_body_type_annotation_in(&arg.replace(',', ", "), &vars)?;
        *arg = substitute(&ty, outer)?;
    }
    body.ast()?;
    Ok(body.call.type_arguments)
}

pub fn checked_arguments(ast: &Value) -> Result<Vec<String>> {
    let body: Body = serde_json::from_value(ast["body"].clone())?;
    body.ast()?;
    Ok(body.call.type_arguments)
}

pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    serde_json::from_value::<Body>(ast["body"].clone())?.ast()
}

pub struct Site {
    pub name: Option<String>,
    pub direct: Option<DirectCall>,
    pub types: Vec<String>,
    pub arguments: Vec<String>,
}

/// Preserve a call error when the qualified name already denotes
/// a generic sum declaration. Other body families share this call syntax.
pub fn application(
    sig: &Value,
    source: &str,
    declared: impl FnOnce(&str) -> bool,
) -> Result<Option<Site>> {
    if !source.contains("::") || source.len() > 8192 {
        return Ok(None);
    }
    // Leave builtins, including register assembly with its own type arguments,
    // and the exact record specialization path to their original checkers.
    let sum = |t: &Value| {
        t.as_str()
            .is_some_and(|s| s.starts_with("Option<") || s.starts_with("Result<"))
    };
    if !sum(&sig["result"])
        && !sig["parameters"]
            .as_array()
            .is_some_and(|p| p.iter().any(|v| sum(&v["type"])))
    {
        return Ok(None);
    }
    let Ok(block) = compound::parse(source) else {
        return Ok(None);
    };
    let Ok((call, path)) = tail(&block) else {
        return Ok(None);
    };
    let vars = sig["type_parameters"].as_array().map(Vec::as_slice);
    match parse_site(vars, call, path) {
        Ok(site) => Ok(Some(site)),
        Err(error) => match compound::qualified_call(path) {
            Some((name, _)) if declared(&name) => Err(error),
            _ => Ok(None),
        },
    }
}

pub fn parse(source: &str) -> Result<Site> {
    parse_in(&Value::Null, source)
}

pub fn parse_in(sig: &Value, source: &str) -> Result<Site> {
    let vars = sig.get("type_parameters").and_then(Value::as_array);
    if vars.is_some() {
        prototype(sig)?;
    }
    if source.len() > 8192 {
        return Err(invalid("expected one explicit generic sum tail call"));
    }
    let block = compound::parse(source)?;
    let (call, path) = tail(&block)?;
    parse_site(vars.map(Vec::as_slice), call, path)
}

fn tail(block: &syn::Block) -> Result<(&syn::ExprCall, &syn::Path)> {
    let bad = || invalid("expected one explicit generic sum tail call");
    let [Stmt::Expr(tail, None)] = block.stmts.as_slice() else {
        return Err(bad());
    };
    let Expr::Call(c) = unparenthesized(tail) else {
        return Err(bad());
    };
    let Expr::Path(p) = c.func.as_ref() else {
        return Err(bad());
    };
    if !c.attrs.is_empty()
        || !p.attrs.is_empty()
        || p.qself.is_some()
        || p.path.leading_colon.is_some()
    {
        return Err(bad());
    }
    Ok((c, &p.path))
}

fn parse_site(vars: Option<&[Value]>, c: &syn::ExprCall, path: &syn::Path) -> Result<Site> {
    let bad = || invalid("expected one explicit generic sum tail call");
    let seg = &path.segments;
    let last = seg.last().ok_or_else(bad)?;
    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return Err(invalid("generic sum call requires explicit type arguments"));
    };
    if args.colon2_token.is_none() || args.args.is_empty() {
        return Err(invalid("empty explicit sum type argument list"));
    }
    let types = args
        .args
        .iter()
        .map(|arg| explicit_type(arg, crate::canonical_ast::MAX_SUM_NESTING, vars))
        .collect::<Result<Vec<_>>>()?;
    if vars.is_some_and(|vars| !has_binder(&types, |part| vars.iter().any(|v| v == part))) {
        return Err(invalid("generic sum forwarding requires a declared type parameter"));
    }
    let mut inputs = c.args.iter();
    let (name, direct) = match seg.len() {
        1 if last.ident == "call" => {
            let mut pin = || match inputs.next() {
                Some(Expr::Lit(l)) if l.attrs.is_empty() => match &l.lit {
                    syn::Lit::Str(s) if s.suffix().is_empty() => Ok(s.value()),
                    _ => Err(bad()),
                },
                _ => Err(bad()),
            };
            let r = DirectCall {
                impl_hash: pin()?,
                required_contract_hash: pin()?,
            };
            r.validate()?;
            (None, Some(r))
        }
        n if n >= 2 && seg.iter().all(|s| identifier(&s.ident.to_string())) => {
            let (name, _) = compound::qualified_call(path).ok_or_else(bad)?;
            (Some(name), None)
        }
        _ => return Err(bad()),
    };
    let bad = || invalid("a generic sum argument must name one caller parameter");
    let arguments = inputs
        .map(|a| match unparenthesized(a) {
            Expr::Path(v) if v.attrs.is_empty() && v.qself.is_none() => v
                .path
                .get_ident()
                .map(ToString::to_string)
                .filter(|s| identifier(s))
                .ok_or_else(bad),
            _ => Err(bad()),
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Site {
        name,
        direct,
        types,
        arguments,
    })
}

pub fn project(
    sig: &Value,
    source: &str,
    reference: Reference,
    signature: RecordCallSignature,
) -> Result<(NamedFunctionText, Value)> {
    let site = parse_in(sig, source)?;
    let bad = || invalid("invalid generic sum caller signature or reference");
    if ["safety", "callable_kind"]
        .iter()
        .any(|k| sig.get(k).is_some())
    {
        return Err(bad());
    }
    let params = sig["parameters"].as_array().ok_or_else(bad)?;
    let mut inputs = site.arguments.clone();
    let (kind, path, interface, wire) = match &reference {
        Reference::Direct(r) => {
            let wire = ScalarReference::RecordDirect {
                reference: r.clone(),
                signature: signature.clone(),
            };
            if let Some(d) = site.direct {
                if d != *r {
                    return Err(bad());
                }
                inputs.splice(
                    0..0,
                    [
                        format!("{:?}", r.impl_hash),
                        format!("{:?}", r.required_contract_hash),
                    ],
                );
                ("direct_call", "call".into(), None, wire)
            } else {
                let name = site.name.ok_or_else(bad)?;
                ("interface_call", name.replace('.', "::"), Some(name), wire)
            }
        }
        Reference::Package(r) if crate::unified_imports::same_qualified_path(
            site.name.as_deref().ok_or_else(bad)?, &r.qualified_interface,
        )? => (
            "package_call",
            r.qualified_interface.replace('.', "::"),
            None,
            ScalarReference::RecordPackage {
                reference: r.clone(),
                signature: signature.clone(),
            },
        ),
        _ => return Err(bad()),
    };
    let text = format!(
        "{{\n    {path}::<{}>({})\n}}",
        site.types.join(", "),
        inputs.join(", ")
    );
    let mut body = Body {
        kind: KIND.into(),
        parameters: params
            .iter()
            .map(|p| p["type"].as_str().map(parametric_sum::compact_signature_type).ok_or_else(bad))
            .collect::<Result<_>>()?,
        result: parametric_sum::compact_signature_type(sig["result"].as_str().ok_or_else(bad)?),
        call: Call {
            kind: kind.into(),
            interface,
            reference,
            signature,
            type_arguments: site.types,
            arguments: site
                .arguments
                .iter()
                .map(|a| params.iter().position(|p| p["name"] == *a).ok_or_else(bad))
                .collect::<Result<_>>()?,
        },
    };
    if let Some(vars) = sig["type_parameters"].as_array() {
        let caller = prototype(sig)?;
        let spell = |t: &BodyType| Ok(t.unified_annotation()?.replace(", ", ","));
        body.parameters = caller.parameters.iter().map(spell).collect::<Result<_>>()?;
        body.result = spell(&caller.result)?;
        let names = vars
            .iter()
            .map(|v| v.as_str().map(String::from).ok_or_else(bad))
            .collect::<Result<Vec<_>>>()?;
        for arg in &mut body.call.type_arguments {
            *arg = spell(&parse_body_type_annotation_in(
                &arg.replace(',', ", "),
                &names,
            )?)?;
        }
    }
    let named = NamedFunctionText {
        version: TEXT_VERSION,
        text,
        scalar_signature: Some(crate::function_signature_text(sig)?),
        scalar_references: vec![wire],
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: vec![],
        record_field_type: None,
        record_constructor_type_hash: None,
    };
    Ok((named, body.ast()?))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(s) = &named.scalar_signature else {
        return Ok(None);
    };
    if !named.text.contains("::<") {
        return Ok(None);
    }
    let (r, signature) = match named.scalar_references.as_slice() {
        [ScalarReference::RecordDirect {
            reference,
            signature,
        }] => (Reference::Direct(reference.clone()), signature),
        [ScalarReference::RecordPackage {
            reference,
            signature,
        }] => (Reference::Package(reference.clone()), signature),
        _ => return Ok(None),
    };
    if arity(signature).is_err() {
        return Ok(None);
    }
    let sig = crate::signature::decode_signature(s)?;
    let (expected, body) = project(&sig, &named.text, r, signature.clone())?;
    if expected != *named {
        return Err(invalid("generic sum text or metadata mismatch"));
    }
    Ok(Some(body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        canonical_ast::{decode_body, encode_body},
        signature::decode_signature,
    };

    // AST replay alone never traverses the shared named-reference codec.
    fn check_named_wire(named: &NamedFunctionText, tree: &Value) -> crate::record::wire::SemanticFunctionRecord {
        use crate::{record, semantic_identity::SemanticFunction};
        use prost::Message;
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let signature = crate::signature::digest(&manifest, named.scalar_signature.as_deref().unwrap());
        let scoped = |os| SemanticFunction::from_projection(
            &signature, tree.clone(), &"2".repeat(64), "", os, Some(named.clone()),
        ).unwrap();
        let function = scoped("");
        let row = function.to_row().unwrap();
        crate::check_semantic_record(crate::WireProfile::Unified, &manifest, "functions",
            &function.impl_hash, &row, true).unwrap();
        let source = scoped("rust-lang");
        assert!(crate::check_semantic_record(crate::WireProfile::Unified, &manifest, "functions",
            &source.impl_hash, &source.to_row().unwrap(), true).is_err());
        let bytes = record::encode_unified_function_row(&function.impl_hash, &row).unwrap();
        assert_eq!(record::decode_unified_function_row(&bytes).unwrap(), (function.impl_hash, row));
        record::wire::SemanticFunctionRecord::decode(bytes.as_slice()).unwrap()
    }

    #[test]
    fn scoped_input_keeps_the_binder_but_never_supplies_a_value() {
        let provider = decode_signature(
            "<Element>(loan: Shared<Element>, value: Option<Element>) -> Option<Element>",
        )
        .unwrap();
        let reversed = decode_signature(
            "<Item>(value: Option<Item>, loan: Shared<Item>) -> Option<Item>",
        )
        .unwrap();
        for (id, sig) in [&provider, &reversed].into_iter().enumerate() {
            assert_eq!(parametric_sum::shared_input_slot(sig), Some(id));
            let (source, ast) =
                parametric_sum::project(sig, "{ let payload = value?; Some(payload) }").unwrap();
            let mut forged = ast.clone();
            forged.body.statements = vec![crate::canonical_ast::Statement::Return {
                value: crate::canonical_ast::Expression::Binding { id: id as u32 },
            }];
            assert!(encode_body(&serde_json::to_value(forged).unwrap()).is_err());
            let body = serde_json::to_value(ast).unwrap();
            assert_eq!(parametric_sum::replay(&source).unwrap(), Some(body.clone()));
            assert_eq!(decode_body(&encode_body(&body).unwrap()).unwrap(), body);
            for bad in [
                "{ Some(loan) }",
                "{ let v = loan; value }",
                "{ Some(*loan) }",
            ] {
                assert!(parametric_sum::project(sig, bad).is_err());
            }
        }
        let closed =
            decode_signature("(item: Option<ByteVec>, view: Shared<ByteVec>) -> Option<ByteVec>")
                .unwrap();
        let reference = Reference::Direct(DirectCall {
            impl_hash: "a".repeat(64),
            required_contract_hash: "b".repeat(64),
        });
        let (_, relay) = project(
            &reversed,
            "{ ops::keep::<Item>(loan, value) }",
            reference.clone(),
            prototype(&provider).unwrap(),
        )
        .unwrap();
        assert_eq!(instantiate(&relay, &["ByteVec".into()]).unwrap(), ["ByteVec"]);
        let (named, tree) = project(
            &closed,
            "{ ops::keep::<ByteVec>(view, item) }",
            reference,
            prototype(&provider).unwrap(),
        )
        .unwrap();
        assert_eq!(tree["body"]["call"]["arguments"], json!([1, 0]));
        assert_eq!(replay(&named).unwrap(), Some(tree.clone()));
        assert_eq!(decode_body(&encode_body(&tree).unwrap()).unwrap(), tree);
        for args in [[0, 1], [1, 1], [0, 0]] {
            let mut wrong = tree.clone();
            wrong["body"]["call"]["arguments"] = json!(args);
            assert!(checked_arguments(&wrong).is_err());
        }
        let mut erased = tree.clone();
        erased["body"]["call"]["signature"]["parameters"][0] = json!("T");
        assert!(checked_arguments(&erased).is_err());
    }

    #[test]
    fn repeated_and_fixed_result_slots_keep_the_abstract_header() {
        let mut signatures = std::collections::BTreeSet::new();
        for (kind, pair) in [
            ("I32", "T,T"),
            ("I32", "T,I32"),
            ("I32", "I32,T"),
            ("I64", "I64,T"),
            ("U16", "T,U16"),
        ] {
            let closed = decode_signature(&format!(
                "(fallback: {kind}, item: Result<{kind},{kind}>) -> {kind}"
            ))
            .unwrap();
            let header = decode_signature(&format!(
                "<T>(item: Result<{pair}>, fallback: {kind}) -> {kind}"
            ))
            .unwrap();
            let reference = Reference::Direct(DirectCall {
                impl_hash: "a".repeat(64),
                required_contract_hash: "b".repeat(64),
            });
            let (named, tree) = project(
                &closed,
                &format!("{{ ops::read::<{kind}>(item, fallback) }}"),
                reference,
                prototype(&header).unwrap(),
            )
            .unwrap();
            assert!(observer_call(&tree));
            assert_eq!(tree["body"]["call"]["arguments"], json!([1, 0]));
            assert_eq!(replay(&named).unwrap(), Some(tree.clone()));
            assert_eq!(decode_body(&encode_body(&tree).unwrap()).unwrap(), tree);
            let mut wire = check_named_wire(&named, &tree);
            if kind == "U16" {
                use prost::Message;
                let reference = &mut wire.canonical_text.as_mut().unwrap().scalar_references[0];
                reference.parameters[0] = "Result<T, I16>".into();
                assert!(crate::record::decode_unified_function_row(&wire.encode_to_vec()).is_err());
            }
            assert!(signatures.insert(tree["body"]["call"]["signature"].to_string()));
            let mut wrong = tree.clone();
            wrong["body"]["call"]["type_arguments"] = json!(["U8"]);
            assert!(checked_arguments(&wrong).is_err());
        }
    }

    #[test]
    fn explicit_application_checks_order_slots_and_metadata_on_replay() {
        let sig = decode_signature("(error: I64, value: Option<U8>) -> Result<U8,I64>").unwrap();
        let provider = decode_signature(
            "<Element, Problem>(value: Option<Element>, error: Problem) -> Result<Element,Problem>",
        )
        .unwrap();
        let reference = Reference::Direct(DirectCall {
            impl_hash: "a".repeat(64),
            required_contract_hash: "b".repeat(64),
        });
        let (mut named, tree) = project(
            &sig,
            "{ (options::ok_or::<U8,I64>(((value)),(error))) }",
            reference,
            prototype(&provider).unwrap(),
        )
        .unwrap();
        assert_eq!(named.text, "{\n    options::ok_or::<U8, I64>(value, error)\n}");
        assert_eq!(tree["body"]["call"]["arguments"], json!([1, 0]));
        assert_eq!(decode_body(&encode_body(&tree).unwrap()).unwrap(), tree);
        assert_eq!(replay(&named).unwrap(), Some(tree.clone()));
        for (key, bad) in [
            ("arguments", json!([1, 1])),
            ("arguments", json!([0, 1])),
            ("arguments", json!([1, 2])),
            ("type_arguments", json!(["I64", "U8"])),
            ("type_arguments", json!(["U8"])),
            ("type_arguments", json!(["U8", "_"])),
            ("receiver", json!(0)),
        ] {
            let mut edited = tree.clone();
            edited["body"]["call"][key] = bad;
            assert!(encode_body(&edited).is_err());
        }
        named.text = named.text.replace("U8, I64", "I64, U8");
        assert!(replay(&named).is_err());
    }

    #[test]
    fn result_projection_keeps_ordered_binders_and_explicit_error_type() {
        let provider =
            decode_signature("<Item, Fault>(value: Result<Item,Fault>) -> Option<Item>").unwrap();
        let original = decode_signature("<T, E>(value: Result<T,E>) -> Option<T>").unwrap();
        let abstract_sig = prototype(&provider).unwrap();
        assert_eq!(abstract_sig, prototype(&original).unwrap());
        let quoted = decode_signature(r#"<T, E>(value: "Result<T, E>") -> Option<T>"#).unwrap();
        assert_eq!(abstract_sig, prototype(&quoted).unwrap());
        assert_eq!(crate::named_function_text::result_option_parameter(&quoted), Some("value"));
        assert!(!parametric_sum::covers(&quoted));
        let caller = decode_signature("(input: Result<U8,I32>) -> Option<U8>").unwrap();
        let reference = Reference::Direct(DirectCall {
            impl_hash: "a".repeat(64),
            required_contract_hash: "b".repeat(64),
        });
        let (mut named, tree) = project(
            &caller,
            "{ projections::ok::<U8, I32>(input) }",
            reference,
            abstract_sig,
        )
        .unwrap();
        assert_eq!(tree["body"]["call"]["type_arguments"], json!(["U8", "I32"]));
        assert_eq!(decode_body(&encode_body(&tree).unwrap()).unwrap(), tree);
        assert_eq!(replay(&named).unwrap(), Some(tree.clone()));
        // Changing the discarded error type still changes the input.
        named.text = named.text.replace("I32", "U32");
        assert!(replay(&named).is_err());
        let shadow = decode_signature("<U8, E>(value: Result<U8,E>) -> Option<U8>").unwrap();
        assert!(prototype(&shadow).is_err());
    }

    #[test]
    fn nested_budget_is_checked_after_substitution_and_on_wire_replay() {
        let provider = decode_signature("<Item>() -> Option<Item>").unwrap();
        let instance = |n| {
            let t = format!(
                "{}Result<ByteVec,I32>{}",
                "Option<".repeat(n),
                ">".repeat(n)
            );
            let caller = decode_signature(&format!("() -> Option<{t}>"))?;
            let reference = Reference::Direct(DirectCall {
                impl_hash: "a".repeat(64),
                required_contract_hash: "b".repeat(64),
            });
            project(
                &caller,
                &format!("{{ options::empty::<{t}>() }}"),
                reference,
                prototype(&provider)?,
            )
        };
        let (named, mut tree) = instance(6).unwrap();
        assert_eq!(replay(&named).unwrap(), Some(tree.clone()));
        assert!(instance(7).is_err());
        tree["body"]["call"]["type_arguments"][0] = json!("Option<I32>");
        assert!(encode_body(&tree).is_err());
        for bad in [
            "Option<_>",
            "Option<self::U8>",
            "Option::<U8>",
            "Option<U8,>",
            "Result<U8>",
            "Result<U8,T>",
            "Option<Vector<U8>>",
        ] {
            assert!(parse(&format!("{{ options::empty::<{bad}>() }}")).is_err());
        }
        for bad in [
            "Option",
            "Option<Bool,>",
            "Result<I32, U8>",
            "Option<IWord>",
            "Option<Vector<U8>>",
        ] {
            assert!(concrete_type(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn forwarding_substitutes_by_position_and_preserves_named_binders() {
        let provider = decode_signature("<T, E>(item: Option<T>, spare: E) -> Option<T>").unwrap();
        let project_as = |left: &str, right: &str| {
            let caller = decode_signature(&format!(
                "<{left}, {right}>(spare: {left}, item: Option<{right}>) -> Option<{right}>"
            ))?;
            let reference = Reference::Direct(DirectCall {
                impl_hash: "a".repeat(64),
                required_contract_hash: "b".repeat(64),
            });
            project(
                &caller,
                &format!("{{ options::choose::<{right}, {left}>(item, spare) }}"),
                reference,
                prototype(&provider)?,
            )
        };
        let (mut named, tree) = project_as("Left", "Right").unwrap();
        assert_eq!(replay(&named).unwrap(), Some(tree.clone()));
        assert_eq!(tree, project_as("U", "T").unwrap().1);
        assert_eq!(decode_body(&encode_body(&tree).unwrap()).unwrap(), tree);
        assert_eq!(checked_arguments(&tree).unwrap(), ["U", "T"]);
        assert_eq!(
            instantiate(&tree, &["Option<U8>".into(), "Result<I32,U8>".into()]).unwrap(),
            ["Result<I32,U8>", "Option<U8>"]
        );
        for bad in [vec!["Bool".into()], vec!["T".into(), "U".into()]] {
            assert!(instantiate(&tree, &bad).is_err());
        }
        for bad in [
            json!(["T", "U"]),
            json!(["U", "U"]),
            json!(["U", "I32"]),
            json!(["U", "X"]),
        ] {
            let mut forged = tree.clone();
            forged["body"]["call"]["type_arguments"] = bad;
            assert!(encode_body(&forged).is_err());
        }
        named.text = named.text.replace("Right, Left", "Left, Right");
        assert!(replay(&named).is_err());
    }

    #[test]
    fn forwarding_uses_all_declared_positions_independently_of_result_order() {
        let declaration = "<A, B, C, D, E, F, G>(v: Result<G,A>, x: Result<B,C>, y: Result<D,E>, spare: F) -> Result<F,G>";
        let sig = decode_signature(declaration).unwrap();
        let source = "{ match v { Ok(reason) => Err(reason), Err(_) => Ok(spare) } }";
        let (named, body) = parametric_sum::project(&sig, source).unwrap();
        assert_eq!(parametric_sum::replay(&named).unwrap(), Some(json!(body)));
        let wrong = source.replace("Err(reason)", "Ok(reason)");
        assert!(parametric_sum::project(&sig, &wrong).is_err());

        let caller = decode_signature(
            "<A, B, C, D, E, F, G>(v: Result<A,G>, x: Result<F,E>, y: Result<D,C>, spare: B) -> Result<B,A>",
        )
        .unwrap();
        let (named, tree) = project(
            &caller,
            "{ local::service::choose::<G, F, E, D, C, B, A>(v, x, y, spare) }",
            Reference::Direct(DirectCall {
                impl_hash: "a".repeat(64),
                required_contract_hash: "b".repeat(64),
            }),
            prototype(&sig).unwrap(),
        )
        .unwrap();
        assert_eq!(replay(&named).unwrap(), Some(tree.clone()));
        check_named_wire(&named, &tree);
        assert_eq!(decode_body(&encode_body(&tree).unwrap()).unwrap(), tree);
        assert_eq!(tree["body"]["call"]["interface"], "local.service.choose");
        assert!(parse("{ local::service::<I64>::choose::<I64>(v) }").is_err());
        let args = ["I8", "U8", "I16", "U16", "I32", "U32", "ByteVec"].map(str::to_owned);
        assert_eq!(
            instantiate(&tree, &args).unwrap(),
            ["ByteVec", "U32", "I32", "U16", "I16", "U8", "I8"]
        );
        for bad in [
            declaration.replace("Result<B,C>", "Result<A,C>"),
            declaration.replace("F, G>", "F, G, H>").replace("Result<G,A>", "Result<H,A>"),
        ] {
            assert!(prototype(&decode_signature(&bad).unwrap()).is_err());
        }
    }

    #[test]
    fn nested_forwarding_rechecks_outer_depth_and_payload_order() {
        let provider = decode_signature(
            "<T, E>(item: Option<Result<T,E>>, spare: Result<T,E>) -> Result<T,E>",
        )
        .unwrap();
        let body = "{ match item { Some(value) => value, None => spare } }";
        let (named, ast) = parametric_sum::project(&provider, body).unwrap();
        assert_eq!(parametric_sum::replay(&named).unwrap(), Some(json!(ast)));

        let sig = "<A, B>(item: Option<Result<Option<A>,B>>, spare: Result<Option<A>,B>) -> Result<Option<A>,B>";
        let forward = |s: &str, error: &str| {
            project(
                &decode_signature(s)?,
                &format!("{{ options::choose::<Option<A>, {error}>(item, spare) }}"),
                Reference::Direct(DirectCall {
                    impl_hash: "a".repeat(64),
                    required_contract_hash: "b".repeat(64),
                }),
                prototype(&provider)?,
            )
        };
        let (named, ast) = forward(sig, "B").unwrap();
        assert_eq!(replay(&named).unwrap(), Some(ast.clone()));
        check_named_wire(&named, &ast);
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let quoted = r#"<A, B>(item: "Option<Result<Option<A>, B>>", spare: "Result<Option<A>, B>") -> "Result<Option<A>, B>""#;
        let (spaced, same) = forward(quoted, "B").unwrap();
        assert_eq!(same, ast);
        assert_ne!(spaced.scalar_signature, named.scalar_signature);
        check_named_wire(&spaced, &same);
        assert!(forward(&quoted.replace(">, B>", ">,  B>"), "B").is_err());
        assert_eq!(
            instantiate(&ast, &["ByteVec".into(), "I16".into()]).unwrap(),
            ["Option<ByteVec>", "I16"]
        );
        let deep = format!("{}U8{}", "Option<".repeat(6), ">".repeat(6));
        assert!(instantiate(&ast, &[deep, "I16".into()]).is_err());
        let swapped = sig.replace("spare: Result<Option<A>,B>", "spare: Result<B,Option<A>>");
        assert!(forward(&swapped, "B").is_err());
        let mixed = sig.replace("<A, B>", "<A>").replace(",B>", ",U16>");
        let (named, ast) = forward(&mixed, "U16").unwrap();
        assert_eq!(replay(&named).unwrap(), Some(ast.clone()));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        assert_eq!(
            instantiate(&ast, &["ByteVec".into()]).unwrap(),
            ["Option<ByteVec>", "U16"]
        );
        assert!(forward(&mixed, "I16").is_err());
        assert!(forward(&mixed.replace("U16", "UWord"), "UWord").is_err());
        let mixed = decode_signature("<T>(item: Result<T,I32>, code: I32) -> Result<T,I32>").unwrap();
        let transfer = "{ let held = item; match held { Ok(value) => Ok(value), Err(_) => Err(code) } }";
        let (named, ast) = parametric_sum::project(&mixed, transfer).unwrap();
        assert_eq!(parametric_sum::replay(&named).unwrap(), Some(json!(ast)));
        assert!(parametric_sum::project(&mixed, &transfer.replace("Ok(value),", "Ok(code),")).is_err());
    }

    #[test]
    fn relative_chain_preserves_simultaneous_arguments() {
        let sig = decode_signature("<A, B>(a: Option<A>, b: Option<B>) -> Option<A>").unwrap();
        let provider = decode_signature("<X, Y>(b: Option<Y>, a: Option<X>) -> Option<X>").unwrap();
        let reference = Reference::Direct(DirectCall {
            impl_hash: "a".repeat(64),
            required_contract_hash: "b".repeat(64),
        });
        let (_, tree) = project(
            &sig,
            "{ local::choose::<A, B>(b, a) }",
            reference,
            prototype(&provider).unwrap(),
        )
        .unwrap();
        assert_eq!(
            compose(&tree, &["U".into(), "T".into()]).unwrap(),
            ["U", "T"]
        );
        assert!(compose(&tree, &["T".into(), "Missing".into()]).is_err());
        assert!(instantiate(&tree, &["U".into(), "T".into()]).is_err());
        let args = ["Result<U8,Bool>".into(), "Option<I32>".into()];
        assert_eq!(instantiate(&tree, &args).unwrap(), args);
    }

    #[test]
    fn no_method_inference_or_borrowed_application() {
        for text in [
            "{ opt::present(value) }",
            "{ opt::present::<_>(value) }",
            "{ opt::<>::present::<I64>(value) }",
            "{ opt::core::<U8>::present::<I64>(value) }",
            "{ opt::present::<T>(value) }",
            "{ opt::present::<I64>(&value) }",
            "{ value.present::<I64>() }",
            "{ opt::present::<I64>(self) }",
            "{ let bound = value.present; bound() }",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
        let scalar = decode_signature("(input: I64) -> I64").unwrap();
        assert!(application(&scalar, "{ builtin::cast::<I64>(input) }", |_| true)
            .unwrap()
            .is_none());
    }
}
