//! A closed runtime-checked managed body with opaque region handles.

use super::{
    admit, callback_arguments, check_exact_host_record, direct_call, domain_signature, local,
    lower, native_record, text, validation, BinOp, Block, Expr, ExprClosure, Graph,
    Ident, Lit, Package, Pat, Result, Stmt, UnOp, EXACT_LAYOUTS_LANGUAGE_VERSION,
};
use serde_json::Value;
use std::collections::BTreeSet;
use syn::visit_mut::VisitMut;

struct Runtime<'a> {
    package: &'a Package,
    graph: Option<&'a Graph>,
    admitted: bool,
}

impl Runtime<'_> {
    fn block(
        &mut self,
        body: &mut Block,
        outer: &BTreeSet<Ident>,
        active: Option<&Ident>,
    ) -> Result<()> {
        let mut locals = outer.clone();
        for statement in &mut body.stmts {
            match statement {
                Stmt::Local(statement) => {
                    let initializer = statement
                        .init
                        .as_mut()
                        .filter(|value| value.diverge.is_none())
                        .ok_or_else(|| validation("managed locals require an initialized binding"))?;
                    let patterns = match &statement.pat {
                        Pat::Tuple(tuple) if snapshot_arity(&initializer.expr) == Some(tuple.elems.len()) => {
                            tuple.elems.iter().collect::<Vec<_>>()
                        }
                        pattern => vec![pattern],
                    };
                    let mut bindings = BTreeSet::new();
                    for pattern in patterns {
                        let Pat::Ident(binding) = pattern else {
                            return Err(validation(
                                "managed locals require direct bindings or a tuple from one managed read",
                            ));
                        };
                        if binding.by_ref.is_some()
                            || binding.mutability.is_some()
                            || binding.subpat.is_some()
                            || locals.contains(&binding.ident)
                            || active == Some(&binding.ident)
                            || !bindings.insert(binding.ident.clone())
                        {
                            return Err(validation("managed local must bind a new ordinary value"));
                        }
                    }
                    self.value(&mut initializer.expr, &locals, active)?;
                    locals.extend(bindings);
                }
                Stmt::Expr(value, _) => self.value(value, &locals, active)?,
                _ => return Err(validation("unsupported runtime managed statement")),
            }
        }
        Ok(())
    }

    fn value(
        &mut self,
        expression: &mut Expr,
        locals: &BTreeSet<Ident>,
        active: Option<&Ident>,
    ) -> Result<()> {
        match expression {
            Expr::Path(path)
                if path.qself.is_none()
                    && path
                        .path
                        .get_ident()
                        .is_some_and(|name| locals.contains(name)) => {}
            Expr::Lit(literal) if matches!(literal.lit, Lit::Bool(_) | Lit::Int(_)) => {}
            Expr::Struct(record) if record.qself.is_none() && record.rest.is_none() => {
                let pin = native_record::exact_path(&record.path).ok_or_else(|| {
                    validation("managed body requires an exact record constructor")
                })?;
                if let Some(graph) = self.graph { check_exact_host_record(self.package, graph, &pin)?; }
                for field in &mut record.fields {
                    self.value(&mut field.expr, locals, active)?;
                }
            }
            Expr::Paren(group) => self.value(&mut group.expr, locals, active)?,
            Expr::Unary(unary)
                if matches!(unary.op, UnOp::Not(_))
                    || matches!(unary.op, UnOp::Neg(_))
                        && matches!(unary.expr.as_ref(), Expr::Lit(_)) =>
            {
                self.value(&mut unary.expr, locals, active)?;
            }
            Expr::Binary(binary) if safe_scalar_operator(binary) => {
                self.value(&mut binary.left, locals, active)?;
                self.value(&mut binary.right, locals, active)?;
            }
            Expr::Block(block) if block.label.is_none() => {
                self.block(&mut block.block, locals, active)?
            }
            Expr::If(branch) => {
                self.value(&mut branch.cond, locals, active)?;
                self.block(&mut branch.then_branch, locals, active)?;
                if let Some((_, otherwise)) = &mut branch.else_branch {
                    self.value(otherwise, locals, active)?;
                }
            }
            Expr::Return(value) => {
                if let Some(value) = &mut value.expr {
                    self.value(value, locals, active)?;
                }
            }
            Expr::Match(branch) => self.admission(branch, locals, active)?,
            Expr::Call(_) => self.region_call(expression, locals, active)?,
            _ => return Err(validation("unsupported runtime managed expression")),
        }
        Ok(())
    }

    fn admission(
        &mut self,
        branch: &mut syn::ExprMatch,
        locals: &BTreeSet<Ident>,
        active: Option<&Ident>,
    ) -> Result<()> {
        if self.admitted || active.is_some() {
            return Err(validation("runtime managed bodies admit one local region"));
        }
        let call = direct_call(&branch.expr, "region_admit")
            .ok_or_else(|| validation("runtime managed match requires a direct admission"))?;
        let [domain, pin, value, mapping] = call
            .args
            .iter()
            .collect::<Vec<_>>()
            .try_into()
            .ok()
            .ok_or_else(|| validation("invalid runtime managed admission argument count"))?;
        if domain_signature(self.package, &text(domain)?)?["compatibility"] != "runtime" {
            return Err(validation(
                "runtime managed publication requires a runtime domain",
            ));
        }

        let [accepted, refused] = branch.arms.as_mut_slice() else {
            return Err(validation(
                "runtime managed admission requires Some and None arms",
            ));
        };
        let Pat::TupleStruct(some) = &accepted.pat else {
            return Err(validation(
                "runtime managed admission requires Some(mut region)",
            ));
        };
        let Pat::Ident(handle) = some
            .elems
            .first()
            .ok_or_else(|| validation("runtime managed admission requires one region binding"))?
        else {
            return Err(validation(
                "runtime managed admission requires a direct region binding",
            ));
        };
        let is_none = match &refused.pat {
            Pat::Ident(name) => {
                name.ident == "None"
                    && name.subpat.is_none()
                    && name.by_ref.is_none()
                    && name.mutability.is_none()
            }
            Pat::Path(path) => path.qself.is_none() && path.path.is_ident("None"),
            _ => false,
        };
        if !some.path.is_ident("Some")
            || some.elems.len() != 1
            || handle.mutability.is_none()
            || handle.by_ref.is_some()
            || handle.subpat.is_some()
            || locals.contains(&handle.ident)
            || !is_none
            || accepted.guard.is_some()
            || refused.guard.is_some()
        {
            return Err(validation(
                "runtime managed admission requires unguarded Some(mut region) and None arms",
            ));
        }

        self.admitted = true;
        let mut candidate = value.clone();
        self.value(&mut candidate, locals, None)?;
        *branch.expr = admit(
            self.package,
            self.graph,
            domain,
            pin,
            &candidate,
            mapping,
        )?;
        self.value(&mut accepted.body, locals, Some(&handle.ident))?;
        self.value(&mut refused.body, locals, None)
    }

    fn region_call(
        &mut self,
        expression: &mut Expr,
        locals: &BTreeSet<Ident>,
        active: Option<&Ident>,
    ) -> Result<()> {
        let active = active.ok_or_else(|| {
            validation("managed access requires the admission's live local region")
        })?;
        if let Some(update) = direct_call(expression, "region_update") {
            let [region, input, _] = update
                .args
                .iter()
                .collect::<Vec<_>>()
                .try_into()
                .ok()
                .ok_or_else(|| validation("invalid runtime managed update argument count"))?;
            require_region(region, active, true)?;
            self.value(&mut input.clone(), locals, None)?;
            *expression = lower(self.package, "region_update", update)?;
        } else if let Some(read) = direct_call(expression, "region_read") {
            let [region, projection] = read
                .args
                .iter()
                .collect::<Vec<_>>()
                .try_into()
                .ok()
                .ok_or_else(|| validation("invalid runtime managed read argument count"))?;
            require_region(region, active, false)?;
            if !matches!(projection, Expr::Closure(closure) if bounded_projection(closure)) {
                return Err(validation(
                    "runtime managed reads require an inline field projection",
                ));
            }
            *expression = lower(self.package, "region_read", read)?;
        } else {
            return Err(validation("unsupported call in a runtime managed body"));
        }
        Ok(())
    }
}

fn require_region(region: &Expr, name: &Ident, exclusive: bool) -> Result<()> {
    if matches!(region, Expr::Reference(reference) if reference.mutability.is_some() == exclusive
        && local(&reference.expr, name))
    {
        Ok(())
    } else {
        Err(validation(
            "managed access requires a direct borrow of its admitted region",
        ))
    }
}

fn snapshot_arity(expression: &Expr) -> Option<usize> {
    let read = direct_call(expression, "region_read")?;
    let Expr::Closure(callback) = read.args.iter().nth(1)? else { return None };
    let Expr::Tuple(fields) = callback.body.as_ref() else { return None };
    Some(fields.elems.len())
}

fn bounded_projection(closure: &ExprClosure) -> bool {
    closure.capture.is_none()
        && closure.constness.is_none()
        && closure.movability.is_none()
        && closure.lifetimes.is_none()
        && callback_arguments(closure, 1)
            .is_some_and(|args| super::field_projections(&closure.body, args[0]))
}

fn safe_scalar_operator(binary: &syn::ExprBinary) -> bool {
    matches!(
        binary.op,
        BinOp::Eq(_)
            | BinOp::Ne(_)
            | BinOp::Lt(_)
            | BinOp::Le(_)
            | BinOp::Gt(_)
            | BinOp::Ge(_)
            | BinOp::And(_)
            | BinOp::Or(_)
    ) || matches!(binary.op, BinOp::Sub(_))
        && matches!(
            binary.left.as_ref(), Expr::Lit(literal) if matches!(&literal.lit, Lit::Int(value)
                if value.suffix() == "u64" && value.base10_parse().ok() == Some(u64::MAX))
        )
}

pub(super) fn logical(package:&Package,sig:&Value,source:&str)->Result<Block>{
 let locals=sig["parameters"].as_array().unwrap().iter().map(|p|native_record::field_ident(p["name"].as_str().unwrap())).collect::<Result<BTreeSet<_>>>()?;
 let mut body:Block=syn::parse_str(source).map_err(validation)?;
 let mut runtime=Runtime{package,graph:None,admitted:false};
 runtime.block(&mut body,&locals,None)?;
 if !runtime.admitted{return Err(validation("missing local managed admission"))}
 Ok(body)
}

pub(crate) fn lower_exact_runtime(
    package: &Package,
    graph: &Graph,
    row: &Value,
    check_types: bool,
) -> Result<Option<Block>> {
    if package.manifest.language_version != EXACT_LAYOUTS_LANGUAGE_VERSION {
        return Ok(None);
    }
    let Some(source) = row["canonical_body"]
        .as_str()
        .filter(|body| body.contains("region_admit"))
    else {
        return Ok(None);
    };
    let pins = llmlang_spg::structure::managed_region_pins(source).map_err(validation)?;
    if pins.is_empty()
        || !pins.iter().all(|(domain, _)| {
            domain_signature(package, domain)
                .is_ok_and(|signature| signature["compatibility"] == "runtime")
        })
    {
        return Ok(None);
    }

    let signature = package.function_signature(row).map_err(validation)?;
    if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || signature.typed["safety"] == "unsafe"
        || signature.typed.get("type_parameters").is_some()
    {
        return Err(validation(
            "runtime managed bodies require an ordinary synchronous function",
        ));
    }
    let locals = signature.typed["parameters"]
        .as_array()
        .expect("canonical parameters")
        .iter()
        .map(|parameter| {
            let kind = parameter["type"].as_str().unwrap_or_default();
            if kind != "Bool" && llmlang_spg::scalar_integer_kind(kind).is_none() {
                return Err(validation(
                    "runtime managed parameters require fixed-width integers or Boolean",
                ));
            }
            native_record::field_ident(parameter["name"].as_str().expect("parameter name"))
        })
        .collect::<Result<BTreeSet<_>>>()?;
    let result = &signature.typed["result"];
    if let Some(pin) = result["type_hash"].as_str() {
        check_exact_host_record(package, graph, pin)?;
    } else if !matches!(result.as_str(), Some("Bool" | "I64" | "U64")) {
        return Err(validation("runtime managed result requires Bool, I64, U64 or an owned exact record"));
    }

    #[derive(Default)]
    struct Attributes(bool);
    impl VisitMut for Attributes {
        fn visit_attribute_mut(&mut self, _: &mut syn::Attribute) {
            self.0 = true;
        }
    }
    let mut body: Block = syn::parse_str(source).map_err(validation)?;
    let mut attributes = Attributes::default();
    attributes.visit_block_mut(&mut body);
    if attributes.0 {
        return Err(validation(
            "attributes are not allowed in runtime managed bodies",
        ));
    }
    let mut runtime = Runtime {
        package,
        graph: Some(graph),
        admitted: false,
    };
    runtime.block(&mut body, &locals, None)?;
    if !runtime.admitted {
        return Err(validation(
            "runtime managed body requires one admission match",
        ));
    }
    if check_types {
        super::super::native::check_exact_managed_types(package, &signature.typed, source, &body)?;
    }
    Ok(Some(body))
}
