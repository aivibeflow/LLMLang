//! One private runtime domain. All value types and paths are reconstructed
//! before lowering. A checked runtime decision is not a publication theorem.
use super::*;
use llmlang_spg::named_function_text::transaction as syntax;

pub(crate) fn matches(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == syntax::KIND
}

fn bad() -> crate::ServerError {
    validation("incompatible transaction operand, field path or receipt")
}
struct Types<'a> {
    package: &'a Package,
    body: &'a Value,
    root: &'a str,
}
impl Types<'_> {
    fn leaf(&self, path: &Value) -> Result<String> {
        let fields = path.as_array().ok_or_else(bad)?;
        let mut decl = native_record::declaration(self.package, self.root)?;
        for (i, n) in fields.iter().enumerate() {
            match member_type(&decl, n.as_str().ok_or_else(bad)?) {
                Some(MemberType::Structure { struct_impl_hash }) => {
                    decl = native_record::declaration(self.package, &struct_impl_hash)?
                }
                Some(MemberType::Scalar(k)) if i + 1 == fields.len() => return Ok(k),
                _ => return Err(bad()),
            }
        }
        Err(bad())
    }
    fn scalar(&self, e: &Value) -> Result<String> {
        if let Some(i) = e["arg"].as_u64() {
            return self.body["parameters"][i as usize]
                .as_str()
                .map(String::from)
                .ok_or_else(bad);
        }
        if let Some(k) = e["literal"][0].as_str() {
            return Ok(k.into());
        }
        if e == "status" {
            return Ok("I32".into());
        }
        if e == "committed" {
            return Ok("Bool".into());
        }
        if e == "request" {
            return self.scalar(&self.body["input"]);
        }
        if let Some(p) = e.get("draft") {
            return self.leaf(p);
        }
        if let Some(p) = e.get("read") {
            if !self.body["mapping"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m[1] == p[0])
            {
                return Err(bad());
            }
            return self.leaf(p);
        }
        if let Some(b) = e.get("binary") {
            let l = self.scalar(&b[1])?;
            if self.scalar(&b[2])? != l || l == "Bool" {
                return Err(bad());
            }
            return Ok(if b[0] == "+" || b[0] == "-" {
                l
            } else {
                "Bool".into()
            });
        }
        if let Some(c) = e.get("choice") {
            let t = self.scalar(&c[1])?;
            if self.scalar(&c[0])? != "Bool" || self.scalar(&c[2])? != t {
                return Err(bad());
            }
            return Ok(t);
        }
        Err(bad())
    }
    fn record(&self, r: &Value, id: &str) -> Result<()> {
        let d = native_record::declaration(self.package, id)?;
        let fields = r["fields"].as_array().ok_or_else(bad)?;
        if r["struct_impl_hash"] != id || d.fields.len() != fields.len() {
            return Err(bad());
        }
        for (f, val) in d.fields.iter().zip(fields) {
            if val[0] != f.name {
                return Err(bad());
            }
            match &f.kind {
                MemberType::Structure { struct_impl_hash } => {
                    self.record(&val[1]["record"], struct_impl_hash)?
                }
                MemberType::Scalar(k) if self.scalar(&val[1])? == *k => (),
                _ => return Err(bad()),
            }
        }
        Ok(())
    }
}
pub(crate) fn check(
    package: &Package,
    row: &Value,
) -> Result<(crate::structural_result::CheckedRow, Value)> {
    if !package.is_unified_profile()
        || package.manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
        || llmlang_spg::target_scope(row).map_err(validation)? != ("x86_64", "linux")
    {
        return Err(validation("expected unified Linux x86-64 transaction"));
    }
    let sig = package.function_signature(row).map_err(validation)?.typed;
    let src = row["named_text"]["text"].as_str().ok_or_else(bad)?;
    let (named, ast) = syntax::project(&sig, src).map_err(validation)?;
    if ast != row["canonical_body"] || serde_json::to_value(named)? != row["named_text"] {
        return Err(validation("stale transaction projection"));
    }
    let b = &ast["body"];
    let provided = row["provided_contract_hash"].as_str().ok_or_else(bad)?;
    crate::changes::check_exact_function_contract(package, provided)?;
    if package.tables["contract_rules"]
        .values()
        .any(|r| r["contract_hash"] == provided)
    {
        return Err(validation(
            "runtime transaction cannot establish additional function clauses",
        ));
    }
    let root = b["initial"]["struct_impl_hash"].as_str().ok_or_else(bad)?;
    let result = sig["result"]["struct_impl_hash"].as_str().ok_or_else(bad)?;
    let layouts =
        unified::selected_layouts(package, vec![root.into(), result.into()], Some(result))?;
    let ty = Types {
        package,
        body: b,
        root,
    };
    if ty.scalar(&b["status"])? != "I32" || ty.scalar(&b["stop"])? != "Bool" {
        return Err(bad());
    }
    if ty.scalar(&b["input"])? != "I64" {
        return Err(validation("expected I64 region update request"));
    }
    ty.record(&b["initial"], root)?;
    for key in ["receipt", "early", "refused"] {
        ty.record(&b[key], result)?
    }
    for write in b["writes"].as_array().ok_or_else(bad)? {
        if !b["mapping"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m[1] == write[0][0])
            || ty.leaf(&write[0])? != ty.scalar(&write[1])?
        {
            return Err(bad());
        }
    }
    let body = runtime_checked::logical(package, &sig, src)?;
    let mut pins = BTreeMap::new();
    for (id, l) in &layouts {
        pins.insert(
            id.clone(),
            json!({"layout_hash":l.layout_hash(),"type_hash":l.type_hash().map_err(validation)?}),
        );
    }
    let rules: BTreeMap<_, _> = package.tables["contract_rules"]
        .iter()
        .filter(|(_, r)| r["contract_hash"] == b["domain"])
        .collect();
    // Native predicates widen leaves to i128. An addition or subtraction
    // increases their maximum magnitude by at most one bit per level.
    fn bounded(e: &Value, depth: usize) -> bool {
        if depth > 62 {
            return false;
        }
        match e["op"].as_str() {
            Some("binary") => bounded(&e["left"], depth + 1) && bounded(&e["right"], depth + 1),
            Some("not") => bounded(&e["operand"], depth + 1),
            Some("bool" | "int" | "field") => true,
            _ => false,
        }
    }
    if rules.values().any(|r| !bounded(&r["predicate"], 0)) {
        return Err(validation(
            "managed runtime predicate exceeds safe i128 evaluation depth",
        ));
    }
    // Resolve the receipt independently through the System V ABI
    // classifier. The signature itself remains a logical declaration.
    let target = llmlang_spg::LINUX_X86_64_C_ABI;
    let abi_layouts = llmlang_spg::abi_contract::foreign_layouts(
        &package.tables,
        target,
        std::iter::once(&sig["result"]),
    )
    .map_err(validation)?;
    if abi_layouts
        .exact
        .iter()
        .any(|(pin, l)| layouts.get(pin).map(|x| x.layout_hash()) != Some(l.layout_hash()))
    {
        return Err(validation(
            "managed receipt ABI layout differs from selected layout",
        ));
    }
    let params = sig["parameters"]
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .map(|p| p["type"].clone())
        .collect::<Vec<_>>();
    let function_abi = llmlang_spg::abi_contract::function_abi_contract(
        target,
        "C",
        &package.manifest.language_version,
        &params,
        &sig["result"],
        &abi_layouts.classified,
        &Default::default(),
    )
    .map_err(validation)?;
    protocol_inverse::check(&body,&sig,&ast,&rules)?;
    let mut evidence = json!({
        "status":"CHECKED","compatibility":"runtime","implementation_hash":row["impl_hash"],
        "signature_hash":row["function_signature_hash"],"provided_contract_hash":provided,
        "protocol":protocol::projection(&body,b)?,
        "domain":b["domain"],"mapping":b["mapping"],"layouts":pins,"rules":rules,
        "target":{"arch":"x86_64","os":"linux"},"function_abi":function_abi,
        "runtime":crate::hash(&include_str!("../native_region_runtime.rs"))?
    });
    evidence["context_hash"] = json!(crate::hash(&("llmlang-local-transaction/v1", &evidence))?);
    Ok((
        crate::structural_result::CheckedRow { body, layouts },
        evidence,
    ))
}
