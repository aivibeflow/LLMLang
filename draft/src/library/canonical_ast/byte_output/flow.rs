//! Check one buffer operation at a time. Only a declaration in the outer
//! block extends the environment for the next step. Match arms, branches
//! and loops keep their own bindings, including any shadowed names.
use super::super::lexical::lexical_form;
use crate::{invalid, Result};
use quote::ToTokens;
use syn::{parse_quote, Block, Expr, Ident, Pat, Path, Stmt};

struct Flow<'a> {
    remaining: std::slice::Iter<'a, Stmt>,
    names: Vec<Ident>,
    roles: Vec<Ident>,
}

fn binding(stmt: &Stmt) -> Option<Ident> {
    let Stmt::Local(local) = stmt else {
        return None;
    };
    let pattern = match &local.pat {
        Pat::Type(typed) => typed.pat.as_ref(),
        pattern => pattern,
    };
    let Pat::Ident(name) = pattern else {
        return None;
    };
    Some(name.ident.clone())
}

impl<'a> Flow<'a> {
    fn step(&mut self, expected: Stmt) -> Result<()> {
        let reject = || invalid("changed output measurement, reservation, ownership or byte order");
        let actual = self.remaining.next().ok_or_else(reject)?;
        let form = |stmt: &Stmt, names: &[Ident]| {
            let block = Block {
                brace_token: Default::default(),
                stmts: vec![stmt.clone()],
            };
            lexical_form(block, names.to_vec()).ok_or_else(reject)
        };
        if form(actual, &self.names)? != form(&expected, &self.roles)? {
            return Err(reject());
        }
        if let Some(role) = binding(&expected) {
            self.names.push(binding(actual).ok_or_else(reject)?);
            self.roles.push(role);
        }
        Ok(())
    }

    fn finish(&mut self, result: Expr) -> Result<()> {
        self.step(Stmt::Expr(result, None))?;
        if self.remaining.next().is_some() {
            return Err(invalid("unexpected operation after output result"));
        }
        Ok(())
    }
}

fn check(
    source: &str,
    parameters: Vec<Ident>,
    inspect: impl FnOnce(&mut Flow<'_>) -> Result<()>,
) -> Result<String> {
    let block: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid bounded output syntax"))?;
    inspect(&mut Flow {
        remaining: block.stmts.iter(),
        names: parameters.clone(),
        roles: parameters,
    })?;
    Ok(block.to_token_stream().to_string())
}

fn push(byte: Expr, failure: Expr) -> Stmt {
    parse_quote! {
        if let Err(_) = allocation::push(&mut output, #byte) { return #failure; }
    }
}

pub(super) fn echo(source: &str, [acquire, send, combine]: [Path; 3]) -> Result<String> {
    check(source, vec![parse_quote!(args)], |flow| {
        // Reserve exactly one extra byte, then append before acquiring the stream.
        flow.step(parse_quote! {
            let mut output = match #combine(args, b' ', 1usize) {
                Ok(owner) => owner,
                Err(_) => return 1,
            };
        })?;
        flow.step(push(parse_quote!(b'\n'), parse_quote!(1)))?;
        flow.step(parse_quote! {
            let mut stream = match #acquire() {
                Ok(file) => file,
                Err(_) => return 1,
            };
        })?;
        flow.finish(parse_quote! {
            match #send(&mut stream, allocation::prefix(&output)) {
                Ok(()) => 0,
                Err(_) => 1,
            }
        })
    })
}

fn measure(flow: &mut Flow<'_>) -> Result<()> {
    flow.step(parse_quote!(let maximum: USize = !0usize;))?;
    flow.step(parse_quote!(let mut capacity = spare;))?;
    flow.step(parse_quote!(let mut previous = false;))?;
    flow.step(parse_quote! {
        for value in values {
            if previous {
                if capacity == maximum { return Err(1u8); }
                capacity = capacity + 1;
            }
            let count = slice::len(value);
            if count > maximum - capacity { return Err(1u8); }
            capacity = capacity + count;
            previous = true;
        }
    })
}

fn reserve(flow: &mut Flow<'_>) -> Result<()> {
    flow.step(
        parse_quote!(let reservation: Option<Allocation<U8>> = allocation::try_values(capacity);),
    )?;
    flow.step(parse_quote! {
        let mut output = match reservation {
            Some(owner) => owner,
            None => return Err(2u8),
        };
    })
}

fn fill(flow: &mut Flow<'_>) -> Result<()> {
    let separator = push(parse_quote!(separator), parse_quote!(Err(3u8)));
    let byte = push(parse_quote!(byte), parse_quote!(Err(3u8)));
    flow.step(parse_quote!(previous = false;))?;
    flow.step(parse_quote! {
        for value in values {
            if previous { #separator }
            for &byte in value { #byte }
            previous = true;
        }
    })
}

pub(super) fn join(source: &str) -> Result<String> {
    let parameters = vec![
        parse_quote!(values),
        parse_quote!(separator),
        parse_quote!(spare),
    ];
    check(source, parameters, |flow| {
        measure(flow)?;
        reserve(flow)?;
        fill(flow)?;
        flow.finish(parse_quote!(Ok(output)))
    })
}

fn decimal_suffix(flow: &mut Flow<'_>) -> Result<()> {
    flow.step(parse_quote!(let negative = errno < 0;))?;
    flow.step(parse_quote! {
        let mut magnitude = if negative { (-(errno + 1)) as U64 + 1u64 } else { errno as U64 };
    })?;
    flow.step(parse_quote!(let mut scratch = [0u8; 19];))?;
    flow.step(parse_quote!(let mut start: USize = 19;))?;
    flow.step(parse_quote! {
        loop {
            start = start - 1;
            scratch[start] = b'0' + (magnitude % 10u64) as U8;
            magnitude = magnitude / 10u64;
            if magnitude == 0 { break; }
        }
    })
}

fn output_extent(flow: &mut Flow<'_>) -> Result<()> {
    flow.step(parse_quote!(let sign: USize = if negative { 1 } else { 0 };))?;
    flow.step(
        parse_quote!(let required = slice::len(prefix) + sign + (19 - start) + slice::len(suffix);),
    )?;
    flow.step(parse_quote!(if slice::len(dst) < required {
        return 0usize;
    }))
}

fn store(byte: Expr) -> Vec<Stmt> {
    parse_quote! {
        dst[position] = #byte;
        position = position + 1;
    }
}

fn copy(segment: Expr) -> Stmt {
    let writes = store(parse_quote!(byte));
    parse_quote!(for &byte in #segment { #(#writes)* })
}

pub(super) fn errno(source: &str) -> Result<String> {
    check(
        source,
        vec![parse_quote!(errno), parse_quote!(dst)],
        |flow| {
            flow.step(parse_quote!(let prefix = b"Error: Kernel(Errno(";))?;
            flow.step(parse_quote!(let suffix = b"))\n";))?;
            decimal_suffix(flow)?;
            output_extent(flow)?;
            flow.step(parse_quote!(let mut position: USize = 0;))?;
            flow.step(copy(parse_quote!(prefix)))?;
            let sign = store(parse_quote!(b'-'));
            flow.step(parse_quote!(if negative { #(#sign)* }))?;
            flow.step(copy(parse_quote!(&scratch[start..])))?;
            flow.step(copy(parse_quote!(suffix)))?;
            flow.finish(parse_quote!(position))
        },
    )
}
