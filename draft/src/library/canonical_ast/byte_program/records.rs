//! Typed, non-escaping byte calls. Declaration names are retained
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
    Exclusive(usize),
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
            "\"&mut [U8]\"" => "MutSequence<U8>",
            "Bool" => "bool",
            "USize" => "usize",
            "U64" => "u64",
            "U8" => "u8",
            _ => return Err(bad()),
        };
        parameters.push(serde_json::from_value(json!(ty))?);
    }
    let result = serde_json::from_value(json!(match result {
        "ByteVec" => "Vector<U8>",
        "Bool" => "bool",
        "I32" => "i32",
        "U64" => "u64",
        "USize" => "usize",
        _ => return Err(bad()),
    }))?;
    let sig = RecordCallSignature { parameters, result };
    validate(&sig)?;
    Ok((names, sig))
}

pub(super) fn validate(sig: &RecordCallSignature) -> Result<()> {
    if tag(&sig.result)? == "i32"
        && sig.parameters.len() == 2
        && sig
            .parameters
            .iter()
            .all(|ty| tag(ty).is_ok_and(|s| s == "Sequence<U8>"))
    {
        return Ok(());
    }
    if sig.parameters.is_empty()
        || sig.parameters.len() > 4
        || !sig
            .parameters
            .iter()
            .any(|ty| tag(ty).is_ok_and(|s| s == "Sequence<U8>"))
        || !matches!(
            tag(&sig.result)?.as_str(),
            "Vector<U8>" | "bool" | "u64" | "usize"
        )
    {
        return Err(invalid("invalid byte record prototype"));
    }
    let mut exclusive = false;
    for ty in &sig.parameters {
        if tag(ty)? == "MutSequence<U8>" {
            if exclusive || !matches!(tag(&sig.result)?.as_str(), "bool" | "usize") {
                return Err(invalid("expected one nonescaping byte destination"));
            }
            exclusive = true;
            continue;
        }
        if !matches!(
            tag(ty)?.as_str(),
            "Sequence<U8>" | "bool" | "u8" | "usize" | "u64"
        ) {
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
    if reference.impl_hash == super::super::ACTIVE_BOOTSTRAP_BYTE_ORDER {
        let (body, nested) = text.shared_order(&package.function_signature(target)?)?;
        if nested.is_some()
            || crate::target_scope(target)? != ("", "")
            || serde_json::to_value(&body)? != target["canonical_body"]
        {
            return Err(invalid("expected exact portable byte comparator"));
        }
    } else if target["canonical_body"]["body"]["kind"] == super::super::file_buffer::KIND {
        // The File and its package bindings belong to the callee. The
        // caller only sees the typed, non-escaping byte buffer and status.
        use super::super::file_buffer;
        let (prototype, _) = file_buffer::decode(&target["canonical_body"])?;
        if prototype != file_buffer::READ
            || ty != prototype
            || crate::target_scope(target)? != ("x86_64", "linux")
        {
            return Err(invalid("expected scoped File reader"));
        }
    } else if target["canonical_body"]["body"]["kind"] != KIND
        && !text.has_bootstrap_emitter_shape()
        && !text.is_framing_scan()
        && !text.framing_utf8_scan()
    {
        return Err(invalid("unsupported typed byte callee"));
    }
    Ok(prototype(&ty)?.1)
}

/// Resolve vector requirements from calls, never from text in comments or literals.
pub fn vector_operations(block: &syn::Block) -> Vec<&'static str> {
    use syn::visit_mut::{self, VisitMut};
    struct Calls([bool; 3]);
    impl VisitMut for Calls {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if let syn::Expr::Path(p) = &*call.func {
                let name = p
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect::<Vec<_>>()
                    .join(".");
                if let Some(i) = super::VECTOR_OPS.iter().position(|n| *n == name) {
                    self.0[i] = true;
                }
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let mut calls = Calls([false; 3]);
    calls.visit_block_mut(&mut block.clone());
    super::VECTOR_OPS
        .into_iter()
        .zip(calls.0)
        .filter_map(|(name, used)| used.then_some(name))
        .collect()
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

    #[test]
    fn exclusive_bytes_require_their_own_bounds() {
        let params = r#"(data: ByteSlice, dst: "&mut [U8]", i: USize) -> Bool"#;
        let body = "{
            if i >= slice::len(data) || i >= slice::len(dst) { return false; }
            dst[i] = data[i];
            true
        }";
        let ast = parse(params, body).unwrap();
        lower(&ast, params, &[]).unwrap();
        assert!(parse(params, &body.replace("len(dst)", "len(data)")).is_err());
        assert!(parse(params, &body.replace("dst[i]", "data[i]")).is_err());
        assert!(parse(params, &body.replace("dst[i]", "dst[i + 1]")).is_err());
        assert!(parse(
            &params.replace("i: USize", r#"other: "&mut [U8]", i: USize"#),
            body
        )
        .is_err());
    }

    #[test]
    fn vector_roles_use_parsed_calls_in_provider_order() {
        let block = syn::parse_quote!({
            let text = "stdlib::extend_from_slice(x,y)";
            stdlib::push_value(output, 3);
            stdlib::to_vec(input);
            stdlib::push_value(output, 5);
        });
        assert_eq!(
            vector_operations(&block),
            ["stdlib.to_vec", "stdlib.push_value"]
        );
    }

    #[test]
    fn exclusive_call_cannot_escape_or_alias_input() {
        let params = r#"(input: ByteSlice, dst: "&mut [U8]") -> USize"#;
        let body = format!(
            r#"{{ let count = call("{}", "{}", input, &mut dst[..]); count }}"#,
            "1".repeat(64),
            super::super::super::BOOTSTRAP_LENGTH_CONTRACT
        );
        let check = |text: &str| {
            project(&syn::parse_str(text).unwrap(), params, &[], &|_| {
                Ok(prototype(params)?.1)
            })
        };
        let ast = check(&body).unwrap();
        lower(&ast, params, &[]).unwrap();
        for bad in [
            body.replace("input,", "dst,"),
            body.replace("&mut dst", "&mut input"),
            body.replace("&mut dst", "&dst"),
            body.replace("let count = ", "").replace("; count", ""),
        ] {
            assert!(check(&bad).is_err(), "{bad}");
        }
    }
}
