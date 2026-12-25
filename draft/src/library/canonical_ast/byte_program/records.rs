//! Typed, shared, non-escaping byte calls. Declaration names are retained
//! only by the named reader. The semantic tree carries positional types.
use super::*;
use crate::canonical_ast::{DirectCall, RecordCallSignature};
use crate::named_function_text::ScalarReference;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Call {
    pub kind: CallKind,
    pub reference: DirectCall,
    pub signature: RecordCallSignature,
    pub arguments: Vec<Argument>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Argument {
    Shared(Bytes),
    Value(Expr),
}

pub(super) fn tag(ty: &crate::canonical_ast::BodyType) -> Result<String> {
    serde_json::to_value(ty)?
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid("invalid byte operand"))
}

pub(super) fn scalar(ty: &crate::canonical_ast::BodyType) -> Result<Word> {
    match tag(ty)?.as_str() {
        "u8" => Ok(Word::U8),
        "u64" => Ok(Word::U64),
        "usize" => Ok(Word::Usize),
        "bool" => Ok(Word::Bool),
        _ => Err(invalid("expected byte program scalar")),
    }
}

pub fn prototype(text: &str) -> Result<(Vec<Ident>, RecordCallSignature)> {
    let bad = || invalid("unsupported byte record signature");
    let (params, result) = text
        .strip_prefix('(')
        .and_then(|s| s.split_once(") -> "))
        .ok_or_else(bad)?;
    let mut names = Vec::new();
    let mut parameters = Vec::new();
    for p in params.split(", ") {
        let (n, t) = p.split_once(": ").ok_or_else(bad)?;
        let ident = syn::parse_str::<Ident>(n).map_err(|_| bad())?;
        if names.contains(&ident) {
            return Err(bad());
        }
        names.push(ident);
        let ty = match t {
            "ByteSlice" => "Sequence<U8>",
            "Bool" => "bool",
            "USize" => "usize",
            "U8" => "u8",
            _ => return Err(bad()),
        };
        parameters.push(serde_json::from_value(json!(ty))?);
    }
    let result = serde_json::from_value(json!(match result {
        "ByteVec" => "Vector<U8>",
        "Bool" => "bool",
        "U64" => "u64",
        _ => return Err(bad()),
    }))?;
    let sig = RecordCallSignature { parameters, result };
    validate(&sig)?;
    Ok((names, sig))
}

pub(super) fn validate(sig: &RecordCallSignature) -> Result<()> {
    if sig.parameters.is_empty()
        || sig.parameters.len() > 3
        || tag(&sig.parameters[0])? != "Sequence<U8>"
        || !matches!(tag(&sig.result)?.as_str(), "Vector<U8>" | "bool" | "u64")
    {
        return Err(invalid("invalid byte record prototype"));
    }
    for ty in &sig.parameters {
        if !matches!(tag(ty)?.as_str(), "Sequence<U8>" | "bool" | "u8" | "usize") {
            return Err(invalid("invalid byte record parameter"));
        }
    }
    Ok(())
}

pub fn references(ast: &Value) -> Result<Vec<ScalarReference>> {
    fn visit(
        v: &Value,
        out: &mut std::collections::BTreeMap<String, ScalarReference>,
    ) -> Result<()> {
        if v["kind"] == "direct_call" && v.get("signature").is_some() {
            let call: Call = serde_json::from_value(v.clone())?;
            let pin = call.reference.impl_hash.clone();
            let reference = ScalarReference::RecordDirect {
                reference: call.reference,
                signature: call.signature,
            };
            if out
                .insert(pin, reference.clone())
                .is_some_and(|prior| prior != reference)
            {
                return Err(invalid("conflicting byte call declarations"));
            }
            return visit(&v["arguments"], out);
        }
        if let Some(fields) = v.as_object() {
            for child in fields.values() {
                visit(child, out)?;
            }
        }
        if let Some(items) = v.as_array() {
            for child in items {
                visit(child, out)?;
            }
        }
        Ok(())
    }
    let mut out = std::collections::BTreeMap::new();
    visit(&ast["body"]["program"], &mut out)?;
    Ok(out.into_values().collect())
}

pub fn declaration(
    package: &crate::Package,
    reference: &DirectCall,
) -> Result<RecordCallSignature> {
    let target = package.tables["functions"]
        .get(&reference.impl_hash)
        .ok_or_else(|| invalid("missing typed shared byte callee"))?;
    let ty = crate::function_signature_text(&package.function_signature(target)?.typed)?;
    if target["provided_contract_hash"] != reference.required_contract_hash
        || reference.required_contract_hash != super::super::BOOTSTRAP_LENGTH_CONTRACT
        || !matches!(crate::target_scope(target)?, ("", "") | ("x86_64", "linux"))
        || target["named_text"].is_null()
    {
        return Err(invalid("incorrect typed byte callee contract or scope"));
    }
    let text: crate::named_function_text::NamedFunctionText =
        serde_json::from_value(target["named_text"].clone())?;
    if target["canonical_body"]["body"]["kind"] != KIND
        && !text.has_bootstrap_emitter_shape()
        && !text.is_framing_scan()
    {
        return Err(invalid("unsupported typed byte callee"));
    }
    Ok(prototype(&ty)?.1)
}

pub fn project(
    block: &syn::Block,
    text: &str,
    refs: &[super::super::PackageCall],
    lookup: &dyn Fn(&DirectCall) -> Result<RecordCallSignature>,
) -> Result<Value> {
    let (names, signature) = prototype(text)?;
    let mut program = source::record(block, names, signature, lookup)?;
    program.vectors = requirements(refs)?;
    program.checked()?;
    Ok(program.value())
}

pub fn lower(ast: &Value, text: &str, providers: &[Ident]) -> Result<syn::Block> {
    let program = decode(ast)?;
    let (names, sig) = prototype(text)?;
    if program.record.as_ref() != Some(&sig) {
        return Err(invalid("changed byte record declaration"));
    }
    let slots = (0..names.len()).map(name);
    let code = program.emit(providers)?;
    syn::parse2(quote!({let (#(#slots,)*)=(#(#names,)*); #code}))
        .map_err(|e| invalid(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(params: &str, body: &str) -> Result<Value> {
        project(&syn::parse_str(body).unwrap(), params, &[], &|_| {
            Err(invalid("unexpected call"))
        })
    }

    #[test]
    fn byte_program_record_scope_and_stable_bounds() {
        let params = "(data: ByteSlice, offset: USize) -> U64";
        let body = "{
            let mut i: USize = offset;
            if i >= slice::len(data) { return 0; }
            data[i] as U64
        }";
        let ast = parse(params, body).unwrap();
        let rename = |s: &str| s.replace("data", "input").replace("offset", "start");
        assert_eq!(parse(&rename(params), &rename(body)).unwrap(), ast);
        lower(&ast, params, &[]).unwrap();
        assert!(lower(&ast, "(data: ByteSlice, offset: U8) -> U64", &[]).is_err());
        assert!(parse(params, &body.replace(">=", ">")).is_err());
        for op in [
            "i = slice::len(data);",
            "if offset == 0 { i = slice::len(data); }",
            "let mut j: USize = 0; while j < 1 { i = slice::len(data); j += 1; }",
            "break;",
        ] {
            assert!(
                parse(params, &body.replace("data[i]", &format!("{op} data[i]"))).is_err(),
                "{op}"
            );
        }
    }
}
