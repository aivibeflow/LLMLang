//! Remove lexical names once. Slot indices are shared by admission and proof.
use super::*;
use syn::{Expr, Pat, Stmt};

// Only a real control expression selects this profile for a plain
// record signature. Neither a comment nor an interface named "matches"
// changes the admission path of a historical tail call.
pub(super) fn has_control_call(source: &str) -> bool {
    use syn::visit_mut::{self, VisitMut};
    #[derive(Default)]
    struct Forms {
        control: bool,
        qualified: bool,
    }
    impl VisitMut for Forms {
        fn visit_expr_mut(&mut self, expr: &mut Expr) {
            match expr {
                Expr::Match(_) | Expr::Try(_) => self.control = true,
                Expr::Call(c) if matches!(&*c.func, Expr::Path(p) if compound::plain_qualified_call(p).is_some()) => {
                    self.qualified = true
                }
                _ => (),
            }
            visit_mut::visit_expr_mut(self, expr)
        }
    }
    compound::parse(source).is_ok_and(|mut syntax| {
        let mut forms = Forms::default();
        forms.visit_block_mut(&mut syntax);
        forms.control && forms.qualified
    })
}

fn slot(expr: &Expr, names: &[String]) -> Result<usize> {
    let Expr::Path(p) = expr else {
        return Err(bad());
    };
    if p.qself.is_some() || !p.attrs.is_empty() {
        return Err(bad());
    }
    let name = p.path.get_ident().ok_or_else(bad)?.to_string();
    names.iter().rposition(|n| n == &name).ok_or_else(bad)
}

fn node(
    resolve: &mut calls::Resolve<'_>,
    expr: &Expr,
    names: &[String],
    budget: usize,
    tail: bool,
) -> Result<Node> {
    let next = budget.checked_sub(1).ok_or_else(bad)?;
    Ok(match expr {
        Expr::Path(p) if p.qself.is_none() && p.attrs.is_empty() && p.path.is_ident("None") => {
            Node::None
        }
        Expr::Return(r) if tail && r.attrs.is_empty() => {
            return node(
                resolve,
                r.expr.as_deref().ok_or_else(bad)?,
                names,
                next,
                true,
            )
        }
        Expr::Paren(p) if p.attrs.is_empty() => return node(resolve, &p.expr, names, next, tail),
        Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => {
            return block(resolve, &b.block, names, next, tail)
        }
        Expr::Try(t) if t.attrs.is_empty() => {
            Node::Try(Box::new(node(resolve, &t.expr, names, next, false)?))
        }
        Expr::Match(m) if m.attrs.is_empty() => return branch(resolve, m, names, next, tail),
        Expr::Lit(l) if l.attrs.is_empty() => match &l.lit {
            syn::Lit::Bool(b) => Node::Bool(b.value),
            syn::Lit::Int(i) => integer(i, false)?,
            _ => return Err(bad()),
        },
        Expr::Unary(u) if u.attrs.is_empty() && matches!(u.op, syn::UnOp::Neg(_)) => {
            let Expr::Lit(syn::ExprLit {
                attrs,
                lit: syn::Lit::Int(i),
            }) = crate::canonical_ast::byte_expression_source::unparenthesized(&u.expr)
            else {
                return Err(bad());
            };
            if !attrs.is_empty() {
                return Err(bad());
            }
            integer(i, true)?
        }
        Expr::Path(_) => Node::Input(slot(expr, names)?),
        Expr::Field(f) if f.attrs.is_empty() => {
            let syn::Member::Named(name) = &f.member else {
                return Err(bad());
            };
            match node(resolve, &f.base, names, next, false)? {
                Node::Input(slot) => Node::Field {
                    slot,
                    name: name.to_string(),
                },
                base => Node::Member {
                    base: Box::new(base),
                    name: name.to_string(),
                },
            }
        }
        Expr::Struct(s)
            if s.attrs.is_empty()
                && s.qself.is_none()
                && s.rest.is_none()
                && s.dot2_token.is_none() =>
        {
            let name = s.path.get_ident().ok_or_else(bad)?.to_string();
            let pin = crate::structure::source_record_pin(&name).ok_or_else(bad)?;
            let fields = s
                .fields
                .iter()
                .map(|f| {
                    let syn::Member::Named(name) = &f.member else {
                        return Err(bad());
                    };
                    if !f.attrs.is_empty() {
                        return Err(bad());
                    }
                    Ok((
                        name.to_string(),
                        node(resolve, &f.expr, names, next, false)?,
                    ))
                })
                .collect::<Result<_>>()?;
            Node::Record {
                struct_impl_hash: pin.to_owned(),
                fields,
            }
        }
        Expr::Call(c) if c.attrs.is_empty() => {
            let Expr::Path(p) = c.func.as_ref() else {
                return Err(bad());
            };
            if p.qself.is_some() || !p.attrs.is_empty() {
                return Err(bad());
            }
            if let Some(name) = compound::plain_qualified_call(p) {
                let (reference, signature) = resolve(&name)?;
                return Ok(Node::Call {
                    kind: match reference {
                        Reference::Direct(_) => "interface_call",
                        Reference::Package(_) => "package_call",
                    }
                    .into(),
                    reference,
                    signature,
                    arguments: c
                        .args
                        .iter()
                        .map(|arg| node(resolve, arg, names, next, false))
                        .collect::<Result<_>>()?,
                });
            }
            if c.args.len() != 1 {
                return Err(bad());
            }
            let arg = Box::new(node(resolve, &c.args[0], names, next, false)?);
            match p.path.get_ident().ok_or_else(bad)?.to_string().as_str() {
                "Some" => Node::Some(arg),
                "Ok" => Node::Ok(arg),
                "Err" => Node::Err(arg),
                _ => return Err(bad()),
            }
        }
        _ => return Err(bad()),
    })
}

fn integer(lit: &syn::LitInt, negative: bool) -> Result<Node> {
    let kind = lit.suffix().to_string();
    let n = lit.base10_parse::<u64>().map_err(|_| bad())?;
    let value = if negative {
        if !kind.starts_with('i') {
            return Err(bad());
        }
        json!(i64::try_from(-i128::from(n)).map_err(|_| bad())?)
    } else {
        json!(n)
    };
    Ok(Node::Integer { kind, value })
}

fn binder(pat: &Pat) -> Result<String> {
    match pat {
        Pat::Ident(p)
            if p.attrs.is_empty()
                && p.by_ref.is_none()
                && p.mutability.is_none()
                && p.subpat.is_none() =>
        {
            parametric_sum::name(&p.ident.to_string())
        }
        Pat::Wild(p) if p.attrs.is_empty() => Ok(String::new()),
        _ => Err(bad()),
    }
}

pub(super) fn block(
    resolve: &mut calls::Resolve<'_>,
    block: &syn::Block,
    names: &[String],
    budget: usize,
    tail: bool,
) -> Result<Node> {
    let (last, prefix) = block.stmts.split_last().ok_or_else(bad)?;
    let mut scope = names.to_vec();
    let mut steps = Vec::new();
    for stmt in prefix {
        let (name, value) = match stmt {
            Stmt::Local(l) if l.attrs.is_empty() => {
                let name = binder(&l.pat)?;
                let init = l
                    .init
                    .as_ref()
                    .filter(|v| v.diverge.is_none())
                    .ok_or_else(bad)?;
                (name, init.expr.as_ref())
            }
            Stmt::Expr(t, Some(_)) if compound::discarded_try(t) => (String::new(), t),
            _ => return Err(bad()),
        };
        steps.push(node(resolve, value, &scope, budget, false)?);
        scope.push(name);
    }
    let value = match last {
        Stmt::Expr(Expr::Return(r), _) if tail && r.attrs.is_empty() => {
            r.expr.as_deref().ok_or_else(bad)?
        }
        Stmt::Expr(e, None) => e,
        _ => return Err(bad()),
    };
    let result = node(resolve, value, &scope, budget, tail)?;
    if steps.is_empty() {
        Ok(result)
    } else {
        Ok(Node::Block {
            steps,
            tail: Box::new(result),
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Pattern {
    Some,
    None,
    Ok,
    Err,
}
impl Pattern {
    fn other(self) -> Self {
        match self {
            Self::Some => Self::None,
            Self::None => Self::Some,
            Self::Ok => Self::Err,
            Self::Err => Self::Ok,
        }
    }
}

fn arm(
    resolve: &mut calls::Resolve<'_>,
    arm: &syn::Arm,
    expected: Option<Pattern>,
    names: &[String],
    budget: usize,
    tail: bool,
) -> Result<(Pattern, Box<Node>)> {
    if !arm.attrs.is_empty() || arm.guard.is_some() {
        return Err(bad());
    }
    let (pat, name) = match &arm.pat {
        Pat::Ident(p)
            if p.attrs.is_empty()
                && p.by_ref.is_none()
                && p.mutability.is_none()
                && p.subpat.is_none()
                && p.ident == "None" =>
        {
            (Pattern::None, String::new())
        }
        Pat::TupleStruct(t) if t.attrs.is_empty() && t.qself.is_none() && t.elems.len() == 1 => {
            let pat = match t.path.get_ident().ok_or_else(bad)?.to_string().as_str() {
                "Some" => Pattern::Some,
                "Ok" => Pattern::Ok,
                "Err" => Pattern::Err,
                _ => return Err(bad()),
            };
            (pat, binder(&t.elems[0])?)
        }
        Pat::Wild(w) if w.attrs.is_empty() => (expected.ok_or_else(bad)?, String::new()),
        _ => return Err(bad()),
    };
    if expected.is_some_and(|e| e != pat) {
        return Err(bad());
    }
    let mut scope = names.to_vec();
    if pat != Pattern::None {
        scope.push(name)
    }
    Ok((
        pat,
        Box::new(node(resolve, &arm.body, &scope, budget, tail)?),
    ))
}

fn branch(
    resolve: &mut calls::Resolve<'_>,
    m: &syn::ExprMatch,
    names: &[String],
    budget: usize,
    tail: bool,
) -> Result<Node> {
    let [first, second] = m.arms.as_slice() else {
        return Err(bad());
    };
    let selector = Box::new(node(resolve, &m.expr, names, budget, false)?);
    let (pat, a) = arm(resolve, first, None, names, budget, tail)?;
    let (_, b) = arm(resolve, second, Some(pat.other()), names, budget, tail)?;
    let option = matches!(pat, Pattern::Some | Pattern::None);
    let (positive, negative) = if matches!(pat, Pattern::Some | Pattern::Ok) {
        (a, b)
    } else {
        (b, a)
    };
    Ok(Node::Match {
        option,
        selector,
        positive,
        negative,
    })
}
