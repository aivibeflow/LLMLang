//! Concrete sum payloads pinned to a structure declaration. Keep these
//! declaration pins out of the ordinary AST's layout-type namespace.
use super::{
    compound, parametric_sum, record_call::Reference, NamedFunctionText, ScalarReference,
    TEXT_VERSION,
};
use crate::canonical_ast::RecordCallSignature;
use crate::canonical_ast::{BodyType as Ty, MAX_SUM_NESTING};
use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
pub(crate) mod calls;
mod flow;
mod syntax;

pub const KIND: &str = "record_sum";
pub type Catalog = BTreeMap<String, BTreeMap<String, Ty>>;

fn bad() -> crate::Error {
    invalid("expected an exact record or sum constructor over typed inputs")
}

/// A by-name leaf can occur only during interface projection. Concrete
/// record bodies require pins, including inside nested sum payloads.
pub(crate) enum SignatureLeaf<'a> {
    Named(&'a str),
    Exact(&'a str),
    Scalar(&'a str),
}

/// Use one grammar for concrete calls, interface substitution and graph
/// references. Keep each original result separator for signature identity.
pub(crate) fn map_type<T>(
    spelling: &str,
    mut leaf: impl FnMut(SignatureLeaf<'_>) -> Result<T>,
    sum: impl Fn(T, Option<(&str, T)>) -> T,
) -> Result<T> {
    fn parse<T>(
        text: &mut &str,
        depth: usize,
        leaf: &mut impl FnMut(SignatureLeaf<'_>) -> Result<T>,
        sum: &impl Fn(T, Option<(&str, T)>) -> T,
    ) -> Result<T> {
        for (prefix, pair) in [("Option<", false), ("Result<", true)] {
            if let Some(rest) = text.strip_prefix(prefix) {
                let next = depth.checked_sub(1).ok_or_else(bad)?;
                *text = rest;
                let first = parse(text, next, leaf, sum)?;
                let second = if pair {
                    let sep = if text.starts_with(", ") { ", " } else { "," };
                    *text = text.strip_prefix(sep).ok_or_else(bad)?;
                    Some((sep, parse(text, next, leaf, sum)?))
                } else {
                    None
                };
                *text = text.strip_prefix('>').ok_or_else(bad)?;
                return Ok(sum(first, second));
            }
        }
        if text.starts_with(crate::signature_bindings::SPELLING) {
            let end = text.find('>').ok_or_else(bad)? + 1;
            let (name, rest) = text.split_at(end);
            *text = rest;
            return leaf(SignatureLeaf::Named(crate::signature_bindings::qualified(
                name,
            )?));
        }
        let end = text.find([',', '>']).unwrap_or(text.len());
        let (name, rest) = text.split_at(end);
        *text = rest;
        if let Some(pin) = crate::structure::source_record_pin(name) {
            return leaf(SignatureLeaf::Exact(pin));
        }
        if name != "Bool" && crate::scalar_integer_kind(name).is_none() {
            return Err(bad());
        }
        leaf(SignatureLeaf::Scalar(name))
    }
    let mut text = spelling;
    let result = parse(&mut text, MAX_SUM_NESTING, &mut leaf, &sum)?;
    if !text.is_empty() {
        return Err(bad());
    }
    Ok(result)
}

/// Record leaves here carry a struct_impl_hash, never a selected type_hash.
pub fn parse_type(ty: &Value) -> Result<Ty> {
    if let Some(pin) = ty["struct_impl_hash"].as_str() {
        crate::check_hash(pin)?;
        if ty != &json!({"struct_impl_hash":pin}) {
            return Err(bad());
        }
        return Ok(Ty::Record(pin.into()));
    }
    let result = map_type(
        ty.as_str().ok_or_else(bad)?,
        |item| match item {
            SignatureLeaf::Named(_) => Err(bad()),
            SignatureLeaf::Exact(pin) => Ok(Ty::Record(pin.into())),
            SignatureLeaf::Scalar(name) => crate::canonical_ast::parse_body_type_annotation(name),
        },
        |first, second| match second {
            Some((_, next)) => Ty::Result(Box::new(first), Box::new(next)),
            None => Ty::Option(Box::new(first)),
        },
    )?;
    if matches!(result, Ty::Record(_)) {
        return Err(bad());
    }
    Ok(result)
}

pub fn pins<'a>(ty: &'a Ty, out: &mut BTreeSet<&'a str>) {
    match ty {
        Ty::Record(pin) => {
            out.insert(pin);
        }
        Ty::Option(item) => pins(item, out),
        Ty::Result(a, b) => {
            pins(a, out);
            pins(b, out);
        }
        _ => (),
    }
}

fn mixed(inputs: &[Ty], output: &Ty, uses_control: bool) -> bool {
    let mut records = BTreeSet::new();
    let mut sum = uses_control;
    for ty in inputs.iter().chain([output]) {
        pins(ty, &mut records);
        sum |= matches!(ty, Ty::Option(_) | Ty::Result(_, _));
    }
    sum && !records.is_empty()
}

pub fn covers(sig: &Value) -> bool {
    supported(sig, false)
}

// Other profiles also contain matches (for instance region admission).
// Keep their original dispatch when this syntax has no qualified calls.
pub fn candidate(sig: &Value, source: &str) -> bool {
    if covers(sig) {
        return true;
    }
    if !source.contains("match") && !source.contains('?') {
        return false;
    }
    project(sig, source, None).is_ok()
        || (source.len() <= 16384 && supported(sig, true) && syntax::has_control_call(source))
}

fn supported(sig: &Value, uses_control: bool) -> bool {
    if ["safety", "type_parameters", "callable_kind"]
        .iter()
        .any(|k| sig.get(k).is_some())
    {
        return false;
    }
    let Some(parameters) = sig["parameters"].as_array() else {
        return false;
    };
    let Ok(output) = parse_type(&sig["result"]) else {
        return false;
    };
    let Ok(inputs) = parameters
        .iter()
        .map(|p| parse_type(&p["type"]))
        .collect::<Result<Vec<_>>>()
    else {
        return false;
    };
    mixed(&inputs, &output, uses_control)
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Node {
    Input(usize),
    Field {
        slot: usize,
        name: String,
    },
    Record {
        struct_impl_hash: String,
        fields: Vec<(String, Node)>,
    },
    Some(Box<Node>),
    None,
    Ok(Box<Node>),
    Err(Box<Node>),
    Try(Box<Node>),
    Call {
        kind: String,
        reference: Reference,
        #[serde(with = "calls")]
        signature: RecordCallSignature,
        arguments: Vec<Node>,
    },
    // Branches are canonicalized by constructor. The payload is the
    // next lexical slot except for None, which has no payload.
    Match {
        option: bool,
        selector: Box<Node>,
        positive: Box<Node>,
        negative: Box<Node>,
    },
    // Each step adds one slot, even an unnamed discard. No slot escapes.
    Block {
        steps: Vec<Node>,
        tail: Box<Node>,
    },
    // Direct member reads retain the original Field encoding.
    Member {
        base: Box<Node>,
        name: String,
    },
    Bool(bool),
    Integer {
        kind: String,
        value: Value,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    kind: String,
    inputs: Vec<Value>,
    output: Value,
    returned: Node,
}

impl Body {
    fn ast(&self, catalog: Option<&Catalog>) -> Result<Value> {
        let args = self
            .inputs
            .iter()
            .map(parse_type)
            .collect::<Result<Vec<_>>>()?;
        let result = parse_type(&self.output)?;
        let control = self.returned.has_control();
        if self.kind != KIND
            || !mixed(
                &args,
                &result,
                self.returned
                    .any(|n| matches!(n, Node::Match { .. } | Node::Try(_))),
            )
            || (!control
                && self.returned.any(|n| {
                    matches!(
                        n,
                        Node::Block { .. }
                            | Node::Bool(_)
                            | Node::Integer { .. }
                            | Node::Member { .. }
                    )
                }))
        {
            return Err(bad());
        }
        flow::check(&self.returned, &args, &result, catalog)?;
        Ok(json!({"encoding_version":1,"body":self}))
    }
}

pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    serde_json::from_value::<Body>(ast["body"].clone())?.ast(None)
}

pub fn project(
    sig: &Value,
    source: &str,
    catalog: Option<&Catalog>,
) -> Result<(NamedFunctionText, Value)> {
    project_calls(sig, source, catalog, |_| None)
}

/// Bind references in source preorder. A repeated spelling in one body
/// always denotes a single exact target, independently of which arm fires.
pub fn project_calls(
    sig: &Value,
    source: &str,
    catalog: Option<&Catalog>,
    mut resolve: impl FnMut(&str) -> Option<(Reference, RecordCallSignature)>,
) -> Result<(NamedFunctionText, Value)> {
    if source.len() > 16384 || !supported(sig, true) {
        return Err(bad());
    }
    let ps = sig["parameters"].as_array().ok_or_else(bad)?;
    let names = ps
        .iter()
        .map(|p| parametric_sum::name(p["name"].as_str().ok_or_else(bad)?))
        .collect::<Result<Vec<_>>>()?;
    if names.iter().collect::<BTreeSet<_>>().len() != names.len() {
        return Err(bad());
    }
    let syntax = compound::parse(source)?;
    let mut scalar_references = Vec::new();
    let mut seen = BTreeMap::new();
    let mut bind = |name: &str| {
        let (reference, signature) =
            resolve(name).ok_or_else(|| invalid("unresolved mixed function call"))?;
        if let Reference::Package(r) = &reference {
            if !crate::unified_imports::same_qualified_path(name, &r.qualified_interface)? {
                return Err(invalid(
                    "mixed call differs from the required package interface",
                ));
            }
        }
        let entry = calls::named(reference.clone(), signature.clone());
        if seen
            .insert(name.to_owned(), entry.clone())
            .is_some_and(|prior| prior != entry)
        {
            return Err(invalid("inconsistent mixed call target"));
        }
        scalar_references.push(entry);
        Ok((reference, signature))
    };
    let body = Body {
        kind: KIND.into(),
        inputs: ps.iter().map(|p| p["type"].clone()).collect(),
        output: sig["result"].clone(),
        returned: syntax::block(&mut bind, &syntax, &names, MAX_SUM_NESTING * 2 + 2, true)?,
    };
    let named = NamedFunctionText {
        version: TEXT_VERSION,
        text: compound::render(&syntax)?,
        scalar_signature: Some(crate::function_signature_text(sig)?),
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: vec![],
        scalar_references,
        record_field_type: None,
        record_constructor_type_hash: None,
    };
    Ok((named, body.ast(catalog)?))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(text) = named.scalar_signature.as_deref().filter(|s| {
        (s.contains("Record_") || s.contains("struct_impl_hash"))
            && (s.contains("Option<")
                || s.contains("Result<")
                || named.text.contains("match")
                || named.text.contains('?'))
    }) else {
        return Ok(None);
    };
    let sig = crate::signature::decode_signature(text)?;
    if !candidate(&sig, &named.text) {
        return Ok(None);
    }
    let mut references = named.scalar_references.iter();
    let (expected, body) = project_calls(&sig, &named.text, None, |_| {
        calls::target(references.next()?)
    })?;
    if &expected != named {
        return Err(bad());
    }
    Ok(Some(body))
}

impl Node {
    fn any(&self, predicate: fn(&Node) -> bool) -> bool {
        predicate(self)
            || match self {
                Self::Some(v)
                | Self::Ok(v)
                | Self::Err(v)
                | Self::Try(v)
                | Self::Member { base: v, .. } => v.any(predicate),
                Self::Call { arguments, .. } => arguments.iter().any(|v| v.any(predicate)),
                Self::Record { fields, .. } => fields.iter().any(|(_, v)| v.any(predicate)),
                Self::Block { steps, tail } => {
                    steps.iter().any(|v| v.any(predicate)) || tail.any(predicate)
                }
                Self::Match {
                    selector,
                    positive,
                    negative,
                    ..
                } => selector.any(predicate) || positive.any(predicate) || negative.any(predicate),
                _ => false,
            }
    }

    fn has_control(&self) -> bool {
        self.any(|n| matches!(n, Self::Match { .. } | Self::Try(_) | Self::Call { .. }))
    }
}

/// The checked positional tree is also the private proof input. Keep
/// earlier expression shapes on their original certificate path.
pub fn control_tree(ast: &Value) -> Result<Option<Node>> {
    if ast["body"]["kind"] != KIND {
        return Ok(None);
    }
    let body: Body = serde_json::from_value(ast["body"].clone())?;
    Ok(body.returned.has_control().then_some(body.returned))
}

/// The checker consumes each whole record or sum at most once on
/// every path. Routing intact payloads preserves their invariants.
pub fn whole_transfer(ast: &Value) -> Result<bool> {
    let body: Body = serde_json::from_value(ast["body"].clone())?;
    Ok(!body.returned.any(|n| {
        matches!(
            n,
            Node::Field { .. } | Node::Member { .. } | Node::Record { .. }
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};

    #[test]
    fn nested_transfers_preserve_slots_and_pins() -> Result<()> {
        let pin = "a".repeat(64);
        let sig = json!({"parameters":[{"name":"p","type":{"struct_impl_hash":pin}}],
            "result":format!("Option<Result<Record_{pin},Record_{pin}>>")});
        let mut renamed = sig.clone();
        renamed["parameters"][0]["name"] = json!("item");
        for source in ["{ return Some(Ok(p)); }", "{ Some(Err(p)) }", "{ None }"] {
            let (text, ast) = project(&sig, source, None)?;
            assert!(whole_transfer(&ast)?);
            assert_eq!(text.project(&"b".repeat(64))?, ast);
            assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
            assert_eq!(
                project(&renamed, &source.replace("(p)", "(item)"), None)?.1,
                ast
            );
            let mut forged = ast;
            forged["body"]["returned"] = json!({"some":{"ok":{"input":1}}});
            assert!(encode_body(&forged).is_err());
        }
        assert!(project(&sig, "{ Some(p) }", None).is_err());
        renamed["parameters"][0]["type"]["struct_impl_hash"] = json!("b".repeat(64));
        assert!(project(&renamed, "{ Some(Ok(item)) }", None).is_err());
        renamed["parameters"][0]["type"] = renamed["result"].clone();
        assert!(whole_transfer(&project(&renamed, "{ item }", None)?.1)?);
        assert!(parse_type(&json!("Option<Record_short>")).is_err());
        let mut ty = format!("Record_{pin}");
        for _ in 0..MAX_SUM_NESTING {
            ty = format!("Option<{ty}>");
        }
        parse_type(&json!(ty))?;
        assert!(parse_type(&json!(format!("Option<{ty}>"))).is_err());
        Ok(())
    }

    #[test]
    fn check_fields_against_actual_package() -> Result<()> {
        let pin = "a".repeat(64);
        let owner = json!({"struct_impl_hash":pin});
        let opt = json!("Option<I32>");
        let catalog = Catalog::from([(
            pin.clone(),
            BTreeMap::from([("count".into(), parse_type(&opt)?)]),
        )]);
        let mut sig = json!({"parameters":[{"name":"p","type":owner}],"result":opt});
        let (named, ast) = project(&sig, "{ p.count }", Some(&catalog))?;
        assert_eq!(named.project(&"b".repeat(64))?, ast);
        assert!(!whole_transfer(&ast)?);
        assert!(project(&sig, "{ p.other }", Some(&catalog)).is_err());
        sig["result"] = json!("Option<Bool>");
        assert!(project(&sig, "{ p.count }", Some(&catalog)).is_err());
        let sig = json!({"parameters":[{"name":"count","type":opt}],"result":owner});
        for (fields, valid) in [
            ("count:count", true),
            ("", false),
            ("count:count,count:count", false),
            ("other:count", false),
        ] {
            let src = format!("{{ Record_{pin} {{ {fields} }} }}");
            assert_eq!(project(&sig, &src, Some(&catalog)).is_ok(), valid);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "record_sum/tests.rs"]
mod control_tests;
