//! Lower the checked positional AST, including branch-local bindings.
//! Every slot is a logical value. Only its scalar leaves reach the solver.
use super::*;
use record_sum::Node;

mod calls;

struct Projection<'a, 'p> {
    calls: &'a mut Calls<'p>,
    expected: &'a Fields,
    output: &'a Shape,
    types: BTreeMap<String, String>,
}

pub(super) fn lower(
    tree: &Node,
    schema: &Schema,
    params: &[Value],
    mut scope: Scope,
    expected: &Fields,
    body: &mut Vec<Value>,
    calls: &mut Calls,
) -> Result<Fields> {
    let mut slots = schema.signature["parameters"]
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .map(|p| {
            scope
                .remove(p["name"].as_str().ok_or_else(bad)?)
                .ok_or_else(bad)
        })
        .collect::<Result<Vec<_>>>()?;
    let types = params
        .iter()
        .map(|p| {
            Ok((
                p[0].as_str().ok_or_else(bad)?.to_owned(),
                p[1].as_str().ok_or_else(bad)?.to_owned(),
            ))
        })
        .collect::<Result<_>>()?;
    Projection {
        calls,
        expected,
        output: &schema.output,
        types,
    }
    .value(tree, &mut slots, body)
}

fn insert(fields: &mut Fields, member: &str, payload: Fields) -> Result<()> {
    for (suffix, term) in payload {
        let key = if suffix.is_empty() {
            member.to_owned()
        } else {
            join(member, &suffix)
        };
        if fields.insert(key, term).is_some() {
            return Err(bad());
        }
    }
    Ok(())
}

fn tagged(positive: bool) -> Fields {
    Fields::from([("#tag".into(), json!(["bool", positive]))])
}

impl Projection<'_, '_> {
    fn kind(&self, term: &Value) -> Result<String> {
        let tag = term[0].as_str().ok_or_else(bad)?;
        if tag == "var" {
            self.types
                .get(term[1].as_str().ok_or_else(bad)?)
                .cloned()
                .ok_or_else(bad)
        } else if tag == "bool" || scalar_backend::integer_type(tag).is_some() {
            Ok(tag.to_owned())
        } else {
            Err(bad())
        }
    }

    // Join once per leaf instead of duplicating the continuation for every
    // arm. Missing paths are possible only under an inactive constructor.
    // Their canonical padding is the same as Shape::append's.
    fn merge(
        &mut self,
        pred: Value,
        yes: (Fields, Vec<Value>),
        no: (Fields, Vec<Value>),
        body: &mut Vec<Value>,
    ) -> Result<Fields> {
        let ((a, mut left), (b, mut right)) = (yes, no);
        let mut joined = Fields::new();
        for key in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
            let name = format!("join_{}", self.types.len());
            let kind = self.kind(a.get(key).or_else(|| b.get(key)).ok_or_else(bad)?)?;
            let zero = if kind == "bool" {
                json!(false)
            } else {
                json!(0)
            };
            body.push(json!(["let_mut", name, [kind, zero]]));
            self.types.insert(name.clone(), kind);
            for (fields, arm) in [(&a, &mut left), (&b, &mut right)] {
                if let Some(v) = fields.get(key) {
                    arm.push(json!(["assign", name, v]));
                } else {
                    require_inactive(key, fields, arm)?;
                }
            }
            joined.insert(key.clone(), json!(["var", name]));
        }
        if left.is_empty() {
            return Err(bad());
        }
        body.push(json!(["if", pred, left, right]));
        Ok(joined)
    }

    fn value(
        &mut self,
        node: &Node,
        slots: &mut Vec<Fields>,
        body: &mut Vec<Value>,
    ) -> Result<Fields> {
        let slot = |i: usize| slots.get(i).cloned().ok_or_else(bad);
        match node {
            Node::Call {
                reference,
                arguments,
                ..
            } => {
                let args = arguments
                    .iter()
                    .map(|arg| self.value(arg, slots, body))
                    .collect::<Result<Vec<_>>>()?;
                self.call(reference, args, body)
            }
            Node::Input(i) => slot(*i),
            Node::Field { slot: i, name } => access(slot(*i)?, name),
            Node::Member { base, name } => access(self.value(base, slots, body)?, name),
            Node::Bool(b) => Ok(atom(json!(["bool", b]))),
            Node::Integer { kind, value } => Ok(atom(json!([kind, value]))),
            Node::Record { fields, .. } => {
                let mut result = Fields::new();
                for (k, v) in fields {
                    insert(&mut result, k, self.value(v, slots, body)?)?;
                }
                Ok(result)
            }
            Node::None => Ok(tagged(false)),
            Node::Some(n) | Node::Ok(n) | Node::Err(n) => {
                let key = match node {
                    Node::Some(_) => "#some",
                    Node::Ok(_) => "#ok",
                    _ => "#err",
                };
                let mut result = tagged(key != "#err");
                insert(&mut result, key, self.value(n, slots, body)?)?;
                Ok(result)
            }
            Node::Block { steps, tail } => {
                let base = slots.len();
                for step in steps {
                    let value = self.value(step, slots, body)?;
                    slots.push(value);
                }
                let out = self.value(tail, slots, body)?;
                slots.truncate(base);
                Ok(out)
            }
            Node::Try(inner) => {
                let sum = self.value(inner, slots, body)?;
                let tag = sum.get("#tag").ok_or_else(bad)?.clone();
                // Return immediately under the failure guard. Only the
                // success payload reaches subsequent steps in this arm.
                let mut failure = tagged(false);
                let key = match self.output.sums.get("").ok_or_else(bad)? {
                    Family::Option => "#some",
                    Family::Result => {
                        insert(&mut failure, "#err", access(sum.clone(), "#err")?)?;
                        "#ok"
                    }
                };
                let mut early = Vec::new();
                compare(failure, self.expected, &mut early)?;
                body.push(json!([
                    "if",
                    binary("==", tag, json!(["bool", false])),
                    early,
                    []
                ]));
                access(sum, key)
            }
            Node::Match {
                option,
                selector,
                positive,
                negative,
            } => {
                let sum = self.value(selector, slots, body)?;
                let tag = sum.get("#tag").ok_or_else(bad)?.clone();
                let mut arm = |node: &Node, path: Option<&str>| -> Result<_> {
                    let mut code = Vec::new();
                    if let Some(path) = path {
                        slots.push(access(sum.clone(), path)?);
                    }
                    let result = self.value(node, slots, &mut code)?;
                    if path.is_some() {
                        slots.pop();
                    }
                    Ok((result, code))
                };
                let yes = arm(positive, Some(if *option { "#some" } else { "#ok" }))?;
                let no = arm(negative, (!*option).then_some("#err"))?;
                self.merge(tag, yes, no, body)
            }
        }
    }
}
