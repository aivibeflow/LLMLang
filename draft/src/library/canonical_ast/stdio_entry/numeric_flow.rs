//! Structural premises of the signed-decimal storage proof. All fragments
//! share a lexical environment, so the final comparison checks the actual
//! bindings across fragment boundaries too. No fragment is emitted as code.
use super::*;
use quote::quote;

pub(super) const OPERATORS: [(&[u8], &str); 4] =
    [(b"+", "add"), (b"-", "sub"), (b"*", "mul"), (b"/", "div")];

/// The direct-call slots on the wire use operator order. Only reorder
/// disjoint literal patterns, never guards or a catch-all arm.
pub(super) fn order_dispatch(block: &mut Block) -> Result<()> {
    #[derive(Default)]
    struct Dispatch(usize);
    impl VisitMut for Dispatch {
        fn visit_expr_match_mut(&mut self, m: &mut syn::ExprMatch) {
            visit_mut::visit_expr_match_mut(self, m);
            let Some((last, arms)) = m.arms.split_last_mut() else {
                return;
            };
            if arms.len() != OPERATORS.len() || !matches!(last.pat, syn::Pat::Wild(_)) {
                return;
            }
            let mut positions = Vec::new();
            for arm in arms.iter() {
                let syn::Pat::Lit(syn::ExprLit {
                    lit: syn::Lit::ByteStr(key),
                    ..
                }) = &arm.pat
                else {
                    return;
                };
                let Some(index) = OPERATORS.iter().position(|(op, _)| *op == key.value()) else {
                    return;
                };
                if arm.guard.is_some() || positions.contains(&index) {
                    return;
                }
                positions.push(index);
            }
            let original = arms.to_vec();
            for (index, arm) in positions.into_iter().zip(original) {
                arms[index] = arm
            }
            self.0 += 1;
        }
    }
    let mut check = Dispatch::default();
    check.visit_block_mut(block);
    if check.0 != 1 {
        return Err(invalid("ambiguous checked operator dispatch"));
    }
    Ok(())
}

fn append(src: syn::Ident, dst: syn::Ident) -> Stmt {
    parse_quote!(for &byte in #src {
        if let Err(_) = allocation::push(&mut #dst, byte) {return 1;}
    })
}

fn first_line(ok: syn::Ident, err: syn::Ident, capacity: usize) -> Vec<Stmt> {
    let extent = proc_macro2::Literal::usize_unsuffixed(capacity);
    let copy = append(parse_quote!(prior), parse_quote!(next));
    let extend = append(parse_quote!(bytes), parse_quote!(record));
    parse_quote! {
        let mut input = match operand::input() {
            Ok(file)=>file, Err(_)=>break 'record (None,invalid),
        };
        let mut record=match allocation::try_values(#capacity) {Some(owner)=>owner,None=>return 1,};
        let mut buffer=[0_u8;#extent];
        loop {
            let count=match operand::read(&mut input,&mut buffer) {
                Ok(#ok::Bytes(count))=>count, Ok(#ok::Eof)=>break,
                Err(#err::Interrupted)=>continue, _=>break 'record (None,invalid),
            };
            let chunk=&buffer[..count as USize];
            let delimiter=operand::slice_position(chunk,|&byte|byte==b'\n');
            let bytes=match delimiter {Some(end)=>&chunk[..end as USize],None=>chunk};
            let prior=allocation::prefix(&record);
            let capacity=allocation::capacity(&record);
            let length=slice::len(prior);
            if slice::len(bytes)>capacity-length {
                if capacity>(!0usize)/2usize {return 1;}
                let mut next=match allocation::try_values(capacity*2usize) {Some(owner)=>owner,None=>return 1,};
                #copy
                record=next;
            }
            #extend
            if let Some(_)=delimiter {break;}
        }
        let record=allocation::prefix(&record);
    }
}

fn signed_decimal() -> Vec<Stmt> {
    parse_quote! {
        let (digits,negative)=match token {
            [b'-',digits @ ..]=>(digits,true),
            [b'+',digits @ ..]=>(digits,false),
            digits=>(digits,false),
        };
        if operand::empty(digits) {break 'record (None,invalid);}
        for &byte in digits {
            if !operand::digit(byte) {break 'record (None,invalid);}
            let digit=(byte-b'0') as i64;
            let value=operand::and_then(operand::checked_mul(&*operand,10),|prefix|{
                if negative {operand::checked_sub(&prefix,digit)}
                else {operand::checked_add(&prefix,digit)}
            });
            let Some(value)=value else {break 'record (None,invalid);};
            *operand=value;
        }
    }
}

fn binary_expression() -> Vec<Stmt> {
    let convert = signed_decimal();
    let arms = OPERATORS.iter().map(|(op, _)| {
        let key = LitByteStr::new(op, proc_macro2::Span::call_site());
        quote!(#key=>call(left,right),)
    });
    parse_quote! {
        let mut tokens=operand::filter(operand::split(record, |&byte|byte==b' '||byte==b'\t'||byte==b'\r'), |token|!operand::empty(token));
        let (Some(left),Some(operator),Some(right),None)=(operand::advance(&mut tokens),operand::advance(&mut tokens),operand::advance(&mut tokens),operand::advance(&mut tokens)) else {break 'record (None,invalid);};
        let mut operands=[0_i64;2];
        for (operand,token) in operand::zip(operand::exclusive_cursor(&mut operands),[left,right]) {
            #(#convert)*
        }
        let [left,right]=operands;
        let value=match operator {#(#arms)* _=>break 'record (None,invalid),};
    }
}

fn signed_report() -> Block {
    parse_quote!({
        let mut magnitude = operand::magnitude(value);
        let mut start = slice::len(decimal) - 1;
        decimal[start] = b'\n';
        loop {
            start -= 1;
            decimal[start] = b'0' + (magnitude % 10) as u8;
            magnitude /= 10;
            if magnitude == 0 {
                break;
            }
        }
        if value < 0 {
            start -= 1;
            decimal[start] = b'-';
        }
        (&decimal[start..], 0)
    })
}

/// Select only a single repeated byte array in the given lexical scope. The
/// subsequent full match binds it to the actual read or decimal writes.
fn local_extent(block: &Block) -> Result<usize> {
    let mut lengths = block.stmts.iter().filter_map(|stmt| {
        let Stmt::Local(local) = stmt else { return None };
        let Expr::Repeat(array) = local.init.as_ref()?.expr.as_ref() else { return None };
        let Expr::Lit(syn::ExprLit { lit: syn::Lit::Int(value), .. }) = array.expr.as_ref()
        else {
            return None;
        };
        (value.suffix() == "u8").then_some(array.len.as_ref())
    });
    let (Some(Expr::Lit(syn::ExprLit { lit: syn::Lit::Int(n), .. })), None) =
        (lengths.next(), lengths.next())
    else {
        return Err(invalid("expected one literal local array extent"));
    };
    n.base10_parse().map_err(|_| invalid("invalid local array extent"))
}

pub(super) fn obligations(block: &Block) -> Result<(Block, NumericStorage)> {
    let Some(Stmt::Local(result)) = block.stmts.get(3) else {
        return Err(invalid("missing record scope"));
    };
    let Some(Expr::Block(syn::ExprBlock {
        label: Some(label), block: record, ..
    })) = result.init.as_ref().map(|i| i.expr.as_ref())
    else {
        return Err(invalid("expected labelled result"));
    };
    let storage = NumericStorage {
        read_capacity: local_extent(record)?,
        decimal_capacity: local_extent(block)?,
    };
    storage.validate()?;
    let decimal_extent = proc_macro2::Literal::usize_unsuffixed(storage.decimal_capacity);
    let (outcome, error) = super::super::ordinary_run_frame::source_results(block)
        .ok_or_else(|| invalid("missing numeric read patterns"))?;
    crate::check_hash(&outcome)?;
    crate::check_hash(&error)?;
    if outcome == error {
        return Err(invalid("ambiguous read types"));
    }
    let input = first_line(
        quote::format_ident!("Constant_{}", outcome),
        quote::format_ident!("Constant_{}", error),
        storage.read_capacity,
    );
    let apply = binary_expression();
    let report = signed_report();
    // The process contract, including the actual output bytes, is checked
    // against the selected program. Only immutable byte literals are data.
    let mut data = Vec::new();
    for stmt in block.stmts.iter().take(3) {
        let Stmt::Local(local) = stmt else {
            return Err(invalid("expected diagnostic binding"));
        };
        let Some(syn::LocalInit { expr, .. }) = &local.init else {
            return Err(invalid("missing diagnostic"));
        };
        let Expr::Reference(r) = expr.as_ref() else {
            return Err(invalid("expected borrowed diagnostic"));
        };
        let Expr::Index(i) = r.expr.as_ref() else {
            return Err(invalid("expected diagnostic slice"));
        };
        let Expr::Lit(syn::ExprLit {
            lit: syn::Lit::ByteStr(bytes),
            ..
        }) = i.expr.as_ref()
        else {
            return Err(invalid("expected diagnostic bytes"));
        };
        if !bytes.suffix().is_empty() {
            return Err(invalid("invalid diagnostic suffix"));
        }
        data.push(bytes);
    }
    let [bad, range, zero] = data.as_slice() else {
        return Err(invalid("missing diagnostics"));
    };
    let mut proof: Block = parse_quote!({
        let invalid=&#bad[..];
        let overflow=&#range[..];
        let zero_divisor=&#zero[..];
        let result='record:{
            #(#input)*
            #(#apply)*
            let diagnostic=match &value {
                Err(LlmlangError::DivisionByZero)=>zero_divisor,
                Err(LlmlangError::InvalidInput)=>invalid,
                _=>overflow,
            };
            (match value {Ok(v)=>Some(v),Err(_)=>None},diagnostic)
        };
        let mut decimal=[0_u8;#decimal_extent];
        let (output,status)=match result {
            (Some(value),_)=>#report
            (None,diagnostic)=>(diagnostic,1),
        };
        let mut stream=match if status==0 {operand::output()} else {operand::error_output()} {
            Ok(file)=>file,Err(_)=>return 1,
        };
        match operand::write(&mut stream,output) {Ok(())=>status,Err(_)=>1,}
    });
    struct Label(syn::Lifetime);
    impl VisitMut for Label {
        fn visit_lifetime_mut(&mut self, l: &mut syn::Lifetime) {
            *l = self.0.clone();
        }
    }
    Label(label.name.clone()).visit_block_mut(&mut proof);
    Ok((proof, storage))
}
