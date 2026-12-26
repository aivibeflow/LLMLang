//! U018 check for the borrowed argument frontier in the retained historical fixture.

use llmlang_spg::canonical_ast::{
    parse_body_type_annotation as surface, AuthoredExpression as E, AuthoredStatement as S,
    BodyType, DirectCall, DirectCallSignature, ScalarBody, ScalarType,
};
use quote::ToTokens;
use serde_json::Value;
use syn::{visit_mut::VisitMut, Block, Expr, ExprCall, Lit, RangeLimits};

const IDENTIFIER: &str = "d16444f4ae7ba772dd8ad237363cf1e5efdeda15c902ee6164f9dbe9c275a852";
const DECLARATION: &str = "fec6b6e4fc4d076f9e72daa5041ebb57e326df4a528ab3c55953ac160fcf7aef";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const ARCHIVE: &str = include_str!("../../server/tests/fixtures/bootstrap_spg_framing/functions.json");
const SIGNATURES: &str =
    include_str!("../../server/tests/fixtures/bootstrap_spg_framing/function_signatures.json");

struct Calls<'a> {
    pin: &'a str,
    arguments: Vec<ExprCall>,
}

impl VisitMut for Calls<'_> {
    fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
        if matches!(call.func.as_ref(), Expr::Path(path) if path.path.is_ident("call"))
            && matches!(call.args.first(), Some(Expr::Lit(literal))
                if matches!(&literal.lit, Lit::Str(pin) if pin.value() == self.pin))
        {
            self.arguments.push(call.clone());
        }
        syn::visit_mut::visit_expr_call_mut(self, call);
    }
}

fn row<'a>(archive: &'a [Value], pin: &str) -> &'a Value {
    let mut matches = archive.iter().filter(|row| row["implHash"] == pin);
    let result = matches.next().expect("exact archive implementation");
    assert!(matches.next().is_none());
    result
}

#[test]
fn three_archived_windows_type_check_but_exact_borrowed_calls_refuse_them() {
    let archive: Vec<Value> = serde_json::from_str(ARCHIVE).unwrap();
    let signatures: Vec<Value> = serde_json::from_str(SIGNATURES).unwrap();
    let cases = [
        (
            "b287925062b745c4d4f740d8f0e40c9a8d2299cfa66fd24a1ceb0371e59851d8",
            IDENTIFIER,
            9,
            154,
            "name",
            "prefix",
            None,
            "stdlib_enum",
            1,
        ),
        (
            "dcba8f545356617dc53d8d631976fdd9ccb253e58e0bc81ba1e3c11504fd0e34",
            DECLARATION,
            17,
            161,
            "record",
            "start",
            Some("end"),
            "link",
            1,
        ),
        (
            DECLARATION,
            IDENTIFIER,
            9,
            154,
            "name",
            "7",
            None,
            "true",
            2,
        ),
    ];

    for (caller, pin, line, column, base, start, end, other, occurrences) in cases {
        let text = row(&archive, caller)["canonicalBody"].as_str().unwrap();
        let callee = row(&archive, pin);
        let (prototype, other_type, result_type) = if pin == IDENTIFIER {
            (
                "(name: ByteSlice, mixed_case: Bool) -> Bool",
                "Bool",
                "Bool",
            )
        } else {
            (
                "(input: ByteSlice, type_hash: ByteSlice) -> ByteVec",
                "ByteSlice",
                "ByteVec",
            )
        };
        let signature = signatures
            .iter()
            .find(|item| item["functionSignatureHash"] == callee["functionSignatureHash"])
            .unwrap();
        assert_eq!(signature["functionSignatureContent"], prototype);
        assert_eq!(callee["providedContractHash"], CONTRACT);
        let source_line = text.lines().nth(line - 1).unwrap();
        assert!(source_line[column - 1..]
            .starts_with(&format!("&{base}[{start}..{}]", end.unwrap_or("")),));

        let mut syntax = syn::parse_str::<Block>(text).unwrap();
        let mut calls = Calls {
            pin,
            arguments: Vec::new(),
        };
        calls.visit_block_mut(&mut syntax);
        assert_eq!(calls.arguments.len(), occurrences);
        let call = &calls.arguments[0];
        assert_eq!(call.args.len(), 4);
        assert!(matches!(&call.args[1], Expr::Lit(contract)
            if matches!(&contract.lit, Lit::Str(value) if value.value() == CONTRACT)));
        let Expr::Reference(view) = &call.args[2] else {
            panic!("expected shared range")
        };
        assert!(view.attrs.is_empty() && view.mutability.is_none());
        let Expr::Index(index) = view.expr.as_ref() else {
            panic!("expected range expression")
        };
        assert!(matches!(index.expr.as_ref(), Expr::Path(path) if path.path.is_ident(base)));
        let Expr::Range(range) = index.index.as_ref() else {
            panic!("expected exact range")
        };
        assert!(range.attrs.is_empty() && matches!(range.limits, RangeLimits::HalfOpen(_)));
        assert_eq!(
            range.start.as_ref().unwrap().to_token_stream().to_string(),
            start
        );
        assert_eq!(
            range
                .end
                .as_ref()
                .map(|expr| expr.to_token_stream().to_string()),
            end.map(str::to_owned)
        );
        assert_eq!(call.args[3].to_token_stream().to_string(), other);

        let shared = surface("ByteSlice").unwrap();
        let mut parameters = vec![(base.into(), shared.clone())];
        let usize_ty = BodyType::Scalar(ScalarType::Usize);
        let mut bound = |source: &str| {
            if source == "7" {
                E::Integer {
                    ty: ScalarType::Usize,
                    value: source.into(),
                }
            } else {
                parameters.push((source.into(), usize_ty.clone()));
                E::Name(source.into())
            }
        };
        let start = bound(start);
        let end = end.map(&mut bound);
        let range = |start: E| E::RangeSlice {
            base: Box::new(E::Name(base.into())),
            start: Box::new(start),
            end: end.clone().map(Box::new),
        };
        let other_ty = surface(other_type).unwrap();
        let other = if other == "true" {
            E::Bool(true)
        } else {
            parameters.push((other.into(), other_ty.clone()));
            E::Name(other.into())
        };
        let length = |start| {
            ScalarBody::normalize(
                &parameters,
                usize_ty.clone(),
                &[S::Return(E::SliceLen {
                    operand: Box::new(range(start)),
                })],
            )
        };
        assert!(length(start.clone()).is_ok(), "{caller}");
        let signed = E::Integer {
            ty: ScalarType::I32,
            value: "0".into(),
        };
        assert_eq!(
            length(signed).unwrap_err().to_string(),
            "a range view start requires a Usize bound"
        );

        let result = surface(result_type).unwrap();
        let signature =
            DirectCallSignature::borrowed(vec![shared, other_ty], result.clone()).unwrap();
        let invoke = |first| {
            ScalarBody::normalize(
                &parameters,
                result.clone(),
                &[S::Return(E::DirectCall {
                    reference: DirectCall {
                        impl_hash: pin.into(),
                        required_contract_hash: CONTRACT.into(),
                    },
                    signature: signature.clone(),
                    arguments: vec![first, other.clone()],
                })],
            )
        };
        assert!(invoke(E::Name(base.into())).is_ok(), "{caller}");
        assert_eq!(
            invoke(range(start)).unwrap_err().to_string(),
            "invalid direct byte input or borrow"
        );
    }
}
