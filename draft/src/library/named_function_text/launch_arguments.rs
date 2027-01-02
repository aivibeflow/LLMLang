//! Parse and print the name-preserving read-only startup dispatch.
use super::*;
use crate::canonical_ast::launch_arguments::{
    ArgumentGuard, Arm, Dispatch, EntryDispatch, Preflight,
};
use syn::{
    braced, bracketed, parenthesized,
    parse::{Parse, ParseStream},
    Ident, LitByteStr, LitInt, LitStr, Token,
};

pub(super) struct LaunchArguments {
    pub(super) parameter: Ident,
    pub(super) dispatch: EntryDispatch,
    mode_name: Option<Ident>,
    preflight_name: Option<Ident>,
}

fn binding_name(input: ParseStream<'_>) -> syn::Result<Ident> {
    let name: Ident = input.parse()?;
    crate::canonical_ast::lexical::binding_ident(&name.to_string())
        .ok_or_else(|| syn::Error::new(name.span(), "expected a plain startup binding"))?;
    Ok(name)
}

fn unsigned(input: ParseStream<'_>) -> syn::Result<u64> {
    let value: LitInt = input.parse()?;
    if !value.suffix().is_empty() {
        return Err(input.error("startup count and index require unsuffixed integer literals"));
    }
    value.base10_parse()
}

fn status(input: ParseStream<'_>) -> syn::Result<i32> {
    input.parse::<Token![return]>()?;
    let sign = if input.parse::<Option<Token![-]>>()?.is_some() {
        -1
    } else {
        1
    };
    let value: LitInt = input.parse()?;
    if !matches!(value.suffix(), "" | "i32") {
        return Err(input.error("startup dispatch requires an I32 exit status"));
    }
    i32::try_from(sign * i64::from(value.base10_parse::<u32>()?))
        .map_err(|_| input.error("startup exit status is outside I32"))
}

fn argument_test(
    input: ParseStream<'_>,
    parameter: &Ident,
    equal: bool,
) -> syn::Result<ArgumentGuard> {
    input.parse::<Token![&]>()?;
    let argument: Ident = input.parse()?;
    let index;
    bracketed!(index in input);
    let value = unsigned(&index)?;
    let range;
    bracketed!(range in input);
    range.parse::<Token![..]>()?;
    if equal {
        input.parse::<Token![==]>()?;
    } else {
        input.parse::<Token![!=]>()?;
    }
    let bytes: LitByteStr = input.parse()?;
    if argument != *parameter
        || !index.is_empty()
        || !range.is_empty()
        || !bytes.suffix().is_empty()
    {
        return Err(input.error("startup guard requires a whole shared view of one argument"));
    }
    Ok(ArgumentGuard {
        index: value,
        bytes: bytes.value(),
    })
}

fn parse_preflight(
    input: ParseStream<'_>,
    parameter: &Ident,
    mode_name: &Ident,
) -> syn::Result<(Ident, Preflight)> {
    input.parse::<Token![let]>()?;
    let name = binding_name(input)?;
    if name == *parameter || name == *mode_name {
        return Err(input.error("startup preflight cannot shadow its argument or mode binding"));
    }
    input.parse::<Token![=]>()?;
    if input.parse::<Ident>()? != *mode_name {
        return Err(input.error("startup preflight must read the selected mode"));
    }
    input.parse::<Token![==]>()?;
    let mode = input.parse::<LitInt>()?;
    if !matches!(mode.suffix(), "" | "u8") {
        return Err(input.error("startup preflight mode requires a U8 literal"));
    }
    let mode = mode.base10_parse()?;
    input.parse::<Token![&&]>()?;
    let selector = argument_test(input, parameter, true)?;
    input.parse::<Token![;]>()?;
    input.parse::<Token![if]>()?;
    if input.parse::<Ident>()? != name {
        return Err(input.error("startup preflight guard must read its binding"));
    }
    input.parse::<Token![&&]>()?;
    let checks;
    parenthesized!(checks in input);
    let mut required = vec![argument_test(&checks, parameter, false)?];
    while !checks.is_empty() {
        checks.parse::<Token![||]>()?;
        required.push(argument_test(&checks, parameter, false)?);
    }
    let reject;
    braced!(reject in input);
    let failure = status(&reject)?;
    reject.parse::<Token![;]>()?;
    if !reject.is_empty() {
        return Err(reject.error("unexpected startup preflight failure continuation"));
    }
    Ok((
        name,
        Preflight {
            mode,
            selector,
            required,
            failure,
        },
    ))
}

fn frame_branch(
    input: ParseStream<'_>,
    mode: &Ident,
) -> syn::Result<crate::canonical_ast::DirectCall> {
    input.parse::<Token![if]>()?;
    if input.parse::<Ident>()? != *mode {
        return Err(input.error("frame branch must read the selected startup mode"));
    }
    input.parse::<Token![==]>()?;
    if unsigned(input)? != 0 {
        return Err(input.error("frame branch is restricted to startup mode zero"));
    }
    let branch;
    braced!(branch in input);
    branch.parse::<Token![return]>()?;
    if branch.parse::<Ident>()? != "call" {
        return Err(
            branch.error("frame branch requires its exact run_frame implementation and contract")
        );
    }
    let arguments;
    parenthesized!(arguments in branch);
    let implementation = arguments.parse::<LitStr>()?;
    arguments.parse::<Token![,]>()?;
    let contract = arguments.parse::<LitStr>()?;
    branch.parse::<Token![as]>()?;
    if !arguments.is_empty()
        || !implementation.suffix().is_empty()
        || !contract.suffix().is_empty()
        || branch.parse::<Ident>()? != "I32"
    {
        return Err(
            branch.error("frame branch requires a zero-argument call and lossless I32 conversion")
        );
    }
    branch.parse::<Token![;]>()?;
    if !branch.is_empty() {
        return Err(branch.error("unexpected statements after the startup frame return"));
    }
    let reference = crate::canonical_ast::DirectCall {
        impl_hash: implementation.value(),
        required_contract_hash: contract.value(),
    };
    reference
        .validate()
        .map_err(|err| branch.error(err.to_string()))?;
    Ok(reference)
}

impl Parse for LaunchArguments {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let body;
        braced!(body in input);
        // After the arity rejection each read is dominated by the same
        // immutable count. Preserve the order of whole-argument tests in
        // the existing match encoding, including overlapping byte guards.
        if body.peek(Token![if]) {
            body.parse::<Token![if]>()?;
            let namespace: Ident = body.parse()?;
            body.parse::<Token![::]>()?;
            let operation: Ident = body.parse()?;
            let args;
            parenthesized!(args in body);
            let parameter = binding_name(&args)?;
            if namespace != "slice" || operation != "len" || !args.is_empty() {
                return Err(body.error("startup guard requires intrinsic slice::len"));
            }
            body.parse::<Token![!=]>()?;
            let count = unsigned(&body)?;
            let rejected;
            braced!(rejected in body);
            let fallback = status(&rejected)?;
            rejected.parse::<Token![;]>()?;
            if !rejected.is_empty() {
                return Err(rejected.error("unexpected continuation of startup rejection"));
            }
            let mut arms = Vec::new();
            while body.peek(Token![if]) {
                body.parse::<Token![if]>()?;
                let guard = argument_test(&body, &parameter, true)?;
                if guard.index >= count {
                    return Err(body.error("startup argument index exceeds guarded count"));
                }
                let branch;
                braced!(branch in body);
                let result = status(&branch)?;
                branch.parse::<Token![;]>()?;
                if !branch.is_empty() {
                    return Err(branch.error("unexpected continuation of startup byte test"));
                }
                arms.push(Arm { count, guard: Some(guard), status: result });
            }
            if !body.peek(Token![return]) {
                return Err(body.error("after the arity guard only ordered argument byte tests and a final status are supported"));
            }
            let accepted = status(&body)?;
            body.parse::<Token![;]>()?;
            if !body.is_empty() {
                return Err(body.error("unexpected continuation of startup guard"));
            }
            arms.push(Arm { count, guard: None, status: accepted });
            return Ok(Self {
                parameter,
                dispatch: EntryDispatch::Exit(Dispatch { arms, fallback }),
                mode_name: None,
                preflight_name: None,
            });
        }
        let mode_name = if body.peek(Token![let]) {
            body.parse::<Token![let]>()?;
            let name = binding_name(&body)?;
            body.parse::<Token![:]>()?;
            if body.parse::<Ident>()? != "U8" {
                return Err(body.error("startup mode binding requires U8"));
            }
            body.parse::<Token![=]>()?;
            Some(name)
        } else {
            None
        };
        body.parse::<Token![match]>()?;
        let namespace: Ident = body.parse()?;
        body.parse::<Token![::]>()?;
        let operation: Ident = body.parse()?;
        let args;
        parenthesized!(args in body);
        let parameter = binding_name(&args)?;
        if namespace != "slice" || operation != "len" || !args.is_empty() {
            return Err(body.error("startup dispatch requires the intrinsic slice::len count"));
        }
        let branches;
        braced!(branches in body);
        let mut arms = Vec::new();
        while !branches.peek(Token![_]) {
            let count = unsigned(&branches)?;
            let guard = if branches.peek(Token![if]) {
                branches.parse::<Token![if]>()?;
                Some(argument_test(&branches, &parameter, true)?)
            } else {
                None
            };
            branches.parse::<Token![=>]>()?;
            let value = if mode_name.is_some() {
                let literal = branches.parse::<LitInt>()?;
                if !matches!(literal.suffix(), "" | "u8") {
                    return Err(branches.error("startup mode arm requires a U8 literal"));
                }
                i32::from(literal.base10_parse::<u8>()?)
            } else {
                status(&branches)?
            };
            arms.push(Arm {
                count,
                guard,
                status: value,
            });
            branches.parse::<Token![,]>()?;
        }
        branches.parse::<Token![_]>()?;
        branches.parse::<Token![=>]>()?;
        let fallback = status(&branches)?;
        branches.parse::<Option<Token![,]>>()?;
        if !branches.is_empty() {
            return Err(branches.error("unexpected arm after the startup fallback"));
        }
        let dispatch = Dispatch { arms, fallback };
        let mut preflight_name = None;
        let dispatch = if let Some(name) = &mode_name {
            body.parse::<Token![;]>()?;
            if *name == parameter {
                return Err(body.error("startup mode cannot shadow its argument binding"));
            }
            let frame = if body.peek(Token![if]) {
                Some(frame_branch(&body, name)?)
            } else {
                None
            };
            let preflight = if body.peek(Token![let]) {
                let (name, preflight) = parse_preflight(&body, &parameter, name)?;
                preflight_name = Some(name);
                Some(preflight)
            } else {
                None
            };
            if !body.peek(Token![return]) {
                return Err(body.error("startup mode continuation requires a checked body"));
            }
            body.parse::<Token![return]>()?;
            if body.parse::<Ident>()? != *name {
                return Err(body.error("startup result must read the selected mode binding"));
            }
            body.parse::<Token![as]>()?;
            if body.parse::<Ident>()? != "I32" {
                return Err(
                    body.error("startup mode result requires a lossless U8 to I32 conversion")
                );
            }
            body.parse::<Token![;]>()?;
            EntryDispatch::BindMode {
                dispatch,
                frame,
                preflight,
            }
        } else {
            EntryDispatch::Exit(dispatch)
        };
        if !body.is_empty() {
            return Err(body.error("unexpected statements after the startup dispatch"));
        }
        Ok(Self {
            parameter,
            dispatch,
            mode_name,
            preflight_name,
        })
    }
}

impl LaunchArguments {
    pub(super) fn check_signature(&self, signature: &FunctionSignature) -> Result<()> {
        if !launch_args_parameter(&signature.typed)
            .is_some_and(|parameter| self.parameter == parameter)
        {
            return Err(invalid(
                "LaunchArgs dispatch disagrees with its ordinary entry signature",
            ));
        }
        Ok(())
    }

    pub(super) fn render(&self) -> String {
        use std::fmt::Write;
        let parameter = &self.parameter;
        let (head, selected, dispatch) = match &self.dispatch {
            EntryDispatch::Exit(dispatch) => ("".to_owned(), "return ", dispatch),
            EntryDispatch::BindMode { dispatch, .. } => {
                let name = self.mode_name.as_ref().expect("parsed mode binding");
                (format!("let {name}: U8 = "), "", dispatch)
            }
        };
        let mut text = format!("{{\n    {head}match slice::len({parameter}) {{\n");
        for arm in &dispatch.arms {
            write!(text, "        {}", arm.count).expect("write to string");
            if let Some(guard) = &arm.guard {
                let bytes = proc_macro2::Literal::byte_string(&guard.bytes);
                write!(text, " if &{parameter}[{}][..] == {bytes}", guard.index)
                    .expect("write to string");
            }
            writeln!(text, " => {selected}{},", arm.status).expect("write to string");
        }
        write!(text, "        _ => return {},\n    }}", dispatch.fallback)
            .expect("write to string");
        if let Some(name) = &self.mode_name {
            text.push(';');
            if let Some(frame) = self.dispatch.frame() {
                write!(
                    text,
                    "\n    if {name} == 0 {{ return call(\"{}\", \"{}\") as I32; }}",
                    frame.impl_hash, frame.required_contract_hash
                )
                .expect("write to string");
            }
            if let EntryDispatch::BindMode {
                preflight: Some(preflight),
                ..
            } = &self.dispatch
            {
                let gate = self
                    .preflight_name
                    .as_ref()
                    .expect("parsed preflight binding");
                let mode = preflight.mode;
                let selector = &preflight.selector;
                let selector_bytes = proc_macro2::Literal::byte_string(&selector.bytes);
                write!(text, "\n    let {gate} = {name} == {mode} && &{parameter}[{}][..] == {selector_bytes};", selector.index)
                    .expect("write to string");
                let checks = preflight
                    .required
                    .iter()
                    .map(|check| {
                        let bytes = proc_macro2::Literal::byte_string(&check.bytes);
                        format!("&{parameter}[{}][..] != {bytes}", check.index)
                    })
                    .collect::<Vec<_>>()
                    .join(" || ");
                write!(
                    text,
                    "\n    if {gate} && ({checks}) {{ return {}; }}",
                    preflight.failure
                )
                .expect("write to string");
            }
            write!(text, "\n    return {name} as I32;").expect("write to string");
        }
        text.push_str("\n}");
        text
    }
}

pub fn launch_args_parameter(typed: &Value) -> Option<&str> {
    let [parameter] = typed["parameters"].as_array()?.as_slice() else {
        return None;
    };
    if parameter["type"] != "LaunchArgs"
        || typed["result"] != "ExitStatus"
        || typed.get("safety").is_some()
        || typed.get("callable_kind").is_some()
        || typed.get("type_parameters").is_some()
    {
        return None;
    }
    parameter["name"].as_str()
}

#[test]
fn ordered_guard_round_trip_keeps_names_and_first_match() {
    let source = r#"{
        if slice::len(paths) != 2 { return 2; }
        if &paths[1][..] == b"\xff" { return 7; }
        if &paths[0][..] == b"" { return -1; }
        return 0;
    }"#;
    let parse = syn::parse_str::<LaunchArguments>;
    let original = parse(source).unwrap();
    assert!(parse(&source.replace("paths", "None")).is_err());
    assert!(parse(&source.replace("paths", "u64")).is_ok());
    let mode = "{ let mode: U8 = match slice::len(paths) { 0 => 1, _ => return 2, }; return mode as I32; }";
    assert!(parse(mode).is_ok());
    assert!(parse(&mode.replace("mode", "Ok")).is_err());
    assert!(parse(&mode.replace("mode", "r#paths")).is_err());
    let text = original.render();
    assert!(text.contains("match slice::len(paths)"));
    assert!(text.find("paths[1]").unwrap() < text.find("paths[0]").unwrap());
    let canonical = parse(&text).unwrap();
    assert_eq!(canonical.render(), text);
    let body = original.dispatch.project().unwrap();
    assert_eq!(body, canonical.dispatch.project().unwrap());
    assert_eq!(EntryDispatch::from_body(&body).unwrap().project().unwrap(), body);
    for bad in ["paths[2]", "paths[1u8]", "paths[1, 0]", "other[1]"] {
        assert!(parse(&source.replace("paths[1]", bad)).is_err());
    }
}
