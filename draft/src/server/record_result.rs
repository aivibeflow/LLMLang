//! Model closed unsigned-integer expressions in functional postconditions for C records.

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
    if !rule.attrs.is_empty() || rule.args.is_empty() {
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
        let Expr::Path(path) = field.left.as_ref() else {
            return Err(validation("record_result requires a field name"));
        };
        let name = path
            .path
            .get_ident()
            .filter(|_| path.qself.is_none() && path.attrs.is_empty() && field.attrs.is_empty())
            .ok_or_else(|| validation("record_result requires a field name"))?;
        if fields.insert(name.to_string(), *field.right).is_some() {
            return Err(validation("record_result repeats a field name"));
        }
    }
    Ok(Some(fields))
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
    let [rule] = rules else { return Ok(None) };
    if rule["kind"] != "ensures"
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Ok(None);
    }
    let function = &package.tables["functions"][implementation];
    // Exact equality discharges refinement without reasoning about distinct contracts.
    if function["provided_contract_hash"] != obligation["contract_hash"] {
        return Ok(None);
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
    let mutation = function["canonical_body"]["body"]["kind"]
        == llmlang_spg::named_function_text::record_mutation::KIND;
    let named = mutation || function["named_text"]["record_constructor_type_hash"].is_string();
    let declaration = native_record::declaration(package, record)?;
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
    let layouts = if named {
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
    let Some(query) = projected(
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
        || {
            render(
                function,
                &typed,
                &declaration,
                record,
                named,
                members,
                claim,
            )
        },
    )?
    else {
        return Ok(None);
    };
    let mut job = obligation.clone();
    job["implementation_hash"] = json!(implementation);
    job["struct_impl_hash"] = json!(record);
    job["signature"] =
        json!({"roles": [{"name": "result", "shape": {"struct_impl_hash": record}}]});
    job["rule_hash"] = rule["rule_hash"].clone();
    job["record_result"] = query;
    Ok(Some(job))
}

fn render(
    function: &Value,
    typed: &Value,
    declaration: &llmlang_spg::structure::Declaration,
    record: &str,
    named: bool,
    members: Option<Vec<(String, Expr)>>,
    claim: BTreeMap<String, Expr>,
) -> Result<Option<Query>> {
    let mutation = members.is_some();
    let members = if let Some(members) = members {
        members
    } else {
        let source = if named {
            &function["named_text"]["text"]
        } else {
            &function["canonical_body"]
        };
        let Some(block) = source
            .as_str()
            .and_then(|text| syn::parse_str::<Block>(text).ok())
        else {
            return Ok(None);
        };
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
        if mutation && llmlang_spg::structure::receiver_type(&parameter["type"]).is_some() {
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
        let Some(actual) = (Formula {
            arguments: &arguments,
            bits,
            safe_arithmetic: Some(&mut proof),
        })
        .term(&expr) else {
            return Ok(None);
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
