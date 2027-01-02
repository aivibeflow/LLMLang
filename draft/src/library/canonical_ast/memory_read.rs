//! Closed synchronous in-memory stream.
//! Its exclusive scalar record has no address, handle, callbacks or cleanup.
use super::{file_read_exact_candidate as exact, DirectCall, AST_ENCODING_VERSION};
use crate::{
    invalid,
    named_function_text::{NamedFunctionText, TEXT_VERSION},
    FunctionSignature, Result,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::Block;

mod step;

pub fn plain_contract() -> &'static str {
    crate::named_function_text::empty_function_contract()
}
pub use super::file_read_exact_candidate::{reader_target, ReaderTarget};
pub use super::file_transfer::{read_prefix, read_predicate};
pub const READ: &str = "memory_read";
pub const EXACT: &str = "memory_read_exact";

pub fn receiver(sig: &Value) -> Option<&str> {
    let (pin, crate::structure::ReceiverMode::Exclusive) =
        crate::structure::receiver_type(&sig["parameters"][0]["type"])? else { return None };
    crate::check_hash(pin).ok()?;
    Some(pin)
}

/// The induction assumes a closed scalar state with three independent
/// counters and a byte source. Field order and unused bytes are immaterial.
pub fn record(p: &crate::Package, pin: &str) -> Result<crate::structure::Declaration> {
    use crate::structure::{CopyPolicy, Declaration, MemberType};
    let bad = || invalid("expected a closed memory reader with U64 counters and U8 data");
    let row = p.tables["structures"].get(pin).ok_or_else(bad)?;
    let decl: Declaration = serde_json::from_value(row["canonical_declaration"].clone())?;
    let count = |ty: &str| decl.fields.iter()
        .filter(|f| matches!(&f.kind, MemberType::Scalar(kind) if kind == ty)).count();
    let counters = count("U64");
    let bytes = count("U8");
    if decl.copy_policy != CopyPolicy::Copyable || !decl.parents.is_empty()
        || decl.contract_hash.is_some() || decl.resource.is_some() || decl.cleanup.is_some()
        || decl.variants.is_some() || counters < 3 || bytes == 0 || counters + bytes != decl.fields.len()
        || crate::structure_layout::exact_declaration_row(&decl, |_| Err(bad()))?["struct_impl_hash"] != pin
    {
        return Err(bad());
    }
    Ok(decl)
}

pub fn check_record(p: &crate::Package, sig: &Value, ast: &Value) -> Result<()> {
    let bad = || invalid("memory stream receiver or source field mismatch");
    let pin = receiver(sig).ok_or_else(bad)?;
    let decl = record(p, pin)?;
    let body = &ast["body"];
    match body["kind"].as_str() {
        Some(EXACT) if body["file"]["struct_impl_hash"] == pin => {
            let transfer = body["transfer_error"]["struct_impl_hash"].as_str().ok_or_else(bad)?;
            let cause = body["io_error"]["constant_hash"].as_str().ok_or_else(bad)?;
            let row = p.tables["structures"].get(transfer).ok_or_else(bad)?;
            let record: crate::structure::Declaration =
                serde_json::from_value(row["canonical_declaration"].clone())?;
            let fields = super::file_transfer::TransferFields::decode(body)?;
            if sig["result"]["result"][1]["struct_impl_hash"] != transfer
                || record.copy_policy != crate::structure::CopyPolicy::Copyable
                || !record.parents.is_empty() || record.contract_hash.is_some()
                || record.resource.is_some() || record.cleanup.is_some() || record.variants.is_some()
                || !fields.matches(&record, cause)
                || crate::structure_layout::exact_declaration_row(&record, |_| Err(bad()))?["struct_impl_hash"] != transfer
            {
                return Err(invalid("stream error projections differ from the declared result"));
            }
            Ok(())
        },
        Some(READ) if body["signature"] == *sig => {
            let fields = Fields::decode(body)?;
            let has = |name: &str, ty: &str| decl.fields.iter().any(|f| f.name == name
                && matches!(&f.kind, crate::structure::MemberType::Scalar(kind) if kind == ty));
            if has(&fields.byte, "U8") && fields.counters.names().iter().all(|name| has(name, "U64")) {
                Ok(())
            } else {
                Err(bad())
            }
        }
        _ => Err(bad()),
    }
}

pub fn parameters(record: &str) -> Value {
    named_parameters(record, "file", "dst")
}

fn named_parameters(record: &str, receiver: &str, buffer: &str) -> Value {
    json!([{"name":receiver,"type":{"borrow":"exclusive","type":{"struct_impl_hash":record}}},
           {"name":buffer,"type":"&mut [U8]"}])
}

pub fn exact_signature(record: &str, transfer: &str) -> Value {
    json!({"safety":"safe","parameters":parameters(record),
           "result":{"result":["Unit",{"struct_impl_hash":transfer}]}})
}

/// Reconstruct both argument slots from a declaration or a retained loan.
pub fn valid_entry(record: &str, entry: &Value) -> bool {
    let Some([a, b]) = entry.as_array().map(Vec::as_slice) else { return false };
    let (Some(owner), Some(buffer)) = (a["name"].as_str(), b["name"].as_str()) else { return false };
    owner != buffer && super::binding_ident(owner).is_some() && super::binding_ident(buffer).is_some()
        && *entry == named_parameters(record, owner, buffer)
}

fn result_pins(sig: &Value) -> Option<(&str, &str)> {
    let (record, Some(_), _) = super::file_transfer::prototype(sig)? else { return None };
    let inputs = &sig["parameters"];
    if !valid_entry(record, inputs) { return None; }
    let pair = &sig["result"]["result"];
    let outcome = pair[0]["constant_hash"].as_str()?;
    let error = pair[1]["constant_hash"].as_str()?;
    (crate::check_hash(record).is_ok() && crate::check_hash(outcome).is_ok() && crate::check_hash(error).is_ok() &&
        sig == &json!({"safety":"safe","parameters":inputs,
            "result":{"result":[{"constant_hash":outcome},{"constant_hash":error}]}}))
        .then_some((outcome, error))
}

/// Only an unconditional prefix postcondition on a legal local is admissible.
pub fn prefix_contract(predicate: &str) -> Option<String> {
    super::file_transfer::prefix_operand(predicate)?;
    Some(crate::semantic_identity::ensures_contract(predicate))
}

pub fn reader_contract(sig: &Value) -> Result<String> {
    read_predicate(sig).and_then(|predicate| prefix_contract(&predicate))
        .ok_or_else(|| invalid("invalid reader destination"))
}

pub fn reader_signature(sig: &Value) -> bool {
    result_pins(sig).is_some()
}

pub fn matches_signature(sig: &Value, looping: bool) -> bool {
    if looping {
        exact::prototype(sig).is_some_and(|(record, transfer)|
            crate::check_hash(record).is_ok() && crate::check_hash(transfer).is_ok()
            && valid_entry(record, &sig["parameters"])
            && *sig == json!({"safety":"safe","parameters":sig["parameters"],
                "result":{"result":["Unit",{"struct_impl_hash":transfer}]}}))
    } else {
        reader_signature(sig)
    }
}

pub fn check_pair(candidate: &Value, reader: &Value) -> Result<()> {
    let body = &candidate["body"];
    let provider = &reader["body"];
    let (outcome, error) = result_pins(&provider["signature"])
        .ok_or_else(|| invalid("invalid stream reader prototype"))?;
    if body["reader"]["reference"]["required_contract_hash"] != reader_contract(&provider["signature"])?
        || provider["kind"] != READ || body["file"]["struct_impl_hash"].as_str() != receiver(&provider["signature"])
        || body["read_outcome"]["constant_hash"] != outcome
        || body["io_error"]["constant_hash"] != error {
        return Err(invalid("read_exact result patterns differ from the selected reader"));
    }
    Ok(())
}

pub fn loop_signature(sig: &Value) -> bool {
    exact::prototype(sig).is_some()
}

/// Bind each abstract transition variable to its own scalar projection.
/// Only the original wire encoding omits the counter map.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Counters {
    available: String,
    retry: String,
    failure: String,
}

impl Counters {
    fn v1() -> Self {
        Self { available: "remaining".into(), retry: "interrupt_at".into(), failure: "fail_at".into() }
    }

    fn names(&self) -> [&str; 3] {
        [&self.available, &self.retry, &self.failure]
    }
}

pub struct Fields {
    pub counters: Counters,
    pub byte: String,
}

impl Fields {
    fn validate(&self) -> Result<()> {
        let mut names = std::collections::BTreeSet::new();
        for name in self.counters.names().into_iter().chain([self.byte.as_str()]) {
            if super::binding_ident(name).is_none() || !names.insert(name) {
                return Err(invalid("memory reader requires distinct scalar fields"));
            }
        }
        Ok(())
    }

    pub fn decode(body: &Value) -> Result<Self> {
        let counters = match body.get("counter_fields") {
            Some(v) => serde_json::from_value(v.clone())?,
            None => Counters::v1(),
        };
        let byte = body["branches"][4][1]["store"]["field"].as_str()
            .ok_or_else(|| invalid("missing stream byte"))?.to_owned();
        let fields = Self { counters, byte };
        fields.validate()?;
        Ok(fields)
    }

    fn encode(&self, signature: &Value) -> Result<Value> {
        self.validate()?;
        result_pins(signature).ok_or_else(|| invalid("invalid stream result"))?;
        let mut ast = json!({"encoding_version":AST_ENCODING_VERSION,
        "body":{"kind":READ,"signature":signature,"branches":[
          ["dst_empty","EmptyRequest"],["remaining_zero","Eof"],
          ["remaining_eq_interrupt_at","clear_interrupt_at","Interrupted"],
          ["remaining_eq_fail_at","InvalidAccess"],
          ["otherwise",{"store":{"index":0,"field":self.byte}},"decrement_remaining",{"Bytes":1}]]}});
        if self.counters != Counters::v1() {
            ast["body"]["counter_fields"] = json!(self.counters);
        }
        Ok(ast)
    }
}

fn active(mut body: Value) -> Result<Value> {
    body["body"]["kind"] = json!(EXACT);
    Ok(body)
}

pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    if ast["body"]["kind"] == READ {
        return Fields::decode(&ast["body"])?.encode(&ast["body"]["signature"]);
    }
    let mut candidate = ast.clone();
    candidate["body"]["kind"] = json!("file_read_exact_candidate");
    active(exact::FileReadExactCandidate::from_pinned_body(&candidate)?.pinned_body()?)
}

pub fn project(
    sig: &FunctionSignature,
    source: &str,
    selected: Option<(DirectCall, String)>,
    stored: bool,
) -> Result<(NamedFunctionText, Value)> {
    let (text, body) = if let Some((outcome, error)) = result_pins(&sig.typed) {
        let mut parsed: Block = syn::parse_str(source).map_err(|_| invalid("invalid memory reader"))?;
        let formal = |slot: usize| sig.typed["parameters"][slot]["name"].as_str()
            .ok_or_else(|| invalid("missing stream parameter"));
        let fields = step::resolve(&mut parsed, formal(0)?, formal(1)?, outcome, error)
            .ok_or_else(|| invalid("memory read changed its guard, store, result or release"))?;
        (parsed.to_token_stream().to_string(), fields.encode(&sig.typed)?)
    } else {
        let (text, op) = exact::project_loop(&sig.typed, source, selected)?;
        (text, active(op.pinned_body()?)?)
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
    if !named.package_references.is_empty() { return Ok(None); }
    let Some(text) = named.scalar_signature.as_deref() else { return Ok(None) };
    let Ok(sig) = crate::parse_function_signature(&super::file_acquisition::manifest(), text)
        else { return Ok(None) };
    if !reader_signature(&sig.typed) && !matches_signature(&sig.typed, true) {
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
    let sig = p.function_signature(row)?.typed;
    let contract = if looping { plain_contract().to_owned() } else { reader_contract(&sig)? };
    if p.manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || crate::target_scope(row)? != ("x86_64", "linux")
        || !matches_signature(&sig, looping)
        || row["provided_contract_hash"] != contract
        || row["named_text"].is_null()
    {
        return Err(invalid("incorrect memory stream declaration"));
    }
    check_record(p, &sig, &row["canonical_body"])?;
    if looping {
        let reference: DirectCall =
            serde_json::from_value(row["canonical_body"]["body"]["reader"]["reference"].clone())?;
        let mut edges = p.tables["verification_obligations"]
            .values()
            .filter(|e| e["kind"] == "call_compatibility" && e["caller_impl_hash"] == key);
        if !p.tables["functions"]
            .get(&reference.impl_hash)
            .is_some_and(|provider| {
                check_pair(&row["canonical_body"], &provider["canonical_body"]).is_ok()
                    && provider["provided_contract_hash"] == reference.required_contract_hash
            })
            || !edges.next().is_some_and(|e| {
                e["callee_impl_hash"] == reference.impl_hash
                    && e["caller_required_contract_hash"] == reference.required_contract_hash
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
