use super::*;
fn merge(a: Ty, b: Ty) -> Result<Ty> {
    if a == Never {
        Ok(b)
    } else if b == Never || a == b {
        Ok(a)
    } else {
        Err(invalid(format!("branch mismatch {a:?} {b:?}")))
    }
}
fn binding(p: &Pat) -> Result<(Ident, bool)> {
    let Pat::Ident(p) = p else { return Err(bad()) };
    if p.by_ref.is_some() || p.subpat.is_some() {
        return Err(bad());
    }
    Ok((p.ident.clone(), p.mutability.is_some()))
}
impl Checker<'_> {
    pub(super) fn block(&mut self, b: &Block, want: Option<Ty>) -> Result<Checked> {
        let start = self.steps.len();
        let depth = self.locals.len();
        let mut code = vec![];
        let mut result = Unit;
        for (pos, s) in b.stmts.iter().enumerate() {
            let before = self.steps.len();
            match s {
                Stmt::Local(local) => {
                    let (pat, hint) = match &local.pat {
                        Pat::Type(p) => (
                            &*p.pat,
                            Some(Ty::parse(&p.ty.to_token_stream().to_string())?),
                        ),
                        p => (p, None),
                    };
                    let (name, mutable) = binding(pat)?;
                    let init = local
                        .init
                        .as_ref()
                        .filter(|i| i.diverge.is_none())
                        .ok_or_else(bad)?;
                    let v = self
                        .expr(&init.expr, hint)
                        .map_err(|e| invalid(format!("in {name}: {e}")))?;
                    let ty = v.ty;
                    if hint.is_some_and(|t| ty != t)
                        || matches!(ty, Never | Unit | Read | Write | Arguments)
                        || matches!(ty, Buffer | Vector) && v.origin.is_some()
                    {
                        return Err(bad());
                    }
                    let n = self.bind(name, ty, mutable, if ty == Bytes { v.origin } else { None });
                    let id = slot(n);
                    let m = mutable.then(|| quote!(mut));
                    let value = v.tokens;
                    self.steps.push(Step(before, Unit, Op::Local(n, mutable)));
                    code.push(quote!(let #m #id=#value;));
                }
                Stmt::Expr(e, semi) => {
                    let tail = semi.is_none() && pos + 1 == b.stmts.len();
                    let x = self.expr(e, if tail { want } else { None })?;
                    if x.ty == Never && !tail && pos + 1 != b.stmts.len() {
                        return Err(bad());
                    }
                    let v = x.tokens;
                    if tail {
                        result = x.ty;
                        code.push(v)
                    } else {
                        if !matches!(x.ty, Unit | Never) {
                            return Err(bad());
                        }
                        if x.ty == Never {
                            result = Never
                        }
                        code.push(quote!(#v;))
                    }
                }
                _ => return Err(bad()),
            }
        }
        if self.locals[depth..]
            .iter()
            .any(|l| l.ty == Acquisition && !l.moved)
        {
            return Err(bad());
        }
        self.locals.truncate(depth);
        Ok(self.step(start, result, Op::Block, quote!({#(#code)*})))
    }
    pub(super) fn control(&mut self, e: &Expr, want: Option<Ty>) -> Result<Checked> {
        let start = self.steps.len();
        let (ty, op, code) = match e {
            Expr::If(i) => {
                let cond = self.expr(&i.cond, Some(Flag))?.expect(Flag)?;
                let yes = self.block(&i.then_branch, want)?;
                let a = yes.tokens;
                if let Some((_, other)) = &i.else_branch {
                    let no = self.expr(other, want.or((yes.ty != Never).then_some(yes.ty)))?;
                    let b = no.tokens;
                    (
                        merge(yes.ty, no.ty)?,
                        Op::Branch,
                        quote!(if #cond #a else #b),
                    )
                } else {
                    merge(yes.ty, Unit)?;
                    (Unit, Op::Branch, quote!(if #cond #a))
                }
            }
            Expr::Block(b) if b.label.is_none() => return self.block(&b.block, want),
            Expr::Loop(l) if l.label.is_none() => {
                self.loops.push(false);
                let body = self.block(&l.body, None)?.expect(Unit)?;
                (
                    if self.loops.pop() == Some(true) {
                        Unit
                    } else {
                        Never
                    },
                    Op::Loop,
                    quote!(loop #body),
                )
            }
            Expr::While(w) if w.label.is_none() => {
                let cond = self.expr(&w.cond, Some(Flag))?.expect(Flag)?;
                self.loops.push(false);
                let body = self.block(&w.body, None)?.expect(Unit)?;
                self.loops.pop();
                (Unit, Op::While, quote!(while #cond #body))
            }
            Expr::Break(b) if b.label.is_none() && b.expr.is_none() => {
                *self.loops.last_mut().ok_or_else(bad)? = true;
                (Never, Op::Break, quote!(break))
            }
            Expr::Continue(c) if c.label.is_none() && !self.loops.is_empty() => {
                (Never, Op::Continue, quote!(continue))
            }
            Expr::Return(r) => {
                let x = self
                    .expr(r.expr.as_ref().ok_or_else(bad)?, Some(Status))?
                    .expect(Status)?;
                (Never, Op::Return, quote!(return Ok(#x)))
            }
            Expr::Match(m) => return self.cases(m, want),
            _ => {
                return Err(invalid(format!(
                    "unsupported dispatcher expression {:.80}",
                    e.to_token_stream()
                )))
            }
        };
        Ok(self.step(start, ty, op, code))
    }
    fn cases(&mut self, m: &syn::ExprMatch, want: Option<Ty>) -> Result<Checked> {
        let start = self.steps.len();
        let scrutinee = if let Some(l) = self.local(&m.expr).ok().filter(|l| l.ty == Acquisition) {
            self.locals
                .iter_mut()
                .find(|v| v.id == l.id)
                .ok_or_else(bad)?
                .moved = true;
            let id = slot(l.id);
            self.leaf(Acquisition, Op::Slot(l.id), quote!(#id))
        } else {
            self.expr(&m.expr, None)?
        };
        let value = scrutinee.tokens;
        let results = self.read_results.as_ref().map(|(outcome, cause)| (
            format_ident!("Constant_{}", outcome), format_ident!("Constant_{}", cause),
        ));
        if scrutinee.ty == Read && results.is_none() { return Err(bad()); }
        let read = results.as_ref().map(|pins| &pins.0);
        let error = results.as_ref().map(|pins| &pins.1);
        let n = m.arms.len();
        if !match scrutinee.ty {
            Read => n == 4,
            Acquisition | Write => n == 2,
            Bytes | Byte => n >= 2,
            _ => false,
        } {
            return Err(bad());
        }
        let mut arms = vec![];
        let mut seen = BTreeSet::new();
        let mut ty = Never;
        for (i, a) in m.arms.iter().enumerate() {
            let before = self.steps.len();
            let depth = self.locals.len();
            if a.guard.is_some() {
                return Err(bad());
            }
            let original = a.pat.to_token_stream().to_string();
            let mut forward = None;
            let p = match (scrutinee.ty, i) {
                (Acquisition, 0) | (Read, 0) => {
                    let Pat::TupleStruct(s) = &a.pat else {
                        return Err(bad());
                    };
                    if s.elems.len() != 1 || !s.path.is_ident("Ok") {
                        return Err(bad());
                    }
                    if scrutinee.ty == Acquisition {
                        let (name, false) = binding(&s.elems[0])? else {
                            return Err(bad());
                        };
                        if ident(&a.body)? != &name {
                            return Err(bad());
                        }
                        forward = Some(Checked::new(File, quote!(acquired)));
                        quote!(Ok(acquired))
                    } else {
                        let Pat::TupleStruct(inner) = &s.elems[0] else {
                            return Err(bad());
                        };
                        if inner.elems.len() != 1
                            || inner.path.to_token_stream().to_string()
                                != quote!(#read::Bytes).to_string()
                        {
                            return Err(bad());
                        }
                        let (name, false) = binding(&inner.elems[0])? else {
                            return Err(bad());
                        };
                        let id = slot(self.bind(name, Size, false, None));
                        quote!(Ok(#read::Bytes(#id)))
                    }
                }
                _ => {
                    let pat = match (scrutinee.ty, i) {
                        (Read, 1) => quote!(Ok(#read::Eof)),
                        (Read, 2) => quote!(Err(#error::Interrupted)),
                        (Read, 3) => quote!(_),
                        (Write, 0) => quote!(Ok(())),
                        (Write | Acquisition, 1) => quote!(Err(_)),
                        (Byte | Bytes, _) if i + 1 == n => quote!(_),
                        (Byte | Bytes, _) => {
                            let Pat::Lit(l) = &a.pat else {
                                return Err(bad());
                            };
                            match (&l.lit, scrutinee.ty) {
                                (Lit::ByteStr(x), Bytes) if x.suffix().is_empty() => {
                                    let x = proc_macro2::Literal::byte_string(&x.value());
                                    quote!(#x)
                                }
                                (Lit::Int(x), Byte) if x.suffix().is_empty() => {
                                    let x = proc_macro2::Literal::u8_unsuffixed(
                                        x.base10_parse().map_err(|_| bad())?,
                                    );
                                    quote!(#x)
                                }
                                _ => return Err(bad()),
                            }
                        }
                        _ => return Err(bad()),
                    };
                    if original != pat.to_string() {
                        return Err(invalid(format!("expected {pat}, got {original}")));
                    }
                    pat
                }
            };
            if !seen.insert(p.to_string()) {
                return Err(bad());
            }
            let v = match forward {
                Some(v) => v,
                None => self.expr(&a.body, want.or((ty != Never).then_some(ty)))?,
            };
            if scrutinee.ty == Acquisition && i == 1 && v.ty != Never {
                return Err(bad());
            }
            ty = merge(ty, v.ty)?;
            let code = v.tokens;
            self.locals.truncate(depth);
            self.steps.push(Step(before, v.ty, Op::Arm(p.to_string())));
            arms.push(quote!(#p=>#code,))
        }
        Ok(self.step(start, ty, Op::Match, quote!(match #value{#(#arms)*})))
    }
}
