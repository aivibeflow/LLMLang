//! Closed local zip followed by two first events or one first observation.
use super::{compound, iterator_chain::pin, NamedFunctionText, TEXT_VERSION};
use crate::{canonical_ast::DirectCall, invalid, Result};
use quote::ToTokens;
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

fn modes() -> impl Iterator<Item = Mode> {
    const ELEMENTS: [&str; 2] = ["ByteVec", "I32"];
    ELEMENTS.into_iter().flat_map(|left| {
        ELEMENTS.into_iter().flat_map(move |right| {
            [true, false].map(move |search| Mode {
                left,
                right,
                search,
            })
        })
    })
}
pub fn recognize(sig: &Value) -> Option<Mode> {
    let result = sig["result"].as_str()?;
    if !(result == "Option<USize>" || result.starts_with("Option<Pair<"))
        || ["type_parameters", "safety", "callable_kind"]
            .iter()
            .any(|k| sig.get(k).is_some())
    {
        return None;
    }
    let params = sig["parameters"].as_array()?;
    if !params.first()?["type"].as_str()?.starts_with("Iterator<") {
        return None;
    }
    modes().find(|m| {
        m.result() == result
            && params
                .iter()
                .map(|p| p["type"].as_str().unwrap_or_default())
                .eq(m.params())
    })
}
pub fn decode(tree: &Value) -> Result<(Mode, [DirectCall; 2])> {
    let calls = serde_json::from_value(tree["body"]["calls"].clone())?;
    for m in modes() {
        if m.body(&calls)? == *tree {
            return Ok((m, calls));
        }
    }
    Err(invalid("changed zip state, ownership or specialization"))
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Value)> {
    let bad = || invalid("expected one scoped zip and exact ordered pair consumption");
    let m = recognize(sig).ok_or_else(bad)?;
    if source.len() > 4096 {
        return Err(bad());
    }
    let block = compound::parse(source)?;
    let Some((syn::Stmt::Expr(tail, None), locals)) = block.stmts.split_last() else {
        return Err(bad());
    };
    let mut names = std::collections::BTreeSet::new();
    let mut bind = |s: &str| -> Result<String> {
        let name = super::parametric_sum::name(s)?;
        if !names.insert(name.clone())
            || s.starts_with("llmlang_source_")
            || matches!(s, "call" | "self" | "Pair")
        {
            return Err(bad());
        }
        Ok(s.to_owned())
    };
    let args = sig["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| bind(p["name"].as_str().ok_or_else(bad)?))
        .collect::<Result<Vec<_>>>()?;
    let mut vars = vec![];
    let mut edges = vec![];
    for stmt in locals {
        let syn::Stmt::Local(local) = stmt else {
            return Err(bad());
        };
        let syn::Pat::Ident(pat) = &local.pat else {
            return Err(bad());
        };
        vars.push(bind(&pat.ident.to_string())?);
        edges.push(pin(&local.init.as_ref().ok_or_else(bad)?.expr)?);
    }
    if vars.len() != if m.search { 1 } else { 2 } {
        return Err(bad());
    }
    let calls = [edges[0].clone(), pin(tail)?];
    let [zip, consumer] = calls
        .each_ref()
        .map(|e| format!("{:?}, {:?}", e.impl_hash, e.required_contract_hash));
    let cursor = &vars[0];
    let mut text = format!(
        "{{\n    let mut {cursor} = call::<{}, {}>({zip}, {}, {});\n",
        m.left, m.right, args[0], args[1]
    );
    let pair = m.pair();
    if m.search {
        text.push_str(&format!(
            "    call::<{pair}>({consumer}, {cursor}, {})\n}}",
            args[2]
        ));
    } else {
        let pull = format!("call::<{pair}>({consumer}, {cursor})");
        text.push_str(&format!("    let {} = {pull};\n    {pull}\n}}", vars[1]));
    }
    // The repeated pull must have exactly the same pin and argument. Compare
    // all tokens including mutable place, distinct bindings and terminal use.
    if compound::parse(&text)?.to_token_stream().to_string() != block.to_token_stream().to_string()
    {
        return Err(bad());
    }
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
    for m in modes() {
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
        let src = format!("{{let mut stream={zip};{first}{consume}}}");
        let (named, tree) = project(&sig, &src).unwrap();
        assert_eq!(replay(&named).unwrap().unwrap(), tree);
        assert_eq!(
            project(&sig, &src.replace("stream", "pairs")).unwrap().1,
            tree
        );
        let wire = encode_body(&tree).unwrap();
        assert_eq!(decode_body(&wire).unwrap(), tree);
        assert!(bodies.insert(wire));
        for (path, bad) in [
            ("/body/cleanup", json!([])),
            ("/body/sites/0/move", json!([0, 0])),
            ("/body/sites/1/exclusive", json!("other")),
            ("/body/type_arguments/1", json!(["ByteVec"])),
        ] {
            let mut altered = tree.clone();
            *altered.pointer_mut(path).unwrap() = bad;
            assert!(encode_body(&altered).is_err());
        }
    }
}
