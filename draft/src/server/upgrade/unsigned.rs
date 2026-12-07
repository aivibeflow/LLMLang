//! Convert the retired unsigned spelling in v9 catalogs.

use super::*;
use proc_macro2::Span;
use std::ops::Range;
use syn::{spanned::Spanned, visit_mut::{self, VisitMut}};

#[derive(Default)]
pub(super) struct Migration {
    affected: BTreeSet<String>,
    identities: BTreeMap<String, Identities>,
}

#[derive(Default)]
struct Identities {
    contracts: BTreeMap<String, String>,
    functions: BTreeMap<String, String>,
}

impl Migration {
    pub(super) fn new(old: &State, dependencies: &BTreeMap<String, Vec<String>>) -> Result<Self> {
        let mut affected = BTreeSet::new();
        for (id, program) in &old.snapshots {
            if has_legacy_spelling(program)? {
                affected.insert(id.clone());
            }
        }
        // A package and its dependencies must use the same language tuple.
        let mut neighbors = BTreeMap::<_, Vec<_>>::new();
        for (id, pins) in dependencies {
            for pin in pins {
                neighbors.entry(id).or_default().push(pin);
                neighbors.entry(pin).or_default().push(id);
            }
        }
        let mut pending: Vec<_> = affected.iter().cloned().collect();
        while let Some(id) = pending.pop() {
            for neighbor in neighbors.get(&id).into_iter().flatten() {
                if affected.insert((*neighbor).clone()) {
                    pending.push((*neighbor).clone());
                }
            }
        }
        Ok(Self {
            affected,
            ..Self::default()
        })
    }

    pub(super) fn includes(&self, id: &str) -> bool {
        self.affected.contains(id)
    }

    pub(super) fn convert(
        &mut self,
        server: &Server,
        id: &str,
        dependencies: &[String],
        program: &mut Program,
    ) -> Result<()> {
        let mut identities = Identities::default();
        for dependency in dependencies {
            let provider = &self.identities[dependency];
            for (from, to) in &provider.contracts {
                record_mapping(&mut identities.contracts, from.clone(), to.clone())?;
            }
            for (from, to) in &provider.functions {
                record_mapping(&mut identities.functions, from.clone(), to.clone())?;
            }
        }
        let old_manifest = program.manifest.clone();
        program.manifest.language_version = llmlang_spg::UNSIGNED_LANGUAGE_VERSION.into();
        let update_fp8 =
            old_manifest.language_version == llmlang_spg::INITIAL_SMALL_FLOAT_LANGUAGE_VERSION;
        convert_signatures(program, &old_manifest, update_fp8)?;
        convert_contracts(program, &mut identities.contracts)?;
        convert_functions(server, program, update_fp8, &mut identities)?;
        convert_verification(program, &identities)?;
        self.identities.insert(id.into(), identities);
        Ok(())
    }
}

fn record_mapping(map: &mut BTreeMap<String, String>, from: String, to: String) -> Result<()> {
    if map
        .insert(from, to.clone())
        .is_some_and(|previous| previous != to)
    {
        return Err(validation("conflicting v9 identity mappings"));
    }
    Ok(())
}

fn text<'a>(row: &'a Value, field: &str) -> Result<&'a str> {
    row[field]
        .as_str()
        .ok_or_else(|| validation(format!("missing v9 {field}")))
}

fn mapped(value: &mut Value, ids: &BTreeMap<String, String>) {
    if let Some(new) = value.as_str().and_then(|old| ids.get(old)) {
        *value = json!(new);
    }
}

fn insert_row(rows: &mut BTreeMap<String, Value>, key: String, row: Value) -> Result<()> {
    if rows.get(&key).is_some_and(|previous| previous != &row) {
        return Err(validation("conflicting v9 rows after identity migration"));
    }
    rows.insert(key, row);
    Ok(())
}

fn unsigned_width(name: &str, prefix: &str) -> Option<&'static str> {
    match name.strip_prefix(prefix)? {
        "8" => Some("8"),
        "16" => Some("16"),
        "32" => Some("32"),
        "64" => Some("64"),
        _ => None,
    }
}

fn type_name(name: &str, update_fp8: bool) -> Option<String> {
    if let Some(width) = unsigned_width(name, "UI") {
        Some(format!("U{width}"))
    } else if update_fp8 && matches!(name, "E4M3FN" | "E5M2") {
        Some(format!("F8{name}"))
    } else {
        None
    }
}

fn rewrite_type(kind: &mut Value, update_fp8: bool) {
    if let Some(name) = kind.as_str() {
        let separator = |c: char| !c.is_ascii_alphanumeric() && c != '_';
        let converted: String = name
            .split_inclusive(separator)
            .map(|part| {
                let token = part.trim_end_matches(separator);
                match type_name(token, update_fp8) {
                    Some(new) => format!("{new}{}", &part[token.len()..]),
                    None => part.to_owned(),
                }
            })
            .collect();
        *kind = json!(converted);
    }
}

fn rewrite_signature(typed: &mut Value, update_fp8: bool) {
    for param in typed["parameters"].as_array_mut().unwrap() {
        rewrite_type(&mut param["type"], update_fp8);
    }
    rewrite_type(&mut typed["result"], update_fp8);
}

fn has_legacy_spelling(program: &Program) -> Result<bool> {
    for (hash, row) in &program.tables["function_signatures"] {
        let source = text(row, "function_signature_content")?;
        if source.contains("UI") {
            let old = llmlang_spg::decode_v9_signature(&program.manifest, hash, source)
                .map_err(validation)?;
            let mut current = old.clone();
            rewrite_signature(&mut current, false);
            if current != old {
                return Ok(true);
            }
        }
    }
    for row in program.tables["functions"].values() {
        if let Some(source) = row["canonical_body"].as_str() {
            if (source.contains("UI") || source.contains("ui"))
                && !native::is_syscall_wrapper(&program.name, row)
            {
                let edits = source_edits(source, false, program.name == BUILTIN)?;
                if !edits.edits.is_empty() {
                    return Ok(true);
                }
            }
        }
    }
    for row in program.tables["contract_rules"].values() {
        if predicate_edits(row)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn convert_signatures(
    program: &mut Program,
    old_manifest: &llmlang_spg::Manifest,
    update_fp8: bool,
) -> Result<()> {
    let mut package = program.package();
    let mut ids = BTreeMap::new();
    for (old, row) in std::mem::take(package.tables.get_mut("function_signatures").unwrap()) {
        let source = text(&row, "function_signature_content")?;
        let mut typed =
            llmlang_spg::decode_v9_signature(old_manifest, &old, source).map_err(validation)?;
        rewrite_signature(&mut typed, update_fp8);
        let new = package
            .stage_function_signature(&typed)
            .map_err(validation)?;
        ids.insert(old, new);
    }
    for row in package.tables.get_mut("functions").unwrap().values_mut() {
        row["function_signature_hash"] =
            json!(mapped_id(&ids, text(row, "function_signature_hash")?)?);
    }
    program.tables = package.tables;
    Ok(())
}

fn canonical_builtin(name: &str) -> Option<String> {
    let (direction, kind) = name.strip_suffix("_f80")?.rsplit_once('_')?;
    if !matches!(direction, "from" | "to" | "try_to") {
        return None;
    }
    let width = unsigned_width(kind, "ui")?;
    Some(format!("{direction}_u{width}_f80"))
}

type Pin = (Span, String);

#[derive(Default)]
struct SourceEdits {
    edits: Vec<(Range<usize>, String)>,
    functions: Vec<Pin>,
    contracts: Vec<Pin>,
    update_fp8: bool,
    builtin: bool,
    predicate: bool,
}

impl SourceEdits {
    fn edit(&mut self, span: Span, replacement: String) {
        self.edits.push((span.byte_range(), replacement));
    }

    fn rewrite(mut self, source: &str, ids: &Identities) -> String {
        for (pins, map) in [
            (std::mem::take(&mut self.functions), &ids.functions),
            (std::mem::take(&mut self.contracts), &ids.contracts),
        ] {
            for (span, old) in pins {
                if let Some(new) = map.get(&old) {
                    self.edit(span, format!("{new:?}"));
                }
            }
        }
        self.edits.sort_by_key(|(range, _)| range.start);
        let mut result = source.to_owned();
        for (range, replacement) in self.edits.into_iter().rev() {
            result.replace_range(range, &replacement);
        }
        result
    }
}

impl VisitMut for SourceEdits {
    fn visit_lit_int_mut(&mut self, literal: &mut syn::LitInt) {
        if let Some(width) = unsigned_width(literal.suffix(), "ui") {
            let old = literal.to_string();
            self.edit(
                literal.span(),
                format!("{}u{width}", &old[..old.len() - literal.suffix().len()]),
            );
        }
    }

    fn visit_type_path_mut(&mut self, kind: &mut syn::TypePath) {
        if let Some(name) = kind.path.get_ident() {
            if let Some(new) = type_name(&name.to_string(), self.update_fp8) {
                self.edit(name.span(), new);
            }
        }
        visit_mut::visit_type_path_mut(self, kind);
    }

    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        if let syn::Expr::Path(path) = call.func.as_ref() {
            let segments = &path.path.segments;
            let name = &segments.last().unwrap().ident;
            let old = name.to_string();
            if !self.predicate && segments.len() == 2 && segments[0].ident == BUILTIN {
                if let Some((source, target)) = crate::bitcast::legacy_pair(&old) {
                    self.edit(path.path.span(), format!("bitcast::<{source}, {target}>"));
                    visit_mut::visit_expr_call_mut(self, call);
                    return;
                }
            }
            let new = match segments.len() {
                1 if self.predicate => old
                    .strip_prefix("fits_")
                    .and_then(|kind| unsigned_width(kind, "ui"))
                    .map(|width| format!("fits_u{width}")),
                1 if self.builtin => old
                    .strip_prefix("builtin__")
                    .and_then(canonical_builtin)
                    .map(|symbol| format!("builtin__{symbol}")),
                2 if segments[0].ident == BUILTIN => canonical_builtin(&old),
                _ => None,
            };
            if let Some(new) = new {
                self.edit(name.span(), new);
            }
            if path.path.is_ident("call") {
                let mut args = call.args.iter();
                for pins in [&mut self.functions, &mut self.contracts] {
                    if let Some(syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(pin),
                        ..
                    })) = args.next()
                    {
                        pins.push((pin.span(), pin.value()));
                    }
                }
            }
        }
        visit_mut::visit_expr_call_mut(self, call);
    }
}

fn source_edits(source: &str, update_fp8: bool, builtin: bool) -> Result<SourceEdits> {
    let mut edits = SourceEdits {
        update_fp8,
        builtin,
        ..SourceEdits::default()
    };
    edits.visit_block_mut(&mut syn::parse_str(source).map_err(validation)?);
    Ok(edits)
}

fn predicate_edits(row: &Value) -> Result<Option<SourceEdits>> {
    let Some(source) = row["predicate"]
        .as_str()
        .filter(|source| source.contains("ui") || source.contains("UI"))
    else {
        return Ok(None);
    };
    if !matches!(
        row["kind"].as_str(),
        Some("requires" | "ensures" | "error_guard")
    ) {
        return Ok(None);
    }
    let mut edits = SourceEdits {
        predicate: true,
        ..SourceEdits::default()
    };
    edits.visit_expr_mut(&mut syn::parse_str(source).map_err(validation)?);
    Ok((!edits.edits.is_empty()).then_some(edits))
}

fn convert_contracts(program: &mut Program, ids: &mut BTreeMap<String, String>) -> Result<()> {
    let mut rules = BTreeMap::<String, BTreeMap<String, Value>>::new();
    for (_, mut row) in std::mem::take(program.tables.get_mut("contract_rules").unwrap()) {
        let owner = text(&row, "contract_hash")?.to_owned();
        if let Some(edits) = predicate_edits(&row)? {
            row["predicate"] =
                json!(edits.rewrite(text(&row, "predicate")?, &Identities::default()));
            let mut material = row.as_object().unwrap().clone();
            material.remove("contract_hash");
            material.remove("rule_hash");
            row["rule_hash"] = json!(changes::rule_identity(&Value::Object(material))?);
        }
        insert_row(
            rules.entry(owner).or_default(),
            text(&row, "rule_hash")?.into(),
            row,
        )?;
    }
    let contracts = program.tables.get_mut("contracts").unwrap();
    let mut converted_rules = BTreeMap::new();
    for (old, mut row) in std::mem::take(contracts) {
        let owned_rules = rules.remove(&old).unwrap_or_default();
        let new = changes::contract_identity(
            &program.manifest,
            text(&row, "contract_kind")?,
            &row["state_signature"],
            owned_rules.keys(),
        )?;
        row["contract_hash"] = json!(new);
        if let Some(previous) = contracts.get(&new) {
            for field in ["user_request_texts", "review_records"] {
                let entries = row[field]
                    .as_array_mut()
                    .ok_or_else(|| validation("invalid contract metadata"))?;
                for entry in previous[field].as_array().into_iter().flatten() {
                    if !entries.contains(entry) {
                        entries.push(entry.clone());
                    }
                }
            }
        }
        contracts.insert(new.clone(), row);
        for (hash, mut rule) in owned_rules {
            rule["contract_hash"] = json!(new);
            insert_row(&mut converted_rules, format!("{new}:{hash}"), rule)?;
        }
        record_mapping(ids, old, new)?;
    }
    if !rules.is_empty() {
        return Err(validation("v9 contract rule has no local contract"));
    }
    program
        .tables
        .insert("contract_rules".into(), converted_rules);

    let interfaces = program.tables.get_mut("interfaces").unwrap();
    let mut interface_ids = BTreeMap::new();
    for (old, mut row) in std::mem::take(interfaces) {
        mapped(&mut row["public_contract_hash"], ids);
        if program.name == BUILTIN {
            let name = text(&row, "name")?;
            if let Some(new) = canonical_builtin(name.strip_prefix("builtin.").unwrap_or(name)) {
                row["name"] = json!(if name.starts_with("builtin.") {
                    format!("builtin.{new}")
                } else {
                    new
                });
            }
        }
        let new =
            changes::interface_identity(text(&row, "name")?, text(&row, "public_contract_hash")?)?;
        row["interface_hash"] = json!(new);
        insert_row(interfaces, new.clone(), row)?;
        interface_ids.insert(old, new);
    }
    for row in program.tables.get_mut("bindings").unwrap().values_mut() {
        mapped(&mut row["interface_hash"], &interface_ids);
    }
    for row in program.tables.get_mut("structures").unwrap().values_mut() {
        if let Some(contract) = row.get_mut("contract_hash") {
            mapped(contract, ids);
        }
    }
    Ok(())
}

pub(super) fn retire_archived_builtin_wrappers(program: &mut Program) {
    if program.name != BUILTIN {
        return;
    }
    let known = [
        ("c13a912da278de99b8b893c74af3ea26049c9e556468f48f8766823e38eb6328",
         "{\n    builtin__len(value)\n}"),
        ("sha256:f07799f88a86e254d4ae5d4c02583270ff21171fbd7e331f387dc15335c5d5d1",
         "{\n    builtin__cstring_from_bytes(bytes)\n}"),
        ("2a57a5508fd4b62f4b5bbf2057230df429f5ef402b21397c8014818b2ea0235f",
         "{\n    builtin__cstring_from_bytes(bytes)\n}"),
        ("sha256:e146cfe07b2b0f231cdfca119e26f45bfba3b052b2f61fc34c946c2a76b24ef0",
         "{\n    builtin__errno_message(errno)\n}"),
        ("164c8bf5fbfb0925983d620d193a6da338244748e79b322168939955c937971a",
         "{\n    builtin__errno_message(errno)\n}"),
        ("269cf3430c7f07c3bd2196e591b80449a98c08c75d5f5ba9744b096c6150327d",
         "{\n    builtin__join(value, other)\n}"),
        ("4632ee474299e77229f349a695316d2e669e5af4319c0e4aef85d152d9a0673d",
         "{\n    builtin__zip(value, other)\n}"),
        ("cacea7c20aac6013085fc9b272274701427bc01bd3b8e50cefb381aefe8de7ad",
         "{\n    builtin__filter(value, other)\n}"),
        ("c4cd1e2cc5a28fb9237bced6784a555f4bea69db81d1cdcb87a0c97d67d8e464",
         "{\n    builtin__from_f64_e4m3fn(value)\n}"),
        ("1523318bdf84ad4962a0e73d9c55a77196c89734303fee88bc8bc20a215699e1",
         "{\n    builtin__from_f64_e5m2(value)\n}"),
        ("eb1fcaee226ef4e3b1b7e286a26324c190e7d5657eb7c37a9e29524b2167d972",
         "{\n    builtin__sqrt_e4m3fn(value)\n}"),
        ("dce9704af592879e6ce8b4ba4dd047b28f2c8b61a909d145a94cbada33f39cdd",
         "{\n    builtin__sqrt_e5m2(value)\n}"),
        ("7afd1f1895ffe848d6701dd6960705922a4e5f6db499c6a5b511a038204c1883",
         "{\n    builtin__to_f64_f16(value)\n}"),
        ("e81a78554a3d381a73d1029d83abea4d74a2895e13f800907238acb182a59819",
         "{\n    builtin__to_f64_e4m3fn(value)\n}"),
        ("c99d42027740d20d1082390a8e3424db075b6e936afbeca015101e848591f66b",
         "{\n    builtin__to_f64_e5m2(value)\n}"),
        ("3ae2a849fb0fdd970fc40c8a0bd04a2615ad18691bb52d9438971637e6af3873",
         "{\n    builtin__iter(value)\n}"),
        ("b0bea99908b189c98bbbb03ebf54a57dda99edb3e558b0f98e172a5b4810c852",
         "{\n    builtin__iter_mut(value)\n}"),
        ("a629c67e21ac966280000b9021406f812f5e9624969c3d08332d11ca75c7cedd",
         "{\n    builtin__split(value, other)\n}"),
        ("103621709e64c45018bcfbfc9ee657e303674c24783801cc561fa607b5065df0",
         "{\n    builtin__position(value, other)\n}"),
        ("e9c5ac3aa6100cb08e54ebcd0c32322935eff01493817844c2ea2d1a29e4ff0d",
         "{\n    builtin__next(value)\n}"),
        ("b8789c29388b85dc1527e4fa60c7c68f856ed8218c126007ec6b8a15f8869475",
         "{\n    builtin__unsigned_abs(value)\n}"),
        ("56faec7a4124910b456fdc7d8530bbd85b7eee5bbc629e582aa3e6eeadcbf6dd",
         "{\n    builtin__checked_mul(value, other)\n}"),
        ("791cb6bf44cf6fe5608d4ddd19086ba75f6f8aa9726dea567e197b085880b7f0",
         "{\n    builtin__checked_add(value, other)\n}"),
        ("ebe5ad9ddc6d885733db2d0656a0acfc51ed3bdae407469e755f3314421b5099",
         "{\n    builtin__checked_sub(value, other)\n}"),
        ("13c6b77eb85e79909d55ebfd1b566e402344c5ef4930c1e9c136b66584a0e6fe",
         "{\n    builtin__to_vec(value)\n}"),
        ("540a106b089bfe4ed67143d6af225e264480e242afb1c04cb470befdf5f56e7d",
         "{\n    builtin__extend_from_slice(value, other)\n}"),
        ("eec594dfcd1f068a4ddd18cb0db56b2c0aa5fe768d4aac56a9e5814aeba32dbe",
         "{\n    builtin__push(value, other)\n}"),
        ("ca6212e411d25ff55f4c19b291e3ddc2def2db40cb91824d1712b4616ff84f66",
         "{\n    builtin__to_owned(value)\n}"),
        ("cd6eaa4bd270295e18cfe0278932866209bf6f642314eae3cc8cda286207e3a8",
         "{\n    builtin__push_str(value, other)\n}"),
        ("3f33cfde1f552b6f86b600a76e1d823fa50d830dc369acac038205aca3739b26",
         "{\n    builtin__to_string(value)\n}"),
        ("22ba39e552f669798f15e0a4d901d668a6d1a0c7970bab1d8a3157fcf3418292",
         "{\n    builtin__from_f64_f16(value)\n}"),
        ("67c947b7ca09e358baf36132cf375a8ff9df0953a0b3dd32e8ab4cf5465b8fc5",
         "{\n    builtin__sqrt_f16(value)\n}"),
        ("ce2590d36cff8c32799df7e4693d752b6db1bf873006e26049b58409253047f4",
         "{\n    builtin__sockaddr_in_loopback(port)\n}"),
        ("9e0a7538d1db043ad4d11d8b559cb9659135abdbee18201ee0134e2085e07c52",
         "{\n    builtin__size_of::<sockaddr_in>()\n}"),
        ("sha256:05c715ae413c93568127940ac2bb5f68e892494c34fabfdd09494e3261e850ba",
         "{\n    builtin__sockaddr_in_loopback(port)\n}"),
        ("sha256:8c0580f99b23d85dddaa72b4d65119b2f2f430ec5c335de5854229b3cf5f3971",
         "{\n    builtin__size_of::<sockaddr_in>()\n}"),
    ];
    let retired: BTreeSet<_> = program.tables["functions"]
        .iter()
        .filter_map(|(id, row)| {
            let body = row["canonical_body"].as_str()?;
            (crate::bitcast::legacy_wrapper(body)
                || super::f80_copysign::raw_wrapper(id, body)
                || super::f80_widenings::raw_wrapper(id, body)
                || super::f80_narrowing::raw_wrapper(id, body)
                || super::f80_integer_narrowings::raw_wrapper(id, body)
                || known.iter().any(|(wrapper, source)| id.as_str() == *wrapper && body == *source))
                .then(|| id.clone())
        })
        .collect();
    remove_archived_wrappers(program, &retired);
}

pub(super) fn remove_archived_wrappers(program: &mut Program, retired: &BTreeSet<String>) {
    let mut interfaces = BTreeSet::new();
    program.tables.get_mut("bindings").unwrap().retain(|_, row| {
        if row["impl_hash"].as_str().is_none_or(|id| !retired.contains(id)) {
            return true;
        }
        interfaces.insert(row["interface_hash"].as_str().expect("validated binding").to_owned());
        false
    });
    program.tables.get_mut("functions").unwrap().retain(|id, _| !retired.contains(id));
    for row in program.tables["bindings"].values() {
        if let Some(interface) = row["interface_hash"].as_str() {
            interfaces.remove(interface);
        }
    }
    program.tables.get_mut("interfaces").unwrap().retain(|id, _| !interfaces.contains(id));
}

fn rewrite_archived_slice_lengths(implementation: &str, original: &str, mut body: String) -> Result<String> {
    let digest = match implementation {
        "6bcee14e7ca97d42e3641500794e323756c62d259380e2679e158ce73036ef9d" =>
            "efb4b5db3d814b8a34f618c240df33ac637cf14500d2d331c6dba75f226a3220",
        "654974e716ea2353560f352cebd33ae6f9af9abc09fbacf85467b1b52427d108" =>
            "7c5ab427211775c4e7ef55c1f3827692096a47ad6c33f20e593774a7f783a0c1",
        "b447ffec5ca6633e4f33e971d4f2608e52eaf389fee4b248982c966b9a1d0b18" =>
            "173666f04964780c45e7af0c5852681e914eeffb6ee314c2291e9b912297d449",
        "d535e36a55328a11398ea31cd64a7d29a669a4831ea3b0b048184ef549bda30d" =>
            "8eda987f5fc01577a07c6a61e3c642f7f4f9ea1cf164a588639ed0dbf89e77fe",
        "ef192c18df51a6172fdeeb54e74a282c4a813f29063b268523758a4f8ec137a1" =>
            "c28491774f3459315f42e41aac4984606477502bb0606e404876e18c63fda399",
        "6421e2f38429cf741a6db23ef3b9160ef0bb2b51c033d39bc4900c9c6c924ece" =>
            "891b393a39e3f2291b5b26721347bf982eb0d3e75e9ad5b76cdd984480daa9a5",
        _ => return Ok(body),
    };
    if format!("{:x}", Sha256::digest(original.as_bytes())) != digest {
        return Ok(body);
    }

    #[derive(Default)]
    struct LengthCalls(Vec<Range<usize>>);
    impl VisitMut for LengthCalls {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if let syn::Expr::Path(path) = call.func.as_ref() {
                if path.qself.is_none() && path.path.leading_colon.is_none()
                    && path.path.segments.len() == 2
                    && path.path.segments[0].ident == BUILTIN
                    && path.path.segments[1].ident == "len"
                    && path.path.segments.iter().all(|segment| segment.arguments.is_empty())
                    && call.args.len() == 1
                {
                    self.0.push(path.path.span().byte_range());
                }
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let mut syntax: syn::Block = syn::parse_str(&body).map_err(validation)?;
    let mut calls = LengthCalls::default();
    calls.visit_block_mut(&mut syntax);
    calls.0.sort_by_key(|range| range.start);
    for range in calls.0.into_iter().rev() {
        body.replace_range(range, native::SLICE_LEN);
    }
    Ok(body)
}

pub(super) fn rewrite_archived_errno_message(
    package: &str,
    implementation: &str,
    original: &str,
    body: String,
) -> String {
    use sha2::{Digest, Sha256};

    let (digest, argument) = match (package, implementation) {
        ("0004-syscall-echo", "sha256:0d09f65a60f7a19e14167fcc5cf5ac451d97ca8c53a5ab142ecce97dbb8c9571") =>
            ("c912cc63165f9cdf054d6a87ffba9299043d43e5443cb1bd614f828da4fd349a", "-error"),
        ("0005-syscall-copy", "sha256:8442149bb4e8bd39550e33fda538939f41e525c0c8765982efa2dfaec1aa71db") =>
            ("8178733d692d7ada23cbb8f0a9206110200f7e61e4fdae0ff44d04e4b968c14a", "-result"),
        ("0004-syscall-echo", "654974e716ea2353560f352cebd33ae6f9af9abc09fbacf85467b1b52427d108") =>
            ("7c5ab427211775c4e7ef55c1f3827692096a47ad6c33f20e593774a7f783a0c1", "-error"),
        ("0005-syscall-copy", "860c60eba591de6867b15a6f828664453b5779ae10ae234d08ab09254d6ef5bf") =>
            ("89d9acdc33d1e9821e4aa693d76966208533f3b9e9bdfe5fbd4df6a339919f17", "-result"),
        _ => return body,
    };
    if format!("{:x}", Sha256::digest(original.as_bytes())) != digest {
        return body;
    }
    inline_archived_errno_message(&body, argument)
}

pub(super) fn inline_archived_errno_message(body: &str, argument: &str) -> String {
    let call = format!("builtin::errno_message({argument})");
    let value = format!("({argument})");
    let formatter = include_str!("errno_message.llm").trim()
        .replace("__archived_errno_value__", &value);
    body.replace(&call, &formatter)
        .replace("args.len()", "slice::len(args)")
        .replace("buffer.len()", "slice::len(buffer)")
        .replace("diagnostic.len()", "slice::len(diagnostic)")
}

pub(super) fn rewrite_archived_tcp_echo(implementation: &str, body: String) -> String {
    use sha2::{Digest, Sha256};

    let matches_v9 = implementation == "b447ffec5ca6633e4f33e971d4f2608e52eaf389fee4b248982c966b9a1d0b18";
    let matches_v8 = implementation == "sha256:a9a834eaf54ac0e5870962458a3165ec33771b901a7d72e0221f083368439a12"
        && format!("{:x}", Sha256::digest(body.as_bytes()))
            == "576e9d33d41d244d5aee861a0cd4d15233ab367f1e75b98ba8f0ee67ed9e1d23";
    if !(matches_v8 || matches_v9) {
        return body;
    }
    // The archived example uses port zero, which asks Linux to select a free port.
    // Four native words encode AF_INET, port zero, 127.0.0.1 and eight zero bytes.
    // These words keep the address aligned when getsockname overwrites it.
    let body = body.replace("builtin::sockaddr_in_loopback(0)", "[2u32, 0x0100007fu32, 0u32, 0u32]")
        .replace("builtin::sockaddr_in_size() as I32", "16i32");
    if matches_v8 {
        // Both receive buffers have the same fixed size as the example payload.
        body.replace("message.len()", "19")
            .replace("bytes.len()", "19")
            .replace("response.len()", "19")
    } else {
        body
    }
}

const ARCHIVED_CALCULATOR_SPLIT: &str = r#"let mut tokens = builtin::filter(builtin::split(record, |&byte| byte == b' ' || byte == b'\t' || byte == b'\r'), |token| !builtin::is_empty(token));
        let (Some(left), Some(operator), Some(right), None) =
            (builtin::next(tokens), builtin::next(tokens), builtin::next(tokens), builtin::next(tokens))
        else {
            break 'calculate (None, invalid);
        };"#;

const MIGRATED_CALCULATOR_SPLIT: &str = r#"let mut tokens = [&record[..0]; 3];
        let mut token_count: Usize = 0;
        let mut cursor: Usize = 0;
        let length = slice::len(record);
        while cursor < length {
            if record[cursor] == b' ' || record[cursor] == b'\t' || record[cursor] == b'\r' {
                cursor = cursor + 1;
                continue;
            }
            if token_count == 3 {
                break 'calculate (None, invalid);
            }
            let start = cursor;
            while cursor < length && record[cursor] != b' ' && record[cursor] != b'\t' && record[cursor] != b'\r' {
                cursor = cursor + 1;
            }
            tokens[token_count] = &record[start..cursor];
            token_count = token_count + 1;
        }
        if token_count != 3 {
            break 'calculate (None, invalid);
        }
        let [left, operator, right] = tokens;"#;

fn rewrite_archived_calculator(implementation: &str, body: String) -> String {
    if implementation != "6bcee14e7ca97d42e3641500794e323756c62d259380e2679e158ce73036ef9d" {
        return body;
    }
    // This snapshot predates the ordinary stdlib search package. Its only
    // position call uses a temporary slice iterator and an equality test.
    // The mutable zip visits two fixed operand slots with [left, right].
    // Replace its split/filter/next chain with a scan of the same three
    // ASCII separators and preserve exactly three nonempty tokens.
    // Its checked arithmetic parses decimal digits between 0 and 9.
    // Test the range before multiplying the prefix or incorporating the digit.
    body.replace(
        "builtin::position(builtin::iter(chunk), |&byte| byte == b'\\n')",
        "{\n                let mut index: Usize = 0;\n                let length = slice::len(chunk);\n                while index < length && chunk[index] != b'\\n' {\n                    index = index + 1;\n                }\n                if index < length { Some(index) } else { None }\n            }",
    ).replace(
        ARCHIVED_CALCULATOR_SPLIT,
        MIGRATED_CALCULATOR_SPLIT,
    ).replace(
        "for (operand, token) in builtin::zip(builtin::iter_mut(operands), [left, right]) {",
        "let mut operand_index: Usize = 0;\n        for token in [left, right] {\n            let operand = &mut operands[operand_index];\n            operand_index = operand_index + 1;",
    ).replace(
        "builtin::to_vec(b\"\")",
        "vector::new()",
    ).replace(
        "builtin::extend_from_slice(record, &chunk[..end]);",
        "vector::reserve(&mut record, end);\n                for &byte in &chunk[..end] { vector::push(&mut record, byte); }",
    ).replace(
        "builtin::extend_from_slice(record, chunk);",
        "vector::reserve(&mut record, slice::len(chunk));\n            for &byte in chunk { vector::push(&mut record, byte); }",
    ).replace(
        "builtin::unsigned_abs(value)",
        "{ if value < 0 { (-(value + 1i64) as U64) + 1u64 } else { value as U64 } }",
    ).replace(
        "builtin::checked_mul(operand, 10)",
        "{ let value = *operand; if value >= -922337203685477580i64 && value <= 922337203685477580i64 { Some(value * 10) } else { None } }",
    ).replace(
        "builtin::checked_sub(prefix, digit)",
        "{ if prefix >= -9223372036854775808i64 + digit { Some(prefix - digit) } else { None } }",
    ).replace(
        "builtin::checked_add(prefix, digit)",
        "{ if prefix <= 9223372036854775807i64 - digit { Some(prefix + digit) } else { None } }",
    )
}

fn rewrite_archived_argument_echo(implementation: &str, body: String) -> String {
    if implementation != "278bda7daa722126b683e06c9882acb1d27d4de97955c7096269a02decf34307" {
        return body;
    }
    // Keep the entire argument list and newline in one buffer for the
    // original write call. Empty arguments still participate in separators.
    body.replace(
        "let mut output = builtin::join(args, &b' ');\n    builtin::push(output, b'\\n');",
        r#"let mut output = vector::new();
    let mut previous = false;
    for arg in &args {
        if previous { vector::push(&mut output, b' '); }
        vector::reserve(&mut output, slice::len(arg));
        for &byte in arg { vector::push(&mut output, byte); }
        previous = true;
    }
    vector::push(&mut output, b'\n');"#,
    )
}

const BALANCE_V8: &str = "sha256:f1d169acfcb053c6c7ae70cd2882e8d293f455bd57658ad5fd279e9e6ccb6a92";
const BALANCE_V9: &str = "ef192c18df51a6172fdeeb54e74a282c4a813f29063b268523758a4f8ec137a1";

fn balance_write(fd: u8, buffer: &str) -> String {
    format!(r#"{{
        let mut remaining = {buffer};
        loop {{
            if slice::len(remaining) == 0 {{ break Ok(()); }}
            let written = fd::write({fd}i32, remaining);
            if written == -EINTR {{ continue; }}
            if written < 0 {{ break Err(-written as I32); }}
            if written == 0 {{ break Err(5i32); }}
            remaining = &remaining[written as Usize..];
        }}
    }}"#)
}

pub(super) fn rewrite_archived_balance_transfer(implementation: &str, original: &str, body: String) -> String {
    let digest = match implementation {
        BALANCE_V8 => "2da2895084d3b9920b828edc105fc3ce43dc6311be2b0ffba551b59c337e22b9",
        BALANCE_V9 => "c28491774f3459315f42e41aac4984606477502bb0606e404876e18c63fda399",
        _ => return body,
    };
    if format!("{:x}", Sha256::digest(original.as_bytes())) != digest {
        return body;
    }

    let body = body.replace("args.len()", "slice::len(args)")
        .replace("builtin::len(args)", "slice::len(args)")
        .replace("token.is_empty()", "slice::len(token) == 0")
        .replace("builtin::is_empty(token)", "slice::len(token) == 0")
        .replace("!byte.is_ascii_digit()", "byte < b'0' || byte > b'9'")
        .replace("!builtin::is_ascii_digit(byte)", "byte < b'0' || byte > b'9'");
    let old_loop = if implementation == BALANCE_V8 {
        "for (value, token) in values.iter_mut().zip(args.iter()) {"
    } else {
        "for (value, token) in builtin::zip(builtin::iter_mut(values), builtin::iter(args)) {"
    };
    let old_arithmetic = if implementation == BALANCE_V8 {
        "let Some(parsed) = value.checked_mul(10).and_then(|prefix| prefix.checked_add(digit))"
    } else {
        "let Some(parsed) = builtin::and_then(builtin::checked_mul(value, 10), |prefix| builtin::checked_add(prefix, digit))"
    };
    let mut body = body.replace(old_loop, r#"let mut index: Usize = 0;
        for token in &args {
            let value = &mut values[index];
            index = index + 1;"#)
        .replace(old_arithmetic, r#"let Some(parsed) = ({
                    if *value <= 1844674407370955161u64 {
                        let prefix = *value * 10u64;
                        if prefix <= 18446744073709551615u64 - digit {
                            Some(prefix + digit)
                        } else { None }
                    } else { None }
                })"#);
    // v9's exact calls and their contracts are left in place. The v8
    // implementation expresses the same checked operations as methods.
    if implementation == BALANCE_V8 {
        body = body.replace("source.checked_sub(debit)",
            "({ if source >= debit { Some(source - debit) } else { None } })")
            .replace("destination.checked_add(credit)",
            "({ if destination <= 18446744073709551615u64 - credit { Some(destination + credit) } else { None } })")
            .replace("!source.checked_sub(source_after).is_some_and(|delta| delta == debit)",
                "source < source_after || source - source_after != debit")
            .replace("!destination_after.checked_sub(destination).is_some_and(|delta| delta == credit)",
                "destination_after < destination || destination_after - destination != credit");
    }
    for text in ["insufficient funds", "balance overflow", "committed"] {
        body = body.replace(&format!(r#""{text}""#), &format!(r#"&b"{text}"[..]"#));
    }
    for diagnostic in ["invalid input", "inconsistent transaction"] {
        body = body.replace(&format!(r#"builtin::write(2, "{diagnostic}\n")"#),
            &balance_write(2, &format!(r#"&b"{diagnostic}\n"[..]"#)));
    }

    let Some((head, _)) = body.split_once("    let (source_after, destination_after, ledger) = state;") else {
        return body;
    };
    // ASCII status, three decimal U64 values and separators fit in 82 bytes.
    // Format the same report once and keep it contiguous across partial writes.
    format!("{head}{}\n    match {} {{\n        Ok(()) => status,\n        Err(_) => 2,\n    }}\n}}",
        include_str!("balance_transfer_output.llm").trim_end(), balance_write(1, "&report[..used]"))
}

const F16_WIDENING: &str = include_str!("f16_to_f64.llm");
const F16_NARROWING: &str = include_str!("f16_from_f64.llm");
const E4M3FN_NARROWING: &str = include_str!("e4m3fn_from_f64.llm");
const E5M2_NARROWING: &str = include_str!("e5m2_from_f64.llm");
const E5M2_WIDENING: &str = include_str!("e5m2_to_f64.llm");
const E4M3FN_WIDENING: &str = include_str!("e4m3fn_to_f64.llm");

fn rewrite_archived_small_float_widening(implementation: &str, body: String) -> String {
    let (call, widening) = match implementation {
        "40c094d16b6aebc3799c30e09a62a47fc3a06e5e60250efff3bb967cf6e288db"
        | "6f56148bf509c6e92fb6ce80b32a757365be663f456110792e20b98a5fa633ee"
        | "7ee87403d29124aae047a023c599e421ce5996ddccecbf18598ef510ed23724e"
        | "d11bf13c7e794efa5e02ffd71a957a8169ad2f38237a2272cab08da74de52d81" =>
            ("builtin::to_f64_f16(value)", F16_WIDENING),
        "000aa874c017495c4daa20d7251ab5533e97a17abf4f7304e7c6b278b0ae10d3"
        | "3580155303b82473462ae2b26440c27a3ab290db911ea3e2ae7bef1f0fac1708"
        | "686178dffec792a0b7bd0fe61b40694e5aafa371491abefdd9c34ff6f0f714e1"
        | "a228b59d5c3ebd514fa55a02927e42254d9cf6a403d20609c6ae60220afa9c73" =>
            ("builtin::to_f64_e5m2(value)", E5M2_WIDENING),
        "600aa5f6417fccf3a500d3ed1797dadf69439e57199abd9eef266e7138834020"
        | "6153ea96b94d5bb75e92d669dab8b09eb2c5a201217b2025746877a4cd2cd067"
        | "9240cf70400278613446205c27560d9d8977b86e1231c3fd37fd171807206b53"
        | "9537d1af51d101cb4147f586745af7d9023447eef75192d803463a19b7e58ef5" =>
            ("builtin::to_f64_e4m3fn(value)", E4M3FN_WIDENING),
        _ => return body,
    };
    body.replace(call, widening.trim())
}

fn rewrite_archived_small_float_narrowing(implementation: &str, body: String) -> String {
    let (rounding, suffix, narrowing) = match implementation {
        "40c094d16b6aebc3799c30e09a62a47fc3a06e5f6db499c6a5b511a038204c1883" =>
            ("round_ties_even_f64", "f16", F16_NARROWING),
        "6f56148bf509c6e92fb6ce80b32a757365be663f456110792e20b98a5fa633ee" =>
            ("trunc_f64", "f16", F16_NARROWING),
        "7ee87403d29124aae047a023c599e421ce5996ddccecbf18598ef510ed23724e" =>
            ("floor_f64", "f16", F16_NARROWING),
        "d11bf13c7e794efa5e02ffd71a957a8169ad2f38237a2272cab08da74de52d81" =>
            ("ceil_f64", "f16", F16_NARROWING),
        "000aa874c017495c4daa20d7251ab5533e97a17abf4f7304e7c6b278b0ae10d3" =>
            ("trunc_f64", "e5m2", E5M2_NARROWING),
        "3580155303b82473462ae2b26440c27a3ab290db911ea3e2ae7bef1f0fac1708" =>
            ("round_ties_even_f64", "e5m2", E5M2_NARROWING),
        "686178dffec792a0b7bd0fe61b40694e5aafa371491abefdd9c34ff6f0f714e1" =>
            ("floor_f64", "e5m2", E5M2_NARROWING),
        "a228b59d5c3ebd514fa55a02927e42254d9cf6a403d20609c6ae60220afa9c73" =>
            ("ceil_f64", "e5m2", E5M2_NARROWING),
        "600aa5f6417fccf3a500d3ed1797dadf69439e57199abd9eef266e7138834020" =>
            ("floor_f64", "e4m3fn", E4M3FN_NARROWING),
        "6153ea96b94d5bb75e92d669dab8b09eb2c5a201217b2025746877a4cd2cd067" =>
            ("round_ties_even_f64", "e4m3fn", E4M3FN_NARROWING),
        "9240cf70400278613446205c27560d9d8977b86e1231c3fd37fd171807206b53" =>
            ("ceil_f64", "e4m3fn", E4M3FN_NARROWING),
        "9537d1af51d101cb4147f586745af7d9023447eef75192d803463a19b7e58ef5" =>
            ("trunc_f64", "e4m3fn", E4M3FN_NARROWING),
        _ => return body,
    };
    let input = format!("libm::{rounding}(widened)");
    body.replace(
        &format!("builtin::from_f64_{suffix}({input})"),
        &format!("{{ let value: F64 = {input}; {} }}", narrowing.trim()),
    )
}

fn rewrite_archived_small_float_sqrt(implementation: &str, body: String) -> String {
    let source = match (implementation, body.as_str()) {
        ("a0472f88218fd0e2b86c028ce81f903fc1fa0cb5e8ded7786e838b6e5907a236",
         "{\n    builtin::sqrt_f16(value)\n}") => include_str!("f16_sqrt.llm"),
        ("6e9d712991a3f876381c6900012fbe073da6080286398f4dfca564524e38ffa7",
         "{\n    builtin::sqrt_e5m2(value)\n}") => include_str!("e5m2_sqrt.llm"),
        ("8ea6462ebc01e5339ce21802e5c07c4f5bc74a5d11a1e202c1d4fcecc29c55d2",
         "{\n    builtin::sqrt_e4m3fn(value)\n}") => include_str!("e4m3fn_sqrt.llm"),
        _ => return body,
    };
    source.trim().to_owned()
}

// The v9 catalog can contain the retired F32 conversion wrappers.
fn rewrite_small_float_conversion(implementation: &str, body: String) -> String {
    let narrowing = match (implementation, body.as_str()) {
        ("348f4b617d7f35354843886e8a6f0bf1e71c14c3c30f437e5fadf7abcc056a4a",
         "{\n    builtin__from_f32_f16(value)\n}") => Some(F16_NARROWING),
        ("c5c665549aaea6cf0f2730fe52930db16ac1fa38a56491aed756c589eabc837e",
         "{\n    builtin__from_f32_e5m2(value)\n}") => Some(E5M2_NARROWING),
        ("310e20320daca7c7bf3b460ff9d548b59e91f2394f9e5577f930efca4221a2d7",
         "{\n    builtin__from_f32_e4m3fn(value)\n}") => Some(E4M3FN_NARROWING),
        _ => None,
    };
    if let Some(narrowing) = narrowing {
        return format!("{{ let value: F64 = value as F64; {} }}", narrowing.trim());
    }
    let source = body.trim();
    let Some(call) = source.strip_prefix('{').and_then(|block| block.strip_suffix('}')) else {
        return body;
    };
    let Some(name) = call.trim().strip_prefix("builtin__").and_then(|call| call.strip_suffix("(value)")) else {
        return body;
    };
    let Some((direction, suffix)) = name.split_once("_f32_") else {
        return body;
    };
    if !matches!(suffix, "f16" | "e4m3fn" | "e5m2") {
        return body;
    }
    match direction {
        "to" if suffix == "e5m2" => format!("{{ ({}) as F32 }}", E5M2_WIDENING.trim()),
        "to" if suffix == "e4m3fn" => format!("{{ ({}) as F32 }}", E4M3FN_WIDENING.trim()),
        "to" => format!("{{ ({}) as F32 }}", F16_WIDENING.trim()),
        _ => body,
    }
}

fn convert_functions(
    server: &Server,
    program: &mut Program,
    update_fp8: bool,
    ids: &mut Identities,
) -> Result<()> {
    retire_archived_builtin_wrappers(program);
    let combined = server.combined_package(program)?;
    let catalogs = server.native_catalogs(program)?;
    let functions = program.tables.get_mut("functions").unwrap();
    let mut pending = BTreeMap::new();
    for (old, mut row) in std::mem::take(functions) {
        mapped(&mut row["provided_contract_hash"], &ids.contracts);
        let edits = if native::is_syscall_wrapper(&program.name, &row) {
            SourceEdits::default()
        } else {
            source_edits(
                text(&row, "canonical_body")?,
                update_fp8,
                program.name == BUILTIN,
            )?
        };
        if requires_v9_scope(&program.name, &row)? {
            row["arch"] = json!(native::LINUX_X86_64.0);
            row["os"] = json!(native::LINUX_X86_64.1);
        }
        pending.insert(old, (row, edits));
    }

    while !pending.is_empty() {
        // An exact call embeds the callee identity in its caller's source.
        let old = pending
            .iter()
            .find(|(_, (_, edits))| {
                edits
                    .functions
                    .iter()
                    .all(|(_, callee)| ids.functions.contains_key(callee))
            })
            .map(|(old, _)| old.clone())
            .ok_or_else(|| validation("unresolved v9 direct call during migration"))?;
        let (mut row, edits) = pending.remove(&old).unwrap();
        let body = edits.rewrite(text(&row, "canonical_body")?, ids);
        row["canonical_body"] = if program.name == BUILTIN {
            json!(rewrite_small_float_conversion(&old, body))
        } else if let Some(body) = super::f80_copysign::rewrite(
            &program.name, &old, text(&row, "canonical_body")?,
        ) {
            json!(body)
        } else if let Some(copy) = super::restore_archived_syscall_copy(
            &old, text(&row, "canonical_body")?,
        ) {
            json!(copy)
        } else {
            let body = rewrite_archived_argument_echo(&old, body);
            let body = rewrite_archived_balance_transfer(&old, text(&row, "canonical_body")?, body);
            let body = rewrite_archived_small_float_sqrt(&old, body);
            let body = rewrite_archived_small_float_widening(&old, body);
            let body = rewrite_archived_small_float_narrowing(&old, body);
            let body = rewrite_archived_errno_message(&program.name, &old, text(&row, "canonical_body")?, body);
            let body = rewrite_archived_tcp_echo(&old, rewrite_archived_calculator(&old, body));
            json!(rewrite_archived_slice_lengths(&old, text(&row, "canonical_body")?, body)?)
        };
        // V9 linked source identities use a sha256: prefix. Authored identities are bare.
        let new = if old.starts_with("sha256:") {
            native::implementation_identity(&program.name, &combined, &row, &catalogs.interfaces[&old])?
        } else {
            let signature = combined.function_signature(&row).map_err(validation)?;
            changes::function_identity(
                &signature.typed,
                &row["canonical_body"],
                text(&row, "provided_contract_hash")?,
                llmlang_spg::target_scope(&row).map_err(validation)?,
            )?
        };
        row["impl_hash"] = json!(new);
        insert_row(functions, new.clone(), row)?;
        record_mapping(&mut ids.functions, old, new)?;
    }
    for row in program.tables.get_mut("bindings").unwrap().values_mut() {
        mapped(&mut row["impl_hash"], &ids.functions);
    }
    if let Some(entry) = program.selection.entry_point.as_mut() {
        *entry = mapped_id(&ids.functions, entry)?.into();
    }
    let mut package = program.package();
    changes::rebuild_selection(&mut package, &program.selection)?;
    program.tables = package.tables;
    Ok(())
}

fn convert_verification(program: &mut Program, ids: &Identities) -> Result<()> {
    let rows = program.tables.get_mut("verification_obligations").unwrap();
    for (_, mut row) in std::mem::take(rows) {
        // validate_edit derives call obligations from the converted source and bindings.
        if row["kind"] == "call_compatibility" {
            continue;
        }
        mapped(&mut row["caller_impl_hash"], &ids.functions);
        if let Some(contract) = row.get_mut("public_contract_hash") {
            mapped(contract, &ids.contracts);
        }
        let material = row
            .as_object_mut()
            .ok_or_else(|| validation("invalid v9 obligation"))?;
        material.remove("obligation_hash");
        row["verification_context_hash"] = json!(hash(&(
            "llmlang-upgrade-v9-verification-context/v1",
            &program.manifest,
            &row,
        ))?);
        let id = hash(&("llmlang-verification-obligation/v1", &row))?;
        row["obligation_hash"] = json!(id);
        insert_row(rows, id, row)?;
    }
    // The backup retains runs for the original, pre-migration identities.
    program.tables.get_mut("verification_runs").unwrap().clear();
    Ok(())
}
