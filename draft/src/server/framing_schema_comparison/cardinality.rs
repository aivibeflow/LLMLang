//! Partial U018 projection of archive field cardinality and punctuation.
use super::{first_loop, validation, Package, Result};
use crate::{bootstrap_path::CONTRACT, callable_source, framing_json_comparison::EMITTER};
use llmlang_spg::canonical_ast::{ScalarBody, ScalarType};
use quote::{quote, ToTokens};
use syn::{Expr, LitBool, Stmt};

/// Check the two archived punctuation branches and preserve the literal bare-output flag.
fn bare_output(block: &syn::Block) -> Result<LitBool> {
    let [.., open, Stmt::Expr(Expr::While(outer), None), close, _, _] = block.stmts.as_slice()
    else {
        return Err(validation("missing schema punctuation boundaries"));
    };
    let scan = first_loop(&outer.body)?;
    let Some(Stmt::Expr(Expr::If(matching), None)) = scan.body.stmts.get(8) else {
        return Err(validation("missing matching field branch"));
    };
    let Some(first) = matching.then_branch.stmts.get(1) else {
        return Err(validation("missing first field punctuation"));
    };
    let [.., finish, _] = outer.body.stmts.as_slice() else {
        return Err(validation("missing final field punctuation"));
    };
    let finish_expected = quote! {
        if count == 0 {
            if mode == 1 { return stdlib::to_vec(&b""[..]); }
            if mode == 2 || mode == 4 || mode == 5 {
                if wrote { stdlib::push_value(output, b','); }
                wrote = true;
                last = name;
                output = call(#EMITTER, #CONTRACT, name, &output[..]);
                if slice::len(output) == 0 { return output; }
                stdlib::push_value(output, b':');
                match mode {
                    2 => stdlib::extend_from_slice(output, b"[]"),
                    4 => stdlib::push_value(output, b'0'),
                    _ => stdlib::extend_from_slice(output, b"\"recorded\""),
                }
            }
        } else {
            if mode == 2 || mode == 3 { stdlib::push_value(output, b']'); }
            if kind == 5 || kind == 6 { stdlib::push_value(output, b'}'); }
        }
    };
    if finish.to_token_stream().to_string() != finish_expected.to_string() {
        return Err(validation("changed renderer field completion"));
    }
    for bare in [false, true].map(|flag| LitBool::new(flag, proc_macro2::Span::call_site())) {
        let first_expected = quote! {
            if count == 0 && !#bare {
                if last == name { return stdlib::to_vec(&b""[..]); }
                if wrote { stdlib::push_value(output, b','); }
                wrote = true;
                last = name;
                output = call(#EMITTER, #CONTRACT, name, &output[..]);
                if slice::len(output) == 0 { return output; }
                stdlib::push_value(output, b':');
                if mode == 2 || mode == 3 { stdlib::push_value(output, b'['); }
                if kind == 5 || kind == 6 { stdlib::push_value(output, b'{'); }
            } else if count != 0 {
                if mode != 2 && mode != 3 && kind != 5 && kind != 6 { return stdlib::to_vec(&b""[..]); }
                stdlib::push_value(output, b',');
            }
        };
        if first.to_token_stream().to_string() == first_expected.to_string()
            && open.to_token_stream().to_string() == quote!(if !#bare { stdlib::push_value(output, b'{'); }).to_string()
            && close.to_token_stream().to_string() == quote!(if !#bare { stdlib::push_value(output, b'}'); }).to_string()
        {
            return Ok(bare);
        }
    }
    Err(validation("changed renderer first field punctuation or bare-output flag"))
}

/// Project ordered output actions as four-bit trace symbols under the checked source guards.
fn project(package: &Package, block: &syn::Block) -> Result<(bool, [ScalarBody; 2])> {
    let bare = bare_output(block)?;
    let project = |signature, source: proc_macro2::TokenStream| {
        let signature = llmlang_spg::parse_function_signature(&package.manifest, signature)
            .map_err(validation)?;
        callable_source::project_with_imports(
            package, signature, &source.to_string(), &Default::default(),
        )
    };
    // 1 comma, 2 name, 3 colon, 4/5 array/object open, 6/7 array/object
    // close, 8 empty array, 9 zero, 10 recorded string. None is refusal.
    let start = project(
        "(count: Usize, mode: U8, kind: U8, wrote: Bool, same_name: Bool, name_ok: Bool) -> Option<Usize>",
        quote!({
            let mut trace = 0usize;
            if count == 0 && !#bare {
                if same_name { return None; }
                if wrote { trace = 1; }
                if !name_ok { return None; }
                trace = trace * 16 + 2;
                trace = trace * 16 + 3;
                if mode == 2 || mode == 3 { trace = trace * 16 + 4; }
                if kind == 5 || kind == 6 { trace = trace * 16 + 5; }
            } else {
                if count != 0 {
                    if mode != 2 && mode != 3 && kind != 5 && kind != 6 { return None; }
                    trace = 1;
                }
            }
            Some(trace)
        }),
    )?;
    let finish = project(
        "(count: Usize, mode: U8, kind: U8, wrote: Bool, name_ok: Bool) -> Option<Usize>",
        quote!({
            let mut trace = 0usize;
            if count == 0 {
                if mode == 1 { return None; }
                if mode == 2 || mode == 4 || mode == 5 {
                    if wrote { trace = 1; }
                    if !name_ok { return None; }
                    trace = trace * 16 + 2;
                    trace = trace * 16 + 3;
                    if mode == 2 { trace = trace * 16 + 8; }
                    else {
                        if mode == 4 { trace = trace * 16 + 9; }
                        else { trace = trace * 16 + 10; }
                    }
                }
            } else {
                if mode == 2 || mode == 3 { trace = 6; }
                if kind == 5 || kind == 6 { trace = trace * 16 + 7; }
            }
            Some(trace)
        }),
    )?;
    Ok((bare.value, [start, finish]))
}

/// Compare both typed decisions against independently listed action traces.
pub(super) fn check(package: &Package, archive: &syn::Block, stored: &syn::Block) -> Result<()> {
    use crate::float_oracle::{run, Outcome, Value};

    let (bare, old) = project(package, archive)?;
    let (stored_bare, new) = project(package, stored)?;
    if bare != stored_bare {
        return Err(validation("changed renderer bare-output projection"));
    }
    for (historical, candidate) in old.iter().zip(&new) {
        if historical.body_hash().map_err(validation)? != candidate.body_hash().map_err(validation)? {
            return Err(validation("changed renderer cardinality projection"));
        }
    }
    let observe = |body: &ScalarBody, inputs: &[Value], actions: Option<&[u8]>| -> Result<()> {
        let expected = actions.map(|actions| {
            let packed = actions.iter().fold(0, |value, action| value * 16 + i128::from(*action));
            Box::new(Value::Integer(ScalarType::Usize, packed))
        });
        let outcome = run(body, inputs, &Default::default())
            .map_err(|error| validation(format!("renderer punctuation oracle refused: {error:?}")))?;
        if outcome != Outcome::Returned(Value::OptionValue(expected)) {
            return Err(validation(format!("renderer punctuation disagrees at {inputs:?}: {outcome:?}")));
        }
        Ok(())
    };
    let count = |value| Value::Integer(ScalarType::Usize, value);
    let byte = |value| Value::Integer(ScalarType::U8, value);
    let header = |actions: &'static [u8]| Some(if bare { &[][..] } else { actions });
    for (seen, mode, kind, wrote, same, name_ok, actions) in [
        (0, 0, 0, false, false, true, header(&[2, 3])),
        (0, 2, 0, true, false, true, header(&[1, 2, 3, 4])),
        (0, 3, 5, false, false, true, header(&[2, 3, 4, 5])),
        (0, 1, 6, true, false, true, header(&[1, 2, 3, 5])),
        (0, 1, 0, false, true, true, bare.then_some(&[][..])),
        (0, 1, 0, true, false, false, bare.then_some(&[][..])),
        (1, 0, 0, true, true, true, None),
        (1, 2, 0, false, true, false, Some(&[1][..])),
        (2, 3, 0, false, false, false, Some(&[1][..])),
        (2, 0, 5, false, false, false, Some(&[1][..])),
        (2, 0, 6, false, false, false, Some(&[1][..])),
    ] {
        observe(&old[0], &[
            count(seen), byte(mode), byte(kind), Value::Bool(wrote),
            Value::Bool(same), Value::Bool(name_ok),
        ], actions)?;
    }
    for (seen, mode, kind, wrote, name_ok, actions) in [
        (0, 0, 0, false, true, Some(&[][..])),
        (0, 1, 0, true, true, None),
        (0, 2, 0, false, true, Some(&[2, 3, 8][..])),
        (0, 3, 0, false, true, Some(&[][..])),
        (0, 4, 0, true, true, Some(&[1, 2, 3, 9][..])),
        (0, 5, 0, false, true, Some(&[2, 3, 10][..])),
        (0, 2, 0, true, false, None),
        (1, 1, 0, true, true, Some(&[][..])),
        (1, 2, 0, true, true, Some(&[6][..])),
        (2, 3, 5, true, true, Some(&[6, 7][..])),
        (2, 0, 6, false, false, Some(&[7][..])),
    ] {
        observe(&old[1], &[
            count(seen), byte(mode), byte(kind), Value::Bool(wrote), Value::Bool(name_ok),
        ], actions)?;
    }
    Ok(())
}
