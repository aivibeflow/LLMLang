//! Closed local zip followed by two first events or one first observation.
use super::{
    compound,
    iterator_chain::{application, binding, formals, normalize_tail},
    sum_call::sequence_element,
    NamedFunctionText, TEXT_VERSION,
};
use crate::{canonical_ast::DirectCall, invalid, Result};
use serde_json::{json, Value};

pub const KIND: &str = "consume_local_zip";
#[derive(Clone, Copy)]
pub struct Mode {
    pub left: &'static str,
    pub right: &'static str,
    pub search: bool,
}
impl Mode {
    pub fn pair(self) -> String {
        format!("Pair<{},{}>", self.left, self.right)
    }
    fn params(self) -> Vec<String> {
        let mut v = vec![
            format!("Iterator<{}>", self.left),
            format!("IntoIterator<{}>", self.right),
        ];
        if self.search {
            v.push(format!("CallableMut<{},Bool>", self.pair()))
        }
        v
    }
    fn result(self) -> String {
        if self.search {
            "Option<USize>".into()
        } else {
            format!("Option<{}>", self.pair())
        }
    }
    fn body(self, calls: &[DirectCall; 2]) -> Result<Value> {
        for e in calls {
            e.validate()?
        }
        if calls[0].impl_hash == calls[1].impl_hash {
            return Err(invalid("zip and consumer must be distinct"));
        }
        let mut sites = vec![json!({"edge":0,"move":[0,1],"capture":"cursor"})];
        if self.search {
            sites.push(json!({"edge":1,"exclusive":"cursor","move":[2],"return":"position"}));
        } else {
            sites.push(json!({"edge":1,"exclusive":"cursor","move_to":"previous"}));
            sites.push(json!({"edge":1,"exclusive":"cursor","return":"current"}));
        }
        let cleanup = if self.search {
            json!(["cursor"])
        } else {
            json!(["previous", "cursor"])
        };
        Ok(
            json!({"encoding_version":1,"body":{"kind":KIND,"parameters":self.params(),"result":self.result(),
            "type_arguments":[[self.left,self.right],[self.pair()]],"calls":calls,"sites":sites,"cleanup":cleanup}}),
        )
    }
}

fn mode<'a>(parameters: impl Iterator<Item = &'a str> + Clone, result: &str) -> Option<Mode> {
    let mut inputs = parameters.clone();
    let mut element =
        |kind: &str| sequence_element(inputs.next()?.strip_prefix(kind)?.strip_suffix('>')?);
    let mode = Mode {
        left: element("Iterator<")?,
        right: element("IntoIterator<")?,
        search: result == "Option<USize>",
    };
    (result == mode.result() && parameters.eq(mode.params())).then_some(mode)
}

pub fn recognize(sig: &Value) -> Option<Mode> {
    if ["type_parameters", "safety", "callable_kind"]
        .iter()
        .any(|k| sig.get(k).is_some())
    {
        return None;
    }
    let params = sig["parameters"].as_array()?;
    mode(
        params
            .iter()
            .map(|p| p["type"].as_str().unwrap_or_default()),
        sig["result"].as_str()?,
    )
}

pub fn decode(tree: &Value) -> Result<(Mode, [DirectCall; 2])> {
    let bad = || invalid("changed zip state, ownership or specialization");
    let body = &tree["body"];
    let params = body["parameters"].as_array().ok_or_else(bad)?;
    let m = mode(
        params.iter().map(|p| p.as_str().unwrap_or_default()),
        body["result"].as_str().ok_or_else(bad)?,
    )
    .ok_or_else(bad)?;
    let calls = serde_json::from_value(body["calls"].clone())?;
    if m.body(&calls)? != *tree {
        return Err(bad());
    }
    Ok((m, calls))
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Value)> {
    let bad = || invalid("expected one scoped zip and exact ordered pair consumption");
    let m = recognize(sig).ok_or_else(bad)?;
    if source.len() > 4096 {
        return Err(bad());
    }
    let mut block = compound::parse_ungrouped(source)?;
    normalize_tail(&mut block)?;
    let Some((syn::Stmt::Expr(tail, None), locals)) = block.stmts.split_last() else {
        return Err(bad());
    };
    let inputs = formals(sig)?;
    if inputs.iter().any(|id| id == "Pair") || locals.len() != if m.search { 1 } else { 2 } {
        return Err(bad());
    }
    let local = |i: usize, mutable| {
        let syn::Stmt::Local(stmt) = &locals[i] else {
            return Err(bad());
        };
        let init = stmt.init.as_ref().ok_or_else(bad)?;
        let id = binding(&stmt.pat, mutable)?;
        let name = super::parametric_sum::name(&id.to_string())?;
        if !stmt.attrs.is_empty()
            || init.diverge.is_some()
            || name.starts_with("llmlang_source_")
            || matches!(name.as_str(), "call" | "Pair")
        {
            return Err(bad());
        }
        Ok((id, &*init.expr))
    };
    // The constructor sees both formals before the cursor enters scope.
    let (cursor, init) = local(0, true)?;
    let zip = application(init, &[m.left, m.right], &[&inputs[0], &inputs[1]])?;
    let pair = format!("Pair<{}, {}>", m.left, m.right);
    let types = [pair.as_str()];
    let consumer = if m.search {
        if cursor == &inputs[2] {
            return Err(bad());
        }
        application(tail, &types, &[cursor, &inputs[2]])?
    } else {
        let (previous, pull) = local(1, false)?;
        let first = application(pull, &types, &[cursor])?;
        if previous == cursor || application(tail, &types, &[cursor])? != first {
            return Err(bad());
        }
        first
    };
    let calls = [zip, consumer];
    // Stored rows use compact nested type arguments. Only checked calls,
    // hash literals and plain bindings reach this formatting step.
    let text = compound::render(&block)?.replace(&pair, &m.pair());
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
    let Some(header) = named
        .scalar_signature
        .as_deref()
        .filter(|s| s.contains(": Iterator<") && s.contains("Pair<") && s.contains(" -> Option<"))
    else {
        return Ok(None);
    };
    let sig = crate::signature::decode_signature(header)?;
    if recognize(&sig).is_none() {
        return Ok(None);
    }
    let (expected, tree) = project(&sig, &named.text)?;
    if expected != *named {
        return Err(invalid("changed zip caller text"));
    }
    Ok(Some(tree))
}

#[test]
fn pair_type_order_and_release_are_identity() {
    use crate::canonical_ast::{decode_body, encode_body};
    let mut bodies = std::collections::BTreeSet::new();
    let pairs = [
        ("ByteVec", "ByteVec"),
        ("ByteVec", "I32"),
        ("I32", "ByteVec"),
        ("I32", "I32"),
        ("Bool", "U8"),
        ("I8", "U16"),
        ("I16", "U32"),
        ("I64", "U64"),
    ];
    for m in pairs.into_iter().flat_map(|(left, right)| {
        [false, true].map(move |search| Mode {
            left,
            right,
            search,
        })
    }) {
        let params = ["left", "right", "predicate"]
            .into_iter()
            .zip(m.params())
            .map(|(n, t)| format!("{n}: {t}"))
            .collect::<Vec<_>>()
            .join(", ");
        let sig =
            crate::signature::decode_signature(&format!("({params}) -> {}", m.result())).unwrap();
        let zip = format!(
            "call::<{},{}>({:?},{:?},left,right)",
            m.left,
            m.right,
            "1".repeat(64),
            "2".repeat(64)
        );
        let consume = format!(
            "call::<{}>({:?},{:?},stream{})",
            m.pair(),
            "3".repeat(64),
            "4".repeat(64),
            if m.search { ",predicate" } else { "" }
        );
        let first = if m.search {
            String::new()
        } else {
            format!("let old={consume};")
        };
        let src = format!("{{let mut stream=({zip});{first}({consume})}}");
        let (named, tree) = project(&sig, &src).unwrap();
        assert_eq!(replay(&named).unwrap().unwrap(), tree);
        assert_eq!(
            project(&sig, &src.replace("stream", "left")).unwrap().1,
            tree
        );
        let explicit = format!("{{let mut stream={zip};{first}return {consume};}}");
        assert_eq!(project(&sig, &explicit).unwrap().0.text, named.text);
        assert!(project(&sig, &explicit.replace("let mut", "let ref mut")).is_err());
        assert!(project(&sig, &explicit.replace("return", "return &")).is_err());
        if !m.search {
            for pin in ["3", "4"] {
                assert!(project(&sig, &src.replacen(&pin.repeat(64), &"5".repeat(64), 1)).is_err());
            }
        }
        let captured = if m.search {
            src.replace("stream", "predicate")
        } else {
            src.replace("old", "stream")
        };
        assert!(project(&sig, &captured).is_err());
        let wire = encode_body(&tree).unwrap();
        assert_eq!(decode_body(&wire).unwrap(), tree);
        assert!(bodies.insert(wire));
        let (_, calls) = decode(&tree).unwrap();
        let unsupported = Mode { left: "USize", ..m }.body(&calls).unwrap();
        assert!(encode_body(&unsupported).is_err());
        for (path, bad) in [
            ("/body/cleanup", json!([])),
            ("/body/sites/0/move", json!([0, 0])),
            ("/body/sites/1/exclusive", json!("other")),
            (
                "/body/parameters/0",
                json!(format!("IntoIterator<{}>", m.left)),
            ),
            ("/body/type_arguments/1", json!(["ByteVec"])),
        ] {
            let mut altered = tree.clone();
            *altered.pointer_mut(path).unwrap() = bad;
            assert!(encode_body(&altered).is_err());
        }
    }
}
