//! A closed Result branch transferring one of two exact owned records.
use super::*;
use syn::{
    braced, parenthesized,
    parse::{Parse, ParseStream},
    Ident, Token,
};

pub(super) struct RecordOutcome {
    records: [RecordMove; 2],
    choice: Ident,
}

struct RecordMove {
    local: Ident,
    parameter: Ident,
    pin: String,
}

impl Parse for RecordMove {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        input.parse::<Token![let]>()?;
        let local = input.parse()?;
        input.parse::<Token![:]>()?;
        let annotation: Ident = input.parse()?;
        let annotation = annotation.to_string();
        let pin = annotation
            .strip_prefix("Record_")
            .ok_or_else(|| input.error("Result requires an exact owned record"))?;
        crate::check_hash(pin).map_err(|error| input.error(error.to_string()))?;
        input.parse::<Token![=]>()?;
        let parameter = input.parse()?;
        input.parse::<Token![;]>()?;
        Ok(Self {
            local,
            parameter,
            pin: pin.into(),
        })
    }
}

fn consume(input: ParseStream<'_>, variant: &str, local: &Ident) -> syn::Result<()> {
    if input.parse::<Ident>()? != variant {
        return Err(input.error("Result branch requires its declared variant"));
    }
    let arguments;
    parenthesized!(arguments in input);
    if arguments.parse::<Ident>()? != *local || !arguments.is_empty() {
        return Err(arguments.error("Result branch must move its declared record exactly once"));
    }
    Ok(())
}

impl Parse for RecordOutcome {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let body;
        braced!(body in input);
        let ok: RecordMove = body.parse()?;
        let err: RecordMove = body.parse()?;
        body.parse::<Token![if]>()?;
        let choice: Ident = body.parse()?;
        let arm;
        braced!(arm in body);
        arm.parse::<Token![return]>()?;
        consume(&arm, "Ok", &ok.local)?;
        arm.parse::<Token![;]>()?;
        consume(&body, "Err", &err.local)?;
        let identifiers = [
            &choice,
            &ok.parameter,
            &err.parameter,
            &ok.local,
            &err.local,
        ];
        if !arm.is_empty()
            || !body.is_empty()
            || identifiers.into_iter().collect::<BTreeSet<_>>().len() != identifiers.len()
        {
            return Err(body.error("Result branch has an unexpected statement or reused binding"));
        }
        Ok(Self {
            records: [ok, err],
            choice,
        })
    }
}

impl RecordOutcome {
    pub(super) fn check_signature(&self, signature: &FunctionSignature) -> Result<()> {
        let [ok, err] = &self.records;
        let typed = &signature.typed;
        let owned = |value: &Value| {
            value.as_object().is_some_and(|fields| fields.len() == 1)
                && value["struct_impl_hash"].as_str().is_some()
        };
        let parameters = typed["parameters"].as_array();
        let result = typed["result"]["result"].as_array();
        if !matches!((parameters.map(Vec::as_slice), result.map(Vec::as_slice)),
            (Some([choice, on_ok, on_err]), Some([value, error]))
            if choice["type"] == "Bool" && choice["name"] == self.choice.to_string()
               && on_ok["name"] == ok.parameter.to_string() && on_err["name"] == err.parameter.to_string()
               && owned(value) && owned(error) && &on_ok["type"] == value && &on_err["type"] == error)
            || typed.get("safety").is_some()
            || typed.get("callable_kind").is_some()
            || typed.get("type_parameters").is_some()
        {
            return Err(invalid(
                "Result branches disagree with their exact owned parameters and payload types",
            ));
        }
        Ok(())
    }

    pub(super) fn body(&self) -> ScalarBody {
        crate::canonical_ast::owned_record_result_body(&self.records[0].pin, &self.records[1].pin)
    }

    pub(super) fn render(&self) -> String {
        let [ok, err] = &self.records;
        format!("{{\n    let {}: Record_{} = {};\n    let {}: Record_{} = {};\n    if {} {{ return Ok({}); }}\n    Err({})\n}}",
            ok.local, ok.pin, ok.parameter, err.local, err.pin, err.parameter, self.choice, ok.local, err.local)
    }
}
