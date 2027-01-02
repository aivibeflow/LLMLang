//! Check right-aligned suffix copies from small byte records.

use super::sequence_proof::{binding_with_size, path_is, unsupported};
use super::{native, native_record, validation, Package, Result};
use llmlang_spg::structure::MemberType;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use syn::{BinOp, Block, Expr, Lit, Member, Pat, Stmt};

const MAX_FIELDS: usize = 20;

struct Proof<'a> {
    definitions: String,
    failures: Vec<String>,
    locals: BTreeMap<String, String>,
    writable: BTreeSet<String>,
    array: &'a str,
    dst: &'a str,
    width: usize,
    size_spelling: &'a str,
    output: String,
    counter: usize,
}

impl Proof<'_> {
    fn define(&mut self, sort: &str, term: &str) -> String {
        let symbol = format!("suffix_{}", self.counter);
        self.counter += 1;
        writeln!(self.definitions, "(define-fun {symbol} () {sort} {term})").unwrap();
        symbol
    }

    fn require(&mut self, live: &str, property: &str) {
        self.failures.push(format!("(and {live} (not {property}))"));
    }

    fn arithmetic(&mut self, operator: &str, left: &str, right: &str, live: &str) -> String {
        let result = self.define("Int", &format!("({operator} {left} {right})"));
        self.require(live, &format!("(<= 0 {result} max_usize)"));
        result
    }

    fn index(&mut self, expr: &Expr, live: &str) -> Result<String> {
        match expr {
            Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => {
                let name = path.path.get_ident().ok_or_else(unsupported)?.to_string();
                self.locals.get(&name).cloned().ok_or_else(unsupported)
            }
            Expr::Paren(expr) if expr.attrs.is_empty() => self.index(&expr.expr, live),
            Expr::Lit(expr) if expr.attrs.is_empty() => {
                let Lit::Int(value) = &expr.lit else {
                    return Err(unsupported());
                };
                if !matches!(value.suffix(), "" | "usize") {
                    return Err(unsupported());
                }
                Ok(value
                    .base10_parse::<u64>()
                    .map_err(|_| unsupported())?
                    .to_string())
            }
            Expr::Binary(expr) if expr.attrs.is_empty() => {
                let operation = match expr.op {
                    BinOp::Add(_) => "+",
                    BinOp::Sub(_) => "-",
                    _ => return Err(unsupported()),
                };
                let left = self.index(&expr.left, live)?;
                let right = self.index(&expr.right, live)?;
                Ok(self.arithmetic(operation, &left, &right, live))
            }
            _ => Err(unsupported()),
        }
    }

    fn byte(&mut self, expr: &Expr, live: &str) -> Result<String> {
        match expr {
            Expr::Index(expr) if expr.attrs.is_empty() && path_is(&expr.expr, self.array) => {
                let index = self.index(&expr.index, live)?;
                self.require(
                    live,
                    &format!("(and (<= 0 {index}) (< {index} {}))", self.width),
                );
                Ok(format!("(select actual_digits {index})"))
            }
            Expr::Paren(expr) if expr.attrs.is_empty() => self.byte(&expr.expr, live),
            Expr::Lit(expr) if expr.attrs.is_empty() => {
                let Lit::Int(value) = &expr.lit else {
                    return Err(unsupported());
                };
                if !matches!(value.suffix(), "" | "u8") {
                    return Err(unsupported());
                }
                Ok(value
                    .base10_parse::<u8>()
                    .map_err(|_| unsupported())?
                    .to_string())
            }
            _ => Err(unsupported()),
        }
    }

    fn guard(&mut self, expr: &Expr, live: &str) -> Result<String> {
        if let Expr::Paren(expr) = expr {
            if expr.attrs.is_empty() {
                return self.guard(&expr.expr, live);
            }
        }
        let Expr::Binary(expr) = expr else {
            return Err(unsupported());
        };
        if !expr.attrs.is_empty() {
            return Err(unsupported());
        }
        if matches!(expr.op, BinOp::And(_)) {
            let left = self.guard(&expr.left, live)?;
            let right = self.guard(&expr.right, &format!("(and {live} {left})"))?;
            return Ok(format!("(and {left} {right})"));
        }
        let byte_operands = is_byte_expression(&expr.left) || is_byte_expression(&expr.right);
        let op = match expr.op {
            BinOp::Eq(_) => "=",
            BinOp::Ne(_) => "distinct",
            BinOp::Lt(_) => "<",
            BinOp::Le(_) => "<=",
            BinOp::Gt(_) => ">",
            BinOp::Ge(_) => ">=",
            _ => return Err(unsupported()),
        };
        let (left, right) = if byte_operands {
            (self.byte(&expr.left, live)?, self.byte(&expr.right, live)?)
        } else {
            (
                self.index(&expr.left, live)?,
                self.index(&expr.right, live)?,
            )
        };
        Ok(format!("({op} {left} {right})"))
    }

    fn initialize(&mut self, stmt: &Stmt, mutable: bool, live: &str) -> Result<()> {
        if !matches!(stmt, Stmt::Local(local) if matches!(local.pat, Pat::Type(_))) {
            return Err(unsupported());
        }
        let (ident, value) = binding_with_size(stmt, mutable, self.size_spelling)?;
        let name = ident.to_string();
        if self.locals.contains_key(&name) || self.array == name || self.dst == name {
            return Err(unsupported());
        }
        let value = self.index(value, live)?;
        if mutable {
            self.writable.insert(name.clone());
        }
        self.locals.insert(name, value);
        Ok(())
    }

    fn advance_local(&mut self, expr: &syn::ExprBinary, live: &str) -> Result<()> {
        let Expr::Path(left) = expr.left.as_ref() else {
            return Err(unsupported());
        };
        let name = left.path.get_ident().ok_or_else(unsupported)?.to_string();
        if !self.writable.contains(&name) {
            return Err(unsupported());
        }
        let old = self.index(&expr.left, live)?;
        let right = self.index(&expr.right, live)?;
        let operator = match expr.op {
            BinOp::AddAssign(_) => "+",
            BinOp::SubAssign(_) => "-",
            _ => return Err(unsupported()),
        };
        let value = self.arithmetic(operator, &old, &right, live);
        let value = self.define("Int", &format!("(ite {live} {value} {old})"));
        self.locals.insert(name, value);
        Ok(())
    }

    fn store(&mut self, expr: &syn::ExprAssign, live: &str) -> Result<()> {
        let Expr::Index(dst) = expr.left.as_ref() else {
            return Err(unsupported());
        };
        if !dst.attrs.is_empty() || !path_is(&dst.expr, self.dst) {
            return Err(unsupported());
        }
        let index = self.index(&dst.index, live)?;
        let byte = self.byte(&expr.right, live)?;
        self.require(live, &format!("(and (<= 0 {index}) (< {index} capacity))"));
        self.output = self.define(
            "Int",
            &format!(
                "(ite (and {live} (= {index} probe)) {byte} {})",
                self.output,
            ),
        );
        Ok(())
    }

    fn unroll(&mut self, stmt: &Stmt, entered: &str, writes: bool) -> Result<()> {
        let Stmt::Expr(Expr::While(expr), None) = stmt else {
            return Err(unsupported());
        };
        if !expr.attrs.is_empty() || expr.label.is_some() || expr.body.stmts.len() > 3 {
            return Err(unsupported());
        }
        let mut live = entered.to_owned();
        for _ in 0..self.width {
            let guard = self.guard(&expr.cond, &live)?;
            live = self.define("Bool", &format!("(and {live} {guard})"));
            for stmt in &expr.body.stmts {
                match stmt {
                    Stmt::Expr(Expr::Assign(expr), Some(_)) if writes && expr.attrs.is_empty() => {
                        self.store(expr, &live)?;
                    }
                    Stmt::Expr(Expr::Binary(expr), Some(_)) if expr.attrs.is_empty() => {
                        self.advance_local(expr, &live)?;
                    }
                    _ => return Err(unsupported()),
                }
            }
        }
        let guard = self.guard(&expr.cond, &live)?;
        self.require(&live, &format!("(not {guard})"));
        Ok(())
    }
}

fn is_byte_expression(expr: &Expr) -> bool {
    match expr {
        Expr::Index(_) => true,
        Expr::Lit(expr) => matches!(&expr.lit, Lit::Int(value) if value.suffix() == "u8"),
        Expr::Paren(expr) => is_byte_expression(&expr.expr),
        _ => false,
    }
}

fn call_one(expr: &Expr, function: &str, argument: &str) -> bool {
    matches!(expr, Expr::Call(call) if call.attrs.is_empty() && call.args.len() == 1
        && path_is(&call.args[0], argument)
        && matches!(call.func.as_ref(), Expr::Path(path)
            if path.attrs.is_empty() && path.qself.is_none() && path.path.leading_colon.is_none()
                && path.path.segments.iter().all(|segment| segment.arguments.is_empty())
                && native::call_spelling(&path.path) == function))
}

fn conditions(source: &str, dst: &str, record: &str, fields: &[String], pad: u8, size_spelling: &str) -> Result<String> {
    if source.len() > 4096 || fields.is_empty() || fields.len() > MAX_FIELDS {
        return Err(unsupported());
    }
    let body: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let [capacity, Stmt::Expr(Expr::If(short), None), array, trim_start, trim, start, copy_start, copy, Stmt::Expr(result, None)] =
        body.stmts.as_slice()
    else {
        return Err(unsupported());
    };
    let (cap, size) = binding_with_size(capacity, false, size_spelling)?;
    if !matches!(array, Stmt::Local(local) if matches!(local.pat, Pat::Ident(_))) {
        return Err(unsupported());
    }
    let (array_name, items) = binding_with_size(array, false, size_spelling)?;
    let name = array_name.to_string();
    let cap = cap.to_string();
    if BTreeSet::from([dst, record, name.as_str(), cap.as_str()]).len() != 4
        || !call_one(size, native::SLICE_LEN, dst)
        || !short.attrs.is_empty()
        || short.else_branch.is_some()
    {
        return Err(unsupported());
    }
    let Expr::Array(items) = items else {
        return Err(unsupported());
    };
    if !items.attrs.is_empty() || items.elems.len() != fields.len() {
        return Err(unsupported());
    }
    let width = fields.len();
    let mut proof = Proof {
        definitions: format!(
            "(define-fun max_usize () Int 18446744073709551615)\n\
            (declare-const capacity Int)\n(declare-const probe Int)\n(declare-const old_byte Int)\n\
            (assert (<= 0 capacity max_usize))\n"
        ),
        failures: Vec::new(),
        locals: BTreeMap::from([(cap, "capacity".into())]),
        writable: BTreeSet::new(),
        array: &name,
        dst,
        width, size_spelling,
        output: "old_byte".into(),
        counter: 0,
    };
    let mut correct = "((as const (Array Int Int)) 0)".to_owned();
    let mut actual = correct.clone();
    for (index, item) in items.elems.iter().enumerate() {
        let Expr::Field(item) = item else {
            return Err(unsupported());
        };
        let Member::Named(field) = &item.member else {
            return Err(unsupported());
        };
        if !item.attrs.is_empty() || !path_is(&item.base, record) {
            return Err(unsupported());
        }
        let slot = fields
            .iter()
            .position(|name| field == name)
            .ok_or_else(unsupported)?;
        writeln!(
            proof.definitions,
            "(declare-const field_{index} Int)\n(assert (<= 0 field_{index} 255))"
        )
        .unwrap();
        actual = format!("(store {actual} {index} field_{slot})");
        correct = format!("(store {correct} {index} field_{index})");
    }
    writeln!(
        proof.definitions,
        "(define-fun actual_digits () (Array Int Int) {actual})\n\
        (define-fun expected_digits () (Array Int Int) {correct})"
    )
    .unwrap();
    let expected_first = (0..width - 1)
        .rev()
        .fold((width - 1).to_string(), |rest, index| {
            format!("(ite (distinct field_{index} {pad}) {index} {rest})")
        });
    writeln!(
        proof.definitions,
        "(declare-const trimmed Int)\n(assert (and (<= 0 trimmed) (< trimmed {width})))\n\
        (define-fun expected_start () Int (- capacity (- {width} trimmed)))"
    )
    .unwrap();

    let Stmt::Expr(Expr::Return(returned), Some(_)) =
        short.then_branch.stmts.first().ok_or_else(unsupported)?
    else {
        return Err(unsupported());
    };
    if short.then_branch.stmts.len() != 1 || !returned.attrs.is_empty() {
        return Err(unsupported());
    }
    let short = proof.guard(&short.cond, "true")?;
    let short = proof.define("Bool", &short);
    proof.require("true", &format!("(= {short} (< capacity {width}))"));
    let failed = proof.index(returned.expr.as_deref().ok_or_else(unsupported)?, &short)?;
    proof.require(&short, &format!("(= {failed} capacity)"));
    let enough = format!("(not {short})");
    proof.initialize(trim_start, true, &enough)?;
    proof.unroll(trim, &enough, false)?;
    let trim_name = binding_with_size(trim_start, true, size_spelling)?.0.to_string();
    proof.require(
        &enough,
        &format!("(= {} {expected_first})", proof.locals[&trim_name]),
    );
    // The copy proof is universal in the starting index. Its only effectful
    // predecessor has established the exact index and made no writes.
    proof.locals.insert(trim_name, "trimmed".into());
    proof.initialize(start, false, &enough)?;
    proof.initialize(copy_start, true, &enough)?;
    proof.unroll(copy, &enough, true)?;
    let returned = proof.index(result, &enough)?;
    proof.require(&enough, &format!("(= {returned} expected_start)"));
    proof.require(&format!("(and {enough} (<= 0 probe) (< probe capacity))"), &format!(
        "(= {} (ite (<= expected_start probe) (select expected_digits (+ (- probe capacity) {width})) old_byte))",
        proof.output,
    ));
    Ok(format!(
        "{}(assert (or {}))",
        proof.definitions,
        proof.failures.join("\n")
    ))
}

pub(super) fn padding(signature: &Value, rule: &Value) -> Option<u8> {
    let [dst, record] = signature["parameters"].as_array()?.as_slice() else { return None };
    if rule["kind"] != "ensures" || !rule["check_boundary"].is_null() {
        return None;
    }
    let dst = dst["name"].as_str()?;
    let record = record["name"].as_str()?;
    rule["predicate"].as_str()?
        .strip_prefix(&format!("writes_trimmed_record_suffix({dst}, {record}, "))?
        .strip_suffix(')')?.parse().ok()
}

/// The suffix is specified over byte fields in declaration order.
pub(super) fn byte_fields(package: &Package, record_hash: &str) -> Result<Option<Vec<String>>> {
    let shape = native_record::declaration(package, record_hash)?;
    if !shape.parents.is_empty()
        || shape.variants.is_some()
        || shape.cleanup.is_some()
        || shape.resource.is_some()
        || shape.contract_hash.is_some()
    {
        return Ok(None);
    }
    let fields = shape
        .fields
        .into_iter()
        .map(|field| match field.kind {
            MemberType::Scalar(kind) if kind == "U8" => Some(field.name),
            _ => None,
        })
        .collect::<Option<Vec<_>>>();
    Ok(fields)
}

pub(super) fn query(
    package: &Package,
    signature: &Value,
    rule: &Value,
    source: &str,
) -> Result<Option<String>> {
    let Some([dst, record]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Ok(None);
    };
    let (Some(dst_name), Some(record_name), Some(record_hash)) = (
        dst["name"].as_str(),
        record["name"].as_str(),
        record["type"]["struct_impl_hash"].as_str(),
    ) else {
        return Ok(None);
    };
    let size_spelling = if package.is_unified_profile() { "USize" } else { "Usize" };
    if dst["type"] != "&mut [U8]"
        || signature["result"] != size_spelling
        || signature.get("type_parameters").is_some()
    {
        return Ok(None);
    }
    let Some(pad) = padding(signature, rule) else { return Ok(None) };
    let fields = byte_fields(package, record_hash)?;
    let Some(fields) = fields else {
        return Ok(None);
    };
    match conditions(source, dst_name, record_name, &fields, pad, size_spelling) {
        Ok(query) => Ok(Some(query)),
        Err(error) if error.code == "UnsupportedProfile" => Ok(None),
        Err(error) => Err(validation(error)),
    }
}
