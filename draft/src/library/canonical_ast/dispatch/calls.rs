use super::*;
fn pin(e: &Expr) -> Result<String> {
    if let Expr::Lit(syn::ExprLit {
        lit: Lit::Str(s), ..
    }) = e
    {
        if s.suffix().is_empty() {
            return Ok(s.value());
        }
    }
    Err(bad())
}
impl Checker<'_> {
    pub(super) fn call(&mut self, c: &syn::ExprCall) -> Result<Checked> {
        let start = self.steps.len();
        let name = c.func.to_token_stream().to_string().replace(" :: ", ".");
        let args = c.args.iter().collect::<Vec<_>>();
        if name == "call" {
            let [hash, contract, values @ ..] = args.as_slice() else {
                return Err(bad());
            };
            let reference = DirectCall {
                impl_hash: pin(hash)?,
                required_contract_hash: pin(contract)?,
            };
            reference.validate()?;
            if !crate::canonical_ast::byte_program::refusal::direct(&reference.required_contract_hash) {
                return Err(bad());
            }
            let hash = reference.impl_hash.clone();
            let signature = (self.lookup)(&reference)?;
            if signature.parameters.len() != values.len()
                || values.len() > 4 && (!self.launch || values.len() != 8)
            {
                return Err(bad());
            }
            let mut arguments = vec![];
            let mut loans = BTreeMap::new();
            for (e, t) in values.iter().zip(&signature.parameters) {
                let ty = Ty::of(t)?;
                let x = if ty == Buffer {
                    let Expr::Reference(r) = e else {
                        return Err(bad());
                    };
                    self.window(r, true)?
                } else {
                    self.expr(e, Some(ty))?
                };
                if let Some(owner) = x.origin {
                    if let Some(old) = loans.insert(owner, ty) {
                        if old == Buffer || ty == Buffer {
                            return Err(invalid("aliased output buffer"));
                        }
                    }
                }
                arguments.push(x.expect(ty)?)
            }
            let ty = Ty::of(&signature.result)?;
            let f = format_ident!("llmlang_source_{}", hash);
            self.direct.insert(
                hash.clone(),
                ScalarReference::RecordDirect {
                    reference,
                    signature,
                },
            );
            return Ok(self.step(start, ty, Op::Direct(hash), quote!(#f(#(#arguments),*)?)));
        }
        if let ("slice.len", [v]) = (name.as_str(), args.as_slice()) {
            let x = self.expr(v, None)?;
            if !(x.ty.sequence() || matches!(x.ty, Arguments | Strings)) {
                return Err(bad());
            }
            let b = x.tokens;
            return Ok(self.step(start, Size, Op::Length, quote!(((#b).len() as u64))));
        }
        if self.launch {
            return Err(bad());
        }
        let (reference, f) = (self.provider)(&name)?;
        if reference.qualified_interface != name {
            return Err(bad());
        }
        let receiver = matches!(args.first(), Some(Expr::Reference(r)) if r.mutability.is_some());
        let mutable_buffer = matches!(args.get(1), Some(Expr::Reference(r)) if r.mutability.is_some());
        let role = classify(&reference, args.is_empty(), receiver, mutable_buffer)?;
        if self.imports.insert(name.clone(), reference.clone()).is_some_and(|old| old != reference) {
            return Err(bad());
        }
        let (ty, code) = match (role, args.as_slice()) {
            (Role::Vector(VectorOp::Clone), [v]) => {
                let x = self.expr(v, Some(Bytes))?.expect(Bytes)?;
                (Vector, quote!(#f::<u8>(#x)))
            }
            (Role::Vector(VectorOp::Push) | Role::Vector(VectorOp::Extend), [dst, v]) => {
                let l = self.local(dst)?;
                if !l.mutable || l.ty != Vector {
                    return Err(bad());
                }
                self.exclusive(l.id)?;
                let owner = slot(l.id);
                self.leaf(Vector, Op::Slot(l.id), quote!());
                let ty = if role == Role::Vector(VectorOp::Push) { Byte } else { Bytes };
                let x = self.expr(v, Some(ty))?;
                if x.origin == Some(l.id) {
                    return Err(bad());
                }
                let x = x.expect(ty)?;
                (
                    Unit,
                    quote!({let addition=#x;#f::<u8>(&mut #owner,addition);}),
                )
            }
            (Role::StreamAcquisition, []) => (Acquisition, quote!(#f()?)),
            (Role::Open, [path, options]) => {
                let p = self.expr(path, Some(Bytes))?.expect(Bytes)?;
                let o = self.expr(options, Some(Options))?.expect(Options)?;
                (Acquisition, quote!(#f(#p,#o)?))
            }
            (Role::Io(IoOp::Read) | Role::Io(IoOp::WriteAll), [Expr::Reference(r), v]) => {
                let l = self.local(&r.expr)?;
                if !l.mutable || l.ty != File || r.mutability.is_none() {
                    return Err(bad());
                }
                let id = slot(l.id);
                self.leaf(File, Op::FileLoan(l.id), quote!());
                let (ty, b) = if role == Role::Io(IoOp::Read) {
                    let Expr::Reference(r) = v else {
                        return Err(bad());
                    };
                    (Read, self.window(r, true)?.expect(Buffer)?)
                } else {
                    (Write, self.expr(v, Some(Bytes))?.expect(Bytes)?)
                };
                (ty, quote!(#f(&mut #id,#b)?))
            }
            _ => return Err(bad()),
        };
        Ok(self.step(start, ty, Op::Import(name), code))
    }
}
