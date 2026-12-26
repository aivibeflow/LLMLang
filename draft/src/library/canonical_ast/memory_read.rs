//! Closed synchronous in-memory stream. Both methods are source-only.
//! Its exclusive scalar record has no address, handle, callbacks or cleanup.
use super::{file_read_exact_candidate as exact, DirectCall, AST_ENCODING_VERSION};
use crate::{
    invalid,
    named_function_text::{NamedFunctionText, TEXT_VERSION},
    FunctionSignature, Result,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub const MEMORY: &str = "cd3ba496b9e9a6ae901b372f95b54b18a53c194b10381680efe57fb89d15bc1f";
pub const TRANSFER: &str = "352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd";
pub const PLAIN: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
pub const PREFIX: &str = exact::PREFIX_CONTRACT;
pub const READ: &str = "memory_read";
pub const EXACT: &str = "memory_read_exact";

pub fn signature(looping: bool) -> Value {
    let result = if looping {
        json!(["Unit",{"struct_impl_hash":TRANSFER}])
    } else {
        json!([{"constant_hash":exact::READ_OUTCOME},{"constant_hash":exact::IO_ERROR}])
    };
    json!({"safety":"safe","parameters":[
        {"name":"file","type":{"borrow":"exclusive","type":{"struct_impl_hash":MEMORY}}},
        {"name":"dst","type":"&mut [U8]"}],"result":{"result":result}})
}

pub fn loop_signature(sig: &Value) -> bool {
    exact::prototype(sig).is_some()
}

fn reader(field: &str) -> Result<(String, Value)> {
    if !matches!(field, "byte" | "other") {
        return Err(invalid("invalid stream byte"));
    }
    let outcome = format_ident!("Constant_{}", exact::READ_OUTCOME);
    let error = format_ident!("Constant_{}", exact::IO_ERROR);
    let member = format_ident!("{field}");
    let block: Block = parse_quote!({
        if slice::len(dst) == 0 { return Ok(#outcome::EmptyRequest); }
        if file.remaining == 0u64 { return Ok(#outcome::Eof); }
        if file.remaining == file.interrupt_at {
            file.interrupt_at = 0u64;
            return Err(#error::Interrupted);
        }
        if file.remaining == file.fail_at { return Err(#error::InvalidAccess); }
        dst[0] = file.#member;
        file.remaining -= 1u64;
        Ok(#outcome::Bytes(1u64))
    });
    Ok((
        block.to_token_stream().to_string(),
        json!({"encoding_version":AST_ENCODING_VERSION,
        "body":{"kind":READ,"signature":signature(false),"branches":[
          ["dst_empty","EmptyRequest"],["remaining_zero","Eof"],
          ["remaining_eq_interrupt_at","clear_interrupt_at","Interrupted"],
          ["remaining_eq_fail_at","InvalidAccess"],
          ["otherwise",{"store":{"index":0,"field":field}},"decrement_remaining",{"Bytes":1}]]}}),
    ))
}

fn active(mut body: Value) -> Result<Value> {
    if body["body"]["file"]["struct_impl_hash"] != MEMORY
        || body["body"]["transfer_error"]["struct_impl_hash"] != TRANSFER
    {
        return Err(invalid("memory read_exact nominal types differ"));
    }
    body["body"]["kind"] = json!(EXACT);
    Ok(body)
}

pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    if ast["body"]["kind"] == READ {
        return Ok(reader(
            ast["body"]["branches"][4][1]["store"]["field"]
                .as_str()
                .unwrap_or(""),
        )?
        .1);
    }
    let mut candidate = ast.clone();
    candidate["body"]["kind"] = json!("file_read_exact_candidate");
    active(exact::FileReadExactCandidate::from_body(&candidate)?.canonical_body()?)
}

pub fn project(
    sig: &FunctionSignature,
    source: &str,
    selected: Option<DirectCall>,
    stored: bool,
) -> Result<(NamedFunctionText, Value)> {
    let (text, body) = if sig.typed == signature(false) {
        let parsed: Block = syn::parse_str(source).map_err(|_| invalid("invalid memory reader"))?;
        let wire = parsed.to_token_stream().to_string();
        ["byte", "other"]
            .into_iter()
            .map(reader)
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .find(|(s, _)| *s == wire)
            .ok_or_else(|| invalid("memory read changed its guard, store, result or release"))?
    } else {
        let (text, op) = exact::project_source(&sig.typed, source, selected)?;
        (text, active(op.canonical_body()?)?)
    };
    if stored && source != text {
        return Err(invalid("noncanonical memory reader text"));
    }
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text,
            scalar_signature: Some(crate::function_signature_text(&sig.typed)?),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![],
            scalar_references: vec![],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        body,
    ))
}

pub(crate) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(text) = named
        .scalar_signature
        .as_deref()
        .filter(|s| s.contains(MEMORY))
    else {
        return Ok(None);
    };
    let sig = crate::parse_function_signature(&super::file_acquisition::manifest(), text)?;
    if sig.typed != signature(false) && sig.typed != signature(true) {
        return Ok(None);
    }
    let (expected, body) = project(&sig, &named.text, None, true)?;
    if &expected != named {
        return Err(invalid("changed memory reader references"));
    }
    Ok(Some(body))
}

/// A loop is never a standalone archive row. Recovery requires the very
/// same local reader body, rule and pinned obligation as authoring.
pub(crate) fn check_archive(p: &crate::Package, key: &str, row: &Value) -> Result<()> {
    let looping = match row["canonical_body"]["body"]["kind"].as_str() {
        Some(READ) => false,
        Some(EXACT) => true,
        _ => return Ok(()),
    };
    if p.manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || crate::target_scope(row)? != ("x86_64", "linux")
        || p.function_signature(row)?.typed != signature(looping)
        || row["provided_contract_hash"] != if looping { PLAIN } else { PREFIX }
        || row["named_text"].is_null()
    {
        return Err(invalid("incorrect memory stream declaration"));
    }
    if looping {
        let reference: DirectCall =
            serde_json::from_value(row["canonical_body"]["body"]["reader"]["reference"].clone())?;
        let mut edges = p.tables["verification_obligations"]
            .values()
            .filter(|e| e["kind"] == "call_compatibility" && e["caller_impl_hash"] == key);
        if !p.tables["functions"]
            .get(&reference.impl_hash)
            .is_some_and(|provider| {
                provider["canonical_body"]["body"]["kind"] == READ
                    && provider["provided_contract_hash"] == PREFIX
            })
            || !edges.next().is_some_and(|e| {
                e["callee_impl_hash"] == reference.impl_hash
                    && e["caller_required_contract_hash"] == PREFIX
            })
            || edges.next().is_some()
        {
            return Err(invalid(
                "memory read_exact missing exact local reader or call",
            ));
        }
    }
    Ok(())
}
