//! Lower logical fields of admitted exact-layout records.

use super::{native_record, validation, Result};
use llmlang_spg::{
    structure::{Declaration, MemberType},
    structure_layout::{ByteOrder, ExactLayout},
    Graph, Row,
};
use quote::format_ident;
use serde_json::Value;
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::{parse_quote, Block, Expr, ExprField, ExprStruct, Member, Pat, Stmt};

#[derive(Clone)]
struct Record<'a> {
    declaration: Declaration,
    layout: &'a ExactLayout,
}

#[derive(Clone)]
struct Place<'a> {
    record: Record<'a>,
    writable: bool,
}

struct Lower<'a> {
    graph: &'a Graph,
    locals: BTreeMap<String, Option<Place<'a>>>,
}

impl<'a> Lower<'a> {
    fn record(&self, pin: &str) -> Result<Record<'a>> {
        let (structure, layout) = self.graph.exact_structure_type(pin)
            .ok_or_else(|| validation(format!("missing exact record type {pin}")))?;
        let declaration = serde_json::from_value(structure.canonical_declaration.clone())?;
        Ok(Record { declaration, layout })
    }

    fn nested_record(&self, place: &Place<'a>, name: &str) -> Result<Record<'a>> {
        let layout = place.record.layout.nested_layout_hash(name)
            .and_then(|pin| self.graph.exact_structure_layout(pin))
            .ok_or_else(|| validation(format!("missing exact nested layout for field {name}")))?;
        let declaration = self.graph.get("structures", &[layout.declaration_hash()])
            .ok_or_else(|| validation(format!("missing exact nested declaration for field {name}")))?;
        let Row::ExactStructure(declaration) = &declaration.object().row else {
            return Err(validation(format!("invalid exact nested declaration for field {name}")));
        };
        let declaration = serde_json::from_value(declaration.canonical_declaration.clone())?;
        Ok(Record { declaration, layout })
    }

    fn field(
        &mut self, field: &ExprField,
    ) -> Result<(Expr, Place<'a>, String, MemberType)> {
        let Member::Named(name) = &field.member else {
            return Err(validation("exact records require named fields"));
        };
        let (base, place) = self.value(&field.base)?;
        let place = place.ok_or_else(|| validation("field receiver requires an exact record type"))?;
        let name = name.unraw().to_string();
        let kind = native_record::member_type(&place.record.declaration, &name)
            .ok_or_else(|| validation(format!("unknown exact record field {name}")))?;
        Ok((base, place, name, kind))
    }

    fn constructor(&mut self, record: &ExprStruct) -> Result<(Expr, Option<Place<'a>>)> {
        if record.qself.is_some() || record.rest.is_some() || !record.attrs.is_empty() {
            return Err(validation("exact record construction requires all named members"));
        }
        let pin = native_record::exact_path(&record.path)
            .ok_or_else(|| validation("constructor requires an exact record type"))?;
        let selected = self.record(&pin)?;
        let declaration = &selected.declaration;
        if declaration.contract_hash.is_some() || declaration.cleanup.is_some() || declaration.resource.is_some() {
            return Err(validation("exact record construction requires an admitted state and cleanup model"));
        }
        let mut fields = BTreeMap::new();
        for field in &record.fields {
            let Member::Named(name) = &field.member else {
                return Err(validation("exact records require named fields"));
            };
            if !field.attrs.is_empty() || fields.insert(name.unraw().to_string(), &field.expr).is_some() {
                return Err(validation("duplicate or annotated exact constructor field"));
            }
        }
        let mut values = Vec::new();
        for name in declaration.parents.iter().map(|parent| &parent.name)
            .chain(declaration.fields.iter().map(|field| &field.name))
        {
            let value = fields.remove(name)
                .ok_or_else(|| validation(format!("missing exact constructor field {name}")))?;
            values.push(self.value(value)?.0);
        }
        if let Some((name, _)) = fields.first_key_value() {
            return Err(validation(format!("unknown exact constructor field {name}")));
        }
        let symbol = native_record::symbol(&pin);
        Ok((parse_quote!(#symbol::__llmlang_new(#(#values),*)), Some(Place {
            record: selected, writable: true,
        })))
    }

    fn value(&mut self, expression: &Expr) -> Result<(Expr, Option<Place<'a>>)> {
        match expression {
            Expr::Path(path) if path.qself.is_none() && path.attrs.is_empty() => {
                let name = path.path.get_ident().ok_or_else(|| validation("expected a local value"))?;
                let place = self.locals.get(&name.unraw().to_string())
                    .ok_or_else(|| validation(format!("unknown local value {name}")))?;
                Ok((expression.clone(), place.clone()))
            }
            Expr::Lit(literal) if literal.attrs.is_empty()
                && matches!(literal.lit, syn::Lit::Int(_) | syn::Lit::Bool(_)) =>
            {
                Ok((expression.clone(), None))
            }
            Expr::Struct(record) => self.constructor(record),
            Expr::Field(field) if field.attrs.is_empty() => {
                let (base, place, name, kind) = self.field(field)?;
                let member = &field.member;
                match kind {
                    MemberType::Scalar(_) if place.record.layout.field_byte_order(&name) != ByteOrder::Host => {
                        let get = format_ident!("__llmlang_get_{name}");
                        Ok((parse_quote!(#base.#get()), None))
                    }
                    MemberType::Scalar(_) => Ok((parse_quote!(#base.#member), None)),
                    MemberType::Structure { .. } => {
                        let record = self.nested_record(&place, &name)?;
                        Ok((parse_quote!(#base.#member), Some(Place { record, writable: place.writable })))
                    }
                    MemberType::Constant { .. } => Err(validation("unsupported exact-layout field type")),
                }
            }
            Expr::Paren(group) if group.attrs.is_empty() => {
                let (value, place) = self.value(&group.expr)?;
                Ok((parse_quote!((#value)), place))
            }
            Expr::Reference(_) => Err(validation("ordinary references to exact fields require host byte order")),
            _ => Err(validation("unsupported exact-layout expression")),
        }
    }

    fn assignment(&mut self, write: &syn::ExprAssign) -> Result<Expr> {
        let Expr::Field(field) = write.left.as_ref() else {
            return Err(validation("exact-layout assignment requires a scalar field"));
        };
        let (base, place, name, kind) = self.field(field)?;
        if !place.writable || !matches!(kind, MemberType::Scalar(_)) {
            return Err(validation("exact field assignment requires an exclusive record and scalar field"));
        }
        let declaration = &place.record.declaration;
        if declaration.contract_hash.is_some() || declaration.cleanup.is_some() || declaration.resource.is_some() {
            return Err(validation("exact field assignment requires an admitted state and cleanup model"));
        }
        let (value, _) = self.value(&write.right)?;
        if place.record.layout.field_byte_order(&name) == ByteOrder::Host {
            let member = &field.member;
            Ok(parse_quote!(#base.#member = #value))
        } else {
            let set = format_ident!("__llmlang_set_{name}");
            Ok(parse_quote!(#base.#set(#value)))
        }
    }
}

pub(super) fn lower(graph: &Graph, signature: &Value, source: &str) -> Result<Block> {
    let mut lower = Lower { graph, locals: BTreeMap::new() };
    for parameter in signature["parameters"].as_array().expect("canonical parameters") {
        let kind = &parameter["type"];
        let pin = kind.get("type_hash").or_else(|| kind["type"].get("type_hash")).and_then(Value::as_str);
        let place = pin.map(|pin| {
            lower.record(pin).map(|record| Place { record, writable: kind["borrow"] == "exclusive" })
        }).transpose()?;
        lower.locals.insert(parameter["name"].as_str().expect("canonical parameter").into(), place);
    }
    let mut block: Block = syn::parse_str(source).map_err(validation)?;
    for statement in &mut block.stmts {
        match statement {
            Stmt::Local(local) => {
                let (Pat::Ident(binding), Some(init)) = (&local.pat, &mut local.init) else {
                    return Err(validation("exact-layout locals require a direct initialized binding"));
                };
                let name = binding.ident.unraw().to_string();
                if lower.locals.contains_key(&name) || !local.attrs.is_empty() || !binding.attrs.is_empty()
                    || binding.by_ref.is_some() || binding.subpat.is_some() || init.diverge.is_some()
                {
                    return Err(validation("exact-layout locals require a distinct direct binding"));
                }
                let (expression, place) = lower.value(&init.expr)?;
                *init.expr = expression;
                let place = place.map(|place| Place {
                    writable: place.writable && binding.mutability.is_some(), ..place
                });
                lower.locals.insert(name, place);
            }
            Stmt::Expr(Expr::Assign(write), _) if write.attrs.is_empty() => {
                let assignment = lower.assignment(write)?;
                let Stmt::Expr(expression, _) = statement else { unreachable!("assignment statement") };
                *expression = assignment;
            }
            Stmt::Expr(expression, _) => *expression = lower.value(expression)?.0,
            _ => return Err(validation("unsupported exact-layout statement")),
        }
    }
    Ok(block)
}
