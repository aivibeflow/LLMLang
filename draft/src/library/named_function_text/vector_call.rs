//! Explicit calls on an exclusive vector, a separate shared slice and/or
//! a moved element. No capability follows from an unconstrained binder.
use super::{
    compound,
    iterator_chain::{application, formals, operands, reads, same_roles},
    NamedFunctionText, TEXT_VERSION,
};
use crate::{canonical_ast::DirectCall, invalid, Result};
use serde_json::{json, Value};
pub const KIND: &str = "vector_applications";
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Push,
    Extend,
    Indexed,
    Both,
}
use Form::*;
#[derive(Clone, Copy)]
pub struct Mode {
    pub form: Form,
    pub item: &'static str,
}
impl Mode {
    pub fn roles(self) -> &'static [Form] {
        match self.form {
            Push | Indexed => &[Push],
            Extend => &[Extend],
            Both => &[Extend, Push],
        }
    }
    pub fn forwarding(self) -> bool {
        matches!(self.form, Push | Extend)
    }
    fn signature(self) -> String {
        let t = self.item;
        let rest = match self.form {
            Push => format!("value: {t}) -> Unit"),
            Extend => format!("source: CloneSequence<{t}>) -> Unit"),
            Both => format!("source: CloneSequence<{t}>, value: {t}) -> Unit"),
            Indexed => format!("source: Sequence<{t}>, index: USize) -> Bool"),
        };
        format!("(output: MutVector<{t}>, {rest}")
    }
    fn body(self, calls: &[DirectCall]) -> Result<Value> {
        if calls.len() != self.roles().len()
            || calls.len() == 2 && calls[0].impl_hash == calls[1].impl_hash
        {
            return Err(invalid("wrong vector providers"));
        }
        for pin in calls {
            pin.validate()?
        }
        let mut sites = vec![];
        for role in self.roles() {
            let input = match (role, self.form) {
                (Extend, _) => json!({"shared":1}),
                (Push, Indexed) => json!({"copy_index":{"sequence":1,"index":2}}),
                (Push, Both) => json!({"move":2}),
                _ => json!({"move":1}),
            };
            sites.push(json!({"exclusive":0,"input":input,"release":"on_return"}));
        }
        let guard = if self.form == Indexed {
            json!({"lt":[2,{"slice_len":1}],"hit":true,"miss":false})
        } else {
            Value::Null
        };
        Ok(
            json!({"encoding_version":1,"body":{"kind":KIND,"signature":self.signature(),
            "type_arguments":[self.item],"calls":calls,"sites":sites,"guard":guard}}),
        )
    }
}
fn forms(item: &'static str) -> impl Iterator<Item = Mode> {
    [Push, Extend, Indexed, Both]
        .into_iter()
        .map(move |form| Mode { item, form })
        .filter(|m| m.item != "ByteVec" || m.form == Push)
}
fn mode(header: &str) -> Option<Mode> {
    if !header.starts_with("(output: MutVector<") {
        return None;
    }
    super::sum_call::SEQUENCE_ELEMENTS
        .into_iter()
        .flat_map(forms)
        .find(|m| m.signature() == header)
}
pub fn recognize(sig: &Value) -> Option<Mode> {
    let inner = sig["parameters"][0]["type"]
        .as_str()?
        .strip_prefix("MutVector<")?
        .strip_suffix('>')?;
    let item = super::sum_call::sequence_element(inner)?;
    forms(item).find(|m| same_roles(sig, &m.signature()))
}
pub fn decode(tree: &Value) -> Result<(Mode, Vec<DirectCall>)> {
    let bad = || invalid("changed vector transfer or index guard");
    let m = mode(tree["body"]["signature"].as_str().ok_or_else(bad)?).ok_or_else(bad)?;
    let calls: Vec<DirectCall> = serde_json::from_value(tree["body"]["calls"].clone())?;
    if m.body(&calls)? != *tree {
        return Err(bad());
    }
    Ok((m, calls))
}
pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Value)> {
    let bad = || invalid("expected explicit vector calls, exact input order and guarded access");
    let m = recognize(sig).ok_or_else(bad)?;
    if source.len() > 4096 {
        return Err(bad());
    }
    use syn::{Expr, Stmt};
    let mut syntax = compound::parse_ungrouped(source)?;
    let inputs = formals(sig)?;
    let types = [m.item];
    let calls = match (m.form, inputs.as_slice(), syntax.stmts.as_mut_slice()) {
        (Push | Extend, [out, arg], [Stmt::Expr(call, None)]) => {
            vec![application(call, &types, &[out, arg])?]
        }
        (Both, [out, source, value], [Stmt::Expr(first, Some(_)), Stmt::Expr(last, None)]) => vec![
            application(first, &types, &[out, source])?,
            application(last, &types, &[out, value])?,
        ],
        (
            Indexed,
            [out, source, index],
            [Stmt::Expr(Expr::If(guard), None), Stmt::Expr(miss, None)],
        ) => {
            let [Stmt::Expr(call, Some(_)), Stmt::Expr(Expr::Return(hit), Some(_))] =
                guard.then_branch.stmts.as_slice()
            else {
                return Err(bad());
            };
            let boolean = |expr: &Expr, value| {
                matches!(expr, Expr::Lit(syn::ExprLit {
                attrs, lit: syn::Lit::Bool(b)
            }) if attrs.is_empty() && b.value == value)
            };
            if !guard.attrs.is_empty()
                || guard.else_branch.is_some()
                || !hit.attrs.is_empty()
                || !hit.expr.as_deref().is_some_and(|expr| boolean(expr, true))
                || !boolean(miss, false)
            {
                return Err(bad());
            }
            // Both operands are pure reads. Normalize only the strict unsigned
            // bound, then require that it dominates a read of this exact view.
            let Expr::Binary(bound) = &mut *guard.cond else {
                return Err(bad());
            };
            match bound.op {
                syn::BinOp::Lt(_) => (),
                syn::BinOp::Gt(_) => {
                    std::mem::swap(&mut bound.left, &mut bound.right);
                    bound.op = syn::BinOp::Lt(Default::default());
                }
                _ => return Err(bad()),
            }
            let Expr::Call(length) = &*bound.right else {
                return Err(bad());
            };
            let Expr::Path(path) = &*length.func else {
                return Err(bad());
            };
            if !bound.attrs.is_empty()
                || !reads(&bound.left, index)
                || !length.attrs.is_empty()
                || length.args.len() != 1
                || compound::plain_qualified_call(path).as_deref() != Some("slice.len")
                || !reads(&length.args[0], source)
            {
                return Err(bad());
            }
            let (edge, args) = operands(call, &types)?;
            let [destination, Expr::Index(read)] = args.as_slice() else {
                return Err(bad());
            };
            if !reads(destination, out)
                || !read.attrs.is_empty()
                || !reads(&read.expr, source)
                || !reads(&read.index, index)
            {
                return Err(bad());
            }
            vec![edge]
        }
        _ => return Err(bad()),
    };
    let text = compound::render(&syntax)?;
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text,
            scalar_signature: Some(crate::function_signature_text(sig)?),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![],
            scalar_references: vec![],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        m.body(&calls)?,
    ))
}
pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(sig) = named
        .scalar_signature
        .as_deref()
        .filter(|s| s.contains(": MutVector<"))
        .and_then(|s| crate::signature::decode_signature(s).ok())
        .filter(|sig| recognize(sig).is_some())
    else {
        return Ok(None);
    };
    let (text, tree) = project(&sig, &named.text)?;
    if text != *named {
        return Err(invalid("changed vector caller source"));
    }
    Ok(Some(tree))
}
#[test]
fn transfer_and_bound_are_canonical() {
    use crate::canonical_ast::{decode_body, encode_body};
    let mut seen = std::collections::BTreeSet::new();
    for item in [
        "Bool", "I8", "U8", "I16", "U16", "I32", "U32", "I64", "U64", "ByteVec",
    ] {
        for form in [Push, Extend, Both, Indexed] {
            let m = Mode { item, form };
            let sig = crate::signature::decode_signature(&m.signature()).unwrap();
            if item == "ByteVec" && form != Push {
                assert!(recognize(&sig).is_none());
                continue;
            }
            assert_eq!(recognize(&sig).unwrap().signature(), m.signature());
            let call = |id: &str, arg: &str| {
                format!(
                    "call::<{item}>({:?},({:?}),output,({arg}))",
                    id.repeat(64),
                    "f".repeat(64)
                )
            };
            let push = call("1", "value");
            let extend = call("2", "source");
            let src = match form {
                Push => push,
                Extend => extend,
                Both => format!("{extend};{push}"),
                Indexed => format!(
                    "if index<slice::len(source){{{};return true;}}false",
                    call("1", "source[index]")
                ),
            };
            let (named, tree) = project(&sig, &format!("{{{src}}}")).unwrap();
            assert_eq!(replay(&named).unwrap().unwrap(), tree);
            let wire = encode_body(&tree).unwrap();
            assert_eq!(decode_body(&wire).unwrap(), tree);
            assert!(seen.insert(wire));
            for (key, v) in [
                ("sites", json!([])),
                ("guard", json!(true)),
                ("type_arguments", json!(["I32", "I32"])),
            ] {
                let mut bad = tree.clone();
                bad["body"][key] = v;
                assert!(encode_body(&bad).is_err());
            }
        }
    }
    assert_eq!(seen.len(), 37);
    let sig = crate::signature::decode_signature(
        "(Result: MutVector<I32>, Option: Sequence<I32>, pos: USize) -> Bool",
    )
    .unwrap();
    let src = format!(
        "{{if pos<slice::len(Option){{call::<I32>({:?},{:?},Result,Option[pos]);return true;}}false}}",
        "a".repeat(64),
        "b".repeat(64)
    );
    let (named, tree) = project(&sig, &src).unwrap();
    assert_eq!(replay(&named).unwrap().unwrap(), tree);
    let reversed = src.replace("pos<slice::len(Option)", "slice::len(Option)>pos");
    assert_eq!(project(&sig, &reversed).unwrap(), (named, tree));
    for changed in [
        src.replace("Option[pos]", "Option[Result]"),
        reversed.replace("len(Option)", "len(Result)"),
        reversed.replace(">pos", ">=pos"),
        reversed.replace("Option[pos]", "Result[pos]"),
        reversed.replace("slice::len", "other::len"),
        reversed.replace("return true;", "return true; return false;"),
    ] {
        assert!(project(&sig, &changed).is_err(), "{changed}");
    }
}
