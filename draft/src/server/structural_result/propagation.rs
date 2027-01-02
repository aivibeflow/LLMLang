//! Check ownership on positional IDs after both readers agree on the typed
//! tree. Every branch terminates, so no partly moved state crosses a join.
use super::{validation, Result};
use llmlang_spg::canonical_ast::{BodyType, Expression as E, Pattern as P, ScalarBody, Statement as S};
use std::collections::BTreeSet;
use syn::{parse_quote, visit_mut::VisitMut};

type Live = BTreeSet<u32>;

fn consume(value: &E, live: &mut Live) -> Result<usize> {
    match value {
        E::Binding { id } if live.remove(id) => Ok(0),
        E::None { .. } | E::OptionNone { .. } => Ok(0),
        E::DirectCall { arguments, .. } | E::PackageCall { arguments, .. } => {
            for arg in arguments { consume(arg, live)?; }
            Ok(0)
        }
        E::Some { operand } | E::SomeInteger { operand, .. }
        | E::Ok { operand } | E::Err { operand } => consume(operand, live),
        // The canonical checker already requires the exact enclosing sum.
        // Failure transfers its residual and leaves the remaining owners in
        // scope for destruction. Only success reaches the next statement.
        E::Try { operand } if matches!(operand.as_ref(), E::Binding { .. }) =>
            Ok(1 + consume(operand, live)?),
        _ => Err(validation("sum transfer requires an unconsumed binding")),
    }
}

fn exits(statements: &[S], mut live: Live) -> Result<usize> {
    let bad = || validation("invalid sum propagation exit");
    let (tail, prefix) = statements.split_last().ok_or_else(bad)?;
    let mut count = 0;
    for statement in prefix {
        match statement {
            S::Let { initializer: value @ (E::Try { .. } | E::Binding { .. }
                | E::DirectCall { .. } | E::PackageCall { .. }), id, .. } => {
                count += consume(value, &mut live)?;
                if !live.insert(*id) {
                    return Err(bad());
                }
            }
            S::Discard { value: value @ E::Try { .. } } => count += consume(value, &mut live)?,
            _ => return Err(bad()),
        }
    }
    match tail {
        S::Return { value } => count += consume(value, &mut live)?,
        S::Match { scrutinee, arms, temporary } if arms.len() == 2 + usize::from(temporary.is_some()) => {
            count += consume(scrutinee, &mut live)?;
            for (index, arm) in arms.iter().enumerate() {
                let mut branch = live.clone();
                match &arm.pattern {
                    P::Some { payload } | P::Ok { payload } | P::Err { payload } => {
                        match payload.as_ref() {
                            P::Binding { id } if branch.insert(*id) => (),
                            P::Wildcard => (),
                            _ => return Err(bad()),
                        }
                    }
                    P::None => (),
                    _ => return Err(bad()),
                }
                // A false guard dispatches the unchanged suffix on the
                // original temporary. Check it once with the pre-arm live
                // set, never with the guarded payload in scope.
                if let (0, Some(temp)) = (index, temporary) {
                    let [S::If { condition: E::Binding { id }, then_branch, else_branch }] =
                        arm.statements.as_slice() else { return Err(bad()) };
                    let [S::Match { scrutinee: E::Binding { id: read }, arms: rest, temporary: None }] =
                        else_branch.as_slice() else { return Err(bad()) };
                    let (P::Some { payload } | P::Ok { payload }) = &arm.pattern else { return Err(bad()) };
                    if read != temp || rest != &arms[1..]
                        || !matches!(payload.as_ref(), P::Binding { id: bound } if bound == id)
                    {
                        return Err(bad());
                    }
                    count += exits(then_branch, branch)?;
                } else {
                    count += exits(&arm.statements, branch)?;
                }
            }
        }
        _ => return Err(bad()),
    }
    Ok(count)
}

// Lower only the checked slot operations. No trait lookup or error
// conversion. The compiler's ordinary scopes retain the edition 2.5.8.1.1
// drop order on return, discard and the successful continuation.
pub(super) fn lower(body: &ScalarBody, text: &str) -> Result<syn::Block> {
    let expected = exits(&body.statements, (0..body.parameters.len() as u32).collect())?;
    struct Lower {
        option: bool,
        count: usize,
    }
    impl VisitMut for Lower {
        fn visit_expr_mut(&mut self, expr: &mut syn::Expr) {
            let syn::Expr::Try(attempt) = expr else {
                return syn::visit_mut::visit_expr_mut(self, expr);
            };
            let input = &attempt.expr;
            *expr = if self.option {
                parse_quote!(match #input {
                    Some(value) => value,
                    None => return None,
                })
            } else {
                parse_quote!(match #input {
                    Ok(value) => value,
                    Err(error) => return Err(error),
                })
            };
            self.count += 1;
        }
    }
    let mut syntax = syn::parse_str(text).map_err(validation)?;
    let mut lower = Lower { option: matches!(body.result, BodyType::Option(_)), count: 0 };
    lower.visit_block_mut(&mut syntax);
    if lower.count != expected {
        return Err(validation("sum propagation exit count changed during lowering"));
    }
    Ok(syntax)
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::named_function_text::parametric_sum;

    fn sample() -> ScalarBody {
        let sig = serde_json::json!({
            "type_parameters": ["T", "E"],
            "parameters": [{"name":"a","type":"Result<T,E>"}, {"name":"b","type":"Result<T,E>"}],
            "result":"Result<T,E>"
        });
        parametric_sum::project(&sig, "{ let kept = a?; b?; Ok(kept) }").unwrap().1.body
    }

    #[test]
    fn propagation_requires_both_exits_and_single_use() {
        let mut body = sample();
        let source = "{ let kept = a?; b?; Ok(kept) }";
        let lowered = lower(&body, source).unwrap();
        assert_eq!(lowered.stmts.len(), 3);
        assert!(lower(&body, "{ let kept = a?; Ok(kept) }").is_err());
        let S::Discard { value: E::Try { operand } } = &mut body.statements[1] else {
            panic!("missing discarded propagation")
        };
        **operand = E::Binding { id: 0 };
        assert!(lower(&body, source).err().unwrap().message.contains("unconsumed"));
    }

    #[test]
    fn propagation_arms_keep_their_own_move_sets() {
        let scrutinee = E::Binding { id: 0 };
        let mut statements = vec![S::Match {
            scrutinee: scrutinee.clone(),
            temporary: None,
            arms: vec![
                canonical_arm(P::Ok { payload: Box::new(P::Binding { id: 2 }) }),
                canonical_arm(P::Err { payload: Box::new(P::Wildcard) }),
            ],
        }];
        assert_eq!(exits(&statements, Live::from([0, 1])).unwrap(), 0);
        let S::Match { arms, .. } = &mut statements[0] else { unreachable!() };
        arms[1].statements[0] = S::Return { value: E::Binding { id: 2 } };
        assert!(exits(&statements, Live::from([0, 1])).is_err());
    }

    #[test]
    fn guarded_exit_checks_the_binder_and_exact_suffix_once() {
        let mut arms = vec![
            canonical_arm(P::Some { payload: Box::new(P::Binding { id: 2 }) }),
            canonical_arm(P::Some { payload: Box::new(P::Binding { id: 3 }) }),
            canonical_arm(P::None),
        ];
        arms[1].statements = vec![S::Return { value: E::Some {
            operand: Box::new(E::Try { operand: Box::new(E::Binding { id: 1 }) }),
        }}];
        let temp = 1 << 31;
        let guarded = |test, read, suffix| {
            let mut result = arms.clone();
            result[0].statements = vec![S::If {
                condition: E::Binding { id: test },
                then_branch: arms[0].statements.clone(),
                else_branch: vec![S::Match {
                    scrutinee: E::Binding { id: read }, temporary: None, arms: suffix,
                }],
            }];
            exits(&[S::Match {
                scrutinee: E::Binding { id: 0 }, temporary: Some(temp), arms: result,
            }], Live::from([0, 1]))
        };
        assert_eq!(guarded(2, temp, arms[1..].to_vec()).unwrap(), 1);
        assert!(guarded(3, temp, arms[1..].to_vec()).is_err());
        assert!(guarded(2, 0, arms[1..].to_vec()).is_err());
        assert!(guarded(2, temp, arms[2..].to_vec()).is_err());
    }

    fn canonical_arm(pattern: P) -> llmlang_spg::canonical_ast::MatchArm {
        llmlang_spg::canonical_ast::MatchArm {
            pattern, statements: vec![S::Return { value: E::Binding { id: 1 } }],
        }
    }
}
