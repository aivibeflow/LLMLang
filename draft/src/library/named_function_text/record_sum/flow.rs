//! Check the positional tree on every path, including arms not selected by
//! a concrete example. The wire has no field catalog. Only field-dependent
//! types may be deferred to the package pass.
use super::*;

#[derive(Clone, Copy)]
enum Context<'a> {
    Infer,
    Exact(&'a Ty),
    DeferredField,
}
impl<'a> Context<'a> {
    fn field(ty: Option<&'a Ty>) -> Self {
        ty.map_or(Self::DeferredField, Self::Exact)
    }
}

#[derive(Clone)]
struct Scope {
    slots: Vec<Option<Ty>>,
    moved: BTreeSet<usize>,
}
impl Scope {
    fn get(&self, i: usize) -> Result<Option<Ty>> {
        if self.moved.contains(&i) {
            return Err(invalid("mixed sum input was already moved"));
        }
        self.slots.get(i).cloned().ok_or_else(bad)
    }
    fn pop_to(&mut self, size: usize) {
        self.slots.truncate(size);
        self.moved.retain(|i| *i < size);
    }
}

struct Checker<'a> {
    result: &'a Ty,
    catalog: Option<&'a Catalog>,
    control: bool,
}

pub(super) fn check(
    value: &Node,
    args: &[Ty],
    result: &Ty,
    catalog: Option<&Catalog>,
) -> Result<()> {
    let mut scope = Scope {
        slots: args.iter().cloned().map(Some).collect(),
        moved: BTreeSet::new(),
    };
    let checker = Checker {
        result,
        catalog,
        control: value.has_control(),
    };
    checker.node(
        value,
        Context::Exact(result),
        &mut scope,
        MAX_SUM_NESTING * 2 + 2,
    )?;
    Ok(())
}

impl Checker<'_> {
    fn fields(&self, id: &str) -> Result<Option<&BTreeMap<String, Ty>>> {
        self.catalog.map(|c| c.get(id).ok_or_else(bad)).transpose()
    }

    fn member(&self, base: Option<Ty>, name: &str) -> Result<Option<Ty>> {
        if !crate::structure::identifier(name) {
            return Err(bad());
        }
        match base {
            Some(Ty::Record(id)) => self
                .fields(&id)?
                .map(|d| d.get(name).cloned().ok_or_else(bad))
                .transpose(),
            _ => Err(bad()),
        }
    }

    fn node(&self, n: &Node, ctx: Context, scope: &mut Scope, budget: usize) -> Result<Option<Ty>> {
        use Context::*;
        let next = budget.checked_sub(1).ok_or_else(bad)?;
        let actual = match n {
            Node::Input(i) => {
                let ty = scope.get(*i)?;
                // Ordinary copyable record construction retains the original
                // rules. In control bodies, sums and whole records transfer.
                if self.control
                    && matches!(ty, Some(Ty::Option(_) | Ty::Result(_, _) | Ty::Record(_)))
                {
                    scope.moved.insert(*i);
                }
                ty
            }
            Node::Field { slot, name } => self.member(scope.get(*slot)?, name)?,
            Node::Member { base, name } => {
                if matches!(base.as_ref(), Node::Input(_)) {
                    return Err(bad());
                }
                let base = self.node(base, Infer, scope, next)?;
                self.member(base, name)?
            }
            Node::Record {
                struct_impl_hash: id,
                fields: values,
            } => {
                // A record declaration is selected by the enclosing result.
                // This also ensures every pin occurs in the signature.
                if !matches!(ctx,Exact(Ty::Record(want)) if want==id) {
                    return Err(bad());
                }
                let d = self.fields(id)?;
                if d.is_some_and(|d| d.len() != values.len()) {
                    return Err(bad());
                }
                let mut seen = BTreeSet::new();
                for (name, v) in values {
                    if !crate::structure::identifier(name) || !seen.insert(name) {
                        return Err(bad());
                    }
                    let field = d.map(|f| f.get(name).ok_or_else(bad)).transpose()?;
                    self.node(v, Context::field(field), scope, next)?;
                }
                Some(Ty::Record(id.clone()))
            }
            Node::Some(v) | Node::Ok(v) | Node::Err(v) => {
                let payload = match (n, ctx) {
                    (Node::Some(_), Exact(Ty::Option(t)))
                    | (Node::Ok(_), Exact(Ty::Result(t, _)))
                    | (Node::Err(_), Exact(Ty::Result(_, t))) => Exact(t),
                    (_, DeferredField) if self.catalog.is_none() => DeferredField,
                    _ => return Err(bad()),
                };
                self.node(v, payload, scope, next)?;
                if let Exact(t) = ctx {
                    Some(t.clone())
                } else {
                    None
                }
            }
            Node::None => match ctx {
                Exact(t @ Ty::Option(_)) => Some(t.clone()),
                DeferredField if self.catalog.is_none() => None,
                _ => return Err(bad()),
            },
            Node::Bool(_) => Some(Ty::Scalar(crate::canonical_ast::ScalarType::Bool)),
            Node::Integer { kind, value } => {
                let name = kind.to_ascii_uppercase();
                if crate::scalar_integer_kind(&name) != Some(kind) {
                    return Err(bad());
                }
                let Ty::Scalar(s) = crate::canonical_ast::parse_body_type_annotation(&name)? else {
                    return Err(bad());
                };
                let (lo, hi) = s.integer_bounds().ok_or_else(bad)?;
                let i = value
                    .as_i64()
                    .map(i128::from)
                    .or_else(|| value.as_u64().map(i128::from))
                    .ok_or_else(bad)?;
                if !(lo..=hi).contains(&i) {
                    return Err(bad());
                }
                Some(Ty::Scalar(s))
            }
            Node::Call {
                kind,
                reference,
                signature,
                arguments,
            } => {
                calls::check(kind, reference, signature)?;
                if signature.parameters.len() != arguments.len() {
                    return Err(invalid("mixed call argument count mismatch"));
                }
                for (arg, ty) in arguments.iter().zip(&signature.parameters) {
                    self.node(arg, Exact(ty), scope, next)?;
                }
                Some(signature.result.clone())
            }
            Node::Try(inner) => match (self.node(inner, Infer, scope, next)?, self.result) {
                (Some(Ty::Option(item)), Ty::Option(_)) => Some(*item),
                (Some(Ty::Result(item, error)), Ty::Result(_, outer)) if &error == outer => {
                    Some(*item)
                }
                (None, Ty::Option(_) | Ty::Result(_, _)) if self.catalog.is_none() => None,
                _ => {
                    return Err(invalid(
                        "mixed ? requires the same sum family and exact error type",
                    ))
                }
            },
            Node::Block { steps, tail } => {
                if steps.is_empty() {
                    return Err(bad());
                }
                let start = scope.slots.len();
                for step in steps {
                    let ty = self.node(step, Infer, scope, next)?;
                    scope.slots.push(ty);
                }
                let ty = self.node(tail, ctx, scope, next)?;
                scope.pop_to(start);
                ty
            }
            Node::Match {
                option,
                selector,
                positive,
                negative,
            } => {
                let (yes, no) = match (self.node(selector, Infer, scope, next)?, *option) {
                    (Some(Ty::Option(item)), true) => (Some(*item), None),
                    (Some(Ty::Result(ok, err)), false) => (Some(*ok), Some(*err)),
                    (None, _) if self.catalog.is_none() => (None, None),
                    _ => return Err(invalid("mixed match patterns differ from the selected sum")),
                };
                let start = scope.slots.len();
                let mut branch = scope.clone();
                branch.slots.push(yes);
                let a = self.node(positive, ctx, &mut branch, next)?;
                branch.pop_to(start);
                if !option {
                    scope.slots.push(no);
                }
                let b = self.node(negative, ctx, scope, next)?;
                scope.pop_to(start);
                // A continuation needs the variable to be live on both paths.
                scope.moved.extend(branch.moved);
                if a.is_some() && b.is_some() && a != b {
                    return Err(bad());
                }
                a.or(b)
            }
        };
        if let Exact(want) = ctx {
            if actual.as_ref().is_some_and(|ty| ty != want) {
                return Err(bad());
            }
        }
        if self.catalog.is_some() && actual.is_none() {
            return Err(bad());
        }
        Ok(actual)
    }
}
