//! Independently check the typed projection against the original statements.
//! Consume every operation and obligation in order. Never run the lowerer.

use super::{
    source_check::{CheckedSource, EntryReturn, Partition},
    FrameVir, Instruction, Operation, Site, Term,
};
use crate::{
    canonical_ast::{
        BodyType, ConversionMode, DirectCall, Expression as E, LoopDirection, Place, ScalarBody,
        ScalarType, Statement as S,
    },
    invalid, Result,
};
use serde::Serialize;

type Calls<'a> = &'a [(&'a DirectCall, String)];

#[derive(Serialize)]
pub struct CheckedCorrespondence {
    statements: usize,
    expressions: usize,
    obligations: usize,
    calls: usize,
    scope: &'static str,
}

struct Replay<'a> {
    obligations: &'a [Site],
    calls: Calls<'a>,
    statements: usize,
    expressions: usize,
}

fn mismatch(path: &str) -> crate::Error {
    invalid(format!(
        "validator source/VIR correspondence failed at {path}"
    ))
}

fn require(condition: bool, path: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(mismatch(path))
    }
}

fn is_bool(term: &Term<'_>, expected: bool) -> bool {
    matches!(term, Term::Atom { value: E::Bool { value } } if *value == expected)
}

impl Replay<'_> {
    fn obligation(&mut self, path: &str, rule: &str) -> Result<()> {
        match self.obligations.split_first() {
            Some((site, tail)) if site.source == path && site.kind == rule => {
                self.obligations = tail;
                Ok(())
            }
            _ => Err(invalid(format!(
                "validator {rule} obligation missing or changed at {path}"
            ))),
        }
    }

    fn term(&mut self, path: &str, expr: &E, term: &Term<'_>) -> Result<()> {
        self.expressions += 1;
        let mut child = |field, expr, term| self.term(&format!("{path}/{field}"), expr, term);
        match (expr, term) {
            (E::Bool { .. } | E::Integer { .. } | E::Binding { .. }, Term::Atom { value }) => {
                require(*value == expr, path)
            }
            (
                E::Index { base, index },
                Term::Read {
                    base: actual_base,
                    index: actual_index,
                },
            ) => {
                child("base", base, actual_base)?;
                child("index", index, actual_index)?;
                self.obligation(path, "read_bounds")
            }
            (E::ArrayLiteral { elements, length }, Term::Array { elements: actual }) => {
                require(
                    *length == elements.len() as u64 && elements.len() == actual.len(),
                    path,
                )?;
                for (i, (expr, term)) in elements.iter().zip(actual).enumerate() {
                    self.term(&format!("{path}/elements/{i}"), expr, term)?;
                }
                Ok(())
            }
            (
                E::IntegerConversion {
                    source,
                    target,
                    mode: ConversionMode::Proof,
                    operand,
                },
                Term::Convert {
                    source: from,
                    target: to,
                    mode: ConversionMode::Proof,
                    operand: actual,
                },
            ) => {
                require(source == from && target == to, path)?;
                child("operand", operand, actual)?;
                self.obligation(path, "conversion_range")
            }
            (
                E::Compare {
                    operator,
                    left,
                    right,
                },
                Term::Compare {
                    operator: actual,
                    left: a,
                    right: b,
                },
            ) => {
                require(operator == actual, path)?;
                child("left", left, a)?;
                child("right", right, b)
            }
            (
                E::CheckedArithmetic {
                    operator,
                    left,
                    right,
                },
                Term::Arithmetic {
                    operator: actual,
                    left: a,
                    right: b,
                },
            ) => {
                require(operator == actual, path)?;
                child("left", left, a)?;
                child("right", right, b)?;
                self.obligation(path, "checked_arithmetic")
            }
            (
                E::LogicalAnd { left, right },
                Term::Select {
                    condition,
                    on_true,
                    on_false,
                },
            ) => {
                require(is_bool(on_false, false), path)?;
                child("left", left, condition)?;
                child("right", right, on_true)
            }
            (
                E::LogicalOr { left, right },
                Term::Select {
                    condition,
                    on_true,
                    on_false,
                },
            ) => {
                require(is_bool(on_true, true), path)?;
                child("left", left, condition)?;
                child("right", right, on_false)
            }
            (
                E::LogicalNot { operand },
                Term::Select {
                    condition,
                    on_true,
                    on_false,
                },
            ) => {
                require(is_bool(on_true, false) && is_bool(on_false, true), path)?;
                child("operand", operand, condition)
            }
            (
                E::DirectCall {
                    reference,
                    signature,
                    arguments,
                },
                Term::Call {
                    reference: actual,
                    signature: sig,
                    arguments: args,
                },
            ) => {
                require(
                    reference == *actual && signature == *sig && arguments.len() == args.len(),
                    path,
                )?;
                for (i, (expr, term)) in arguments.iter().zip(args).enumerate() {
                    self.term(&format!("{path}/arguments/{i}"), expr, term)?;
                }
                let Some(((pin, occurrence), remaining)) = self.calls.split_first() else {
                    return Err(mismatch(path));
                };
                require(*pin == reference && occurrence == path, path)?;
                self.calls = remaining;
                self.obligation(path, "provider_conformance_and_return")
            }
            _ => Err(mismatch(path)),
        }
    }

    fn block(
        &mut self,
        path: &str,
        offset: usize,
        source: &[S],
        ir: &[Instruction<'_>],
    ) -> Result<()> {
        require(source.len() == ir.len(), path)?;
        for (i, (source, instruction)) in source.iter().zip(ir).enumerate() {
            self.statement(&format!("{path}/{}", i + offset), source, instruction)?;
        }
        Ok(())
    }

    fn statement(&mut self, path: &str, stmt: &S, step: &Instruction<'_>) -> Result<()> {
        require(step.source == path, path)?;
        self.statements += 1;
        match (stmt, &step.operation) {
            (
                S::Let {
                    id,
                    ty,
                    initializer,
                }
                | S::TempLet {
                    id,
                    ty,
                    initializer,
                },
                Operation::Bind {
                    id: binding,
                    ty: actual,
                    value,
                    joins,
                },
            ) => {
                require(
                    id == binding && ty == *actual && *joins == matches!(stmt, S::TempLet { .. }),
                    path,
                )?;
                self.term(&format!("{path}/initializer"), initializer, value)
            }
            (
                S::Assign {
                    place: Place::Local { id },
                    value,
                },
                Operation::SetLocal {
                    id: binding,
                    value: term,
                },
            ) => {
                require(id == binding, path)?;
                self.term(&format!("{path}/value"), value, term)
            }
            (
                S::Assign {
                    place: Place::Element { base, index },
                    value,
                },
                Operation::SetElement {
                    base: actual_base,
                    index: actual_index,
                    value: term,
                },
            ) => {
                self.term(&format!("{path}/value"), value, term)?;
                self.term(&format!("{path}/place/base"), base, actual_base)?;
                self.term(&format!("{path}/place/index"), index, actual_index)?;
                self.obligation(&format!("{path}/place"), "write_bounds")
            }
            (S::Block { statements }, Operation::Scope { body }) => {
                self.block(&format!("{path}/statements"), 0, statements, body)
            }
            (
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                },
                Operation::Branch {
                    condition: test,
                    on_true,
                    on_false,
                },
            ) => {
                self.term(&format!("{path}/condition"), condition, test)?;
                self.block(&format!("{path}/then_branch"), 0, then_branch, on_true)?;
                self.block(&format!("{path}/else_branch"), 0, else_branch, on_false)
            }
            (
                S::While {
                    condition,
                    body,
                    measure,
                },
                Operation::While {
                    condition: test,
                    body: steps,
                    rank,
                },
            ) => {
                require(
                    measure.counter == rank.counter
                        && rank.width == 64
                        && measure.direction == LoopDirection::IncrementToBound
                        && measure.bound == (E::Binding { id: rank.bound }),
                    path,
                )?;
                for rule in [
                    "loop_initialization",
                    "loop_preservation",
                    "loop_exit",
                    "loop_decrease",
                ] {
                    self.obligation(path, rule)?;
                }
                self.term(&format!("{path}/condition"), condition, test)?;
                self.block(&format!("{path}/body"), 0, body, steps)
            }
            (S::Return { value }, Operation::Return { value: term }) => {
                self.term(&format!("{path}/value"), value, term)?;
                self.obligation(path, "boolean_outcome")
            }
            _ => Err(mismatch(path)),
        }
    }
}

impl FrameVir<'_> {
    /// Compare the supplied VIR and ordered obligations to typed source.
    /// The caller binds this result to the resolved named record and profile.
    pub fn check_correspondence(&self, source: &ScalarBody) -> Result<CheckedCorrespondence> {
        let path = "/body/statements";
        require(
            self.schema_version == 1
                && self.parameters == source.parameters
                && self.result == &source.result,
            "/body",
        )?;
        let Some((entry, rest)) = self.entry.split_first() else {
            return Err(mismatch(path));
        };
        let Operation::Bind {
            id,
            ty: BodyType::Scalar(ScalarType::Usize),
            value: Term::EntryLength { loan },
            joins: false,
        } = &entry.operation
        else {
            return Err(mismatch(path));
        };
        require(
            entry.source == "/body/statements/0" && loan.result_binding() == *id,
            path,
        )?;
        loan.replay(source)?;
        let entry = &self.entry_narrowing;
        require(
            entry.premise == super::vir_prefix::extent::PREMISE
                && entry.source == "/body/statements/2/initializer"
                && entry.interval == super::vir_prefix::extent::check(source, &entry.obligation)?,
            "/body/statements/2/initializer",
        )?;
        let mut replay = Replay {
            obligations: &self.obligations,
            calls: &self.calls,
            statements: 1,
            expressions: 1,
        };
        replay.block(path, 1, &source.statements[1..], rest)?;
        require(
            replay.calls.is_empty() && replay.obligations.is_empty(),
            path,
        )?;
        Ok(CheckedCorrespondence {
            statements: replay.statements,
            expressions: replay.expressions,
            obligations: self.obligations.len(),
            calls: self.calls.len(),
            scope: "ordered typed operations and obligation sites",
        })
    }
}

/// Reconcile the abstract checker's observed capacity results with the
/// independent inclusive acceptance interval and the two eager calls.
pub fn check_entry_deductions(source: &CheckedSource) -> Result<()> {
    let declined = |statement| {
        Some(EntryReturn {
            source: format!("/body/statements/{statement}/then_branch/0"),
            value: false,
        })
    };
    let expected = [
        Partition {
            length: [0, 8],
            continues: false,
            ordered_capacity_results: Some([0, 1]),
            returned: declined(5),
        },
        Partition {
            length: [9, 1284],
            continues: true,
            ordered_capacity_results: Some([1, 1]),
            returned: None,
        },
        Partition {
            length: [1285, i32::MAX as u64],
            continues: false,
            ordered_capacity_results: Some([1, 0]),
            returned: declined(6),
        },
        Partition {
            length: [i32::MAX as u64 + 1, u64::MAX],
            continues: false,
            ordered_capacity_results: None,
            returned: declined(1),
        },
    ];
    if source.entry_partitions != expected {
        return Err(invalid(
            "validator entry outcome differs at /body/statements/3/initializer",
        ));
    }
    // Geometry is 4 header bytes and one 5-byte record per ordinal.
    // Check the actual ordered pairs as well as their cardinality.
    let counts = 1..=256;
    require(
        source
            .layout_points
            .iter()
            .copied()
            .eq(counts.clone().map(|count| [4 + 5 * count, count]))
            && source.layout_continuations == counts.clone().count()
            && source.record_entries == counts.map(|count| count as usize).sum::<usize>(),
        "/body/statements/15/condition/left",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{Comparison, DirectCallSignature, ScalarCallSignature};

    fn boolean(value: bool) -> E {
        E::Bool { value }
    }

    fn run(
        source: &[S],
        instructions: &[Instruction<'_>],
        obligations: &[Site],
        calls: Calls<'_>,
    ) -> Result<()> {
        let mut replay = Replay {
            obligations,
            calls,
            statements: 0,
            expressions: 0,
        };
        replay.block("/test", 0, source, instructions)?;
        require(
            replay.obligations.is_empty() && replay.calls.is_empty(),
            "/test",
        )
    }

    #[test]
    fn rejects_lost_reordered_or_changed_obligations_and_results() {
        let yes = boolean(true);
        let no = boolean(false);
        let source = [
            S::Return { value: yes.clone() },
            S::Return { value: no.clone() },
        ];
        let step = |path: &str, value| Instruction {
            source: path.into(),
            operation: Operation::Return {
                value: Term::Atom { value },
            },
        };
        let site = |path: &str| Site {
            source: path.into(),
            kind: "boolean_outcome",
        };
        let mut obligations = [site("/test/0"), site("/test/1")];
        let mut steps = [step("/test/0", &yes), step("/test/1", &no)];
        assert!(run(&source, &steps, &obligations, &[]).is_ok());
        assert!(run(&source, &steps, &obligations[..1], &[]).is_err());
        assert!(run(&source, &steps[..1], &obligations, &[]).is_err());
        obligations.swap(0, 1);
        assert!(run(&source, &steps, &obligations, &[]).is_err());
        obligations.swap(0, 1);
        steps.swap(0, 1);
        assert!(run(&source, &steps, &obligations, &[]).is_err());
        steps.swap(0, 1);
        steps[1] = step("/test/1", &yes);
        assert!(run(&source, &steps, &obligations, &[]).is_err());
    }

    #[test]
    fn rejects_eager_or_reversed_short_circuit_selection() {
        let left = boolean(false);
        let right = E::Binding { id: 0 };
        let skipped = boolean(false);
        let source = E::LogicalAnd {
            left: Box::new(left.clone()),
            right: Box::new(right.clone()),
        };
        let select = |yes, no| Term::Select {
            condition: Box::new(Term::Atom { value: &left }),
            on_true: Box::new(Term::Atom { value: yes }),
            on_false: Box::new(Term::Atom { value: no }),
        };
        let mut replay = Replay {
            obligations: &[],
            calls: &[],
            statements: 0,
            expressions: 0,
        };
        assert!(replay
            .term("/guard", &source, &select(&right, &skipped))
            .is_ok());
        assert!(replay
            .term("/guard", &source, &select(&skipped, &right))
            .is_err());
        assert!(replay
            .term("/guard", &source, &select(&right, &right))
            .is_err());
    }

    #[test]
    fn rejects_substituted_pin_operand_order_and_guard_polarity() -> Result<()> {
        let integer = |n: u32| E::Integer {
            ty: ScalarType::I32,
            value: n.to_string(),
        };
        let lo = integer(9);
        let hi = integer(1284);
        let pin = DirectCall {
            impl_hash: "1".repeat(64),
            required_contract_hash: "2".repeat(64),
        };
        let wrong = DirectCall {
            impl_hash: "3".repeat(64),
            ..pin.clone()
        };
        let signature: DirectCallSignature = ScalarCallSignature {
            parameters: vec![ScalarType::I32; 2],
            result: ScalarType::I32,
        }
        .into();
        let source = E::DirectCall {
            reference: pin.clone(),
            signature: signature.clone(),
            arguments: vec![lo.clone(), hi.clone()],
        };
        let term = |reference, a, b| Term::Call {
            reference,
            signature: &signature,
            arguments: vec![Term::Atom { value: a }, Term::Atom { value: b }],
        };
        let obligation = Site {
            source: "/call".into(),
            kind: "provider_conformance_and_return",
        };
        let calls = [(&pin, "/call".into())];
        let check = |term| {
            Replay {
                obligations: std::slice::from_ref(&obligation),
                calls: &calls,
                statements: 0,
                expressions: 0,
            }
            .term("/call", &source, &term)
        };
        assert!(check(term(&pin, &lo, &hi)).is_ok());
        assert!(check(term(&wrong, &lo, &hi)).is_err());
        assert!(check(term(&pin, &hi, &lo)).is_err());
        let guard = E::Compare {
            operator: Comparison::Less,
            left: Box::new(lo.clone()),
            right: Box::new(hi.clone()),
        };
        let comparison = Term::Compare {
            operator: Comparison::Greater,
            left: Box::new(Term::Atom { value: &lo }),
            right: Box::new(Term::Atom { value: &hi }),
        };
        assert!(Replay {
            obligations: &[],
            calls: &[],
            statements: 0,
            expressions: 0
        }
        .term("/guard", &guard, &comparison)
        .is_err());
        Ok(())
    }
}
