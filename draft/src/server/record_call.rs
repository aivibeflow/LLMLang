//! Re-index a checked mutation in the caller's place space. Only a single
//! tail call is admitted, so the two operation-exit boundaries coincide.
use super::{
    changes, decimal_write, native, obligations::ResolvedCall, record_mutation,
    structural_result::CheckedRow, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{parse_body_type_annotation, BodyType, DirectCall, RecordCallSignature},
    named_function_text::{
        record_call,
        record_mutation::{Body, Read, Step},
        NamedFunctionText,
    },
    structure::receiver_type,
    FunctionSignature,
};
use serde_json::{json, Value};

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == record_call::KIND
}
pub(super) struct Checked {
    pub name: String,
    pub call: ResolvedCall,
    pub outcome: CheckedRow,
    pub job: Value,
}
impl Checked {
    pub fn select(
        &self,
        package: &Package,
        catalog: &native::Catalog,
    ) -> Result<Vec<ResolvedCall>> {
        decimal_write::select_named_bindings(
            package,
            catalog,
            [self.call.clone()],
            [self.name.as_str()],
        )
    }
}

pub(super) fn project(
    package: &Package,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value, Checked)> {
    changes::check_exact_function_contract(package, provided)?;
    if target != native::LINUX_X86_64
        || package.tables["contract_rules"]
            .values()
            .any(|r| r["contract_hash"] == provided)
    {
        return Err(validation(
            "record forward requires Linux x86-64 and an empty function contract",
        ));
    }
    let (name, slots) = record_call::arguments(&sig.typed, source).map_err(validation)?;
    let provider = decimal_write::provider(package, &name, provided)?;
    if provider["canonical_body"]["body"]["kind"]
        != llmlang_spg::named_function_text::record_mutation::KIND
    {
        return Err(validation(
            "record call requires a checked mutation provider",
        ));
    }
    let (callee, _) = record_mutation::checked(package, provider)?;
    let mut body: Body = serde_json::from_value(provider["canonical_body"]["body"].clone())?;
    let parameters = sig.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing record arguments"))?;
    if body.result != sig.typed["result"]
        || slots.len() != body.parameters.len()
        || slots.len() != parameters.len()
        || slots
            .iter()
            .zip(&body.parameters)
            .any(|(i, t)| parameters[*i]["type"] != *t)
    {
        return Err(validation(
            "wrong record declaration, result or loan mode at call",
        ));
    }
    let record = |ty: &Value| -> Result<BodyType> {
        let (pin, _) =
            receiver_type(ty).ok_or_else(|| validation("expected exact record parameter"))?;
        let layout = callee
            .layouts
            .get(pin)
            .ok_or_else(|| validation("missing exact argument layout"))?;
        Ok(BodyType::Record(layout.type_hash().map_err(validation)?))
    };
    let result = if let Some(t) = body.result.as_str() {
        parse_body_type_annotation(t).map_err(validation)?
    } else {
        record(&body.result)?
    };
    let signature = RecordCallSignature {
        parameters: body.parameters.iter().map(record).collect::<Result<_>>()?,
        result,
    };
    let pin = provider["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing record provider"))?;
    let reference = DirectCall {
        impl_hash: pin.into(),
        required_contract_hash: provided.into(),
    };
    let (text, ast) =
        record_call::project(&sig.typed, source, reference, signature).map_err(validation)?;

    let remap = |read: &mut Read| match read {
        Read::Slot(i) if *i < slots.len() => *i = slots[*i],
        Read::Field { slot, .. } => *slot = slots[*slot],
        _ => {}
    };
    body.parameters = parameters.iter().map(|p| p["type"].clone()).collect();
    for step in &mut body.steps {
        match step {
            Step::ParentWrite { .. } => {}
            Step::Bind(value) => remap(value),
            Step::Write { slot, value, .. } => {
                *slot = slots[*slot];
                remap(value);
            }
        }
    }
    remap(&mut body.returned);
    body.ast().map_err(validation)?;
    let mut syntax: syn::Block = syn::parse_str(&text.text).map_err(validation)?;
    let [syn::Stmt::Expr(syn::Expr::Call(call), None)] = syntax.stmts.as_mut_slice() else {
        return Err(validation("missing record tail call"));
    };
    let function = native::source_symbol(pin);
    call.func = Box::new(syn::parse_quote!(#function));
    let (outcome, mut job) = record_mutation::plan(package, &body, syntax, false)?;
    job["record_call"] =
        json!({"callee_impl_hash":pin,"required_contract_hash":provided,"argument_slots":slots});
    let call = ResolvedCall {
        callee_impl_hash: pin.into(),
        required_contract_hash: provided.into(),
        binding: None,
    };
    Ok((
        text,
        ast,
        Checked {
            name,
            call,
            outcome,
            job,
        },
    ))
}

pub(super) fn checked(package: &Package, row: &Value) -> Result<Checked> {
    let sig = package.function_signature(row).map_err(validation)?;
    let (named, ast, mut checked) = project(
        package,
        &sig,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing record call contract"))?,
        row["named_text"]["text"]
            .as_str()
            .ok_or_else(|| validation("missing named record call"))?,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if serde_json::to_value(named)? != row["named_text"] || row["canonical_body"] != ast {
        return Err(validation(
            "record call no longer matches selected provider or contract",
        ));
    }
    checked.job["implementation_hash"] = row["impl_hash"].clone();
    Ok(checked)
}
