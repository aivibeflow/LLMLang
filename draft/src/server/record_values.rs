//! Pure fixed scalar construction and projection from a validated canonical body.
//! No input records, writes, calls, or implicit ownership changes.
//! Each arithmetic evaluation carries a guarded range goal for its own width.
use super::{validation, Result};
use llmlang_spg::{
    canonical_ast::{
        BodyType, CheckedArithmetic, Comparison, Expression as E, ScalarBody, ScalarType,
        Statement as S,
    },
    structure::{CopyPolicy, Declaration, MemberType},
};
use std::{collections::BTreeMap, fmt::Write};

type Fields = BTreeMap<String, String>;
#[derive(Clone)]
enum Value {
    Scalar(String),
    Record(Fields),
}
impl Value {
    fn scalar(self) -> Result<String> {
        match self {
            Self::Scalar(s) => Ok(s),
            _ => Err(validation("expected scalar projection")),
        }
    }
    fn record(self) -> Result<Fields> {
        match self {
            Self::Record(r) => Ok(r),
            _ => Err(validation("expected record projection")),
        }
    }
}

pub(super) fn extended(body: &ScalarBody) -> bool {
    // Old bodies end with a literal, or one literal moved directly out.
    let mut declared = false;
    for s in &body.statements {
        let e = match s {
            S::Let { initializer, .. } => initializer,
            S::Return {
                value: E::Binding { .. },
            } if declared => continue,
            S::Return { value } => value,
            _ => return true,
        };
        if declared {
            return true;
        }
        match e {
            E::RecordLiteral { fields, .. } => {
                if fields
                    .iter()
                    .any(|f| matches!(f.value, E::FieldAccess { .. }))
                {
                    return true;
                }
                declared = true;
            }
            E::FieldAccess { .. } => return true,
            _ => {}
        }
    }
    false
}

#[derive(Default)]
pub(super) struct Model {
    pub script: String,
    pub arithmetic: Vec<String>,
    closed_literal: bool,
    u64_slots: std::collections::BTreeSet<u32>,
    pub sites: Vec<(String, Fields)>,
    pub result: Fields,
    bindings: BTreeMap<u32, Value>,
    serial: usize,
    types: BTreeMap<String, BodyType>,
}

impl Model {
    pub fn build(
        body: &ScalarBody,
        arguments: Vec<String>,
        declaration: Option<&Declaration>,
    ) -> Result<Self> {
        let mut model = Self::default();
        if let Some(d) = declaration {
            if d.copy_policy != CopyPolicy::Copyable {
                return Err(validation("record expressions require a copyable layout"));
            }
            for field in &d.fields {
                let MemberType::Scalar(name) = &field.kind else {
                    return Err(validation("expected scalar member"));
                };
                model.types.insert(
                    field.name.clone(),
                    llmlang_spg::canonical_ast::parse_body_type_annotation(name)
                        .map_err(validation)?,
                );
            }
            if model.types.is_empty() {
                return Err(validation("expected nonempty record"));
            }
        }
        if arguments.len() != body.parameters.len() {
            return Err(validation("missing constructor parameters"));
        }
        model.closed_literal = arguments.is_empty()
            && matches!(body.statements.as_slice(), [S::Return { value: E::RecordLiteral { .. } }]);
        for (i, arg) in arguments.into_iter().enumerate() {
            if body.parameters[i] == BodyType::Scalar(ScalarType::U64) {
                model.u64_slots.insert(i as u32);
            }
            model.bindings.insert(i as u32, Value::Scalar(arg));
        }
        let (last, prefix) = body
            .statements
            .split_last()
            .ok_or_else(|| validation("missing result"))?;
        model.block(prefix, "true")?;
        let S::Return { value } = last else {
            return Err(validation("expected returned value"));
        };
        model.result = model.read(value, "true")?.record()?;
        if model.sites.is_empty() {
            return Err(validation("missing explicit record construction"));
        }
        Ok(model)
    }

    fn symbol(&mut self, sort: &str, term: String) -> String {
        let name = format!("constructed_{}", self.serial);
        self.serial += 1;
        writeln!(self.script, "(define-fun {name} () {sort} {term})").unwrap();
        name
    }
    pub fn boolean_fields(&self) -> std::collections::BTreeSet<String> {
        self.types
            .iter()
            .filter(|(_, ty)| **ty == BodyType::Scalar(ScalarType::Bool))
            .map(|(name, _)| name.clone())
            .collect()
    }

    fn check(&self, name: &str, ty: &BodyType) -> Result<()> {
        if !matches!(
            ty,
            BodyType::Scalar(
                ScalarType::U8
                    | ScalarType::U16
                    | ScalarType::U32
                    | ScalarType::U64
                    | ScalarType::I8
                    | ScalarType::I16
                    | ScalarType::I32
                    | ScalarType::I64
                    | ScalarType::Bool
            )
        ) || (!self.types.is_empty() && self.types.get(name) != Some(ty))
        {
            return Err(validation(
                "record expression requires exact fixed scalar field types",
            ));
        }
        Ok(())
    }
    fn unsigned_result(&mut self, e: &E, path: &str, value: String) -> Result<Value> {
        // A closed expression has an independently checked value and type
        // at each node. Open arithmetic is restricted to U64 below.
        let maximum = if self.closed_literal {
            let (ty, _) = llmlang_spg::structure_layout::closed_unsigned(e)
                .ok_or_else(|| validation("invalid closed unsigned expression"))?;
            ty.integer_bounds().ok_or_else(|| validation("expected integer width"))?.1
        } else {
            i128::from(u64::MAX)
        };
        self.arithmetic.push(format!(
            "(=> {path} (and (<= 0 {value}) (<= {value} {maximum})))"
        ));
        Ok(Value::Scalar(value))
    }

    fn read(&mut self, e: &E, path: &str) -> Result<Value> {
        let bad = || validation("unsupported record expression");
        Ok(match e {
            E::Bool { value } => Value::Scalar(value.to_string()),
            E::I64 { value } => {
                Value::Scalar(super::state_solver::constant(&serde_json::json!(value))?)
            }
            E::Integer { value, .. } => Value::Scalar(super::state_solver::constant(
                &serde_json::from_str(value)?,
            )?),
            E::IntegerConversion { operand, .. } if self.closed_literal => {
                let value = self.read(operand, path)?.scalar()?;
                self.unsigned_result(e, path, value)?
            }
            E::CheckedArithmetic {
                operator,
                left,
                right,
            } => {
                if let Some((ty, _)) = llmlang_spg::structure_layout::closed_signed(e) {
                    let op = match operator {
                        CheckedArithmetic::Add => "+",
                        CheckedArithmetic::Subtract => "-",
                        CheckedArithmetic::Multiply => "*",
                        _ => return Err(bad()),
                    };
                    let lhs = self.read(left, path)?.scalar()?;
                    let rhs = self.read(right, path)?.scalar()?;
                    let value = self.symbol("Int", format!("({op} {lhs} {rhs})"));
                    let (lo,hi) = super::state_solver::integer_bounds(match ty {
                        ScalarType::I8 => "I8", ScalarType::I16 => "I16",
                        ScalarType::I32 => "I32", ScalarType::I64 => "I64",
                        _ => return Err(bad()),
                    })?;
                    self.arithmetic.push(format!("(=> {path} (<= {lo} {value} {hi}))"));
                    return Ok(Value::Scalar(value));
                }
                let op = match operator {
                    CheckedArithmetic::Add => "+",
                    CheckedArithmetic::Subtract => "-",
                    CheckedArithmetic::Multiply if self.closed_literal => "*",
                    CheckedArithmetic::Divide if self.closed_literal => "div",
                    _ => return Err(bad()),
                };
                // Restrict both operands, including inner operations, before
                // applying the U64 range. A narrow or signed operation needs
                // its own range and cannot borrow these obligations.
                if !self.closed_literal {
                    for operand in [left.as_ref(), right.as_ref()] {
                        match operand {
                            E::Integer { ty: ScalarType::U64, .. }
                            | E::CheckedArithmetic { .. } => (),
                            E::Binding { id } if self.u64_slots.contains(id) => (),
                            _ => return Err(bad()),
                        }
                    }
                }
                let lhs = self.read(left, path)?.scalar()?;
                let rhs = self.read(right, path)?.scalar()?;
                if matches!(operator, CheckedArithmetic::Divide) {
                    self.arithmetic.push(format!("(=> {path} (> {rhs} 0))"));
                }
                let value = self.symbol("Int", format!("({op} {lhs} {rhs})"));
                self.unsigned_result(e, path, value)?
            }
            E::Binding { id } => self.bindings.get(id).ok_or_else(bad)?.clone(),
            E::FieldAccess { base, field, ty } => {
                self.check(field, ty)?;
                Value::Scalar(
                    self.read(base, path)?
                        .record()?
                        .remove(field)
                        .ok_or_else(bad)?,
                )
            }
            E::RecordLiteral { fields, .. } => {
                // State replay has an already admitted, layout-checked body.
                // Recover the SMT sorts from the first full literal.
                if self.types.is_empty() {
                    self.types = fields
                        .iter()
                        .map(|f| (f.name.clone(), f.ty.clone()))
                        .collect();
                }
                if self.types.len() != fields.len() {
                    return Err(validation("incomplete record initializer"));
                }
                let mut values = Fields::new();
                for f in fields {
                    self.check(&f.name, &f.ty)?;
                    let value = self.read(&f.value, path)?.scalar()?;
                    values.insert(f.name.clone(), value);
                }
                self.sites.push((path.into(), values.clone()));
                Value::Record(values)
            }
            _ => return Err(bad()),
        })
    }
    fn arm(&mut self, body: &[S], path: &str) -> Result<(u32, Value)> {
        let Some((
            S::TempLet {
                id, initializer, ..
            },
            prefix,
        )) = body.split_last()
        else {
            return Err(validation("missing record join"));
        };
        self.block(prefix, path)?;
        Ok((*id, self.read(initializer, path)?))
    }
    fn block(&mut self, body: &[S], path: &str) -> Result<()> {
        for s in body {
            let (id, v) = match s {
                S::Let {
                    id, initializer, ..
                } => (*id, self.read(initializer, path)?),
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let guard = if let E::Compare {
                        operator,
                        left,
                        right,
                    } = condition
                    {
                        let op = match operator {
                            Comparison::Equal => "=",
                            Comparison::NotEqual => "distinct",
                            Comparison::Less => "<",
                            Comparison::LessOrEqual => "<=",
                            Comparison::Greater => ">",
                            Comparison::GreaterOrEqual => ">=",
                        };
                        let left = self.read(left, path)?.scalar()?;
                        let right = self.read(right, path)?.scalar()?;
                        format!("({op} {left} {right})")
                    } else {
                        self.read(condition, path)?.scalar()?
                    };
                    let test = self.symbol("Bool", guard);
                    let yes = self.symbol("Bool", format!("(and {path} {test})"));
                    let no = self.symbol("Bool", format!("(and {path} (not {test}))"));
                    let (id, a) = self.arm(then_branch, &yes)?;
                    let (other, b) = self.arm(else_branch, &no)?;
                    if id != other {
                        return Err(validation("unequal join ids"));
                    }
                    let Some(S::TempLet { ty, .. }) = then_branch.last() else {
                        return Err(validation("missing join type"));
                    };
                    let bools = self.boolean_fields();
                    let mut choose = |boolean: bool, a: String, b: String| {
                        self.symbol(
                            if boolean { "Bool" } else { "Int" },
                            format!("(ite {test} {a} {b})"),
                        )
                    };
                    let joined = match (a, b) {
                        (Value::Scalar(a), Value::Scalar(b)) => {
                            Value::Scalar(choose(*ty == BodyType::Scalar(ScalarType::Bool), a, b))
                        }
                        (Value::Record(a), Value::Record(mut b)) if a.len() == b.len() => {
                            let mut fields = Fields::new();
                            for (k, v) in a {
                                let alt =
                                    b.remove(&k).ok_or_else(|| validation("unmatched field"))?;
                                let flag = bools.contains(&k);
                                fields.insert(k, choose(flag, v, alt));
                            }
                            Value::Record(fields)
                        }
                        _ => return Err(validation("mismatched record choice")),
                    };
                    (id, joined)
                }
                _ => return Err(validation("unsupported constructor statement")),
            };
            if matches!(
                s,
                S::Let {
                    ty: BodyType::Scalar(ScalarType::U64),
                    ..
                }
            ) || matches!(s, S::If { then_branch, .. } if matches!(then_branch.last(),
                    Some(S::TempLet { ty: BodyType::Scalar(ScalarType::U64), .. })))
            {
                self.u64_slots.insert(id);
            }
            self.bindings.insert(id, v);
        }
        Ok(())
    }
}
