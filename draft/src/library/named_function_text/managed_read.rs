//! ADR-054 one-shot observation. The parameter and callback each have
//! one binder. A projection always starts at that callback's copied view.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{invalid, managed_read_type, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{braced, parenthesized, parse::ParseStream, Ident, Token};

pub const KIND: &str = "managed_region_read";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    kind: String,
    handle: Value,
    result: Value,
    observation: Projection,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Projection {
    Scalar(Vec<String>),
    Snapshot(Vec<(String, Vec<String>)>),
}

fn name(s: ParseStream) -> syn::Result<String> {
    let n = s.parse::<Ident>()?.to_string();
    if !crate::structure::identifier(&n) || n.starts_with("r#") {
        return Err(s.error("expected managed read identifier"));
    }
    Ok(n)
}
fn path(s: ParseStream, view: &str) -> syn::Result<Vec<String>> {
    if name(s)? != view {
        return Err(s.error("managed callback cannot capture a different view"));
    }
    let mut path = Vec::new();
    while s.peek(Token![.]) {
        s.parse::<Token![.]>()?;
        path.push(name(s)?);
    }
    Ok(path)
}
struct Parsed {
    parameter: String,
    borrowed: bool,
    view: String,
    pin: Option<String>,
    projection: Projection,
}
impl syn::parse::Parse for Parsed {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let block;
        braced!(block in input);
        let explicit = block.parse::<Option<Token![return]>>()?.is_some();
        if name(&block)? != "region_read" {
            return Err(block.error("expected a direct region_read"));
        }
        let args;
        parenthesized!(args in block);
        let borrowed = args.parse::<Option<Token![&]>>()?.is_some();
        let parameter = name(&args)?;
        args.parse::<Token![,]>()?;
        args.parse::<Token![|]>()?;
        let view = name(&args)?;
        args.parse::<Token![|]>()?;
        let (pin, projection) = if args.peek2(syn::token::Brace) {
            let id = name(&args)?;
            let pin = crate::structure::source_record_pin(&id)
                .ok_or_else(|| args.error("expected exact snapshot revision"))?;
            let fields;
            braced!(fields in args);
            let mut rows = Vec::new();
            while !fields.is_empty() {
                let field = name(&fields)?;
                fields.parse::<Token![:]>()?;
                rows.push((field, path(&fields, &view)?));
                if !fields.is_empty() {
                    fields.parse::<Token![,]>()?;
                }
            }
            (Some(pin.to_owned()), Projection::Snapshot(rows))
        } else {
            (None, Projection::Scalar(path(&args, &view)?))
        };
        if explicit {
            block.parse::<Token![;]>()?;
        }
        if !block.is_empty() || !args.is_empty() {
            return Err(block.error("unexpected managed read statement or operand"));
        }
        Ok(Self {
            parameter,
            borrowed,
            view,
            pin,
            projection,
        })
    }
}

impl Body {
    fn ast(&self) -> Result<Value> {
        let bad = || invalid("expected a mapped scalar read or shared copyable snapshot");
        let handle = managed_read_type(&self.handle)?.ok_or_else(bad)?;
        let mapped = |path: &[String]| {
            path.len() >= 2
                && path.iter().all(|n| crate::structure::identifier(n))
                && handle.mapping.values().any(|member| member == &path[0])
        };
        let valid = match &self.observation {
            Projection::Scalar(p) => {
                matches!(self.result.as_str(), Some("I64" | "U64" | "Bool")) && mapped(p)
            }
            Projection::Snapshot(fields) => {
                let mut seen = std::collections::BTreeSet::new();
                !handle.owned
                    && self.result.as_object().is_some_and(|r| r.len() == 1)
                    && self.result["struct_impl_hash"]
                        .as_str()
                        .is_some_and(crate::structure::exact_digest)
                    && !fields.is_empty()
                    && fields.iter().all(|(name, p)| {
                        crate::structure::identifier(name) && seen.insert(name) && mapped(p)
                    })
            }
        };
        if self.kind != KIND || !valid {
            return Err(bad());
        }
        Ok(json!({"encoding_version":1,"body":self}))
    }
}

pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    serde_json::from_value::<Body>(ast["body"].clone())?.ast()
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Value)> {
    let bad = || invalid("managed read requires one exact region and an independent scoped view");
    let [arg] = sig["parameters"].as_array().ok_or_else(bad)?.as_slice() else {
        return Err(bad());
    };
    let handle = managed_read_type(&arg["type"])?.ok_or_else(bad)?;
    let Parsed {
        parameter,
        borrowed,
        view,
        pin,
        projection,
    } = syn::parse_str(source).map_err(|e| invalid(format!("managed read: {e}")))?;
    if arg["name"] != parameter
        || parameter == view
        || parameter == "region_read"
        || borrowed != handle.owned
        || sig.get("callable_kind").is_some()
        || sig.get("type_parameters").is_some()
        || sig["safety"] == "unsafe"
        || sig["result"]["struct_impl_hash"].as_str() != pin.as_deref()
    {
        return Err(bad());
    }
    let body = Body {
        kind: KIND.into(),
        handle: arg["type"].clone(),
        result: sig["result"].clone(),
        observation: projection,
    };
    let ast = body.ast()?;
    let render = |path: &[String]| format!("{view}.{}", path.join("."));
    let value = match &body.observation {
        Projection::Scalar(path) => render(path),
        Projection::Snapshot(fields) => {
            let contents = fields
                .iter()
                .map(|(name, path)| format!("{name}: {}", render(path)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("Record_{} {{ {contents} }}", pin.ok_or_else(bad)?)
        }
    };
    let prefix = if borrowed { "&" } else { "" };
    let text = format!("{{ region_read({prefix}{parameter}, |{view}| {value}) }}");
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![],
            scalar_signature: Some(crate::function_signature_text(sig)?),
            scalar_references: vec![],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        ast,
    ))
}

pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(text) = named
        .scalar_signature
        .as_deref()
        .filter(|s| s.contains("\"managed_region\""))
    else {
        return Ok(None);
    };
    let sig = crate::signature::decode_signature(text)?;
    if sig["parameters"][0]["type"].get("managed_region").is_none() {
        return Ok(None);
    }
    let (canonical, ast) = project(&sig, &named.text)?;
    if &canonical != named {
        return Err(invalid("noncanonical managed read or metadata"));
    }
    Ok(Some(ast))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};

    #[test]
    fn exact_role_and_projection_survive_named_and_wire_replay() -> Result<()> {
        let domain = "a".repeat(64);
        let sig = json!({"parameters":[{"name":"owner","type":{"managed_region":{
            "domain_contract_hash":domain,"record":{"struct_impl_hash":"b".repeat(64)},
            "mode":"shared","role_mapping":{"from":"left","to":"right"}}}}],"result":"Bool"});
        let src = "{ return region_read(owner, |v| v.left.ready); }";
        let (named, ast) = project(&sig, src)?;
        let bytes = encode_body(&ast)?;
        assert_eq!(decode_body(&bytes)?, ast);
        assert_eq!(named.project(&domain)?, ast);
        let (other, renamed) = project(
            &sig,
            "{ region_read(owner, |snapshot| snapshot.left.ready) }",
        )?;
        assert_ne!(named.text, other.text);
        assert_eq!(encode_body(&renamed)?, bytes);
        assert_ne!(project(&sig, &src.replace("left", "right"))?.1, ast);
        let mut stale = named;
        stale.text.push(' ');
        assert!(stale.project(&domain).is_err());
        for (path, value) in [
            ("/encoding_version", json!(2)),
            ("/body/observation/scalar/0", json!("other")),
            (
                "/body/handle/managed_region/role_mapping/from",
                json!("right"),
            ),
            (
                "/body/handle/managed_region/domain_contract_hash",
                json!("stale"),
            ),
            ("/body/result", json!("I32")),
        ] {
            let mut changed = ast.clone();
            *changed.pointer_mut(path).unwrap() = value;
            assert!(encode_body(&changed).is_err(), "{path}");
        }
        Ok(())
    }
}
