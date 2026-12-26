//! Reconstruct a named transaction from the lowered block. This pass does
//! not call the native admission, update, predicate or read emitters.
use super::*;
use quote::ToTokens;
fn bad() -> crate::ServerError {
    validation("managed lowering differs from source transaction")
}
fn same(a: &impl ToTokens, b: &impl ToTokens) -> bool {
    a.to_token_stream().to_string() == b.to_token_stream().to_string()
}

fn predicate(e: &Expr, v: &Value, map: &BTreeMap<String, String>) -> Result<()> {
    if let Expr::Paren(p) = e {
        return predicate(&p.expr, v, map);
    }
    match v["op"].as_str() {
        Some("binary") => {
            let Expr::Binary(b) = e else {
                return Err(bad());
            };
            let op = match b.op {
                BinOp::And(_) => "and",
                BinOp::Or(_) => "or",
                BinOp::Eq(_) => "eq",
                BinOp::Ne(_) => "ne",
                BinOp::Lt(_) => "lt",
                BinOp::Le(_) => "le",
                BinOp::Gt(_) => "gt",
                BinOp::Ge(_) => "ge",
                BinOp::Add(_) => "add",
                BinOp::Sub(_) => "sub",
                _ => return Err(bad()),
            };
            if v["operator"] != op {
                return Err(bad());
            }
            predicate(&b.left, &v["left"], map)?;
            predicate(&b.right, &v["right"], map)
        }
        Some("not") => match e {
            Expr::Unary(u) if matches!(u.op, UnOp::Not(_)) => {
                predicate(&u.expr, &v["operand"], map)
            }
            _ => Err(bad()),
        },
        Some("bool") if matches!(e,Expr::Lit(l) if matches!(&l.lit,Lit::Bool(b) if v["value"]==b.value)) => {
            Ok(())
        }
        Some("int") => {
            let n = v["value"].as_i64().ok_or_else(bad)?;
            if same(e, &quote!(i128::from(#n))) {
                Ok(())
            } else {
                Err(bad())
            }
        }
        Some("field") => {
            let root = if v["state"] == "before" {
                "before"
            } else {
                "candidate"
            };
            let member = map
                .get(v["role"].as_str().ok_or_else(bad)?)
                .ok_or_else(bad)?;
            let mut p = format!("{root}.{member}");
            for name in v["path"].as_array().ok_or_else(bad)? {
                p.push('.');
                p.push_str(name.as_str().ok_or_else(bad)?)
            }
            let path: Expr = syn::parse_str(&p).map_err(validation)?;
            // Native type checking requires integer leaves to be widened and
            // Boolean leaves to be used directly.
            if same(e, &path) || same(e, &quote!(i128::from(#path))) {
                Ok(())
            } else {
                Err(bad())
            }
        }
        _ => Err(bad()),
    }
}

fn clauses(mut e: &Expr, rules: &[&Value], map: &BTreeMap<String, String>) -> Result<()> {
    for r in rules.iter().rev() {
        let Expr::Binary(b) = e else {
            return Err(bad());
        };
        if !matches!(b.op, BinOp::And(_)) {
            return Err(bad());
        }
        predicate(&b.right, &r["predicate"], map)?;
        e = &b.left;
    }
    if same(e, &quote!(true)) {
        Ok(())
    } else {
        Err(bad())
    }
}

struct Inverse<'a> {
    body: &'a Value,
    rules: &'a BTreeMap<&'a String, &'a Value>,
    failed: bool,
}

impl Inverse<'_> {
    fn admission(&self, call: &ExprCall) -> Result<Expr> {
        let b = self.body;
        let domain = b["domain"].as_str().ok_or_else(bad)?;
        let pin = b["initial"]["struct_impl_hash"].as_str().ok_or_else(bad)?;
        let pairs: Vec<(String, String)> = serde_json::from_value(b["mapping"].clone())?;
        let map = pairs.iter().cloned().collect::<BTreeMap<_, _>>();
        let (hi, lo) = region_brand(domain, &json!(map))?;
        let ty = native_record::symbol(pin);
        let [init, Expr::Closure(entry), Expr::Closure(exit)] =
            call.args.iter().collect::<Vec<_>>()[..]
        else {
            return Err(bad());
        };
        let a = &entry.body;
        let z = &exit.body;
        if !same(
            call,
            &quote!(crate::__llmlang_region::admit::<_,#hi,#lo>(#init,|candidate: &#ty| #a,|before: &#ty,candidate: &#ty| #z,)),
        ) {
            return Err(bad());
        }
        let (mut invariants, transitions): (Vec<_>, Vec<_>) = self
            .rules
            .values()
            .copied()
            .partition(|r| r["kind"] == "invariant");
        clauses(a, &invariants, &map)?;
        invariants.extend(transitions);
        clauses(z, &invariants, &map)?;
        let literals = pairs.iter().map(|(r, p)| quote!((#r,#p)));
        Ok(parse_quote!(region_admit(#domain,#pin,#init,[#(#literals),*])))
    }
    fn restore(&self, e: &mut Expr) -> Result<()> {
        if let Expr::Try(t) = e {
            let Expr::Call(call) = t.expr.as_ref() else {
                return Err(bad());
            };
            let [l, r] = call.args.iter().collect::<Vec<_>>()[..] else {
                return Err(bad());
            };
            *e = if same(&call.func, &quote!(crate::__llmlang_region::checked_add)) {
                parse_quote!(#l + #r)
            } else if same(&call.func, &quote!(crate::__llmlang_region::checked_sub)) {
                parse_quote!(#l - #r)
            } else {
                return Err(bad());
            };
        } else if let Expr::Call(c) = e {
            if same(&c.func, &quote!(crate::__llmlang_region::read)) {
                c.func = parse_quote!(region_read)
            } else if same(&c.func, &quote!(crate::__llmlang_region::update)) {
                if c.args.len() != 3 {
                    return Err(bad());
                }
                let Expr::Closure(editor) = &mut c.args[2] else {
                    return Err(bad());
                };
                let Expr::Block(edit) = editor.body.as_mut() else {
                    return Err(bad());
                };
                let Some(Stmt::Expr(expr, None)) = edit.block.stmts.last_mut() else {
                    return Err(bad());
                };
                let Expr::Call(some) = expr else {
                    return Err(bad());
                };
                if !same(&some.func, &quote!(::core::option::Option::Some)) || some.args.len() != 1
                {
                    return Err(bad());
                }
                *expr = some.args[0].clone();
                c.func = parse_quote!(region_update);
            } else if matches!(&*c.func,Expr::Path(p) if p.path.segments.last().is_some_and(|s|s.ident=="admit"))
            {
                *e = self.admission(c)?;
            }
        }
        Ok(())
    }
}
impl VisitMut for Inverse<'_> {
    fn visit_expr_mut(&mut self, e: &mut Expr) {
        visit_mut::visit_expr_mut(self, e);
        if self.restore(e).is_err() {
            self.failed = true
        }
    }
}
pub(super) fn check(
    block: &Block,
    sig: &Value,
    ast: &Value,
    rules: &BTreeMap<&String, &Value>,
) -> Result<()> {
    let mut inv = Inverse {
        body: &ast["body"],
        rules,
        failed: false,
    };
    let mut recovered = block.clone();
    inv.visit_block_mut(&mut recovered);
    if inv.failed
        || llmlang_spg::named_function_text::transaction::project(
            sig,
            &recovered.to_token_stream().to_string(),
        )
        .map_err(validation)?
        .1 != *ast
    {
        return Err(bad());
    }
    Ok(())
}
