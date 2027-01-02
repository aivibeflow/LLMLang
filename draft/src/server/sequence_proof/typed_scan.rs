//! Feed typed statements to the retained traversal checker. Its input
//! vocabulary is still syn. Bindings are canonical ids, never source names.
use super::{traversal_conditions, unsupported, Bindings, Input, Observation, Result};
use llmlang_spg::canonical_ast::{
    CheckedArithmetic, Comparison, Expression as E, Place, ScalarBody, ScalarType::Usize,
    Statement as S,
};
use syn::{parse_quote, Block, Expr, Ident, Stmt};

fn local(id: u32) -> Ident {
    quote::format_ident!("b{id}")
}

fn expression(value: &E) -> Result<Expr> {
    Ok(match value {
        E::Binding { id } => {
            let name = local(*id);
            parse_quote!(#name)
        }
        E::Integer { ty: Usize, value } => {
            let n = value.parse::<u64>().map_err(|_| unsupported())?;
            let literal = proc_macro2::Literal::u64_unsuffixed(n);
            parse_quote!(#literal)
        }
        E::Compare {
            operator,
            left,
            right,
        } => {
            let left = expression(left)?;
            let right = expression(right)?;
            let op = match operator {
                Comparison::Equal => quote::quote!(==),
                Comparison::NotEqual => quote::quote!(!=),
                Comparison::Less => quote::quote!(<),
                Comparison::Greater => quote::quote!(>),
                Comparison::LessOrEqual => quote::quote!(<=),
                Comparison::GreaterOrEqual => quote::quote!(>=),
            };
            parse_quote!(#left #op #right)
        }
        E::Index { base, index } => {
            let base = expression(base)?;
            let index = expression(index)?;
            parse_quote!(#base[#index])
        }
        E::CheckedArithmetic {
            operator: CheckedArithmetic::Add,
            left,
            right,
        } => {
            let left = expression(left)?;
            let right = expression(right)?;
            parse_quote!(#left + #right)
        }
        E::SomeInteger {
            payload: Usize,
            operand,
        } => {
            let index = expression(operand)?;
            parse_quote!(Some(#index))
        }
        E::OptionNone { payload: Usize } => parse_quote!(None),
        _ => return Err(unsupported()),
    })
}

fn block(statements: &[S]) -> Result<Block> {
    let mut body: Block = parse_quote!({});
    for statement in statements {
        let node: Stmt = match statement {
            S::If {
                condition,
                then_branch,
                else_branch,
            } if else_branch.is_empty() => {
                let condition = expression(condition)?;
                let yes = block(then_branch)?;
                parse_quote!(if #condition #yes)
            }
            S::Assign {
                place: Place::Local { id },
                value,
            } => {
                let name = local(*id);
                let value = expression(value)?;
                parse_quote!(#name = #value;)
            }
            S::Return { value } => {
                let value = expression(value)?;
                parse_quote!(return #value;)
            }
            _ => return Err(unsupported()),
        };
        body.stmts.push(node);
    }
    Ok(body)
}

/// The caller checks the first-match rule and intrinsic identity. Re-read
/// all traversal operands from that same validated body for the solver.
pub(super) fn conditions(body: &ScalarBody) -> Result<String> {
    llmlang_spg::canonical_ast::byte_scan::traversal(body).map_err(crate::validation)?;
    let [S::Let {
        id, initializer, ..
    }, S::Let { id: end, .. }, S::While {
        condition, body, ..
    }, S::Return { value }] = body.statements.as_slice()
    else {
        return Err(unsupported());
    };
    let names = [0, 1, *id, *end].map(|i| local(i).to_string());
    let bindings = Bindings {
        input: Input::Slice {
            name: &names[0],
            length: &names[3],
        },
        observation: Observation::ByteEquals(&names[1]),
        cursor: &names[2],
    };
    let condition = expression(condition)?;
    traversal_conditions(
        &bindings,
        &expression(initializer)?,
        |head, vcs| bindings.condition(&condition, head, vcs),
        &block(body)?,
        &expression(value)?,
        None,
    )
}

#[test]
fn solver_input_tracks_comparison_and_cursor() {
    let mut body =
        llmlang_spg::named_function_text::NamedFunctionText::from_source_tokens(quote::quote!({
            let mut k: USize = 0;
            let stop = slice::len(data);
            while k < stop {
                if data[k] == key {
                    return Some(k);
                }
                k = k + 1;
            }
            None
        }))
        .unwrap()
        .immutable_traversal()
        .unwrap();
    let expected = super::first_observation_conditions(
        "{ let mut k: Usize = 0; let stop = slice::len(data);
           while k < stop { if data[k] == key { return Some(k); } k = k + 1; } None }",
        "data",
        Observation::ByteEquals("key"),
    )
    .unwrap();
    assert_eq!(conditions(&body).unwrap(), expected);
    let S::While { body: steps, .. } = &mut body.statements[2] else {
        panic!()
    };
    let S::If {
        condition: E::Compare { left, right, .. },
        ..
    } = &mut steps[0]
    else {
        panic!()
    };
    std::mem::swap(left, right);
    assert_eq!(conditions(&body).unwrap(), expected);
    let S::While { body: steps, .. } = &mut body.statements[2] else {
        panic!()
    };
    let S::If {
        condition: E::Compare { operator, .. },
        ..
    } = &mut steps[0]
    else {
        panic!()
    };
    *operator = Comparison::NotEqual;
    assert_ne!(conditions(&body).unwrap(), expected);
    let S::Let {
        initializer: E::Integer { value, .. },
        ..
    } = &mut body.statements[0]
    else {
        panic!()
    };
    *value = "1".into();
    let facts = llmlang_spg::canonical_ast::byte_scan::traversal(&body).unwrap();
    assert_eq!(facts.start, 1);
    assert!(!facts.equal);
}
