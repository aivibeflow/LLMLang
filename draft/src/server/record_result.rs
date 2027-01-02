//! Functional integer postconditions for C records.
mod typed;

// Read the referent only for immutable borrows. This never changes the
// passing mode of an actual argument.
pub(super) fn source_type(ty: &Value) -> &Value {
    if ty["borrow"] == "shared" {
        &ty["type"]
    } else {
        ty
    }
}

pub(super) fn transfer_slot(sig: &Value) -> Option<usize> {
    let args = sig["parameters"].as_array()?;
    let slot = llmlang_spg::named_function_text::record_call::mixed_owner(
        args.iter().map(|p| &p["type"]),
    )?;
    (args[slot]["type"] == sig["result"]).then_some(slot)
}

// A complete immutable transfer requires no copy permission. A fresh
// constructor still proves recursive Copy separately for every input.
pub(super) fn view(
    package: &Package,
    ty: &Value,
    transfer: bool,
) -> Result<(super::structural_result::CheckedRow, Value)> {
    let owned = ty["struct_impl_hash"].is_string();
    let ty = source_type(ty);
    if transfer {
        let pin = ty["struct_impl_hash"]
            .as_str()
            .ok_or_else(|| validation("missing transfer type"))?;
        super::parent_record::immutable_input(package, pin, owned)
    } else {
        let body = llmlang_spg::named_function_text::record_mutation::Body::whole(ty)
            .map_err(validation)?;
        super::parent_record::mutation(package, &body, syn::parse_quote!({}), &[], false)
    }
}

pub(crate) use typed::validate as validate_projection;

use super::{native_record, validation, Package, Result};
use llmlang_spg::structure::MemberType;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fmt::Write};
use syn::{BinOp, Block, Expr, Lit, Member, Stmt, Type};

fn width(kind: &str) -> Option<u32> {
    match kind {
        "U8" => Some(8),
        "U16" => Some(16),
        "U32" => Some(32),
        "U64" => Some(64),
        _ => None,
    }
}

fn maximum(bits: u32) -> u128 {
    (1u128 << bits) - 1
}

struct Formula<'a> {
    arguments: &'a BTreeMap<String, (String, u32)>,
    bits: u32,
    safe_arithmetic: Option<&'a mut Vec<String>>,
}

impl Formula<'_> {
    fn cast_width(kind: &Type) -> Option<u32> {
        let Type::Path(path) = kind else { return None };
        if path.qself.is_some() {
            return None;
        }
        width(&path.path.get_ident()?.to_string())
    }

    fn operand_width(&self, expr: &Expr) -> Option<u32> {
        match expr {
            Expr::Paren(expr) => self.operand_width(&expr.expr),
            Expr::Path(expr) => {
                let name = expr.path.get_ident()?.to_string();
                self.arguments.get(&name).map(|(_, bits)| *bits)
            }
            Expr::Lit(expr) => {
                let Lit::Int(value) = &expr.lit else {
                    return None;
                };
                match value.suffix() {
                    "u8" => Some(8),
                    "u16" => Some(16),
                    "u32" => Some(32),
                    "u64" => Some(64),
                    _ => None,
                }
            }
            Expr::Cast(expr) => Self::cast_width(&expr.ty),
            Expr::Binary(expr) => self
                .operand_width(&expr.left)
                .or_else(|| self.operand_width(&expr.right)),
            _ => None,
        }
    }

    fn term(&mut self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Paren(expr) if expr.attrs.is_empty() => self.term(&expr.expr),
            Expr::Lit(expr) if expr.attrs.is_empty() => {
                let Lit::Int(value) = &expr.lit else {
                    return None;
                };
                if !value.suffix().is_empty() && value.suffix() != format!("u{}", self.bits) {
                    return None;
                }
                let magnitude = value.base10_parse::<u128>().ok()?;
                if self.safe_arithmetic.is_some() && magnitude > maximum(self.bits) {
                    return None;
                }
                Some(magnitude.to_string())
            }
            Expr::Path(expr) if expr.attrs.is_empty() && expr.qself.is_none() => {
                let name = expr.path.get_ident()?.to_string();
                let (symbol, width) = self.arguments.get(&name)?;
                (self.safe_arithmetic.is_none() || *width == self.bits).then(|| symbol.clone())
            }
            Expr::Cast(expr) if expr.attrs.is_empty() => {
                let target = Self::cast_width(&expr.ty)?;
                if target != self.bits {
                    return None;
                }
                let source = self.operand_width(&expr.expr)?;
                let conditions = self.safe_arithmetic.as_deref_mut()?;
                let result = Formula {
                    arguments: self.arguments,
                    bits: source,
                    safe_arithmetic: Some(conditions),
                }
                .term(&expr.expr)?;
                conditions.push(format!(
                    "(and (<= 0 {result}) (<= {result} {}))",
                    maximum(target)
                ));
                Some(result)
            }
            Expr::Binary(expr) if expr.attrs.is_empty() => {
                let operator = match expr.op {
                    BinOp::Add(_) => "+",
                    BinOp::Sub(_) => "-",
                    BinOp::Mul(_) => "*",
                    BinOp::Div(_) => "div",
                    _ => return None,
                };
                let left = self.term(&expr.left)?;
                let right = self.term(&expr.right)?;
                let application = format!("({operator} {left} {right})");
                if let Some(conditions) = &mut self.safe_arithmetic {
                    if operator == "div" {
                        conditions.push(format!("(> {right} 0)"));
                    }
                    conditions.push(format!(
                        "(and (<= 0 {application}) (<= {application} {}))",
                        maximum(self.bits)
                    ));
                    Some(application)
                } else if operator == "div" {
                    // Specifications use totalized quotient truncated toward zero.
                    Some(format!("(ite (= {right} 0) 0 (ite (= (< {left} 0) (< {right} 0)) (div (abs {left}) (abs {right})) (- (div (abs {left}) (abs {right})))))"))
                } else {
                    Some(application)
                }
            }
            _ => None,
        }
    }
}

fn fields(predicate: &Value) -> Result<Option<BTreeMap<String, Expr>>> {
    let Some(source) = predicate
        .as_str()
        .filter(|source| source.trim_start().starts_with("record_result("))
    else {
        return Ok(None);
    };
    let rule = syn::parse_str::<syn::ExprCall>(source).map_err(validation)?;
    if !rule.attrs.is_empty() || rule.args.is_empty()
        || !matches!(rule.func.as_ref(), Expr::Path(p) if p.path.is_ident("record_result")
            && p.attrs.is_empty() && p.qself.is_none()) {
        return Err(validation(
            "record_result requires a nonempty field mapping",
        ));
    }
    let mut fields = BTreeMap::new();
    for argument in rule.args {
        let Expr::Assign(field) = argument else {
            return Err(validation(
                "record_result requires field = value expressions",
            ));
        };
        let name = typed::path(&field.left).filter(|_| field.attrs.is_empty())
            .ok_or_else(|| validation("record_result requires a named result path"))?;
        if fields.insert(name.to_string(), *field.right).is_some() {
            return Err(validation("record_result repeats a field name"));
        }
    }
    Ok(Some(fields))
}

// Case proofs are additional obligations. Leave the universal mapping,
// scheduling and state checks with precisely their original input rules.
pub(super) fn ordinary_rules<'a>(package: &'a Package, contract: &str) -> Vec<&'a Value> {
    package.tables["contract_rules"].values()
        .filter(|r| r["contract_hash"] == contract && r["kind"] != "function_case")
        .collect()
}

pub(super) fn is_record_result(rule: &Value) -> bool {
    rule["kind"] == "ensures"
        && rule["predicate"]
            .as_str()
            .is_some_and(|source| source.trim_start().starts_with("record_result("))
}

// Store only renderer output. A caller must still supply its own obligation
// and discharge it under the currently selected proof context.
pub(super) type Cache = super::proof_derivations::Derivations<Material>;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) enum Material {
    Result(Query),
    Construction(super::state_solver::Construction),
    Compatibility(super::state_solver::Compatibility),
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Query {
    pub script: String,
    pub guarantee: String,
    pub inputs: BTreeMap<String, String>,
    pub result: BTreeMap<String, String>,
    pub expected: BTreeMap<String, String>,
}

pub(super) fn projected(
    cache: &Cache,
    package: &Package,
    input: impl serde::Serialize,
    generate: impl FnOnce() -> Result<Option<Query>>,
) -> Result<Option<Value>> {
    super::run_timing::measure("generator", "request record result", || {
        let key = super::hash(&(
            "llmlang-record-result/v1",
            &package.manifest.language_version,
            &package.manifest.language_component_registry_digest,
            input,
        ))?;
        let material = cache.get_or_restore(key, || {
            super::run_timing::measure("generator", "derive record result", || {
                generate().map_err(Some)?.map(Material::Result).ok_or(None)
            })
        });
        match material {
            Err(None) => Ok(None), // unsupported shapes never enter the cache
            Err(Some(error)) => Err(error),
            Ok(value) => match value.as_ref() {
                Material::Result(query) => Ok(Some(json!(query))),
                _ => Err(validation("wrong record query material")),
            },
        }
    })
}

pub(super) fn job(
    cache: &Cache,
    package: &Package,
    implementation: &str,
    obligation: &Value,
    rules: &[&Value],
) -> Result<Option<Value>> {
    if llmlang_spg::checked_record_transform::covers(
        &package.tables["functions"][implementation]["canonical_body"],
    ) {
        return super::dependency_upgrade::callbacks::records::job(
            cache,
            package,
            implementation,
            obligation,
        );
    }
    let function = &package.tables["functions"][implementation];
    let mut sites = Vec::new();
    let mut helper_projection = None;
    if function["named_text"]["record_constructor_type_hash"].is_string()
        && function["canonical_body"]["body"].get("kind").is_none()
    {
        let mut ast = super::unified_source::decode_row(package, function)?;
        sites = llmlang_spg::structure_layout::static_helper::expand(&mut ast, &package.tables).map_err(validation)?;
        if !sites.is_empty() {
            helper_projection = Some(ast.body);
        }
    }
    if !sites.is_empty() && obligation["kind"] == "callee_precondition" {
        // All occurrences matter, including repeated identical pins. Evaluate
        // actual arguments from the closed tree, never from return claims.
        super::structural_result::checked_row(package, function)?;
        let mut checks = Vec::new();
        let mut arguments = Vec::new();
        for site in sites {
            if obligation["callee_impl_hash"] == site.reference.impl_hash
                && obligation["contract_hash"] == site.reference.required_contract_hash
            {
                arguments.push(site.argument);
                checks.push(format!("(<= {} {})", site.argument, site.limit));
            }
        }
        let Some(rule) = rules.iter().find(|rule| rule["kind"] == "requires") else { return Ok(None) };
        if checks.is_empty() { return Ok(None); }
        let mut job = obligation.clone();
        job["implementation_hash"] = json!(implementation);
        job["rule_hash"] = rule["rule_hash"].clone();
        let caller = package.function_signature(function).map_err(validation)?;
        let result = caller.typed["result"]["struct_impl_hash"].as_str()
            .ok_or_else(|| validation("missing closed helper caller result"))?;
        job["struct_impl_hash"] = json!(result);
        job["signature"] = json!({"roles": [{"name":"result","shape":{"struct_impl_hash": result}}]});
        job["closed_arguments"] = json!(arguments);
        job["record_result"] = json!({"script":"","guarantee":format!("(and {})",checks.join(" ")),
            "inputs":{}, "result":{}, "expected":{}});
        return Ok(Some(job));
    }
    let mut ordinary = rules.iter().copied().filter(|r| r["kind"] != "function_case");
    let (Some(rule), None) = (ordinary.next(), ordinary.next()) else { return Ok(None) };
    if rule["kind"] != "ensures"
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Ok(None);
    }
    // Distinct contract identities can have the same universal mapping.
    // Only the separately checked cases may differ, never another rule.
    if function["provided_contract_hash"] != obligation["contract_hash"] {
        let (Some(provided), Some(required)) = (
            function["provided_contract_hash"].as_str(), obligation["contract_hash"].as_str(),
        ) else { return Ok(None) };
        if !is_record_result(rule) || !package.tables["contract_rules"].values().any(|r|
            r["kind"] == "function_case" && (r["contract_hash"] == provided || r["contract_hash"] == required))
        {
            return Ok(None);
        }
        for contract in [provided, required] {
            super::changes::check_exact_function_contract(package, contract)?;
            if !matches!(ordinary_rules(package, contract).as_slice(), [mapping]
                if mapping["rule_hash"] == rule["rule_hash"])
            {
                return Ok(None);
            }
        }
    }
    let Some(claim) = fields(&rule["predicate"])? else {
        return Ok(None);
    };
    let signature = package.function_signature(function).map_err(validation)?;
    let typed = signature.typed;
    let Some(record) = typed["result"]["struct_impl_hash"].as_str() else {
        return Ok(None);
    };
    if typed.get("type_parameters").is_some()
        || typed.get("callable_kind").is_some()
        || typed["safety"] == "unsafe"
    {
        return Ok(None);
    }
    let mutation = function["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_mutation::KIND;
    let forward = super::record_call::covers(function);
    let named = forward || mutation || function["named_text"]["record_constructor_type_hash"].is_string();
    let declaration = native_record::declaration(package, record)?;
    let is_parent_record = function["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parent_record::KIND;
    let signed = declaration.fields.iter().any(|f| matches!(&f.kind,MemberType::Scalar(k) if matches!(k.as_str(),"I8"|"I16"|"I32"|"I64")));
    let typed_call = forward && typed["parameters"].as_array().is_some_and(|p| {
        p.len() == 1 || p.iter().all(|a| source_type(&a["type"])["struct_impl_hash"].is_string())
    });
    if is_parent_record || (mutation && transfer_slot(&typed).is_some()) || typed_call || (named && signed) {
        return typed::job(package, implementation, obligation, rule, &typed, &claim, helper_projection).map(Some);
    }
    if !declaration.parents.is_empty()
        || declaration.variants.is_some()
        || declaration.cleanup.is_some()
        || declaration.resource.is_some()
        || (!named && declaration.contract_hash.is_some())
    {
        return Ok(None);
    }
    // Recheck nominal layout and ownership even on a hit. For a mutation
    // project the actual final fields before lookup, retaining their order.
    let layouts = if named && !forward {
        super::structural_result::checked_row(package, function)?.map(|row| row.layouts)
    } else {
        None
    };
    let members = if mutation {
        let body = serde_json::from_value(function["canonical_body"]["body"].clone())?;
        Some(super::record_mutation::result_fields(
            &body, &typed, package,
        )?)
    } else {
        None
    };
    let projected_fields = members.as_ref().map(|fields| {
        fields
            .iter()
            .map(|(name, expr)| {
                (
                    name.clone(),
                    quote::ToTokens::to_token_stream(expr).to_string(),
                )
            })
            .collect::<Vec<_>>()
    });
    let contract = obligation["contract_hash"]
        .as_str()
        .and_then(|hash| package.tables["contracts"].get(hash))
        .ok_or_else(|| validation("missing record contract"))?;
    // A forwarded result needs the current callee, slot mapping and
    // selected layout. Revalidate and render it outside the local cache.
    let mut public_call = None;
    let generate = || render(package, function, &typed, &declaration, record, named,
        members, claim, &mut public_call, &sites);
    let query = if forward || !sites.is_empty() {
        generate()?.map(|q| json!(q))
    } else {
        projected(
        cache,
        package,
        (
            "unsigned",
            implementation,
            function,
            &typed,
            &declaration,
            layouts,
            contract,
            rule,
            projected_fields,
        ),
        generate,
    )?
    };
    let Some(query) = query
    else {
        return Ok(None);
    };
    let mut job = obligation.clone();
    job["implementation_hash"] = json!(implementation);
    job["struct_impl_hash"] = json!(record);
    job["signature"] =
        json!({"roles": [{"name": "result", "shape": {"struct_impl_hash": record}}]});
    job["rule_hash"] = rule["rule_hash"].clone();
    if let Some(call) = public_call {
        job["public_result_call"] = call;
    }
    job["record_result"] = query;
    Ok(Some(job))
}

fn render(
    package: &Package,
    function: &Value,
    typed: &Value,
    declaration: &llmlang_spg::structure::Declaration,
    record: &str,
    named: bool,
    members: Option<Vec<(String, Expr)>>,
    claim: BTreeMap<String, Expr>,
    public_call: &mut Option<Value>,
    sites: &[llmlang_spg::structure_layout::static_helper::Site],
) -> Result<Option<Query>> {
    let mutation = members.is_some();
    let forward = super::record_call::covers(function);
    let expression = if named && !mutation && !forward {
        let ast = super::unified_source::decode_row(package, function)?;
        super::record_values::extended(&ast.body).then_some(ast.body)
    } else { None };
    let members = if expression.is_some() || forward {
        Vec::new()
    } else if let Some(members) = members {
        members
    } else {
        let source = if named { &function["named_text"]["text"] } else { &function["canonical_body"] };
        let Some(mut block) = source.as_str()
            .and_then(|text| syn::parse_str::<Block>(text).ok())
        else {
            return Ok(None);
        };
        if !sites.is_empty() {
            super::structural_result::expand_calls(&mut block, sites)?;
        }
        let literal = if named {
            llmlang_spg::named_function_text::record_constructor_literal(&block)
        } else if let [Stmt::Expr(Expr::Struct(literal), None)] = block.stmts.as_slice() {
            Some(literal)
        } else {
            None
        };
        let Some(literal) = literal else {
            return Ok(None);
        };
        if literal.qself.is_some()
            || literal.rest.is_some()
            || !literal.attrs.is_empty()
            || native_record::exact_path(&literal.path).as_deref() != Some(record)
            || literal.fields.len() != declaration.fields.len()
        {
            return Ok(None);
        }
        let mut members = Vec::new();
        for member in &literal.fields {
            let Member::Named(name) = &member.member else {
                return Ok(None);
            };
            if !member.attrs.is_empty() {
                return Ok(None);
            }
            members.push((name.to_string(), member.expr.clone()));
        }
        members
    };
    if claim.len() != declaration.fields.len() {
        return Err(validation("record_result must specify every field"));
    }
    let mut script = String::new();
    let mut arguments = BTreeMap::new();
    for (index, parameter) in typed["parameters"]
        .as_array()
        .expect("decoded parameters")
        .iter()
        .enumerate()
    {
        if (mutation || forward) && llmlang_spg::structure::receiver_type(&parameter["type"]).is_some() {
            continue;
        }
        let Some(bits) = parameter["type"].as_str().and_then(width) else {
            return Ok(None);
        };
        let name = parameter["name"].as_str().expect("decoded parameter name");
        let symbol = format!("record_input_{index}");
        writeln!(
            script,
            "(declare-const {symbol} Int)\n(assert (and (<= 0 {symbol}) (<= {symbol} {})))",
            maximum(bits)
        )
        .unwrap();
        arguments.insert(name.to_owned(), (symbol, bits));
    }
    let (members, mut projected) = if forward {
        // The callee's postcondition is a complete mathematical mapping.
        // Instantiate its formal names by the actual typed argument slots.
        // No implementation expression or hidden assignment is substituted.
        let checked = super::record_call::checked(package, function)?;
        let callee = &checked.call.callee_impl_hash;
        let signature = package.function_signature(&package.tables["functions"][callee])
            .map_err(validation)?;
        let (slots, reference, parameters) = checked.public_mapping(function)?;
        let mut actuals = BTreeMap::new();
        for (formal, slot) in signature.typed["parameters"].as_array().unwrap().iter().zip(slots) {
            let i = slot.as_u64().ok_or_else(|| validation("invalid result argument"))? as usize;
            if formal["type"]["struct_impl_hash"].is_string() { continue; }
            let arg = typed["parameters"][i]["name"].as_str().ok_or_else(|| validation("missing scalar argument"))?;
            actuals.insert(formal["name"].as_str().unwrap().to_owned(),
                arguments.get(arg).ok_or_else(|| validation("missing scalar substitution"))?.clone());
        }
        let mut values = BTreeMap::new();
        for field in &declaration.fields {
            let MemberType::Scalar(kind) = &field.kind else { return Ok(None) };
            let Some(bits) = width(kind) else { return Ok(None) };
            let term = Formula { arguments: &actuals, bits, safe_arithmetic: None }
                .term(claim.get(&field.name).ok_or_else(|| validation("missing public record field"))?)
                .ok_or_else(|| validation("unsupported public record_result expression"))?;
            values.insert(field.name.clone(), term);
        }
        let result_type = checked.outcome.layouts[record].type_hash().map_err(validation)?;
        let mut call_info = json!({"callee_impl_hash":callee,
            "required_contract_hash":checked.call.required_contract_hash,
            "argument_slots":slots,"reference":reference,
            "type_hash":result_type,"layout_hash":package.tables["structure_types"][&result_type]["layout_hash"]});
        if let Some(slot) = checked.jobs[0]["mutation"].get("result_slot") {
            call_info["result_slot"] = slot.clone();
            call_info["parameters"] = parameters.clone();
        }
        *public_call = Some(call_info);
        (values.keys().map(|name| (name.clone(), None)).collect::<Vec<_>>(), values)
    } else if let Some(body) = expression {
        let symbols = (0..body.parameters.len()).map(|i| format!("record_input_{i}")).collect();
        let model = super::record_values::Model::build(&body, symbols, Some(&declaration))?;
        if !model.arithmetic.is_empty() {
            return Err(validation("record_result does not model guarded constructor arithmetic"));
        }
        script.push_str(&model.script);
        (model.result.keys().map(|name| (name.clone(), None)).collect::<Vec<_>>(), model.result)
    } else {
        (members.into_iter().map(|(name, expr)| (name, Some(expr))).collect(), BTreeMap::new())
    };
    let mut proof = Vec::new();
    let mut results = BTreeMap::new();
    let mut expected = BTreeMap::new();
    for (index, (name, expr)) in members.into_iter().enumerate() {
        let Some(field) = declaration.fields.iter().find(|field| field.name == name) else {
            return Ok(None);
        };
        let MemberType::Scalar(kind) = &field.kind else {
            return Ok(None);
        };
        let Some(bits) = width(kind) else {
            return Ok(None);
        };
        let actual = if let Some(expr) = expr {
            let Some(actual) = (Formula {
                arguments: &arguments,
                bits,
                safe_arithmetic: Some(&mut proof),
            }).term(&expr) else { return Ok(None); };
            actual
        } else {
            let value = projected.remove(&name).ok_or_else(|| validation("missing projected result field"))?;
            proof.push(format!("(and (<= 0 {value}) (<= {value} {}))", maximum(bits)));
            value
        };
        let expected_expr = claim.get(&name).ok_or_else(|| {
            validation(format!(
                "record_result requires an arithmetic expression for {name}"
            ))
        })?;
        let wanted = Formula {
            arguments: &arguments,
            bits,
            safe_arithmetic: None,
        }
        .term(expected_expr)
        .ok_or_else(|| validation(format!("unsupported record_result arithmetic for {name}")))?;
        let actual_name = format!("record_actual_{index}");
        let expected_name = format!("record_expected_{index}");
        writeln!(script, "(define-fun {actual_name} () Int {actual})\n(define-fun {expected_name} () Int {wanted})").unwrap();
        proof.push(format!("(= {actual_name} {expected_name})"));
        results.insert(name.clone(), actual_name);
        expected.insert(name, expected_name);
    }
    let inputs: BTreeMap<_, _> = arguments
        .into_iter()
        .map(|(name, (symbol, _))| (name, symbol))
        .collect();
    Ok(Some(Query {
        script,
        guarantee: format!("(and {})", proof.join(" ")),
        inputs,
        result: results,
        expected,
    }))
}

// A receipt must match the entire obligation and its selected public
// substitution. A provider verdict cannot stand in for a caller verdict.
pub(super) fn verified(job: &Value, row: &Value) -> bool {
    let mut expected = job.clone();
    let Some(fields) = expected.as_object_mut() else { return false };
    if fields.remove("record_result").is_none() { return false; }
    expected["status"] = json!("VERIFIED");
    expected == *row
}

#[test]
fn result_receipts_bind_selection_and_permutation() {
    let call = json!({"callee_impl_hash":"provider","argument_slots":[1,0],
                      "type_hash":"type","layout_hash":"layout","required_contract_hash":"rule"});
    let job = json!({"implementation_hash":"caller","public_result_call":call,"record_result":{}});
    let row = json!({"implementation_hash":"caller","public_result_call":call,"status":"VERIFIED"});
    assert!(verified(&job,&row));
    for key in ["callee_impl_hash","argument_slots","required_contract_hash","type_hash","layout_hash"] {
        let mut stale = row.clone();
        stale["public_result_call"][key] = json!("wrong");
        assert!(!verified(&job, &stale));
    }
    let mut typed = job.clone();
    typed["typed_paths"] = json!({"result":{"left.x":"I32"},"selected_call":{"obligation_hash":"current"}});
    typed["context_hash"] = json!("context");
    let mut receipt = row.clone();
    receipt["typed_paths"] = typed["typed_paths"].clone();
    receipt["context_hash"] = typed["context_hash"].clone();
    assert!(verified(&typed,&receipt));
    for path in ["/typed_paths/result/left.x","/typed_paths/selected_call/obligation_hash","/context_hash"] {
        let mut stale = receipt.clone();
        *stale.pointer_mut(path).unwrap() = json!("stale");
        assert!(!verified(&typed, &stale));
    }
    assert!(fields(&json!("record_result(a = x)(a = y)")).is_err());
    assert!(fields(&json!("record_result(a.b = x)")).unwrap().unwrap().contains_key("a.b"));
    assert!(fields(&json!("record_result(a.b = x, a.b = y)")).is_err());
}

#[test]
fn result_receipts_bind_immutable_value_slot_and_live_return() {
    let flow = json!({"owner":1,"moves":[[1,3],[3,4]],
        "origins":[{"exit":"normal","transfer":4}]});
    let release = json!({"owner":1,"selected":{"callee_impl_hash":"drop","layout_hash":"layout"},
        "owner_exit":"transfer","cleanup_sequence":[]});
    let job = json!({"implementation_hash":"provider","transfer_release":release,"immutable_exits":flow,"record_result":{}});
    let receipt = json!({"implementation_hash":"provider","transfer_release":release,"immutable_exits":flow,"status":"VERIFIED"});
    assert!(verified(&job, &receipt));
    for path in ["/immutable_exits/owner", "/immutable_exits/moves/0/0",
                 "/immutable_exits/origins/0/transfer","/transfer_release/owner",
                 "/transfer_release/selected/callee_impl_hash","/transfer_release/selected/layout_hash",
                 "/transfer_release/cleanup_sequence"] {
        let mut stale = receipt.clone();
        *stale.pointer_mut(path).unwrap() = json!(0);
        assert!(!verified(&job, &stale));
    }
}
