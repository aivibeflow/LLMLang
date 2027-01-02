//! A closed Result branch transferring one of two exact owned records.
use super::*;
use syn::{Block, Expr, Ident, Pat, Stmt, Type};

pub(super) struct RecordOutcome {
    records: [RecordMove; 2],
    choice: Ident,
}

struct RecordMove {
    local: Ident,
    parameter: Ident,
    pin: String,
}

fn binding(expr: &Expr) -> Option<&Ident> {
    let Expr::Path(path) = expr else { return None; };
    if path.qself.is_some() || !path.attrs.is_empty() {
        return None;
    }
    path.path.get_ident()
}

impl RecordMove {
    fn from_local(local: &syn::Local) -> Result<Self> {
        let Pat::Type(typed) = &local.pat else { return Err(invalid("Result requires an exact owned record")); };
        let (Pat::Ident(name), Type::Path(annotation)) = (typed.pat.as_ref(), typed.ty.as_ref())
        else { return Err(invalid("Result requires an exact owned record")); };
        if annotation.qself.is_some() || name.mutability.is_some() || name.by_ref.is_some()
            || name.subpat.is_some() || !name.attrs.is_empty() || !typed.attrs.is_empty() || !local.attrs.is_empty()
        {
            return Err(invalid("Result requires an exact owned record"));
        }
        let pin = annotation.path.get_ident().map(Ident::to_string)
            .and_then(|value| value.strip_prefix("Record_").map(str::to_owned))
            .ok_or_else(|| invalid("Result requires an exact owned record"))?;
        crate::check_hash(&pin)?;
        let parameter = local.init.as_ref().filter(|init| init.diverge.is_none())
            .and_then(|init| binding(&init.expr)).cloned()
            .ok_or_else(|| invalid("Result requires a named owned parameter"))?;
        Ok(Self { local: name.ident.clone(), parameter, pin })
    }
}

fn consume(expr: &Expr, variant: &str, local: &Ident) -> Result<()> {
    let Expr::Call(call) = expr else { return Err(invalid("Result branch requires its declared variant")); };
    if !binding(&call.func).is_some_and(|name| name == variant) {
        return Err(invalid("Result branch requires its declared variant"));
    }
    if call.args.len() != 1 || call.args.trailing_punct() || call.args.first().and_then(binding) != Some(local) {
        return Err(invalid("Result branch must move its declared record exactly once"));
    }
    Ok(())
}

impl RecordOutcome {
    pub(super) fn from_block(body: &Block) -> Result<Self> {
        let [Stmt::Local(ok), Stmt::Local(err), Stmt::Expr(Expr::If(branch), None), Stmt::Expr(tail, None)]
            = body.stmts.as_slice()
        else { return Err(invalid("Result branch has an unexpected statement")); };
        let ok = RecordMove::from_local(ok)?;
        let err = RecordMove::from_local(err)?;
        let choice = binding(&branch.cond).cloned().ok_or_else(|| invalid("Result requires a named branch condition"))?;
        let [Stmt::Expr(Expr::Return(output), Some(_))] = branch.then_branch.stmts.as_slice()
        else { return Err(invalid("Result branch requires an owned return")); };
        let output = output.expr.as_deref().ok_or_else(|| invalid("Result branch requires an owned return"))?;
        consume(output, "Ok", &ok.local)?;
        consume(tail, "Err", &err.local)?;
        let identifiers = [&choice, &ok.parameter, &err.parameter, &ok.local, &err.local];
        if identifiers.iter().any(|id| crate::canonical_ast::lexical::binding_ident(&id.to_string()).is_none()) {
            return Err(invalid("Result requires plain binding names"));
        }
        if branch.else_branch.is_some() || identifiers.into_iter().collect::<BTreeSet<_>>().len() != identifiers.len() {
            return Err(invalid("Result branch has an unexpected statement or reused binding"));
        }
        Ok(Self { records: [ok, err], choice })
    }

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

}
