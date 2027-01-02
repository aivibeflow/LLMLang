//! Exact source context for compound bodies that cannot infer parameter types.
use super::{framing_scan, owned, range};
use crate::{canonical_ast::{BodyType, ScalarBody}, invalid, Result};
use syn::{Block, Ident};

pub(super) enum Context {
    Cursor(super::owned_cursor::Context),
    Move(Ident),
    MoveAllocation(Ident),
    Utf8Transfer(Ident),
    ByteReservation { capacity: Ident, failure: Ident },
    Append { output: Ident, input: Ident },
    Range(Vec<(Ident, BodyType)>),
    Scan { input: Ident, mixed: Ident },
    SumTry { inputs: Vec<(String, BodyType)>, result: BodyType },
}

impl Context {
    pub(super) fn parse(signature: &str) -> Result<Option<Self>> {
        fn ident(text: &str) -> Result<Ident> {
            syn::parse_str(text).map_err(|error| invalid(format!("invalid named parameter: {error}")))
        }
        if let Some(kind) = super::owned_cursor::context(signature) {
            return Ok(Some(Self::Cursor(kind)));
        }
        if let Some(input) = super::utf8_transfer::parameter(signature)? {
            return Ok(Some(Self::Utf8Transfer(input)));
        }
        if let Some((capacity, failure)) = super::byte_reservation::parameters(signature) {
            return Ok(Some(Self::ByteReservation { capacity: ident(capacity)?, failure: ident(failure)? }));
        }
        let Some((parameters, result)) = signature.strip_prefix('(').and_then(|text| text.split_once(") -> "))
            else { return Ok(None) };
        if parameters.contains("Option<") || parameters.contains("Result<") {
            let sig = crate::signature::decode_signature(signature)?;
            if let Some(header) = super::parametric_sum::concrete_header(&sig) {
                let inputs = sig["parameters"].as_array().ok_or_else(|| invalid("missing sum inputs"))?
                    .iter()
                    .zip(header.parameters)
                    .map(|(p, ty)| Ok((
                        super::parametric_sum::name(p["name"].as_str().unwrap_or_default())?,
                        ty,
                    )))
                    .collect::<Result<Vec<_>>>()?;
                return Ok(Some(Self::SumTry { inputs, result: header.result }));
            }
        }
        if result == "ByteVec" {
            if let Some(input) = parameters.strip_suffix(": ByteVec") {
                return Ok(Some(Self::Move(ident(input)?)));
            }
            if let Some(input) = parameters.strip_suffix(": Allocation<U8>") {
                return Ok(Some(Self::MoveAllocation(ident(input)?)));
            }
        }
        if result == "Bool" {
            if let Some((output, input)) = parameters.strip_suffix(": Sequence<U8>")
                .and_then(|text| text.split_once(": \"&mut Allocation<U8>\", "))
            {
                return Ok(Some(Self::Append { output: ident(output)?, input: ident(input)? }));
            }
            let parameters = parameters.split(", ").collect::<Vec<_>>();
            if let [slice, offsets @ ..] = parameters.as_slice() {
                if let Some(slice) = slice.strip_suffix(": ByteSlice") {
                    if let [mixed] = offsets {
                        if let Some(mixed) = mixed.strip_suffix(": Bool") {
                            return Ok(Some(Self::Scan { input: ident(slice)?, mixed: ident(mixed)? }));
                        }
                    }
                }
            }
            if parameters.len() <= 3 && parameters.iter().filter(|p| p.ends_with(": ByteSlice")).count() == 1
                && parameters.iter().all(|p| p.ends_with(": ByteSlice") || p.ends_with(": USize"))
            {
                let slots = parameters.into_iter().map(|p| {
                    let (name, ty) = p.rsplit_once(": ").ok_or_else(|| invalid("missing range parameter type"))?;
                    Ok((ident(name)?, if ty == "ByteSlice" { range::bytes() } else { range::word() }))
                }).collect::<Result<_>>()?;
                return Ok(Some(Self::Range(slots)));
            }
        }
        Ok(None)
    }

    pub(super) fn body(&self, block: &Block) -> Result<ScalarBody> {
        self.with_references(block, &[])
    }

    pub(super) fn with_references(&self, block: &Block, refs: &[super::ScalarReference]) -> Result<ScalarBody> {
        if !refs.is_empty() && !matches!(self, Self::SumTry { .. }) {
            return Err(invalid("unexpected compound scalar references"));
        }
        match self {
            Self::Cursor(kind) => super::owned_cursor::project(block, kind).map(|(body, _)| body),
            Self::Utf8Transfer(input) => super::utf8_transfer::project(block, input),
            Self::ByteReservation { capacity, failure } => super::byte_reservation::project(block, capacity, failure),
            Self::Move(input) => owned::moved(block, input),
            Self::MoveAllocation(input) => owned::into_values(block, input),
            Self::Append { output, input } => owned::append(block, output, input),
            Self::Range(parameters) => match parameters.as_slice() {
                [(input, _)] if framing_scan::has_loop(block) => framing_scan::project(block, input, None),
                _ => range::project(block, parameters),
            },
            Self::Scan { input, mixed } => framing_scan::project(block, input, Some(mixed)),
            Self::SumTry { inputs, result } => {
                // Keep the existing control requirement for flat signatures.
                // A nested sum can be returned whole or wrapped directly.
                let sum = |ty: &BodyType| matches!(ty, BodyType::Option(_) | BodyType::Result(_, _));
                let nested = sum(result) && inputs.iter().map(|(_, ty)| ty).chain([result]).any(|ty| match ty {
                    BodyType::Option(item) => sum(item),
                    BodyType::Result(ok, err) => sum(ok) || sum(err),
                    _ => false,
                });
                let statements = super::parametric_sum::sequence_with(refs, nested, block, result, inputs.clone())?;
                // A guarded arm copies its suffix in the positional tree.
                // Bound the expansion before normalization, including replay.
                if statements.iter().map(guards).sum::<usize>() > 1 {
                    return Err(invalid("expected at most one Boolean payload guard"));
                }
                let body = ScalarBody::normalize(inputs, result.clone(), &statements)?;
                if !nested && !body.statements.iter().any(has_control) {
                    return Err(invalid("expected explicit sum propagation or a tail match"));
                }
                if super::ordinary_scalar::references(&serde_json::to_value(&body)?)? != refs {
                    return Err(invalid("sum call references must be exact and canonical"));
                }
                Ok(body)
            }
        }
    }
}

fn guards(stmt: &crate::canonical_ast::AuthoredStatement) -> usize {
    match stmt {
        crate::canonical_ast::AuthoredStatement::Match { arms, .. } => arms.iter().map(|arm| {
            usize::from(arm.guard.is_some()) + arm.statements.iter().map(guards).sum::<usize>()
        }).sum(),
        _ => 0,
    }
}

fn has_control(stmt: &crate::canonical_ast::Statement) -> bool {
    use crate::canonical_ast::{Expression as E, Statement as S};
    match stmt {
        S::Let { initializer: E::Try { .. }, .. } | S::Discard { value: E::Try { .. } } => true,
        S::Return { value: E::Some { operand } | E::SomeInteger { operand, .. } | E::Ok { operand } } =>
            matches!(operand.as_ref(), E::Try { .. }),
        S::Match { .. } => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(signature: &str, source: &str) {
        use crate::canonical_ast::{decode_body, encode_body, AstEnvelope, AST_ENCODING_VERSION};
        use crate::named_function_text::NamedFunctionText;

        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let sig = crate::parse_function_signature(&manifest, signature).unwrap();
        let context = Context::parse(signature).unwrap().unwrap();
        let body = context.body(&syn::parse_str(source).unwrap()).unwrap();
        let ast = AstEnvelope { encoding_version: AST_ENCODING_VERSION, body };
        let named = NamedFunctionText::from_typed_compound(source, &sig, &ast).unwrap().unwrap();
        named.check_signature(&sig).unwrap();
        let tree = serde_json::to_value(&ast).unwrap();
        assert_eq!(named.project(&"a".repeat(64)).unwrap(), tree);
        assert_eq!(decode_body(&encode_body(&tree).unwrap()).unwrap(), tree);
    }

    #[test]
    fn nested_sums_preserve_bindings_constructors_and_propagation() {
        let ty = "Result<Option<Bool>,Result<U8,I32>>";
        let signature = format!("(item: {ty}) -> {ty}");
        for body in [
            "{ item }",
            "{ Ok(item?) }",
            "{ let choice = item?; Ok(choice) }",
            "{ match item { Ok(choice) => Ok(choice), Err(reason) => Err(reason) } }",
            "{ match item { Ok(choice) => match choice { Some(x) => Ok(Some(x)), None => Ok(None) }, Err(e) => Err(e) } }",
        ] {
            round_trip(&signature, body);
        }
        round_trip("(item: Result<Option<U64>,Result<Bool,I32>>) -> Option<Option<U64>>",
            "{ match item { Ok(x) => Some(x), Err(_) => None } }");
        round_trip("(item: Option<Bool>, fallback: I32) -> Result<Option<Bool>,Option<I32>>",
            "{ match item { Some(x) => Ok(Some(x)), None => Err(Some(fallback)) } }");
        round_trip("(item: Option<Option<U64>>, x: U64) -> Option<Option<U64>>",
            "{ Some(Some(x)) }");
        round_trip("(item: Option<Option<Bool>>, fallback: Bool) -> Bool",
            "{ match item { Some(choice) => match choice { Some(x) => x, None => fallback }, None => fallback } }");
    }

    #[test]
    fn nested_sum_types_are_bounded_and_scoped() {
        use crate::named_function_text::parametric_sum::scalar_sum;
        let ty = format!("{}U64{}", "Option<".repeat(8), ">".repeat(8));
        round_trip(&format!("(item: {ty}) -> {ty}"), "{ Some(item?) }");
        assert!(scalar_sum(&format!("Result<Bool,{ty}>")).is_none());
        assert!(scalar_sum("Result<Option<Bool>, Result<U8, I32>>").is_some());
        for invalid in ["Option<Result<Bool,ByteVec>>", "Result<Option<T>,Bool>",
            "Option<Option<F32>>", "Result<Bool,Option<U128>>", "Result<Option<Bool>,  I32>"] {
            assert!(scalar_sum(invalid).is_none(), "{invalid}");
        }
        let ctx = Context::parse("(item: Option<Option<U64>>, x: Bool) -> Option<Option<U64>>")
            .unwrap().unwrap();
        for body in [
            "{ Some(Some(x)) }", "{ Some(None) }", "{ Some(Some(item?)) }",
            "{ Some(Ok(x)) }", "{ let choice = item?; item }",
            "{ match item { Some(choice) => Some(item), None => Some(choice) } }",
        ] {
            assert!(ctx.body(&syn::parse_str(body).unwrap()).is_err(), "{body}");
        }
        let flat = Context::parse("(item: Option<Bool>) -> Option<Bool>").unwrap().unwrap();
        assert!(flat.body(&syn::parse_quote!({ item })).is_err());
    }

    #[test]
    fn concrete_guard_scope_and_replay() {
        let ctx = Context::parse(r#"(a: Option<Bool>, b: "Result<Bool, I32>") -> Option<Bool>"#)
            .unwrap().unwrap();
        let text = "{ match a { Some(x) if x => return Some(x), Some(y) => match b {
            Ok(z) => Some(z), Err(_) => Some(y) }, None => None } }";
        let parse = |source: &str| ctx.body(&syn::parse_str(source).unwrap());
        let body = parse(text).unwrap();
        let printed = super::super::compound::render(&syn::parse_str(text).unwrap()).unwrap();
        assert_eq!(body, parse(&printed).unwrap());
        assert_eq!(body, parse(&text.replace("x", "enabled")).unwrap());
        assert_ne!(body, parse(&text.replace("Some(z)", "Some(y)")).unwrap());
        for edit in [
            text.replace("if x", "if y"),
            text.replace("Some(z)", "Some(x)"),
            text.replace("Ok(z)", "Ok(z) if z => Some(z), Ok(z)"),
            text.replace("Err(_)", "Err(mut e)"),
            text.replace("Some(y) },", "Some(z) },"),
        ] {
            assert!(parse(&edit).is_err(), "{edit}");
        }
    }
}

#[cfg(test)]
mod sum_exits {
    use super::Context;
    use crate::canonical_ast::{AstEnvelope, AST_ENCODING_VERSION, ScalarType, verification_ir::{
        sum_exits::{project, Returned, Projection}, terms::{Term, Sort},
    }};
    use crate::named_function_text::NamedFunctionText;

    fn inspect(signature: &str, source: &str) -> Projection {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let sig = crate::parse_function_signature(&manifest, signature).unwrap();
        let ctx = Context::parse(signature).unwrap().unwrap();
        let body = ctx.body(&syn::parse_str(source).unwrap()).unwrap();
        let ast = AstEnvelope { encoding_version: AST_ENCODING_VERSION, body };
        NamedFunctionText::from_typed_compound(source, &sig, &ast).unwrap().unwrap();
        project(&ast, &sig).unwrap()
    }

    fn flag(name: &str) -> Term { Term::symbol(name, Sort::Bool) }
    fn not(name: &str) -> Term { Term::apply("not", Sort::Bool, vec![flag(name)]) }

    #[test]
    fn integer_sum_payloads_keep_their_width_and_signedness() {
        let view = inspect("(input: Result<I64,U8>) -> Result<I64,U8>", "{ Ok(input?) }");
        let [failure, success] = view.exits.as_slice() else { panic!() };
        assert_eq!(failure.conditions, [not("arg0_tag")]);
        assert_eq!(success.conditions, [flag("arg0_tag")]);
        let Returned::Err(code) = &failure.value else { panic!() };
        let Returned::Ok(value) = &success.value else { panic!() };
        assert_eq!((code.ty, &code.term), (ScalarType::U8, &Term::symbol("arg0_error", Sort::Int)));
        assert_eq!((value.ty, &value.term), (ScalarType::I64, &Term::symbol("arg0_success", Sort::Int)));

        let sig = "(n: Option<U64>) -> Option<U64>";
        let view = inspect(sig, "{ match n { Some(v) => Some(v), None => None } }");
        assert_eq!(view.inputs["arg0_success"], ScalarType::U64);
        assert!(matches!(view.exits[1].value, Returned::None));
        assert!(Context::parse(&sig.replace("U64", "Option<I8>")).unwrap().is_some());
        for payload in ["ByteVec", "USize", "UWord", "Option<UWord>"] {
            assert!(Context::parse(&sig.replace("U64", payload)).unwrap().is_none());
        }
    }

    #[test]
    fn ordered_residuals_and_kept_binding() {
        let fixture = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../server/tests/unified_sum_contracts_e2e.py"));
        let field = |prefix| fixture.split_once(prefix).unwrap().1.split_once('\'').unwrap().0;
        let view = inspect(field("CHAIN = '"), field("PROPAGATE = '"));
        let [first,second,kept] = view.exits.as_slice() else { panic!() };
        assert_eq!(first.conditions, [not("arg0_tag")]);
        assert_eq!(second.conditions, [flag("arg0_tag"), not("arg1_tag")]);
        assert_eq!(kept.conditions, [flag("arg0_tag"), flag("arg1_tag")]);
        for (exit,name) in [(first,"arg0_error"), (second,"arg1_error")] {
            let Returned::Err(v) = &exit.value else { panic!() };
            assert_eq!(v.ty, ScalarType::I32);
            assert_eq!(v.term, Term::symbol(name, Sort::Int));
        }
        let Returned::Ok(v) = &kept.value else { panic!() };
        assert_eq!(v.ty, ScalarType::Bool);
        assert_eq!(v.term, flag("arg0_success"));
    }

    #[test]
    fn guard_false_reuses_the_selected_constructor() {
        let fixture = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../server/tests/unified_sum_contracts_e2e.py"));
        let sig = fixture.split_once("OPTION = \"").unwrap().1.split_once('"').unwrap().0;
        let body = fixture.split_once("OPTIONAL = \"\"\"").unwrap().1.split_once("\"\"\"").unwrap().0;
        let view = inspect(sig,body);
        let [fail_a,hit,fail_b,plain,miss] = view.exits.as_slice() else { panic!() };
        assert_eq!(fail_a.conditions, [flag("arg0_tag"), flag("arg0_success"), not("arg1_tag")]);
        assert_eq!(hit.conditions, [flag("arg0_tag"), flag("arg0_success"), flag("arg1_tag")]);
        assert_eq!(fail_b.conditions, [flag("arg0_tag"), not("arg0_success"), not("arg1_tag")]);
        assert_eq!(plain.conditions, [flag("arg0_tag"), not("arg0_success"), flag("arg1_tag")]);
        assert_eq!(miss.conditions, [not("arg0_tag")]);
        for e in [fail_a, fail_b, miss] { assert_eq!(e.value, Returned::None); }
        for (e, name) in [(hit, "arg1_success"), (plain, "arg2")] {
            let Returned::Some(v) = &e.value else { panic!() };
            assert_eq!(v.ty, ScalarType::Bool);
            assert_eq!(v.term, flag(name));
        }
    }

    #[test]
    fn nested_guard_match_and_forwarded_sum() {
        let fixture = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../server/tests/unified_guarded_sums_e2e.py"));
        let sig = fixture.split_once("ROUTE = ('").unwrap().1.split_once("')").unwrap().0.replace("'\n         '","");
        let body = fixture.split_once("BODY = \"\"\"").unwrap().1.split_once("\"\"\"").unwrap().0;
        let view = inspect(&sig,body);
        let [early, direct, backup_error, kept, primary_error, forwarded, forwarded_error] =
            view.exits.as_slice() else {panic!()};
        // A true guard returns immediately after primary?, without reading backup.
        assert_eq!(early.conditions, [flag("arg0_tag"), flag("arg0_success"), not("arg1_tag")]);
        assert_eq!(direct.conditions, [flag("arg0_tag"), flag("arg0_success"), flag("arg1_tag")]);

        // Only the unguarded Ok arm reaches backup?. Its success retains primary's value.
        assert_eq!(backup_error.conditions, [
            flag("arg0_tag"), not("arg0_success"), flag("arg1_tag"), not("arg2_tag"),
        ]);
        assert_eq!(kept.conditions, [
            flag("arg0_tag"), not("arg0_success"), flag("arg1_tag"), flag("arg2_tag"),
        ]);
        assert_eq!(primary_error.conditions, [flag("arg0_tag"), not("arg0_success"), not("arg1_tag")]);

        // None forwards backup directly, skipping the guard and primary.
        assert_eq!(forwarded.conditions, [not("arg0_tag"), flag("arg2_tag")]);
        assert_eq!(forwarded_error.conditions, [not("arg0_tag"), not("arg2_tag")]);
        for (e, name) in [(early, "arg1_error"), (backup_error, "arg2_error"),
                          (primary_error, "arg1_error"), (forwarded_error, "arg2_error")] {
            let Returned::Err(v) = &e.value else { panic!() };
            assert_eq!(v.ty, ScalarType::I32);
            assert_eq!(v.term, Term::symbol(name, Sort::Int));
        }
        for (e, name) in [(direct, "arg1_success"), (kept, "arg1_success"), (forwarded, "arg2_success")] {
            let Returned::Ok(v) = &e.value else { panic!() };
            assert_eq!(v.ty, ScalarType::Bool);
            assert_eq!(v.term, flag(name));
        }
    }
}
