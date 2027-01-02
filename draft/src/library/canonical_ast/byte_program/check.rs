//! Abstract execution over unsigned words. Retain distances to immutable
//! bounds while following a loop and branch. Mutable outer scalars lose
//! their ranges at loop entry, except for protected induction variables.
mod records;
use super::{name, Expr as E, Op, Word};
use crate::{invalid, Result};
use proc_macro2::TokenStream;
use quote::quote;

#[derive(Clone, Copy)]
pub(super) struct Info {
    ty: Word,
    lo: u64,
    hi: u64,
    // Guaranteed divisor (zero only for constant zero).
    multiple: u64,
    length_of: Option<usize>,
    // The difference bound - value is in [min, max].
    distance: Option<(usize, u64, u64)>,
}

impl Info {
    fn full(ty: Word) -> Self {
        Self {
            ty,
            lo: 0,
            hi: ty.max(),
            multiple: 1,
            length_of: None,
            distance: None,
        }
    }

    fn fixed(ty: Word, n: u64) -> Self {
        Self {
            lo: n,
            hi: n,
            multiple: n,
            ..Self::full(ty)
        }
    }

    pub(super) fn require(self, ty: Word) -> Result<()> {
        if self.ty != ty {
            return Err(invalid("byte program type mismatch"));
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Slot {
    value: Info,
    mutable: bool,
    // For buffers only, indexed elements never inherit length facts.
    length: Option<Info>,
    counter: bool,
    owner: bool,
}

impl Slot {
    fn scalar(value: Info, mutable: bool) -> Self {
        Self {
            value,
            mutable,
            length: None,
            counter: false,
            owner: false,
        }
    }
}

#[derive(Clone)]
pub(super) struct Checker {
    slots: Vec<Slot>,
    stack_bytes: usize,
    record: bool,
    result: Option<Word>,
    facts: Vec<records::Fact>,
    pub(super) vectors: Option<[Option<syn::Ident>; 3]>,
    used: [bool; 3],
    pub(super) allow_calls: bool,
}

fn bounds() -> crate::Error {
    invalid("byte program cannot establish unsigned arithmetic bounds")
}

impl Checker {
    pub(super) fn new(writable: bool) -> Self {
        let slots = (0..2)
            .map(|id| Slot {
                length: Some(Info {
                    hi: i64::MAX as u64,
                    length_of: Some(id),
                    ..Info::full(Word::Usize)
                }),
                ..Slot::scalar(Info::full(Word::U8), id == 1 && writable)
            })
            .collect();
        Self {
            slots,
            stack_bytes: 0,
            record: false,
            result: Some(Word::Bool),
            facts: vec![],
            vectors: None,
            used: [false; 3],
            allow_calls: false,
        }
    }

    fn slot(&self, i: usize) -> Result<Slot> {
        self.slots
            .get(i)
            .copied()
            .ok_or_else(|| invalid("unbound byte program slot"))
    }

    fn buffer(&self, i: usize) -> Result<()> {
        let slot = self.slot(i)?;
        if slot.length.is_none() {
            return Err(invalid("expected byte buffer"));
        }
        slot.value.require(Word::U8)
    }

    fn index(&self, i: usize, index: &E) -> Result<TokenStream> {
        let len = self
            .slot(i)?
            .length
            .ok_or_else(|| invalid("expected indexed storage"))?;
        let (at, value) = self.expr(index)?;
        value.require(Word::Usize)?;
        if value.hi >= len.lo
            && !self.ordered(index, &E::Length(i), true)
            && !value.distance.is_some_and(|(bound, min, _)| {
                min > 0 && self.slots[bound].value.length_of == Some(i)
            })
        {
            return Err(invalid(format!(
                "byte program index is not proved in bounds for slot {i}"
            )));
        }
        let array = name(i);
        Ok(quote!(#array[(#at) as usize]))
    }

    fn refine(&mut self, condition: &E, truth: bool) -> Result<()> {
        let E::Binary(op, left, right) = condition else {
            return Ok(());
        };
        if (op == "||" && !truth) || (op == "&&" && truth) {
            self.refine(left, truth)?;
            return self.refine(right, truth);
        }
        // On the disjunctive path the right operand may never execute.
        // It was checked under its short-circuit guard by expr().
        if op == "&&" || op == "||" {
            return Ok(());
        }
        let right_info = self.expr(right)?.1;
        let mut info = self.expr(left)?.1;
        self.relation(op, left, right, truth)?;
        let id = match left.as_ref() {
            E::Read(id) => Some(*id),
            E::Length(_) => None,
            _ => return Ok(()),
        };
        match (op.as_str(), truth) {
            (">", false) | ("<=", true) => info.hi = info.hi.min(right_info.hi),
            ("!=", false) | ("==", true) => {
                info.lo = info.lo.max(right_info.lo);
                info.hi = info.hi.min(right_info.hi);
            }
            ("<", true) | (">=", false) => {
                info.hi = info
                    .hi
                    .min(right_info.hi.checked_sub(1).ok_or_else(bounds)?);
                if let E::Read(bound) = right.as_ref() {
                    if !self.slot(*bound)?.mutable {
                        info.distance = Some((*bound, 1, right_info.hi));
                    }
                }
            }
            (">", true) | ("<=", false) if self.record => {
                info.lo = info
                    .lo
                    .max(right_info.lo.checked_add(1).ok_or_else(bounds)?);
            }
            (">=", true) | ("<", false) => {
                info.lo = info.lo.max(right_info.lo);
                if let (Some((a, min, max)), Some((b, _, gap))) =
                    (info.distance, right_info.distance)
                {
                    if a == b {
                        info.distance = Some((a, min, max.min(gap)));
                    }
                }
            }
            _ => return Ok(()),
        }
        if info.lo > info.hi || info.distance.is_some_and(|(_, min, max)| min > max) {
            return Err(bounds());
        }
        if let Some(i) = id {
            self.slots[i].value = info;
        }
        if self.record {
            if let E::Length(i) = left.as_ref() {
                if self.slot(*i)?.owner {
                    // Only lower bounds survive an append. The new owner may
                    // have a different length after replacement.
                    self.slots[*i].length.as_mut().ok_or_else(bounds)?.lo = info.lo;
                }
            }
        }
        if let Some(i) = info.length_of {
            let len = self.slots[i].length.as_mut().ok_or_else(bounds)?;
            len.lo = len.lo.max(info.lo);
            len.hi = len.hi.min(info.hi);
        }
        Ok(())
    }

    pub(super) fn expr(&self, e: &E) -> Result<(TokenStream, Info)> {
        // A mutating invocation can only appear on a boolean control path,
        // never under an index, arithmetic operand or other outstanding loan.
        if self.allow_calls
            && !matches!(e, E::Invoke(_) | E::Not(_))
            && !matches!(e, E::Binary(op, ..) if op == "&&" || op == "||")
        {
            let mut no_calls = self.clone();
            no_calls.allow_calls = false;
            return no_calls.expr(e);
        }
        Ok(match e {
            E::CompareBytes(equal, a, b) => {
                if !self.record {
                    return Err(bounds());
                }
                let (x, y) = (self.bytes(a)?, self.bytes(b)?);
                let op = if *equal { quote!(==) } else { quote!(!=) };
                (quote!((#x #op #y)), Info::full(Word::Bool))
            }
            E::Order(op, call) => {
                if !super::refusal::comparator(&call.reference)
                    || super::records::tag(&call.signature.result)? != "i32"
                    || !matches!(op.as_str(), "<" | ">" | "<=" | ">=" | "==" | "!=")
                {
                    return Err(invalid("invalid byte ordering comparison"));
                }
                let test = self.call(call)?;
                let operator: TokenStream = op.parse().map_err(|_| bounds())?;
                (quote!((#test #operator 0i32)), Info::full(Word::Bool))
            }
            E::Shared(call) => (
                self.call(call)?,
                Info::full(super::records::scalar(&call.signature.result)?),
            ),
            E::Number(ty, n) => {
                if *n > ty.max() {
                    return Err(bounds());
                }
                let t = ty.rust();
                let b = *n == 1;
                let token = if *ty == Word::Bool {
                    quote!(#b)
                } else {
                    quote!((#n as #t))
                };
                (token, Info::fixed(*ty, *n))
            }
            E::EqualBytes(i, j) => {
                self.buffer(*i)?;
                self.buffer(*j)?;
                let (a, b) = (name(*i), name(*j));
                (quote!((&#a[..] == &#b[..])), Info::full(Word::Bool))
            }
            E::Invoke(call) => {
                call.reference.validate()?;
                self.buffer(call.input)?;
                self.buffer(call.output)?;
                if self.record
                    || !self.allow_calls
                    || call.input == call.output
                    || !self.slot(call.output)?.mutable
                    || !crate::canonical_ast::byte_program::refusal::admitted(&call.reference.required_contract_hash)
                {
                    return Err(invalid("invalid checked byte call roles or contract"));
                }
                let (a, b) = (name(call.input), name(call.output));
                let target = quote::format_ident!("llmlang_source_{}", call.reference.impl_hash);
                (
                    quote!(#target(&#a[..], &mut #b[..])?),
                    Info::full(Word::Bool),
                )
            }
            E::Read(i) => {
                let slot = self.slot(*i)?;
                if slot.length.is_some() {
                    return Err(invalid("buffer used as a word"));
                }
                let mut value = slot.value;
                if !slot.mutable && value.distance.is_none() {
                    value.distance = Some((*i, 0, 0));
                }
                let local = name(*i);
                (quote!(#local), value)
            }
            E::Length(i) => {
                let buf = name(*i);
                (
                    quote!((<[_]>::len(&#buf[..]) as u64)),
                    self.slot(*i)?.length.ok_or_else(bounds)?,
                )
            }
            E::Index(i, at) => (self.index(*i, at)?, self.slot(*i)?.value),
            E::Not(x) => {
                let (x, value) = self.expr(x)?;
                (quote!((!#x)), Info::full(value.ty))
            }
            E::Cast(ty, x) => {
                let (x, value) = self.expr(x)?;
                if value.ty == Word::Bool || *ty == Word::Bool {
                    return Err(bounds());
                }
                let t = ty.rust();
                let mut result = Info::full(*ty);
                if value.hi <= ty.max() {
                    result.lo = value.lo;
                    result.hi = value.hi;
                }
                (quote!((#x as #t)), result)
            }
            E::Select(test, left, right) => {
                let (condition, ty) = self.expr(test)?;
                ty.require(Word::Bool)?;
                let branch = |arm, truth| {
                    let mut scope = self.clone();
                    scope.refine(test, truth)?;
                    scope.expr(arm)
                };
                let (a, x) = branch(left, true)?;
                let (b, y) = branch(right, false)?;
                x.require(y.ty)?;
                (
                    quote!((if #condition { #a } else { #b })),
                    Info {
                        lo: x.lo.min(y.lo),
                        hi: x.hi.max(y.hi),
                        ..Info::full(x.ty)
                    },
                )
            }
            E::Binary(op, left, right) => {
                let (a, x) = self.expr(left)?;
                let (b, y) = if self.record && matches!(op.as_str(), "||" | "&&") {
                    let mut next = self.clone();
                    next.refine(left, op == "&&")?;
                    next.expr(right)?
                } else {
                    self.expr(right)?
                };
                let ty = if op == "-" && self.ordered(right, left, false) && x.ty != Word::Bool {
                    x.require(y.ty)?;
                    Info {
                        hi: x.hi,
                        ..Info::full(x.ty)
                    }
                } else {
                    binary(op, x, y)?
                };
                // Only operators explicitly checked by binary can be emitted.
                let operator: TokenStream = op.parse().map_err(|_| bounds())?;
                (quote!((#a #operator #b)), ty)
            }
        })
    }

    fn provider(&mut self, index: usize) -> Result<syn::Ident> {
        self.used[index] = true;
        self.vectors
            .as_ref()
            .and_then(|symbols| symbols[index].clone())
            .ok_or_else(|| invalid("missing byte vector operation"))
    }

    fn owner(&self, id: usize) -> Result<syn::Ident> {
        if !self.slot(id)?.owner {
            return Err(invalid("expected owned byte vector"));
        }
        Ok(name(id))
    }

    pub(super) fn owner_result(&self, value: &E) -> Result<syn::Ident> {
        let E::Read(i) = value else {
            return Err(bounds());
        };
        if self.vectors.as_ref().is_none_or(|symbols| symbols.each_ref().map(Option::is_some) != self.used) {
            return Err(invalid("unreferenced byte vector provider"));
        }
        self.owner(*i)
    }

    fn bytes(&self, input: &super::Bytes) -> Result<TokenStream> {
        match input {
            super::Bytes::Slice(i, a, b) if self.record => self.slice(*i, a, b),
            super::Bytes::Slice(..) => return Err(bounds()),
            super::Bytes::Literal(bytes) => {
                let literal = proc_macro2::Literal::byte_string(bytes);
                Ok(quote!(#literal))
            }
            super::Bytes::Buffer(i) => {
                self.buffer(*i)?;
                let id = name(*i);
                Ok(quote!(&#id[..]))
            }
        }
    }

    pub(super) fn block(&mut self, ops: &[Op]) -> Result<TokenStream> {
        let mut tokens = TokenStream::new();
        for op in ops {
            let id = name(self.slots.len());
            let mutability = |m: bool| m.then(|| quote!(mut));
            let code = match op {
                Op::View(_)
                | Op::Branch(..)
                | Op::Return(_)
                | Op::Own(..)
                | Op::Replace(..)
                | Op::Break => self.control(op)?,
                Op::CloneBytes(input) => {
                    let clone = self.provider(0)?;
                    let arg = self.bytes(input)?;
                    // Owners can grow. Never retain a length alias or index
                    // proof across a mutating provider call.
                    self.slots.push(Slot {
                        owner: true,
                        length: Some(Info {
                            hi: i64::MAX as u64,
                            ..Info::full(Word::Usize)
                        }),
                        ..Slot::scalar(Info::full(Word::U8), true)
                    });
                    quote!(let mut #id=#clone::<u8>(#arg);)
                }
                Op::Extend(i, input) => {
                    if !self.slot(*i)?.mutable
                        || matches!(input,super::Bytes::Buffer(j)|super::Bytes::Slice(j,..) if i==j)
                    {
                        return Err(invalid("aliased vector extension"));
                    }
                    let extend = self.provider(1)?;
                    let dest = self.owner(*i)?;
                    let arg = self.bytes(input)?;
                    if matches!(input, super::Bytes::Slice(..)) {
                        // A window endpoint may read the previous destination
                        // length. Evaluate it before taking the exclusive loan.
                        quote!({let part = #arg; #extend::<u8>(&mut #dest,part);})
                    } else {
                        quote!(#extend::<u8>(&mut #dest,#arg);)
                    }
                }
                Op::Push(i, value) => {
                    if !self.slot(*i)?.mutable {
                        return Err(bounds());
                    }
                    let push = self.provider(2)?;
                    let dest = self.owner(*i)?;
                    let (item, ty) = self.expr(value)?;
                    ty.require(Word::U8)?;
                    quote!({let byte=#item; #push::<u8>(&mut #dest,byte);})
                }
                Op::ReturnCopyIf(condition, input) => {
                    if self.record && self.result.is_some() {
                        return Err(bounds());
                    }
                    let clone = self.provider(0)?;
                    let arg = self.bytes(input)?;
                    self.allow_calls = true;
                    let (test, ty) = self.expr(condition)?;
                    self.allow_calls = false;
                    ty.require(Word::Bool)?;
                    if self.record {
                        self.refine(condition, false)?;
                    }
                    quote!(if #test {return ::core::result::Result::Ok(#clone::<u8>(#arg));})
                }
                Op::Let(m, expr) => {
                    let (init, value) = match expr {
                        E::Shared(call) => (
                            self.emit_call(call, true)?,
                            Info::full(super::records::scalar(&call.signature.result)?),
                        ),
                        _ => self.expr(expr)?,
                    };
                    let mode = mutability(*m);
                    self.slots.push(Slot::scalar(value, *m));
                    quote!(let #mode #id = #init;)
                }
                Op::Array(m, _) | Op::Repeat(m, _, _) => {
                    let (values, count) = match op {
                        Op::Array(_, values) => (values.as_slice(), values.len()),
                        Op::Repeat(_, value, count) => (std::slice::from_ref(value), *count),
                        _ => unreachable!(),
                    };
                    let mut items = Vec::new();
                    let ty = self.expr(values.first().ok_or_else(bounds)?)?.1.ty;
                    for value in values {
                        let (item, info) = self.expr(value)?;
                        info.require(ty)?;
                        items.push(item);
                    }
                    if count == 0 || count > super::super::LOCAL_ARRAY_ELEMENTS {
                        return Err(bounds());
                    }
                    self.stack_bytes += count * (ty.bits() as usize).div_ceil(8);
                    if self.stack_bytes > 32768 {
                        return Err(invalid("byte program local array budget exceeded"));
                    }
                    self.slots.push(Slot {
                        length: Some(Info::fixed(Word::Usize, count as u64)),
                        ..Slot::scalar(Info::full(ty), *m)
                    });
                    let mode = mutability(*m);
                    if matches!(op, Op::Repeat(..)) {
                        let item = &items[0];
                        quote!(let #mode #id = [#item; #count];)
                    } else {
                        quote!(let #mode #id = [#(#items),*];)
                    }
                }
                Op::Set(i, rhs) | Op::Store(i, _, rhs) => {
                    let slot = self.slot(*i)?;
                    if !slot.mutable || slot.counter || slot.owner {
                        return Err(invalid("immutable byte program destination"));
                    }
                    let (value, info) = self.expr(rhs)?;
                    info.require(slot.value.ty)?;
                    let place = match op {
                        Op::Store(_, index, _) => self.index(*i, index)?,
                        _ if slot.length.is_none() => {
                            self.forget(*i);
                            self.slots[*i].value = info;
                            let slot = name(*i);
                            quote!(#slot)
                        }
                        _ => return Err(bounds()),
                    };
                    quote!(#place = #value;)
                }
                Op::ExitIf(condition, result) => {
                    if !self.record && self.vectors.is_some() {
                        return Err(bounds());
                    }
                    let (test, ty) = self.expr(condition)?;
                    ty.require(Word::Bool)?;
                    let value = self.returned(result)?;
                    self.refine(condition, false)?;
                    quote!(if #test { return ::core::result::Result::Ok(#value); })
                }
                Op::Count(i, bound, step, body) => {
                    let slot = self.slot(*i)?;
                    slot.value.require(Word::Usize)?;
                    if !slot.mutable || slot.counter || slot.length.is_some() || *step == 0 {
                        return Err(invalid("invalid byte loop counter"));
                    }
                    let (end, limit) = self.expr(bound)?;
                    limit.require(Word::Usize)?;
                    let bound_id = match bound {
                        E::Number(..) => None,
                        E::Read(n) if !self.slot(*n)?.mutable => Some(*n),
                        _ => return Err(invalid("loop bound must be immutable")),
                    };
                    // Both endpoints are multiples of the nonzero stride.
                    // The step therefore cannot overshoot the bound.
                    if slot.value.multiple % step != 0
                        || limit.multiple % step != 0
                        || limit.hi < *step
                        || slot.value.lo > limit.hi - step
                    {
                        return Err(invalid("unproved byte loop stride"));
                    }
                    let mut inner = self.clone();
                    inner.facts.clear();
                    for s in &mut inner.slots {
                        if s.owner {
                            s.length = Self::shared().length;
                        }
                        if s.mutable && !s.counter && s.length.is_none() {
                            s.value = Info::full(s.value.ty);
                        }
                    }
                    inner.slots[*i].counter = true;
                    inner.slots[*i].value = Info {
                        lo: slot.value.lo,
                        hi: limit.hi - step,
                        multiple: *step,
                        distance: bound_id.map(|n| (n, *step, limit.hi)),
                        ..Info::full(Word::Usize)
                    };
                    let nested = inner.block(body)?;
                    self.used = inner.used;
                    self.facts.clear();
                    // Preserve immutable facts, forget every scalar written in
                    // a loop, including facts tied to loop-local bindings.
                    for (index, s) in self.slots.iter_mut().enumerate() {
                        if index == *i || written(body, index) {
                            if s.owner {
                                s.length = Self::shared().length;
                            }
                            s.value = Info::full(s.value.ty);
                        }
                    }
                    let counter = name(*i);
                    let stride = *step;
                    quote!(while #counter < #end { #nested #counter += #stride; })
                }
            };
            tokens.extend(code);
        }
        Ok(tokens)
    }
}

fn written(ops: &[Op], id: usize) -> bool {
    ops.iter().any(|op| match op {
        Op::Branch(_, a, b) => written(a, id) || written(b, id),
        Op::Set(i, _) | Op::Replace(i, _) => *i == id,
        Op::Count(i, _, _, body) => *i == id || written(body, id),
        _ => false,
    })
}

fn binary(op: &str, x: Info, y: Info) -> Result<Info> {
    if matches!(op, "<<" | ">>") {
        if x.ty == Word::Bool || y.ty == Word::Bool || y.hi >= x.ty.bits() as u64 {
            return Err(bounds());
        }
        let mut result = Info::full(x.ty);
        if op == ">>" {
            result.hi = x.hi >> y.lo;
        }
        return Ok(result);
    }
    x.require(y.ty)?;
    let mut out = Info::full(x.ty);
    match op {
        "==" | "!=" => return Ok(Info::full(Word::Bool)),
        "||" | "&&" => {
            x.require(Word::Bool)?;
            return Ok(out);
        }
        _ if x.ty == Word::Bool => return Err(bounds()),
        ">" | ">=" | "<" | "<=" => return Ok(Info::full(Word::Bool)),
        "|" | "^" => {}
        "&" => out.hi = x.hi.min(y.hi),
        "+" => {
            out.hi = x.hi.checked_add(y.hi).ok_or_else(bounds)?;
            out.lo = x.lo.checked_add(y.lo).ok_or_else(bounds)?;
            if let Some((bound, min, max)) = x.distance {
                if min >= y.hi {
                    out.distance =
                        Some((bound, min - y.hi, max.checked_sub(y.lo).ok_or_else(bounds)?));
                }
            }
        }
        "-" => {
            if let (Some((a, lo, hi)), Some((b, min, max))) = (x.distance, y.distance) {
                if a == b && min >= hi {
                    out.lo = min - hi;
                    out.hi = max.checked_sub(lo).ok_or_else(bounds)?;
                    if out.hi > out.ty.max() {
                        return Err(bounds());
                    }
                    return Ok(out);
                }
            }
            out.lo = x.lo.checked_sub(y.hi).ok_or_else(bounds)?;
            out.hi = x.hi.checked_sub(y.lo).ok_or_else(bounds)?;
            if let Some((bound, min, max)) = x.distance {
                out.distance = Some((
                    bound,
                    min.checked_add(y.lo).ok_or_else(bounds)?,
                    max.checked_add(y.hi).ok_or_else(bounds)?,
                ));
            }
        }
        "*" => {
            out.hi = x.hi.checked_mul(y.hi).ok_or_else(bounds)?;
            out.lo = x.lo.checked_mul(y.lo).ok_or_else(bounds)?;
            if y.lo == y.hi {
                out.multiple = y.lo;
            }
        }
        "/" if y.lo > 0 => {
            out.lo = x.lo / y.hi;
            out.hi = x.hi / y.lo;
        }
        "%" if y.lo > 0 => out.hi = x.hi.min(y.hi - 1),
        _ => return Err(bounds()),
    }
    if out.hi > out.ty.max() {
        return Err(bounds());
    }
    Ok(out)
}
