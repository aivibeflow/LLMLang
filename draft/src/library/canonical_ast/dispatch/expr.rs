use super::*;
use proc_macro2::Literal;

use super::file_buffer::option_pins;

/// Option literals in the original postorder encoding are anonymous.
/// Before lowering, bind their nominal types to the selected open provider.
pub fn check_open_options(source: &str, provider_body: &Value) -> Result<()> {
    use syn::visit_mut::VisitMut;
    let inputs = open::Inputs::from_body(provider_body)?;
    struct Check([String; 3], bool, bool);
    impl VisitMut for Check {
        fn visit_expr_struct_mut(&mut self, value: &mut syn::ExprStruct) {
            self.1 = true;
            self.2 &= option_pins(value).is_ok_and(|pins| pins == self.0);
        }
    }
    let mut check = Check([inputs.options, inputs.access, inputs.creation], false, true);
    let mut block: Block = syn::parse_str(source).map_err(|_| bad())?;
    check.visit_block_mut(&mut block);
    if !check.1 || !check.2 {
        return Err(invalid("dispatch options differ from selected open declaration"));
    }
    Ok(())
}

impl Checker<'_> {
    pub(super) fn expr(&mut self, e: &Expr, want: Option<Ty>) -> Result<Checked> {
        let start = self.steps.len();
        match e {
            Expr::Paren(p) => self.expr(&p.expr, want),
            Expr::Path(_) => {
                let l = self.local(e)?;
                if matches!(l.ty, File | Acquisition) {
                    return Err(bad());
                }
                let id = slot(l.id);
                let mut x = self.leaf(l.ty, Op::Slot(l.id), quote!(#id));
                x.origin = Some(l.origin.unwrap_or(l.id));
                Ok(x)
            }
            Expr::Lit(l) => match &l.lit {
                Lit::ByteStr(s) if s.suffix().is_empty() => {
                    let b = Literal::byte_string(&s.value());
                    Ok(self.leaf(Bytes, Op::Literal(s.value()), quote!(&#b[..])))
                }
                Lit::Byte(s) => {
                    let n = s.value();
                    Ok(self.leaf(Byte, Op::Number(n.into()), quote!(#n)))
                }
                Lit::Bool(b) => {
                    let n = b.value;
                    Ok(self.leaf(Flag, Op::Number(n.into()), quote!(#n)))
                }
                Lit::Int(n) => {
                    let ty = match n.suffix() {
                        "u8" => Byte,
                        "u64" => Wide,
                        "usize" => Size,
                        "" => want.filter(|t| t.number()).unwrap_or(Size),
                        _ => return Err(bad()),
                    };
                    let n = n.base10_parse::<u64>().map_err(|_| bad())?;
                    if n > match ty {
                        Byte => 255,
                        Small => u32::MAX.into(),
                        Status => i32::MAX as u64,
                        _ => u64::MAX,
                    } {
                        return Err(bad());
                    }
                    let native = ty.native()?;
                    Ok(self.leaf(ty, Op::Number(n), quote!((#n as #native))))
                }
                _ => Err(bad()),
            },
            Expr::Repeat(r) => {
                // Zeroes encodes the value implicitly. Check the typed
                // operand before discarding its spelling in the wire form.
                let (byte, n) = crate::canonical_ast::byte_expression_source::byte_repeat_literals(r)?;
                if byte != 0 || !matches!(n.suffix(), "" | "usize") {
                    return Err(bad());
                }
                let n = n.base10_parse::<usize>().map_err(|_| bad())?;
                if n == 0 || n > BUDGET - self.bytes {
                    return Err(invalid("dispatcher storage limit"));
                }
                self.bytes += n;
                let allocation = quote!({
                    let mut v=Vec::<u8>::new();
                    v.try_reserve_exact(#n).map_err(|_|LlmlangError::InvalidInput)?;
                    v.resize(#n,0);
                    v
                });
                Ok(self.leaf(Buffer, Op::Zeroes(n), allocation))
            }
            Expr::Array(a) => {
                let n = a.elems.len();
                if !(1..=128).contains(&n) {
                    return Err(bad());
                }
                let mut items = vec![];
                let mut t = None;
                for e in &a.elems {
                    let x = self.expr(e, t)?;
                    if !matches!(x.ty, Byte | Bytes) {
                        return Err(bad());
                    }
                    let ty = *t.get_or_insert(x.ty);
                    items.push(x.expect(ty)?);
                }
                Ok(self.step(
                    start,
                    if t == Some(Byte) { Bytes } else { Strings },
                    Op::List(n),
                    quote!(&[#(#items),*][..]),
                ))
            }
            Expr::Index(i) => {
                let base = self.expr(&i.expr, None)?;
                let idx = self.expr(&i.index, Some(Size))?.expect(Size)?;
                let b = base.tokens;
                let get = quote!((#b).get((#idx) as usize).ok_or(LlmlangError::InvalidInput)?);
                let (ty, t) = match base.ty {
                    Arguments => (Bytes, quote!((#get).as_slice())),
                    Strings => (Bytes, quote!((*#get))),
                    t if t.sequence() => (Byte, quote!((*#get))),
                    _ => return Err(bad()),
                };
                let mut x = self.step(start, ty, Op::At, t);
                x.origin = base.origin;
                Ok(x)
            }
            Expr::Reference(r) => self.window(r, false),
            Expr::Unary(u) if matches!(u.op, syn::UnOp::Not(_)) => {
                let v = self.expr(&u.expr, Some(Flag))?.expect(Flag)?;
                Ok(self.step(start, Flag, Op::Unary, quote!(!(#v))))
            }
            Expr::Cast(c) => {
                let ty = Ty::parse(&c.ty.to_token_stream().to_string())?;
                let value = self.expr(&c.expr, None)?;
                if !value.ty.number() || !ty.number() {
                    return Err(bad());
                }
                let v = value.tokens;
                let t = ty.native()?;
                Ok(self.step(start, ty, Op::Cast, quote!(((#v) as #t))))
            }
            Expr::Binary(b) if matches!(b.op, syn::BinOp::AddAssign(_)) => {
                self.assign(&b.left, &b.right, true)
            }
            Expr::Assign(a) => self.assign(&a.left, &a.right, false),
            Expr::Binary(b) => {
                let lhs = self.expr(&b.left, want.filter(|t| t.number()))?;
                let ty = lhs.ty;
                let x = lhs.tokens;
                let y = self.expr(&b.right, Some(ty))?.expect(ty)?;
                let op = b.op.to_token_stream().to_string();
                let (operator, result) = match op.as_str() {
                    "==" | "!=" if ty.number() || matches!(ty, Bytes | Flag) => (true, Flag),
                    "&&" | "||" if ty == Flag => (true, Flag),
                    "<" | ">" | "<=" | ">=" if ty.number() => (true, Flag),
                    "&" | "|" if ty.number() => (true, ty),
                    _ if ty.number() => (false, ty),
                    _ => return Err(bad()),
                };
                let code = if operator {
                    let bin = &b.op;
                    quote!(((#x) #bin (#y)))
                } else {
                    let method = format_ident!(
                        "checked_{}",
                        match op.as_str() {
                            "+" => "add",
                            "-" => "sub",
                            "*" => "mul",
                            "/" => "div",
                            "%" => "rem",
                            ">>" => "shr",
                            "<<" => "shl",
                            _ => return Err(bad()),
                        }
                    );
                    let y = if matches!(op.as_str(), ">>" | "<<") {
                        quote!(u32::try_from(#y).map_err(|_|LlmlangError::ArithmeticOverflow)?)
                    } else {
                        y
                    };
                    quote!((#x).#method(#y).ok_or(LlmlangError::ArithmeticOverflow)?)
                };
                Ok(self.step(start, result, Op::Binary(op), code))
            }
            Expr::Struct(record_expr) => {
                let mut normalized = record_expr.clone();
                if !normalized.fields.trailing_punct() {
                    normalized.fields.push_punct(Default::default());
                }
                let pins = option_pins(record_expr)?;
                if self.options.as_ref().is_some_and(|prior| prior != &pins) {
                    return Err(bad());
                }
                let [options, access, creation] = self.options.insert(pins);
                let record = format_ident!("Record_{}", options.as_str());
                let access = format_ident!("Constant_{}", access.as_str());
                let creation = format_ident!("Constant_{}", creation.as_str());
                let options = quote!(#record{access:#access::ReadOnly,creation:#creation::OpenExisting,truncate:false,append:false,});
                if normalized.to_token_stream().to_string() != options.to_string() {
                    return Err(bad());
                }
                Ok(self.leaf(Options, Op::Options, options))
            }
            Expr::Call(c) => self.call(c),
            _ => self.control(e, want),
        }
    }
    pub(super) fn window(&mut self, r: &syn::ExprReference, exclusive: bool) -> Result<Checked> {
        let start = self.steps.len();
        if r.mutability.is_some() != exclusive {
            return Err(bad());
        }
        let Expr::Index(i) = &*r.expr else {
            return Err(bad());
        };
        let Expr::Range(range) = &*i.index else {
            return Err(bad());
        };
        if !matches!(range.limits, syn::RangeLimits::HalfOpen(_)) {
            return Err(bad());
        }
        let base = self.expr(&i.expr, None)?;
        if !base.ty.sequence() || exclusive && (base.ty != Buffer || !self.local(&i.expr)?.mutable)
        {
            return Err(bad());
        }
        if exclusive {
            self.exclusive(base.origin.ok_or_else(bad)?)?;
        }
        let b = base.tokens;
        let mut bound = |x: &Option<Box<Expr>>| -> Result<Tokens> {
            if let Some(e) = x {
                let n = self.expr(e, Some(Size))?.expect(Size)?;
                Ok(quote!((#n) as usize))
            } else {
                Ok(quote!())
            }
        };
        let lo = bound(&range.start)?;
        let hi = bound(&range.end)?;
        let method = if exclusive {
            quote!(get_mut)
        } else {
            quote!(get)
        };
        let mut x = self.step(
            start,
            if exclusive { Buffer } else { Bytes },
            Op::Window(exclusive, range.start.is_some(), range.end.is_some()),
            quote!((#b).#method(#lo..#hi).ok_or(LlmlangError::InvalidInput)?),
        );
        x.origin = base.origin;
        Ok(x)
    }
    fn assign(&mut self, left: &Expr, right: &Expr, add: bool) -> Result<Checked> {
        let start = self.steps.len();
        if let Expr::Index(i) = left {
            let l = self.local(&i.expr)?;
            if l.ty != Buffer || !l.mutable || add {
                return Err(bad());
            }
            self.exclusive(l.id)?;
            let id = slot(l.id);
            let v = self.expr(right, Some(Byte))?.expect(Byte)?;
            let n = self.expr(&i.index, Some(Size))?.expect(Size)?;
            let store = quote!({
                let value=#v;
                let index=(#n) as usize;
                *#id.get_mut(index).ok_or(LlmlangError::InvalidInput)?=value;
            });
            return Ok(self.step(start, Unit, Op::Store(l.id), store));
        }
        let l = self.local(left)?;
        if !l.mutable || !(l.ty.number() || !add && matches!(l.ty, Vector | Flag)) {
            return Err(bad());
        }
        let id = slot(l.id);
        self.exclusive(l.id)?;
        let value = self.expr(right, Some(l.ty))?;
        if l.ty == Vector && value.origin.is_some() {
            let src = self.local(right)?;
            self.exclusive(src.id)?;
            if src.id == l.id {
                return Err(bad());
            }
            self.locals
                .iter_mut()
                .find(|x| x.id == src.id)
                .ok_or_else(bad)?
                .moved = true;
        }
        let v = value.expect(l.ty)?;
        let v = if add {
            quote!(#id.checked_add(#v).ok_or(LlmlangError::ArithmeticOverflow)?)
        } else {
            v
        };
        Ok(self.step(start, Unit, Op::Assign(l.id, add), quote!({#id=#v;})))
    }
}
