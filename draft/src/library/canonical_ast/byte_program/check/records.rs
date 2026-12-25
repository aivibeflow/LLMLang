//! A comparison fact is usable only for the same lexical slots while
//! both operands are stable. Invalidate facts on writes and loop entry.
use super::super::{
    records::{scalar, tag, validate, Argument, Call},
    Bytes,
};
use super::*;
use crate::canonical_ast::RecordCallSignature;

#[derive(Clone)]
pub(super) struct Fact {
    left: usize,
    right: usize,
    length: bool,
    strict: bool,
}

impl Checker {
    pub(in super::super) fn record(signature: &RecordCallSignature) -> Result<Self> {
        validate(signature)?;
        if tag(&signature.result)? == "i32" {
            return Err(invalid(
                "signed byte order is only admitted as an exact call",
            ));
        }
        let mut checker = Self::new(false);
        checker.slots.clear();
        checker.result = scalar(&signature.result).ok();
        checker.record = true;
        for ty in &signature.parameters {
            let mut slot = if matches!(tag(ty)?.as_str(), "Sequence<U8>" | "MutSequence<U8>") {
                Slot {
                    mutable: tag(ty)? == "MutSequence<U8>",
                    ..Self::shared()
                }
            } else {
                Slot::scalar(Info::full(scalar(ty)?), false)
            };
            if let Some(len) = &mut slot.length {
                len.length_of = Some(checker.slots.len());
            }
            checker.slots.push(slot);
        }
        Ok(checker)
    }

    pub(super) fn shared() -> Slot {
        Slot {
            length: Some(Info {
                hi: i64::MAX as u64,
                ..Info::full(Word::Usize)
            }),
            ..Slot::scalar(Info::full(Word::U8), false)
        }
    }
    pub(super) fn forget(&mut self, id: usize) {
        self.facts.retain(|f| f.left != id && f.right != id);
    }
    pub(super) fn relation(&mut self, op: &str, left: &E, right: &E, truth: bool) -> Result<()> {
        if !self.record {
            return Ok(());
        }
        let strict = match (op, truth) {
            ("<", true) | (">=", false) => true,
            ("<=", true) | (">", false) | ("==", true) | ("!=", false) => false,
            _ => return Ok(()),
        };
        if let E::Read(a) = left {
            match right {
                E::Read(b) => {
                    self.facts.push(Fact {
                        left: *a,
                        right: *b,
                        length: false,
                        strict,
                    });
                    if let Some(i) = self.slot(*b)?.value.length_of {
                        self.facts.push(Fact {
                            left: *a,
                            right: i,
                            length: true,
                            strict,
                        });
                    }
                }
                E::Length(b) => self.facts.push(Fact {
                    left: *a,
                    right: *b,
                    length: true,
                    strict,
                }),
                _ => {}
            }
        }
        Ok(())
    }
    pub(super) fn ordered(&self, a: &E, b: &E, strict: bool) -> bool {
        let E::Read(id) = a else {
            return false;
        };
        self.facts.iter().any(|f| {
            f.left == *id
                && (!strict || f.strict)
                && match b {
                    E::Read(j) => !f.length && f.right == *j,
                    E::Length(j) => f.length && f.right == *j,
                    _ => false,
                }
        })
    }

    pub(super) fn slice(&self, i: usize, a: &E, b: &E) -> Result<TokenStream> {
        self.buffer(i)?;
        let (lo, x) = self.expr(a)?;
        let (hi, y) = self.expr(b)?;
        x.require(Word::Usize)?;
        y.require(Word::Usize)?;
        let len = self.slot(i)?.length.ok_or_else(bounds)?;
        let full = matches!(b,E::Length(j) if *j==i)
            || matches!(b,E::Binary(op,l,_) if op=="-" && matches!(l.as_ref(),E::Length(j) if *j==i));
        if (x.hi > y.lo && !self.ordered(a, b, false))
            || (!full && y.hi > len.lo && !self.ordered(b, &E::Length(i), false))
        {
            return Err(invalid(format!("unproved shared byte window in slot {i}")));
        }
        let src = name(i);
        Ok(quote!(&#src[(#lo) as usize..(#hi) as usize]))
    }

    pub(super) fn call(&self, c: &Call) -> Result<TokenStream> {
        self.emit_call(c, false)
    }

    // A mutable call is only an initializer. It cannot be embedded in
    // an index, guard or nested argument and then repeated by a proof.
    pub(super) fn emit_call(&self, c: &Call, initializer: bool) -> Result<TokenStream> {
        c.reference.validate()?;
        validate(&c.signature)?;
        if !self.record
            || c.arguments.len() != c.signature.parameters.len()
            || !crate::canonical_ast::byte_program::refusal::direct(&c.reference.required_contract_hash)
        {
            return Err(invalid("bad shared byte call"));
        }
        let output = c.arguments.iter().find_map(|a| match a {
            Argument::Exclusive(id) => Some(*id),
            _ => None,
        });
        if let Some(id) = output {
            self.buffer(id)?;
            let slot = self.slot(id)?;
            if !initializer
                || !slot.mutable
                || slot.owner
                || c.arguments.iter().any(|a| {
                    matches!(
                        a, Argument::Shared(Bytes::Buffer(i) | Bytes::Slice(i, ..)) if *i == id
                    )
                })
            {
                return Err(invalid("expected disjoint exclusive byte output"));
            }
        }
        let mut args = vec![];
        let mut bindings = vec![];
        for (arg, ty) in c.arguments.iter().zip(&c.signature.parameters) {
            if let Argument::Exclusive(i) = arg {
                if tag(ty)? != "MutSequence<U8>" {
                    return Err(invalid("wrong exclusive byte argument"));
                }
                let dst = name(*i);
                args.push(quote!(&mut #dst[..]));
                continue;
            }
            let expr = match arg {
                Argument::Shared(b) if tag(ty)? == "Sequence<U8>" => self.bytes(b)?,
                Argument::Value(e) => {
                    let (t, x) = self.expr(e)?;
                    x.require(scalar(ty)?)?;
                    t
                }
                _ => return Err(invalid("wrong shared byte argument")),
            };
            if output.is_some() {
                // Finish all non-escaping reads before the exclusive reborrow.
                let temp = quote::format_ident!("llmlang_byte_arg_{}", args.len());
                bindings.push(quote!(let #temp = #expr;));
                args.push(quote!(#temp));
            } else {
                args.push(expr);
            }
        }
        let f = quote::format_ident!("llmlang_source_{}", c.reference.impl_hash);
        if output.is_some() {
            Ok(quote!({ #(#bindings)* #f(#(#args),*)? }))
        } else {
            Ok(quote!(#f(#(#args),*)?))
        }
    }

    pub(super) fn returned(&self, e: &E) -> Result<TokenStream> {
        if let Some(result) = self.result {
            let (t, x) = self.expr(e)?;
            x.require(result)?;
            Ok(t)
        } else {
            let E::Read(id) = e else {
                return Err(invalid("expected owned vector result"));
            };
            let id = self.owner(*id)?;
            Ok(quote!(#id))
        }
    }

    pub(in super::super) fn finish(&self, e: &E) -> Result<TokenStream> {
        if self
            .vectors
            .as_ref()
            .is_some_and(|symbols| symbols.each_ref().map(Option::is_some) != self.used)
        {
            return Err(invalid("unused vector requirement"));
        }
        self.returned(e)
    }

    pub(super) fn control(&mut self, op: &Op) -> Result<TokenStream> {
        if !self.record {
            return Err(invalid("expected a byte record program"));
        }
        match op {
            Op::View(bytes) => {
                let mut slot = Self::shared();
                match bytes {
                    Bytes::Literal(v) => {
                        slot.length = Some(Info::fixed(Word::Usize, v.len() as u64))
                    }
                    Bytes::Slice(i, ..) | Bytes::Buffer(i)
                        if self.slot(*i)?.mutable || self.slot(*i)?.owner =>
                    {
                        return Err(invalid("cannot retain a mutable buffer view"))
                    }
                    _ => {}
                }
                let value = self.bytes(bytes)?;
                if let Bytes::Slice(_, a, b) = bytes {
                    let x = self.expr(a)?.1;
                    let y = self.expr(b)?.1;
                    slot.length = Some(Info {
                        lo: y.lo.saturating_sub(x.hi),
                        hi: y.hi.checked_sub(x.lo).ok_or_else(bounds)?,
                        ..Info::full(Word::Usize)
                    });
                }
                let id = name(self.slots.len());
                slot.length.as_mut().unwrap().length_of = Some(self.slots.len());
                self.slots.push(slot);
                Ok(quote!(let #id:&[u8]=#value;))
            }
            Op::Own(m, c) => {
                if tag(&c.signature.result)? != "Vector<U8>" {
                    return Err(bounds());
                }
                let init = self.call(c)?;
                let id = name(self.slots.len());
                let mode = m.then(|| quote!(mut));
                self.slots.push(Slot {
                    mutable: *m,
                    owner: true,
                    ..Self::shared()
                });
                Ok(quote!(let #mode #id=#init;))
            }
            Op::Replace(i, c) => {
                if !self.slot(*i)?.mutable || tag(&c.signature.result)? != "Vector<U8>" {
                    return Err(bounds());
                }
                let dest = self.owner(*i)?;
                let value = self.call(c)?;
                // A grow-only append preserves every lower bound on the length.
                // Replacement can shrink the buffer and invalidates the relation.
                self.forget(*i);
                self.slots[*i].length = Self::shared().length;
                Ok(quote!(#dest=#value;))
            }
            Op::Branch(test, yes, no) => {
                let (t, ty) = self.expr(test)?;
                ty.require(Word::Bool)?;
                let mut left = self.clone();
                let mut right = self.clone();
                left.refine(test, true)?;
                right.refine(test, false)?;
                let a = left.block(yes)?;
                let b = right.block(no)?;
                for i in 0..self.slots.len() {
                    if written(yes, i) || written(no, i) {
                        self.forget(i);
                        if self.slots[i].owner {
                            self.slots[i].length = Self::shared().length;
                        }
                        self.slots[i].value = Info::full(self.slots[i].value.ty);
                    }
                }
                for i in 0..3 {
                    self.used[i] |= left.used[i] || right.used[i];
                }
                Ok(quote!(if #t {#a} else {#b}))
            }
            Op::Return(e) => {
                let value = self.returned(e)?;
                Ok(quote!(return ::core::result::Result::Ok(#value);))
            }
            Op::Break if self.slots.iter().any(|s| s.counter) => Ok(quote!(break;)),
            _ => Err(invalid("invalid record control statement")),
        }
    }
}
