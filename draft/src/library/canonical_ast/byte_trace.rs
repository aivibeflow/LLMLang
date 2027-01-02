//! Structured byte events over resolved scalar bindings. This is a callee
//! summary for later VCs, conditional on valid synchronous input loans.
//! It neither establishes caller permissions nor evaluates paths or loops.
use super::{
    parse_unified_body_type_annotation_in, BodyType, BorrowRole, Expression as Expr, LoopMeasure, Place,
    ScalarBody, ScalarCallableForm, ScalarCallableKind, ScalarType, Statement,
};
use crate::FunctionSignature;

#[derive(Debug, PartialEq)]
struct Unsupported;
type Check<T> = Result<T, Unsupported>;

#[derive(Debug, PartialEq)]
struct Region {
    binding: u32,
    role: BorrowRole,
}

#[derive(Debug, PartialEq)]
enum Observation<'a> {
    Extent(Region),
    Read(Region, &'a Expr),
}

#[derive(Debug, PartialEq)]
struct Eval<'a> {
    term: &'a Expr,
    observations: Vec<Observation<'a>>,
}

// Preserve evaluation sites, including condition reads on each loop test.
// Return terminates its path; a store remains an event even if later restored.
#[derive(Debug, PartialEq)]
enum Step<'a> {
    Let(u32, Eval<'a>),
    Assign(u32, Eval<'a>),
    Store {
        region: Region,
        index: Eval<'a>,
        value: Eval<'a>,
    },
    If {
        condition: Eval<'a>,
        yes: Vec<Step<'a>>,
        no: Vec<Step<'a>>,
    },
    While {
        condition: Eval<'a>,
        measure: &'a LoopMeasure,
        body: Vec<Step<'a>>,
    },
    Return(Eval<'a>),
}

struct Inputs<'a>(&'a [BodyType]);

impl Inputs<'_> {
    fn region(&self, base: &Expr) -> Check<Region> {
        let Expr::Binding { id } = base else {
            return Err(Unsupported);
        };
        let Some(BodyType::Sequence { role, element }) = self.0.get(*id as usize) else {
            return Err(Unsupported);
        };
        if **element != BodyType::Scalar(ScalarType::U8) {
            return Err(Unsupported);
        }
        Ok(Region {
            binding: *id,
            role: *role,
        })
    }

    fn observe<'a>(&self, e: &'a Expr, out: &mut Vec<Observation<'a>>) -> Check<()> {
        match e {
            Expr::Binding { id } if matches!(self.0.get(*id as usize), Some(BodyType::Sequence { .. })) => {
                return Err(Unsupported)
            }
            Expr::Binding { .. }
            | Expr::Integer { .. }
            | Expr::Bool { .. }
            | Expr::I64 { .. }
            | Expr::OptionNone { .. } => (),
            Expr::SliceLen { operand } => out.push(Observation::Extent(self.region(operand)?)),
            Expr::Index { base, index } => {
                self.observe(index, out)?;
                out.push(Observation::Read(self.region(base)?, index));
            }
            Expr::Compare { left, right, .. } | Expr::CheckedArithmetic { left, right, .. } => {
                self.observe(left, out)?;
                self.observe(right, out)?;
            }
            Expr::SomeInteger { operand, .. } | Expr::LogicalNot { operand } => self.observe(operand, out)?,
            _ => return Err(Unsupported),
        }
        Ok(())
    }

    fn eval<'a>(&self, term: &'a Expr) -> Check<Eval<'a>> {
        let mut observations = Vec::new();
        self.observe(term, &mut observations)?;
        Ok(Eval { term, observations })
    }

    fn block<'a>(&self, statements: &'a [Statement]) -> Check<Vec<Step<'a>>> {
        statements
            .iter()
            .map(|statement| {
                Ok(match statement {
                    Statement::Let {
                        id,
                        ty: BodyType::Scalar(_),
                        initializer,
                    } => Step::Let(*id, self.eval(initializer)?),
                    Statement::Assign {
                        place: Place::Local { id },
                        value,
                    } if (*id as usize) >= self.0.len() => Step::Assign(*id, self.eval(value)?),
                    Statement::Assign {
                        place: Place::Element { base, index },
                        value,
                    } => {
                        let region = self.region(base)?;
                        if !region.role.writable() {
                            return Err(Unsupported);
                        }
                        Step::Store {
                            region,
                            index: self.eval(index)?,
                            value: self.eval(value)?,
                        }
                    }
                    Statement::If {
                        condition,
                        then_branch,
                        else_branch,
                    } => Step::If {
                        condition: self.eval(condition)?,
                        yes: self.block(then_branch)?,
                        no: self.block(else_branch)?,
                    },
                    Statement::While {
                        condition,
                        measure,
                        body,
                    } => Step::While {
                        condition: self.eval(condition)?,
                        measure,
                        body: self.block(body)?,
                    },
                    Statement::Return { value } => Step::Return(self.eval(value)?),
                    _ => return Err(Unsupported),
                })
            })
            .collect()
    }
}

fn extract<'a>(signature: &FunctionSignature, body: &'a ScalarBody) -> Check<Vec<Step<'a>>> {
    let sig = &signature.typed;
    crate::function_signature_text(sig).map_err(|_| Unsupported)?;
    if body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
        || ["type_parameters", "safety", "callable_kind"]
            .iter()
            .any(|key| sig.get(key).is_some())
    {
        return Err(Unsupported);
    }
    let ty = |value: &serde_json::Value| {
        parse_unified_body_type_annotation_in(value.as_str().ok_or(Unsupported)?, &[])
            .map_err(|_| Unsupported)
    };
    let parameters = sig["parameters"].as_array().ok_or(Unsupported)?;
    if parameters.len() != body.parameters.len() || ty(&sig["result"])? != body.result {
        return Err(Unsupported);
    }
    for (parameter, actual) in parameters.iter().zip(&body.parameters) {
        if ty(&parameter["type"])? != *actual {
            return Err(Unsupported);
        }
        match actual {
            BodyType::Scalar(_) => (),
            BodyType::Sequence { element, .. } if **element == BodyType::Scalar(ScalarType::U8) => (),
            _ => return Err(Unsupported),
        }
    }
    body.validate().map_err(|_| Unsupported)?;
    Inputs(&body.parameters).block(&body.statements)
}

mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::OnceLock;

    fn stdlib() -> &'static crate::Package {
        static PACKAGE: OnceLock<crate::Package> = OnceLock::new();
        PACKAGE.get_or_init(|| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
            crate::load(&path, crate::SUPPORTED_LANGUAGE_VERSIONS, crate::LoadOptions::default()).unwrap()
        })
    }

    fn function(name: &str) -> &'static serde_json::Value {
        let tables = &stdlib().tables;
        let mut selected = tables["bindings"].values().filter(|binding| {
            let interface = binding["interface_hash"].as_str().unwrap();
            tables["interfaces"][interface]["name"] == name
        });
        let binding = selected.next().unwrap();
        assert!(selected.next().is_none(), "ambiguous binding for {name}");
        &tables["functions"][binding["impl_hash"].as_str().unwrap()]
    }

    fn source(name: &str) -> &'static str {
        function(name)["named_text"]["text"].as_str().unwrap()
    }

    fn replay(name: &str, text: &str) -> Check<(FunctionSignature, ScalarBody)> {
        let row = function(name);
        let signature = stdlib().function_signature(row).unwrap();
        let contract = row["provided_contract_hash"].as_str().unwrap();
        let named = crate::named_function_text::NamedFunctionText::from_source_tokens(text.parse().unwrap())
            .map_err(|_| Unsupported)?;
        named.check_signature(&signature).map_err(|_| Unsupported)?;
        let ast: super::super::AstEnvelope =
            serde_json::from_value(named.project(contract).map_err(|_| Unsupported)?).unwrap();
        ast.validate().unwrap();
        Ok((signature, ast.body))
    }

    #[test]
    fn conditional_store_and_search_loop() {
        let (sig, b) = replay("stdlib.append_byte", source("stdlib.append_byte")).unwrap();
        let trace = extract(&sig, &b).unwrap();
        let [Step::Let(_, len), Step::If { yes, no, .. }] = trace.as_slice() else {
            panic!("{trace:?}")
        };
        assert!(matches!(
            len.observations.as_slice(),
            [Observation::Extent(Region {
                binding: 0,
                role: BorrowRole::Exclusive
            })]
        ));
        assert!(matches!(
            yes.as_slice(),
            [
                Step::Store {
                    region: Region {
                        binding: 0,
                        role: BorrowRole::Exclusive
                    },
                    index: Eval {
                        term: Expr::Binding { id: 1 },
                        ..
                    },
                    value: Eval {
                        term: Expr::Binding { id: 2 },
                        ..
                    }
                },
                Step::Return(_)
            ]
        ));
        assert!(matches!(no.as_slice(), [Step::Return(_)]));
        let (sig, b) = replay("stdlib.first_byte", source("stdlib.first_byte")).unwrap();
        let trace = extract(&sig, &b).unwrap();
        let [Step::Let(counter, _), Step::Let(_, len), Step::While { body, .. }, Step::Return(_)] =
            trace.as_slice()
        else {
            panic!("{trace:?}")
        };
        assert!(matches!(
            len.observations.as_slice(),
            [Observation::Extent(Region {
                binding: 0,
                role: BorrowRole::Shared
            })]
        ));
        let [Step::If { condition, yes, no }, Step::Assign(next, _)] = body.as_slice() else {
            panic!()
        };
        assert_eq!(next, counter);
        assert!(
            matches!(condition.observations.as_slice(),[Observation::Read(Region{binding:0,role:BorrowRole::Shared},Expr::Binding{id})] if id==counter)
        );
        assert!(matches!(yes.as_slice(), [Step::Return(_)]) && no.is_empty());
    }

    #[test]
    fn renamed_locals_preserve_sites() {
        for (key, old, new) in [
            ("stdlib.append_byte", "capacity", "available"),
            ("stdlib.first_byte", "index", "position"),
        ] {
            let text = source(key);
            let renamed = text.replace(old, new);
            assert_ne!(text, renamed);
            let (sig, b) = replay(key, text).unwrap();
            let (other, renamed) = replay(key, &renamed).unwrap();
            assert_eq!(extract(&sig, &b).unwrap(), extract(&other, &renamed).unwrap());
        }
    }

    #[test]
    fn changed_sources_do_not_silently_replay_original_accesses() {
        for (key, old, new) in [
            (
                "stdlib.append_byte",
                "dst[prefix] = byte;",
                "dst[0] = byte; dst[prefix] = byte;",
            ),
            (
                "stdlib.first_byte",
                "if bytes[index]",
                "bytes[index] = needle; if bytes[index]",
            ),
        ] {
            let text = source(key);
            let changed = text.replace(old, new);
            assert_ne!(text, changed);
            // The existing named replay itself can reject edits before extraction.
            assert!(matches!(replay(key, &changed), Err(Unsupported)));
        }
    }

    #[test]
    fn relocated_region_and_extra_read_modify_write_are_visible() {
        let (mut sig, mut b) = replay("stdlib.append_byte", source("stdlib.append_byte")).unwrap();
        sig.typed["parameters"].as_array_mut().unwrap().swap(0, 2);
        b.parameters.swap(0, 2);
        let [Statement::Let {
            initializer: Expr::SliceLen { operand },
            ..
        }, Statement::If { then_branch, .. }] = b.statements.as_mut_slice()
        else {
            panic!()
        };
        **operand = Expr::Binding { id: 2 };
        let Statement::Assign {
            place: Place::Element { base, .. },
            value,
        } = &mut then_branch[0]
        else {
            panic!()
        };
        **base = Expr::Binding { id: 2 };
        *value = Expr::Binding { id: 0 };
        let mut extra = then_branch[0].clone();
        let Statement::Assign {
            place: Place::Element { base, index },
            value,
        } = &mut extra
        else {
            panic!()
        };
        *value = Expr::Index {
            base: base.clone(),
            index: index.clone(),
        };
        **index = Expr::Integer {
            ty: ScalarType::Usize,
            value: "0".into(),
        };
        then_branch.insert(1, extra);
        b.validate().unwrap();
        let trace = extract(&sig, &b).unwrap();
        let [Step::Let(_, len), Step::If { yes, .. }] = trace.as_slice() else {
            panic!()
        };
        assert!(matches!(
            len.observations.as_slice(),
            [Observation::Extent(Region { binding: 2, .. })]
        ));
        let [Step::Store { region: first, .. }, Step::Store { region, index, value }, Step::Return(_)] =
            yes.as_slice()
        else {
            panic!()
        };
        assert_eq!(first, region);
        assert_eq!(region.binding, 2);
        assert!(matches!(index.term,Expr::Integer{value,..} if value=="0"));
        assert!(
            matches!(value.observations.as_slice(),[Observation::Read(r,Expr::Binding{id:1})] if r==region)
        );
    }

    #[test]
    fn missing_or_shared_loan_and_unhandled_statements_are_unsupported() {
        let (mut sig, mut b) = replay("stdlib.append_byte", source("stdlib.append_byte")).unwrap();
        b.statements.insert(0, Statement::Block { statements: vec![] });
        b.validate().unwrap();
        assert_eq!(extract(&sig, &b), Err(Unsupported));
        b.statements.remove(0);
        sig.typed["parameters"][0]["type"] = json!("ByteSlice");
        assert_eq!(extract(&sig, &b), Err(Unsupported));
        let BodyType::Sequence { role, .. } = &mut b.parameters[0] else {
            panic!()
        };
        *role = BorrowRole::Shared;
        assert_eq!(extract(&sig, &b), Err(Unsupported));
        sig.typed["parameters"][0]["type"] = json!(null);
        assert_eq!(extract(&sig, &b), Err(Unsupported));
    }

    use crate::canonical_ast::ordinary_validator_source::closed_byte::project;

    #[test]
    fn generic_projection_matches_both_maintained_bodies() {
        for (key, local, param) in [
            ("stdlib.append_byte", "capacity", "dst"),
            ("stdlib.first_byte", "index", "bytes"),
        ] {
            let text = source(key);
            let (mut sig, expected) = replay(key, text).unwrap();
            assert_eq!(project(&sig, text).unwrap(), expected);
            let renamed = text.replace(local, "cursor").replace(param, "buffer");
            assert!(project(&sig, &renamed).is_err());
            sig.typed["parameters"][0]["name"] = json!("buffer");
            let body = project(&sig, &renamed).unwrap();
            assert_eq!(body, expected);
            extract(&sig, &body).unwrap();
        }
    }

    #[test]
    fn changed_source_resolves_reordered_parameters_and_reports_new_sites() {
        let text = source("stdlib.append_byte");
        let (mut sig, _) = replay("stdlib.append_byte", text).unwrap();
        sig.typed["parameters"].as_array_mut().unwrap().swap(0, 2);
        let changed = text.replace("dst[prefix] = byte;", "dst[prefix] = byte; dst[0] = dst[prefix];");
        let body = project(&sig, &changed).unwrap();
        let trace = extract(&sig, &body).unwrap();
        let [Step::Let(_, len), Step::If { yes, .. }] = trace.as_slice() else {
            panic!()
        };
        assert!(matches!(
            len.observations.as_slice(),
            [Observation::Extent(Region { binding: 2, .. })]
        ));
        let [Step::Store {
            region: first,
            value: original,
            ..
        }, Step::Store { region, index, value }, Step::Return(_)] = yes.as_slice()
        else {
            panic!()
        };
        assert_eq!(first, region);
        assert_eq!(first.binding, 2);
        assert!(matches!(original.term, Expr::Binding { id: 0 }));
        assert!(matches!(index.term,Expr::Integer{value,..} if value=="0"));
        assert!(
            matches!(value.observations.as_slice(),[Observation::Read(r,Expr::Binding{id:1})] if r==region)
        );

        let text = source("stdlib.first_byte");
        let (mut sig, _) = replay("stdlib.first_byte", text).unwrap();
        sig.typed["parameters"].as_array_mut().unwrap().swap(0, 1);
        let changed = text.replace("bytes[index] == needle", "bytes[index] != bytes[index]");
        let body = project(&sig, &changed).unwrap();
        let trace = extract(&sig, &body).unwrap();
        let Step::While { body, .. } = &trace[2] else {
            panic!()
        };
        let Step::If { condition, .. } = &body[0] else {
            panic!()
        };
        assert_eq!(condition.observations.len(), 2);
        assert!(condition.observations.iter().all(|site| matches!(
            site,
            Observation::Read(
                Region {
                    binding: 1,
                    role: BorrowRole::Shared
                },
                _
            )
        )));
    }

    #[test]
    fn generic_projection_rejects_invalid_source_before_tracing() {
        for (key, old, new) in [
            ("stdlib.append_byte", "dst[prefix]", "dst[byte]"),
            ("stdlib.append_byte", "dst[prefix]", "dst[0i64]"),
            ("stdlib.append_byte", "= byte;", "= prefix;"),
            ("stdlib.append_byte", "= byte;", "= unknown(byte);"),
            (
                "stdlib.first_byte",
                "if bytes[index]",
                "bytes[index] = needle; if bytes[index]",
            ),
            ("stdlib.first_byte", "let mut index", "let index"),
            ("stdlib.first_byte", "Some(index)", "Some(needle)"),
        ] {
            let text = source(key);
            let (sig, _) = replay(key, text).unwrap();
            let changed = text.replace(old, new);
            assert_ne!(text, changed);
            assert!(project(&sig, &changed).is_err(), "{changed}");
        }
    }
}
