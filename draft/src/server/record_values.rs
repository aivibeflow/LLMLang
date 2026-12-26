//! Pure unsigned construction and projection from a validated canonical body.
//! No input records, writes, calls, arithmetic, or implicit ownership changes.
//! A scalar is a bounded input, checked literal, or join of equal widths.
use super::{validation, Result};
use llmlang_spg::{
    canonical_ast::{
        BodyType, Comparison, Expression as E, ScalarBody, ScalarType, Statement as S,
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
        for (i, arg) in arguments.into_iter().enumerate() {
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
    fn check(&self, name: &str, ty: &BodyType) -> Result<()> {
        if !matches!(
            ty,
            BodyType::Scalar(ScalarType::U8 | ScalarType::U16 | ScalarType::U32 | ScalarType::U64)
        ) || (!self.types.is_empty() && self.types.get(name) != Some(ty))
        {
            return Err(validation(
                "record expression requires exact unsigned field types",
            ));
        }
        Ok(())
    }
    fn read(&mut self, e: &E, path: &str) -> Result<Value> {
        let bad = || validation("unsupported record expression");
        Ok(match e {
            E::Integer { value, .. } => {
                Value::Scalar(value.parse::<u64>().map_err(validation)?.to_string())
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
                if !self.types.is_empty() && self.types.len() != fields.len() {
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
                    condition:
                        E::Compare {
                            operator,
                            left,
                            right,
                        },
                    then_branch,
                    else_branch,
                } => {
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
                    let test = self.symbol("Bool", format!("({op} {left} {right})"));
                    let yes = self.symbol("Bool", format!("(and {path} {test})"));
                    let no = self.symbol("Bool", format!("(and {path} (not {test}))"));
                    let (id, a) = self.arm(then_branch, &yes)?;
                    let (other, b) = self.arm(else_branch, &no)?;
                    if id != other {
                        return Err(validation("unequal join ids"));
                    }
                    let mut choose =
                        |a: String, b: String| self.symbol("Int", format!("(ite {test} {a} {b})"));
                    let joined = match (a, b) {
                        (Value::Scalar(a), Value::Scalar(b)) => Value::Scalar(choose(a, b)),
                        (Value::Record(a), Value::Record(mut b)) if a.len() == b.len() => {
                            let mut fields = Fields::new();
                            for (k, v) in a {
                                let alt =
                                    b.remove(&k).ok_or_else(|| validation("unmatched field"))?;
                                fields.insert(k, choose(v, alt));
                            }
                            Value::Record(fields)
                        }
                        _ => return Err(validation("mismatched record choice")),
                    };
                    (id, joined)
                }
                _ => return Err(validation("unsupported constructor statement")),
            };
            self.bindings.insert(id, v);
        }
        Ok(())
    }
}
