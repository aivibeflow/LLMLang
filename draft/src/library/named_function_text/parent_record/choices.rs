//! A complete, expression-only construction. Parameter slots are semantic,
//! source names are retained by the ordinary named reader.
use super::{Initializer as Init, *};
use crate::canonical_ast::Comparison;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Test {
    Flag(usize),
    Compare {
        left: usize,
        op: Comparison,
        right: Operand,
    },
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Operand {
    Slot(usize),
    Signed(i64),
}

fn bad() -> crate::Error {
    invalid("expected a guarded complete parent record initializer")
}

fn strip(mut e: &Expr) -> &Expr {
    while let Expr::Paren(p) = e {
        if !p.attrs.is_empty() {
            break;
        }
        e = &p.expr;
    }
    e
}

pub(super) fn candidate(block: &syn::Block) -> Option<&Expr> {
    // Leave flat constructors, fallible initializers and historical literals
    // to their existing readers.
    fn scan(e: &Expr, in_record: bool, flags: &mut (bool, bool)) {
        match strip(e) {
            Expr::Struct(s) => {
                flags.0 |= in_record;
                for f in &s.fields {
                    scan(&f.expr, true, flags);
                }
            }
            Expr::If(i) => {
                flags.1 = true;
                if let Some((a, b)) = super::super::scalar_choice(i) {
                    scan(a, in_record, flags);
                    scan(b, in_record, flags);
                }
            }
            _ => {}
        }
    }
    let e = match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Return(r), Some(_))] if r.attrs.is_empty() => r.expr.as_deref()?,
        [Stmt::Expr(e, None)] => e,
        _ => return None,
    };
    let mut flags = (false, false);
    scan(e, false, &mut flags);
    (flags.0 && flags.1).then_some(e)
}

pub(super) fn projection(block: &syn::Block) -> Option<&Expr> {
    fn reads(e: &Expr) -> bool {
        match strip(e) {
            Expr::Struct(s) => s.fields.iter().any(|f| reads(&f.expr)),
            Expr::If(i) => super::super::scalar_choice(i)
                .is_some_and(|(a, b)| reads(&i.cond) || reads(a) || reads(b)),
            Expr::Field(_) => true,
            Expr::Binary(b) => reads(&b.left) || reads(&b.right),
            Expr::Call(c) => c.args.iter().any(reads),
            _ => false,
        }
    }
    let e = match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Return(r), Some(_))] if r.attrs.is_empty() => r.expr.as_deref()?,
        [Stmt::Expr(e, None)] => e,
        _ => return None,
    };
    (matches!(strip(e), Expr::Struct(_) | Expr::If(_)) && reads(e)).then_some(e)
}

fn slot(e: &Expr, args: &[Value]) -> Option<usize> {
    let Expr::Path(p) = strip(e) else { return None };
    if !p.attrs.is_empty() || p.qself.is_some() {
        return None;
    }
    let name = p.path.get_ident()?.to_string();
    args.iter().position(|arg| arg["name"] == name)
}

fn test(e: &Expr, args: &[Value]) -> Result<Test> {
    use syn::BinOp;
    if let Some(i) = slot(e, args) {
        return Ok(Test::Flag(i));
    }
    let Expr::Binary(b) = strip(e) else {
        return Err(bad());
    };
    if !b.attrs.is_empty() {
        return Err(bad());
    }
    let op = match b.op {
        BinOp::Eq(_) => Comparison::Equal,
        BinOp::Ne(_) => Comparison::NotEqual,
        BinOp::Lt(_) => Comparison::Less,
        BinOp::Le(_) => Comparison::LessOrEqual,
        BinOp::Gt(_) => Comparison::Greater,
        BinOp::Ge(_) => Comparison::GreaterOrEqual,
        _ => return Err(bad()),
    };
    let left = slot(&b.left, args).ok_or_else(bad)?;
    let right = if let Some(i) = slot(&b.right, args) {
        Operand::Slot(i)
    } else if let Init::I64(n) = Init::parse(strip(&b.right))? {
        Operand::Signed(n)
    } else {
        return Err(bad());
    };
    Ok(Test::Compare { left, op, right })
}

pub(super) fn parse(e: &Expr, args: &[Value], refs: &[ScalarReference]) -> Result<Init> {
    Ok(match strip(e) {
        Expr::If(branch) => {
            let (a, b) = super::super::scalar_choice(branch).ok_or_else(bad)?;
            let yes = Box::new(parse(a, args, refs)?);
            let no = Box::new(parse(b, args, refs)?);
            if matches!(strip(&branch.cond), Expr::Call(_)) {
                Init::Guarded {
                    condition: Box::new(parse(&branch.cond, args, refs)?),
                    yes,
                    no,
                }
            } else {
                Init::Choice {
                    test: test(&branch.cond, args)?,
                    yes,
                    no,
                }
            }
        }
        Expr::Struct(s)
            if s.attrs.is_empty()
                && s.qself.is_none()
                && s.rest.is_none()
                && s.dot2_token.is_none() =>
        {
            let id = s.path.get_ident().ok_or_else(bad)?.to_string();
            let mut members = Vec::new();
            for f in &s.fields {
                let syn::Member::Named(name) = &f.member else {
                    return Err(bad());
                };
                if !f.attrs.is_empty() || f.colon_token.is_none() {
                    return Err(bad());
                }
                members.push((name.to_string(), parse(&f.expr, args, refs)?));
            }
            Init::Record {
                struct_impl_hash: source_record_pin(&id).ok_or_else(bad)?.into(),
                members,
            }
        }
        Expr::Call(c)
            if c.attrs.is_empty()
                && matches!(c.func.as_ref(), Expr::Path(p)
            if p.attrs.is_empty() && p.qself.is_none() && p.path.is_ident("call")) =>
        {
            use crate::canonical_ast::DirectCall;
            let mut values = c.args.iter();
            let mut pin = || match values.next() {
                Some(Expr::Lit(syn::ExprLit {
                    attrs,
                    lit: syn::Lit::Str(s),
                    ..
                })) if attrs.is_empty() && s.suffix().is_empty() => Ok(s.value()),
                _ => Err(bad()),
            };
            let reference = DirectCall {
                impl_hash: pin()?,
                required_contract_hash: pin()?,
            };
            let arguments = values
                .map(|e| parse(e, args, refs))
                .collect::<Result<Vec<_>>>()?;
            let signature = refs
                .iter()
                .find_map(|r| match r {
                    ScalarReference::Direct {
                        reference: pin,
                        signature,
                    } if pin == &reference => Some(signature.clone()),
                    _ => None,
                })
                .ok_or_else(bad)?;
            Init::Apply {
                kind: "direct_call".into(),
                reference,
                signature,
                arguments,
            }
        }
        Expr::Binary(b) if b.attrs.is_empty() => {
            let op = match b.op {
                syn::BinOp::Add(_) => "+",
                syn::BinOp::Sub(_) => "-",
                syn::BinOp::Mul(_) => "*",
                _ => return Err(bad()),
            };
            Init::Arithmetic { op: op.into(), left: Box::new(parse(&b.left,args,refs)?),
                               right: Box::new(parse(&b.right,args,refs)?) }
        }
        Expr::Field(_) => {
            let mut path = Vec::new();
            let mut base = strip(e);
            while let Expr::Field(f) = base {
                let syn::Member::Named(id) = &f.member else {
                    return Err(bad());
                };
                if !f.attrs.is_empty() {
                    return Err(bad());
                }
                path.push(id.to_string());
                base = strip(&f.base);
            }
            let index = slot(base,args).ok_or_else(bad)?;
            path.reverse();
            if multiple_sources(args) {
                return Ok(Init::SourceField {slot:index, path});
            }
            if index != 0 { return Err(bad()); }
            match path.as_slice() {
                [field] => Init::DirectField(field.clone()),
                _ => Init::Physical(path),
            }
        }
        Expr::Path(_) => Init::Input(slot(e, args).ok_or_else(bad)?),
        Expr::Lit(_) | Expr::Unary(_) => Init::parse(strip(e))?,
        _ => return Err(bad()),
    })
}

#[derive(PartialEq)]
enum Shape<'a> {
    Scalar(&'a str),
    Record(&'a str, Vec<(&'a str, Shape<'a>)>),
}

fn shape<'a>(value: &'a Init, args: &'a [String], joined: &mut bool) -> Result<Shape<'a>> {
    let arg = |i: usize| args.get(i).map(String::as_str).ok_or_else(bad);
    Ok(match value {
        Init::Choice { test, yes, no } => {
            match test {
                Test::Flag(i) if arg(*i)? == "Bool" => {}
                Test::Compare { left, op, right } => {
                    let ty = arg(*left)?;
                    if ty == "Bool" && !matches!(op, Comparison::Equal | Comparison::NotEqual) {
                        return Err(bad());
                    }
                    let other = match right {
                        Operand::Slot(i) => arg(*i)?,
                        Operand::Signed(_) => "I64",
                    };
                    if other != ty {
                        return Err(bad());
                    }
                }
                _ => return Err(bad()),
            }
            *joined = true;
            let a = shape(yes, args, joined)?;
            if !matches!(a, Shape::Record(..)) || a != shape(no, args, joined)? {
                return Err(invalid(
                    "conditional components require identical record shapes",
                ));
            }
            a
        }
        Init::Record {
            struct_impl_hash,
            members,
        } => {
            crate::check_hash(struct_impl_hash)?;
            let mut seen = BTreeSet::new();
            let mut fields = Vec::new();
            for (name, node) in members {
                if !seen.insert(name) || !crate::structure::identifier(name) {
                    return Err(bad());
                }
                fields.push((name.as_str(), shape(node, args, joined)?));
            }
            Shape::Record(struct_impl_hash, fields)
        }
        Init::Input(i) => Shape::Scalar(arg(*i)?),
        Init::Bool(_) => Shape::Scalar("Bool"),
        Init::I64(_) => Shape::Scalar("I64"),
        Init::Pod(n) if !n.is_word() => Shape::Scalar(
            n.typed(&crate::structure_layout::TargetAbiProfile {
                abi: crate::LINUX_X86_64_C_ABI.into(),
                version: 1,
            })?
            .0,
        ),
        _ => return Err(bad()),
    })
}
// A record source is always slot zero. No alias or whole subobject
// can stand in for a scalar leaf. Package admission resolves each path.
pub(super) fn validate_projection<'a>(pin: &str, guard: bool, value: &'a Init) -> Result<&'a str> {
    crate::check_hash(pin)?;
    let mut pending = vec![value];
    let mut physical = false;
    let mut signatures = std::collections::BTreeMap::new();
    while let Some(v) = pending.pop() {
        match v {
            Init::Record {
                struct_impl_hash,
                members,
            } => {
                crate::check_hash(struct_impl_hash)?;
                let mut names = BTreeSet::new();
                for (name, child) in members {
                    if !names.insert(name) || !crate::structure::identifier(name) {
                        return Err(bad());
                    }
                    pending.push(child);
                }
            }
            Init::Choice {
                test: Test::Flag(1),
                yes,
                no,
            } if guard => {
                pending.extend([yes.as_ref(), no.as_ref()]);
            }
            Init::Guarded { condition, yes, no } => {
                if !matches!(condition.as_ref(),Init::Apply {signature,..} if signature.result==crate::canonical_ast::ScalarType::Bool)
                {
                    return Err(bad());
                }
                pending.extend([condition.as_ref(), yes.as_ref(), no.as_ref()]);
            }
            Init::Apply {
                kind,
                reference,
                signature,
                arguments,
            } => {
                use crate::canonical_ast::ScalarType;
                reference.validate()?;
                if signatures
                    .insert(
                        &reference.impl_hash,
                        (&reference.required_contract_hash, signature),
                    )
                    .is_some_and(|prior| prior != (&reference.required_contract_hash, signature))
                {
                    return Err(bad());
                }
                if kind != "direct_call"
                    || arguments.is_empty()
                    || signature.parameters.len() != arguments.len()
                    || signature
                        .parameters
                        .iter()
                        .chain([&signature.result])
                        .any(|ty| {
                            matches!(
                                ty,
                                ScalarType::IWord | ScalarType::UWord | ScalarType::Usize
                            )
                        })
                    || !arguments
                        .iter()
                        .zip(&signature.parameters)
                        .all(|(arg, ty)| match arg {
                            Init::Physical(_) => true,
                            Init::Apply { signature, .. } => signature.result == *ty,
                            _ => false,
                        })
                {
                    return Err(bad());
                }
                pending.extend(arguments);
            }
            Init::Arithmetic { op, left, right } if matches!(op.as_str(), "+"|"-"|"*") => {
                for child in [left.as_ref(), right.as_ref()] {
                    if !matches!(child, Init::Physical(_) | Init::DirectField(_) | Init::Arithmetic { .. } | Init::Pod(_) | Init::I64(_)) {
                        return Err(bad());
                    }
                    pending.push(child);
                }
            }
            Init::DirectField(field) if crate::structure::identifier(field) => physical = true,
            Init::Physical(path)
                if path.len() >= 2 && path.iter().all(|n| crate::structure::identifier(n)) =>
            {
                physical = true;
            }
            Init::Bool(_) | Init::I64(_) => {}
            Init::Pod(n) if !n.is_word() => {}
            _ => return Err(bad()),
        }
    }
    fn root(v: &Init) -> Result<&str> {
        match v {
            Init::Record {
                struct_impl_hash, ..
            } => Ok(struct_impl_hash),
            Init::Choice { yes, no, .. } | Init::Guarded { yes, no, .. } => {
                let pin = root(yes)?;
                if pin != root(no)? {
                    return Err(bad());
                }
                Ok(pin)
            }
            _ => Err(bad()),
        }
    }
    if !physical {
        return Err(bad());
    }
    root(value)
}

fn multiple_sources(args: &[Value]) -> bool {
    args[0]["type"]["borrow"].is_string() || args.len() > 1 && args[1]["type"] != "Bool"
}

// Preserve the original single-value encoding. Additional sources carry
// their own logical type, passing mode and positional binding.
pub(super) fn validate_sources<'a>(parameters: &[Value], value: &'a Init) -> Result<&'a str> {
    use crate::structure::{receiver_type, ReceiverMode};
    let Some((_, mode)) = parameters.first().and_then(receiver_type) else {
        return Err(bad());
    };
    if mode == ReceiverMode::Exclusive || mode == ReceiverMode::Owned && parameters.len() == 1 {
        return Err(bad());
    }
    let mixed = crate::named_function_text::record_call::mixed_owner(parameters).is_some();
    for ty in parameters {
        let (pin, m) = receiver_type(ty).ok_or_else(bad)?;
        if !mixed && m != mode {
            return Err(bad());
        }
        crate::check_hash(pin)?;
    }
    let Init::Record {
        struct_impl_hash: root,
        ..
    } = value
    else {
        return Err(bad());
    };
    let mut stack = vec![(value, false)];
    let mut read = false;
    while let Some((node, scalar)) = stack.pop() {
        match node {
            Init::Record {
                struct_impl_hash,
                members,
            } if !scalar => {
                crate::check_hash(struct_impl_hash)?;
                let mut names = BTreeSet::new();
                for (name, child) in members {
                    if !names.insert(name) || !crate::structure::identifier(name) {
                        return Err(bad());
                    }
                    stack.push((child, false));
                }
            }
            Init::SourceField { slot, path }
                if *slot < parameters.len()
                    && !path.is_empty()
                    && path.iter().all(|n| crate::structure::identifier(n)) =>
            {
                read = true
            }
            Init::Arithmetic { op, left, right } if matches!(op.as_str(), "+" | "-" | "*") => {
                stack.push((left, true));
                stack.push((right, true));
            }
            Init::I64(_) => (),
            Init::Pod(n) if !n.is_word() => (),
            _ => return Err(bad()),
        }
    }
    if !read {
        return Err(bad());
    }
    Ok(root)
}

pub(super) fn project_fields(sig: &Value, e: &Expr, refs: &[ScalarReference]) -> Result<Init> {
    let args = sig["parameters"].as_array().ok_or_else(bad)?;
    if !args.is_empty() && multiple_sources(args) {
        let mut names = BTreeSet::new();
        if !refs.is_empty()
            || args
                .iter()
                .any(|p| p["name"] == "self" || !names.insert(p["name"].as_str()))
        {
            return Err(bad());
        }
        let parameters = args.iter().map(|a| a["type"].clone()).collect::<Vec<_>>();
        let value = Box::new(parse(e, args, refs)?);
        let root = validate_sources(&parameters, &value)?;
        if sig["result"] != json!({"struct_impl_hash":root}) {
            return Err(bad());
        }
        return Ok(Init::Sources { parameters, value });
    }
    let guard = match args.as_slice() {
        [_] => false,
        [a, b] if b["type"] == "Bool" && a["name"] != b["name"] => true,
        _ => return Err(bad()),
    };
    let pin = args[0]["type"]["struct_impl_hash"]
        .as_str()
        .ok_or_else(bad)?;
    if args[0]["type"] != json!({"struct_impl_hash":pin}) || args[0]["name"] == "self" {
        return Err(bad());
    }
    let value = Box::new(parse(e, args, refs)?);
    let root = validate_projection(pin, guard, &value)?;
    if sig["result"] != json!({"struct_impl_hash":root}) {
        return Err(bad());
    }
    Ok(Init::Projected {
        struct_impl_hash: pin.into(),
        guard,
        value,
    })
}

pub(super) fn validate<'a>(parameters: &'a [String], value: &'a Init) -> Result<&'a str> {
    if parameters
        .iter()
        .any(|ty| ty != "Bool" && crate::scalar_integer_kind(ty).is_none())
    {
        return Err(bad());
    }
    let mut joined = false;
    let Shape::Record(root, fields) = shape(value, parameters, &mut joined)? else {
        return Err(bad());
    };
    if !joined || !fields.iter().any(|(_, v)| matches!(v, Shape::Record(..))) {
        return Err(bad());
    }
    Ok(root)
}
pub(super) fn project(sig: &Value, e: &Expr) -> Result<Init> {
    let args = sig["parameters"].as_array().ok_or_else(bad)?;
    if args.is_empty() {
        return Err(invalid("expected one complete parent record initializer"));
    }
    let parameters = args
        .iter()
        .map(|arg| arg["type"].as_str().map(str::to_owned).ok_or_else(bad))
        .collect::<Result<Vec<_>>>()?;
    let value = Box::new(parse(e, args, &[])?);
    let root = validate(&parameters, &value)?;
    if sig["result"] != json!({"struct_impl_hash":root}) {
        return Err(bad());
    }
    Ok(Init::Conditional { parameters, value })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};

    #[test]
    fn projected_calls_retain_exact_references_and_occurrences() -> Result<()> {
        let root = "a".repeat(64);
        let ty = "b".repeat(64);
        let sig = json!({"parameters":[{"name":"item","type":{"struct_impl_hash":"1".repeat(64)}}],
            "result":{"struct_impl_hash":root}});
        let call = format!(
            "call(\"{}\", \"{}\", item.left.id)",
            "2".repeat(64),
            "3".repeat(64)
        );
        let source = format!("{{ Record_{root} {{ x: {call}, y: {call} }} }}");
        use crate::canonical_ast::{DirectCall, ScalarCallSignature, ScalarType};
        let refs = [ScalarReference::Direct {
            reference: DirectCall {
                impl_hash: "2".repeat(64),
                required_contract_hash: "3".repeat(64),
            },
            signature: ScalarCallSignature {
                parameters: vec![ScalarType::I64],
                result: ScalarType::I64,
            },
        }];
        let (mut named, node) = super::super::project_with_factory(&sig, &source, &ty, &refs)?;
        let ast = node.ast(&ty)?;
        assert_eq!(named.scalar_references.len(), 1);
        assert_eq!(named.project(&"4".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        named.scalar_references.clear();
        assert!(named.project(&"4".repeat(64)).is_err());
        let mut changed = ast.clone();
        let call = &mut changed["body"]["initializer"]["projected"]["value"]["record"]["members"]
            [1][1]["apply"];
        call["signature"]["parameters"] = json!(["u64"]);
        assert!(encode_body(&changed).is_err());
        let call = &mut changed["body"]["initializer"]["projected"]["value"]["record"]["members"]
            [1][1]["apply"];
        call["signature"]["parameters"] = json!([]);
        assert!(encode_body(&changed).is_err());
        Ok(())
    }

    #[test]
    fn qualified_leaves_bind_the_source_revision_and_physical_path() -> Result<()> {
        let child = "1".repeat(64);
        let root = "2".repeat(64);
        let ty = "3".repeat(64);
        let source = format!("{{ Record_{root} {{ n: item.left.base.id }} }}");
        let sig = json!({"parameters":[{"name":"item","type":{"struct_impl_hash":child}}],
            "result":{"struct_impl_hash":root}});
        let (named, node) = super::super::project(&sig, &source, &ty)?;
        let ast = node.ast(&ty)?;
        assert_eq!(named.project(&"4".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        let (_, sibling) = super::super::project(&sig, &source.replace("left", "right"), &ty)?;
        assert_ne!(sibling.ast(&ty)?, ast);
        let mut renamed = sig.clone();
        renamed["parameters"][0]["name"] = json!("owner");
        let (_, same) = super::super::project(&renamed, &source.replace("item", "owner"), &ty)?;
        assert_eq!(same.ast(&ty)?, ast);
        for (path, value) in [
            ("/struct_impl_hash", json!("invalid")),
            ("/value/record/members/0/1/physical", json!(["id"])),
            ("/value/record/members/0/1/physical", json!(["left", "a.b"])),
        ] {
            let mut changed = ast.clone();
            *changed["body"]["initializer"]["projected"]
                .pointer_mut(path)
                .unwrap() = value;
            assert!(encode_body(&changed).is_err());
        }
        Ok(())
    }

    #[test]
    fn typed_arithmetic_keeps_each_ordered_path_and_operation() -> Result<()> {
        let root = "a".repeat(64);
        let ty = "b".repeat(64);
        let sig = json!({"parameters":[{"name":"p","type":{"struct_impl_hash":root}}],
                         "result":{"struct_impl_hash":root}});
        let source = format!("{{ Record_{root} {{ n: (p.left.x + 1i32) - p.extra }} }}");
        let (named, node) = super::super::project(&sig, &source, &ty)?;
        let ast = node.ast(&ty)?;
        assert_eq!(named.project(&"c".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        let mut bad = ast.clone();
        let term = &mut bad["body"]["initializer"]["projected"]["value"]["record"]["members"][0][1]["arithmetic"];
        assert_eq!(term["right"]["direct_field"], "extra");
        assert_eq!(term["left"]["arithmetic"]["left"]["physical"], json!(["left","x"]));
        term["op"] = json!("%");
        assert!(encode_body(&bad).is_err());
        Ok(())
    }

    #[test]
    fn repeated_sources_bind_each_read_to_one_argument() -> Result<()> {
        let pin = "a".repeat(64);
        let ty = "b".repeat(64);
        let source = format!("{{ Record_{pin} {{ n: origin.left.x + peer.right.x }} }}");
        let record = json!({"struct_impl_hash":pin});
        for kind in [record.clone(), json!({"borrow":"shared","type":record})] {
            let sig = json!({"parameters":[{"name":"origin","type":kind},{"name":"peer","type":kind}],"result":record});
            let (named, node) = super::super::project(&sig, &source, &ty)?;
            let ast = node.ast(&ty)?;
            assert_eq!(named.project(&"d".repeat(64))?, ast);
            assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
            let edited = source.replace("peer.right", "origin.right");
            assert_ne!(super::super::project(&sig, &edited, &ty)?.1.ast(&ty)?, ast);
            for (key, replacement) in [
                ("slot", json!(2)),
                ("path", json!([])),
                ("path", json!(["x.y"])),
            ] {
                let mut bad = ast.clone();
                let read=bad.pointer_mut("/body/initializer/sources/value/record/members/0/1/arithmetic/right/source_field").unwrap();
                assert_eq!(*read, json!({"slot":1,"path":["right","x"]}));
                read[key] = replacement;
                assert!(encode_body(&bad).is_err());
            }
        }
        Ok(())
    }

    #[test]
    fn scoped_joins_replay_slots_and_refuse_forged_components() -> Result<()> {
        let root = "a".repeat(64);
        let part = "b".repeat(64);
        let ty = "c".repeat(64);
        let source=format!("{{ Record_{root} {{ left: if flag {{ Record_{part} {{ n: x }} }} else {{ Record_{part} {{ n: 0i64 }} }} }} }}");
        let sig = json!({"parameters":[{"name":"flag","type":"Bool"},{"name":"x","type":"I64"}],"result":{"struct_impl_hash":root}});
        let (named, node) = super::super::project(&sig, &source, &ty)?;
        let ast = node.ast(&ty)?;
        assert_eq!(named.project(&"d".repeat(64))?, ast);
        assert_eq!(decode_body(&encode_body(&ast)?)?, ast);
        let mut rename = sig.clone();
        rename["parameters"][0]["name"] = json!("select");
        let (_, new) = super::super::project(&rename, &source.replace("flag", "select"), &ty)?;
        assert_eq!(new.ast(&ty)?, ast);
        for (path, forged) in [
            ("/test/flag", json!(2)),
            ("/test/flag", json!(1)),
            ("/yes/record/members/0/1/input", json!(9)),
            ("/no/record/struct_impl_hash", json!("e".repeat(64))),
            ("/no/record/members/0/0", json!("missing")),
        ] {
            let mut altered = ast.clone();
            let choice = &mut altered["body"]["initializer"]["conditional"]["value"]["record"]
                ["members"][0][1]["choice"];
            *choice.pointer_mut(path).unwrap() = forged;
            assert!(encode_body(&altered).is_err(), "{path}");
        }
        let mut unscoped = ast.clone();
        unscoped["body"]["initializer"] =
            ast["body"]["initializer"]["conditional"]["value"].clone();
        assert!(encode_body(&unscoped).is_err());
        Ok(())
    }
}
