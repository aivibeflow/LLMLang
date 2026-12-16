//! Parse and print the name-preserving read-only startup dispatch.
use super::*;
use crate::canonical_ast::launch_arguments::{ArgumentGuard, Arm, Dispatch};
use syn::{
    braced, bracketed, parenthesized,
    parse::{Parse, ParseStream},
    Ident, LitByteStr, LitInt, Token,
};

pub(super) struct LaunchArguments {
    pub(super) parameter: Ident,
    pub(super) dispatch: Dispatch,
}

fn unsigned(input: ParseStream<'_>) -> syn::Result<u64> {
    let value: LitInt = input.parse()?;
    if !value.suffix().is_empty() {
        return Err(input.error("startup count and index require unsuffixed integer literals"));
    }
    value.base10_parse()
}

fn status(input: ParseStream<'_>) -> syn::Result<i32> {
    input.parse::<Token![=>]>()?;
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

fn guard(input: ParseStream<'_>, parameter: &Ident) -> syn::Result<ArgumentGuard> {
    input.parse::<Token![if]>()?;
    input.parse::<Token![&]>()?;
    let argument: Ident = input.parse()?;
    let index;
    bracketed!(index in input);
    let value = unsigned(&index)?;
    let range;
    bracketed!(range in input);
    range.parse::<Token![..]>()?;
    input.parse::<Token![==]>()?;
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

impl Parse for LaunchArguments {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let body;
        braced!(body in input);
        body.parse::<Token![match]>()?;
        let namespace: Ident = body.parse()?;
        body.parse::<Token![::]>()?;
        let operation: Ident = body.parse()?;
        let args;
        parenthesized!(args in body);
        let parameter = args.parse()?;
        if namespace != "slice" || operation != "len" || !args.is_empty() {
            return Err(body.error("startup dispatch requires the intrinsic slice::len count"));
        }
        let branches;
        braced!(branches in body);
        let mut arms = Vec::new();
        while !branches.peek(Token![_]) {
            let count = unsigned(&branches)?;
            let guard = if branches.peek(Token![if]) {
                Some(guard(&branches, &parameter)?)
            } else {
                None
            };
            arms.push(Arm {
                count,
                guard,
                status: status(&branches)?,
            });
            branches.parse::<Token![,]>()?;
        }
        branches.parse::<Token![_]>()?;
        let fallback = status(&branches)?;
        branches.parse::<Option<Token![,]>>()?;
        if !branches.is_empty() || !body.is_empty() {
            return Err(body.error("unexpected statements after the startup dispatch"));
        }
        Ok(Self {
            parameter,
            dispatch: Dispatch { arms, fallback },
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
        let mut text = format!("{{\n    match slice::len({parameter}) {{\n");
        for arm in &self.dispatch.arms {
            write!(text, "        {}", arm.count).expect("write to string");
            if let Some(guard) = &arm.guard {
                let bytes = proc_macro2::Literal::byte_string(&guard.bytes);
                write!(text, " if &{parameter}[{}][..] == {bytes}", guard.index)
                    .expect("write to string");
            }
            writeln!(text, " => return {},", arm.status).expect("write to string");
        }
        write!(
            text,
            "        _ => return {},\n    }}\n}}",
            self.dispatch.fallback
        )
        .expect("write to string");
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
