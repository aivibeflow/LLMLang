//! Compare native code emitted from the typed validator with the archived source.
use super::{canonical, validation, validator_native_comparison::emit_validator, Result};
use quote::ToTokens;
use std::{fmt::Write, process::Command};
use syn::{parse_quote, visit_mut::VisitMut, Block, Expr, Stmt};

/// Give the archived witness its production-shaped checked return and borrowed calls.
fn checked_reference(source: &str) -> Result<Block> {
    struct CheckedResults;

    impl VisitMut for CheckedResults {
        fn visit_expr_mut(&mut self, expression: &mut Expr) {
            syn::visit_mut::visit_expr_mut(self, expression);
            match expression {
                Expr::Return(returned) => {
                    if let Some(value) = returned.expr.as_mut() {
                        let original = value.as_ref();
                        **value = parse_quote!(Ok(#original));
                    }
                }
                Expr::Call(call)
                    if matches!(call.func.as_ref(), Expr::Path(path)
                    if path.path.is_ident("layout") || path.path.is_ident("signed_read")) =>
                {
                    *expression = parse_quote!((#call?));
                }
                _ => {}
            }
        }
    }

    let mut syntax: Block = syn::parse_str(source).map_err(validation)?;
    CheckedResults.visit_block_mut(&mut syntax);
    let Some(Stmt::Expr(value, None)) = syntax.stmts.last_mut() else {
        return Err(validation("missing archived validator reference result"));
    };
    let original = &*value;
    *value = parse_quote!(Ok(#original));
    Ok(syntax)
}

/// Compare both results and ordered provider observations under the same fixture semantics.
pub(super) fn check_native_validator(
    body: &canonical::ScalarBody,
    source: &str,
    cases: &[(Vec<u8>, u8, bool)],
) -> Result<()> {
    use canonical::{
        ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_FRAME_LAYOUT, ACTIVE_BOOTSTRAP_SIGNED_READ,
        ACTIVE_BOOTSTRAP_STRIDE, BOOTSTRAP_LENGTH_CONTRACT,
    };
    let mut reference = source.to_owned();
    for (pin, function, occurrences) in [
        (ACTIVE_BOOTSTRAP_CAPACITY, "capacity", 2),
        (ACTIVE_BOOTSTRAP_FRAME_LAYOUT, "layout", 1),
        (ACTIVE_BOOTSTRAP_STRIDE, "stride", 1),
        (ACTIVE_BOOTSTRAP_SIGNED_READ, "signed_read", 1),
    ] {
        let prefix = format!(r#"call("{pin}", "{BOOTSTRAP_LENGTH_CONTRACT}","#);
        assert_eq!(reference.matches(&prefix).count(), occurrences);
        reference = reference.replace(&prefix, &format!("{function}("));
    }
    assert!(!reference.contains("call("));

    let reference = checked_reference(&reference)?.to_token_stream();
    let mut program = HARNESS.to_owned();
    program.push_str(&emit_validator(body)?);
    writeln!(
        program,
        "fn validate_reference(input: &[u8], callee_arity: u8) -> Result<bool, LlmlangError> {reference}"
    ).unwrap();
    let errors = arithmetic_error_witnesses(body)?;
    program.push_str(&errors);
    program.push_str("\nfn main() {\n");
    for (bytes, arity, expected) in cases {
        writeln!(
            program,
            "    compare(&{bytes:?}, {arity}, Fault::None, Ok({expected}));"
        )
        .unwrap();
    }
    program.push_str(SCRIPTED_CASES);

    let directory = tempfile::tempdir()?;
    let input = directory.path().join("validator.rs");
    let output = directory.path().join("validator");
    std::fs::write(&input, program)?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let build = Command::new(&rustc)
            .args([
                "--edition=2021",
                "-C",
                optimization,
                "-C",
                "overflow-checks=yes",
            ])
            .arg(&input)
            .arg("-o")
            .arg(&output)
            .output()?;
        assert!(
            build.status.success(),
            "{optimization}: {}",
            String::from_utf8_lossy(&build.stderr)
        );
        let run = Command::new(&output).output()?;
        assert!(
            run.status.success(),
            "{optimization}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    Ok(())
}

/// Exercise checked arithmetic variants separately from the validator's proved input domain.
fn arithmetic_error_witnesses(body: &canonical::ScalarBody) -> Result<String> {
    use canonical::{CheckedArithmetic, Comparison, Expression, ScalarType, Statement};

    let mut text = String::new();
    let integer = |value: i32| {
        Box::new(Expression::Integer {
            ty: ScalarType::I32,
            value: value.to_string(),
        })
    };
    for (name, operator, left, right) in [
        ("arithmetic_division_zero", CheckedArithmetic::Divide, 1, 0),
        (
            "arithmetic_division_overflow",
            CheckedArithmetic::Divide,
            i32::MIN,
            -1,
        ),
        (
            "arithmetic_addition_overflow",
            CheckedArithmetic::Add,
            i32::MAX,
            1,
        ),
    ] {
        let mut fixture = body.clone();
        fixture.statements = vec![Statement::Return {
            value: Expression::Compare {
                operator: Comparison::Equal,
                left: Box::new(Expression::CheckedArithmetic {
                    operator,
                    left: integer(left),
                    right: integer(right),
                }),
                right: integer(0),
            },
        }];
        text.push_str(&emit_validator(&fixture)?.replacen(
            "fn validate_candidate(",
            &format!("fn {name}("),
            1,
        ));
    }
    Ok(text)
}

const HARNESS: &str = r#"
#![allow(unused_mut, unused_variables, unused_parens, unused_assignments)]
use std::cell::{Cell, RefCell};
type I32 = i32;
type U8 = u8;
type USize = usize;
mod slice { pub fn len(input: &[u8]) -> usize { input.len() } }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LlmlangError { ArithmeticOverflow, DivisionByZero, InvalidInput }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fault {
    None, CapacityError(LlmlangError), CapacityZero, LayoutError(LlmlangError),
    StrideError(LlmlangError), ReadError(LlmlangError), NegativeStride, NegativeByte,
    WideOpcode, FarOffset,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Event { Capacity(i32, i32), Layout(i32), Stride(i32), Read(i32) }
thread_local! {
    static TRACE: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static FAULT: Cell<Fault> = const { Cell::new(Fault::None) };
}
fn capacity(minimum: i32, maximum: i32) -> Result<i32, LlmlangError> {
    TRACE.with_borrow_mut(|trace| trace.push(Event::Capacity(minimum, maximum)));
    match (minimum, maximum, FAULT.get()) {
        (9, 19, Fault::CapacityError(error)) => Err(error),
        (9, 19, Fault::CapacityZero) => Ok(0),
        _ => Ok(i32::from(minimum <= maximum)),
    }
}
fn layout(input: &[u8], count: i32) -> Result<i32, LlmlangError> {
    TRACE.with_borrow_mut(|trace| trace.push(Event::Layout(count)));
    if let Fault::LayoutError(error) = FAULT.get() { return Err(error); }
    Ok(i32::from((1..=256).contains(&count) && input.len() == 4 + 5 * count as usize))
}
fn stride(index: i32) -> Result<i32, LlmlangError> {
    TRACE.with_borrow_mut(|trace| trace.push(Event::Stride(index)));
    match (index, FAULT.get()) {
        (1, Fault::StrideError(error)) => Err(error),
        (1, Fault::NegativeStride) => Ok(-1),
        (1, Fault::FarOffset) => Ok(1284),
        (0..=255, _) => Ok(4 + 5 * index),
        _ => Ok(-1),
    }
}
fn signed_read(input: &[u8], offset: i32) -> Result<i32, LlmlangError> {
    TRACE.with_borrow_mut(|trace| trace.push(Event::Read(offset)));
    match (offset, FAULT.get()) {
        (9, Fault::NegativeByte) => return Ok(-1),
        (9, Fault::ReadError(error)) => return Err(error),
        (9, Fault::WideOpcode) => return Ok(256),
        (1284, Fault::FarOffset) => return Ok(i32::from(b'c')),
        _ => {}
    }
    Ok(usize::try_from(offset).ok().and_then(|index| input.get(index)).copied().map_or(-1, i32::from))
}

fn compare(input: &[u8], arity: u8, fault: Fault, expected: Result<bool, LlmlangError>) -> Vec<Event> {
    FAULT.set(fault);
    let actual = validate_candidate(input, arity);
    let candidate_trace = TRACE.replace(Vec::new());
    let reference = validate_reference(input, arity);
    let reference_trace = TRACE.replace(Vec::new());
    assert_eq!(reference, expected, "reference: input length {}, arity {arity}, {fault:?}", input.len());
    assert_eq!(actual, expected, "candidate: input length {}, arity {arity}, {fault:?}", input.len());
    assert_eq!(candidate_trace, reference_trace, "input length {}, arity {arity}, {fault:?}", input.len());
    candidate_trace
}
"#;

const SCRIPTED_CASES: &str = r#"
    let frame = b"LS1\0c\0\0\0\0c\0\0\0\0c\0\0\0\0";
    let normal = [Event::Capacity(9, 19), Event::Capacity(19, 1284), Event::Layout(3),
        Event::Stride(0), Event::Read(4), Event::Stride(1), Event::Read(9), Event::Stride(2), Event::Read(14)];
    for (fault, expected, trace_length) in [
        (Fault::None, Ok(true), 9),
        (Fault::CapacityZero, Ok(false), 2),
        (Fault::NegativeStride, Ok(false), 6),
        (Fault::NegativeByte, Ok(false), 7),
    ] {
        assert_eq!(compare(frame, 0, fault, expected), normal[..trace_length]);
    }
    use LlmlangError::{ArithmeticOverflow, DivisionByZero, InvalidInput};
    for error in [ArithmeticOverflow, DivisionByZero, InvalidInput] {
        assert_eq!(compare(frame, 0, Fault::CapacityError(error), Ok(false)), normal[..2]);
        assert_eq!(compare(frame, 0, Fault::StrideError(error), Ok(false)), normal[..6]);
        assert_eq!(compare(frame, 0, Fault::LayoutError(error), Err(error)), normal[..3]);
        assert_eq!(compare(frame, 0, Fault::ReadError(error), Err(error)), normal[..7]);
    }
    assert_eq!(arithmetic_division_zero(&[], 0), Err(DivisionByZero));
    assert_eq!(arithmetic_division_overflow(&[], 0), Err(ArithmeticOverflow));
    assert_eq!(arithmetic_addition_overflow(&[], 0), Err(ArithmeticOverflow));

    // These scripted successes violate exact provider facts. Only the
    // comparison emitter's defensive checks are exercised here.
    FAULT.set(Fault::WideOpcode);
    assert_eq!(validate_candidate(frame, 0), Err(ArithmeticOverflow));
    assert_eq!(TRACE.replace(Vec::new()), normal[..7]);
    FAULT.set(Fault::FarOffset);
    assert_eq!(validate_candidate(frame, 0), Err(InvalidInput));
    let mut far_trace = normal[..6].to_vec();
    far_trace.push(Event::Read(1284));
    assert_eq!(TRACE.replace(Vec::new()), far_trace);
}
"#;
