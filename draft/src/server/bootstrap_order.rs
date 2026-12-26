//! U018 evidence for the framing byte comparator, signature search and bootstrap byte matches.
use super::{
    bootstrap_path::{check_private, direct, CONTENT_CALLER, CONTRACT},
    callable_source,
    framing_projection::{self, Bootstrap},
    native, validation, Package, Result,
};
use quote::ToTokens;

pub(super) const ORDER: &str = "9923e5d411d550274da51ad6103e2cfb84d7798761e446739cbd85813401cdda";
const ORDER_HASH: &str = "0fcb7145e36fcb8dd23b7522fc7da7e2899e579c788e01d196c679e649c3d4ed";

fn check_order_emission(item: &syn::ItemFn) -> Result<()> {
    let cmp = native::source_symbol(ORDER);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #cmp(left: &[u8], right: &[u8]) -> I32 {
            let a_length = <[_]>::len(&(left)[..]);
            let b_length = <[_]>::len(&(right)[..]);
            let length = if a_length < b_length { a_length } else { b_length };
            let mut at: Usize = 0;
            while at < length {
                if left[at] < right[at] { return -1; }
                if left[at] > right[at] { return 1; }
                at += 1;
            }
            if a_length < b_length { -1 } else if a_length > b_length { 1 } else { 0 }
        }
    };
    if expected.to_token_stream().to_string() != item.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed byte comparator emission: {}",
            item.to_token_stream()
        )));
    }
    Ok(())
}

pub(super) fn compare_order(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package,
        bootstrap,
        framing_projection::OWNER,
        ORDER,
        "(left: ByteSlice, right: ByteSlice) -> I32",
        4,
        0,
    )?;
    let item = framing_projection::emitted(file, native::source_symbol(ORDER))?;
    check_order_emission(item)?;
    let row = &package.tables["functions"][ORDER];
    let hash = callable_source::project_with_imports(
        package,
        package.function_signature(row).map_err(validation)?,
        row["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("missing byte order source"))?,
        &Default::default(),
    )?
    .body_hash()
    .map_err(validation)?;
    assert_eq!(hash, ORDER_HASH);
    Ok((ORDER_HASH.into(), hash))
}

#[test]
fn byte_order_keeps_signed_results_and_both_length_arms() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(framing_projection::ARCHIVE))?
        .0
        .package();
    let row = &package.tables["functions"][ORDER];
    let source = row["canonical_body"].as_str().unwrap();
    let project = |source: &str| {
        callable_source::project_with_imports(
            &package,
            package.function_signature(row).map_err(validation)?,
            source,
            &Default::default(),
        )?
        .body_hash()
        .map_err(validation)
    };
    assert_eq!(project(source)?, ORDER_HASH);
    for (old, new) in [
        ("left[at] < right[at]", "right[at] < left[at]"),
        ("return -1", "return 1"),
        ("return -1", "return -2147483648"),
        ("b_length { 1 } else { 0 }", "b_length { 1 } else { -1 }"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(source, changed);
        assert_ne!(project(&changed)?, ORDER_HASH);
    }
    assert_eq!(
        ORDER_HASH,
        project(&source.replace("return -1", "return -1_i32"))?
    );
    for (old, new) in [
        ("{ a_length } else { b_length }", "{ b_length } else { a_length }"),
        ("return -1", "return -2147483649"),
        ("return -1", "return -1_u32"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(source, changed);
        assert!(project(&changed).is_err());
    }
    Ok(())
}

#[test]
fn historical_byte_range_match_subtrees_keep_the_index_and_exact_fallback() -> Result<()> {
    use super::{
        bootstrap_calls, bootstrap_path::TO_VEC, bootstrap_tokens::OWNER, native_projection::PACKAGES, Server,
    };
    use quote::quote;
    use syn::visit_mut::{self, VisitMut};

    struct Matches(Vec<syn::ExprMatch>);
    impl VisitMut for Matches {
        fn visit_expr_match_mut(&mut self, branch: &mut syn::ExprMatch) {
            self.0.push(branch.clone());
            visit_mut::visit_expr_match_mut(self, branch);
        }
    }
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?
        .0
        .package();
    let boot = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&boot.output.source).map_err(validation)?;
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let to_vec = native::source_symbol(TO_VEC);
    for (caller, scrutinee) in [
        (
            "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5",
            quote!(input[byte]),
        ),
        (
            "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0",
            quote!(input[byte]),
        ),
        (
            "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0",
            quote!(input[offset + byte]),
        ),
    ] {
        let mut emitted = framing_projection::emitted(&file, native::source_symbol(caller))?.clone();
        let mut observed = Matches(Vec::new());
        observed.visit_item_fn_mut(&mut emitted);
        let mut matching = observed
            .0
            .iter()
            .filter(|branch| branch.expr.to_token_stream().to_string() == scrutinee.to_string());
        let branch = matching
            .next()
            .ok_or_else(|| validation("missing historical byte match"))?;
        assert!(matching.next().is_none());
        let [accept, fallback] = branch.arms.as_slice() else {
            return Err(validation("changed historical byte match arm count"));
        };
        assert!(accept.guard.is_none() && fallback.guard.is_none());
        assert_eq!(
            accept.pat.to_token_stream().to_string(),
            quote!(b'0'..=b'9' | b'a'..=b'f').to_string()
        );
        assert_eq!(accept.body.to_token_stream().to_string(), quote!(()).to_string());
        assert!(matches!(fallback.pat, syn::Pat::Wild(_)));
        assert!(matches!(&*fallback.body, syn::Expr::Return(ret)
            if ret.expr.as_ref().is_some_and(|expr| matches!(&**expr, syn::Expr::Call(call)
                if call.func.to_token_stream().to_string() == to_vec.to_string()
                && call.args.len() == 1 && call.args[0].to_token_stream().to_string().contains("b\"\"")))));

        let accept_pattern = &accept.pat;
        let snippet = quote!({
            match #scrutinee {
                #accept_pattern => (),
                _ => return stdlib::to_vec(b""),
            }
            stdlib::to_vec(b"accepted")
        }).to_string();
        let signature = llmlang_spg::parse_function_signature(&package.manifest,
            "(input: ByteSlice, offset: Usize, byte: Usize) -> ByteVec").map_err(validation)?;
        let project = |source| callable_source::project_with_imports(&package, signature.clone(), source, &imports);
        let checked = serde_json::to_value(project(&snippet)?)?;
        let branch = &checked["statements"][0];
        assert_eq!(branch["scrutinee"]["kind"], "index");
        assert_eq!(branch["arms"][0]["pattern"], serde_json::json!({
            "kind":"byte_ranges", "ranges":[{"start":48,"end":57},{"start":97,"end":102}],
        }));
        assert_eq!(branch["arms"][0]["statements"], serde_json::json!([]));
        let failure = &branch["arms"][1]["statements"][0]["value"];
        assert_eq!(failure["reference"], serde_json::to_value(&imports["stdlib.to_vec"])?);
        assert_eq!(failure["arguments"][0]["bytes"], serde_json::json!([]));
        assert!(project(&snippet.replace("..=", "..")).unwrap_err().message.contains("inclusive byte interval"));
    }

    for byte in 0_u8..=255 {
        let accepted = match byte {
            b'0'..=b'9' | b'a'..=b'f' => true,
            _ => false,
        };
        assert_eq!(accepted, b"0123456789abcdef".contains(&byte));
    }
    let overlapping = |byte| match byte {
        b'0'..=b'9' => 1,
        b'5'..=b'f' => 2,
        _ => 3,
    };
    for (byte, expected) in [
        (b'/', 3),
        (b'0', 1),
        (b'5', 1),
        (b'9', 1),
        (b':', 2),
        (b'f', 2),
        (b'g', 3),
    ] {
        assert_eq!(overlapping(byte), expected);
    }
    Ok(())
}

#[test]
fn proposed_range_if_preserves_single_read_and_fallback_in_the_byte_domain() {
    use std::cell::Cell;

    // The branch experiment uses a separate instrumented read to check
    // the single evaluation and early-fallback behavior.
    fn run(byte: u8, use_if: bool) -> (bool, u8, u8) {
        let reads = Cell::new(0_u8);
        let rejects = Cell::new(0_u8);
        let read = || {
            reads.set(reads.get() + 1);
            byte
        };
        let fallback = || {
            rejects.set(rejects.get() + 1);
            false
        };
        let result = if use_if {
            let value: u8 = read();
            if (value >= b'0' && value <= b'9') || (value >= b'a' && value <= b'f') {
                true
            } else {
                fallback()
            }
        } else {
            match read() {
                b'0'..=b'9' | b'a'..=b'f' => true,
                _ => fallback(),
            }
        };
        (result, reads.get(), rejects.get())
    }

    for byte in 0..=u8::MAX {
        let allowed = b"0123456789abcdef".contains(&byte);
        let expected = (allowed, 1, u8::from(!allowed));
        assert_eq!(run(byte, false), expected, "historical byte {byte}");
        assert_eq!(run(byte, true), expected, "proposed byte {byte}");
    }
}

#[test]
fn projector_platform_choice_preserves_bounded_views_and_short_circuit_order() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use serde_json::json;

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let row = &package.tables["functions"]["3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5"];
    let raw: syn::Block = syn::parse_str(row["canonical_body"].as_str().unwrap()).map_err(validation)?;
    let platform = raw.stmts.iter().find_map(|statement| match statement {
        syn::Stmt::Local(local) if matches!(&local.pat, syn::Pat::Ident(name) if name.ident == "platform_ok") =>
            Some(local),
        _ => None,
    }).expect("the shipped row has a platform check");
    let signature = llmlang_spg::parse_function_signature(&package.manifest,
        "(input: ByteSlice, source_mode: U8) -> Bool").map_err(validation)?;
    let source = quote::quote!({
        let starts = [0 as Usize; 8];
        let ends = [0 as Usize; 8];
        #platform
        platform_ok
    }).to_string();
    let project = |source| callable_source::project_with_imports(&package, signature.clone(), source, &Default::default());
    let body = project(&source)?;
    let canonical = serde_json::to_value(&body)?;
    let branch = &canonical["statements"][2];
    let condition = &branch["condition"];
    assert_eq!(condition["operator"], "equal");
    assert_eq!(condition["left"], json!({"kind":"binding","id":1}));
    assert_eq!(condition["right"], json!({"kind":"integer","ty":"u8","value":"4"}));
    let success = &branch["then_branch"][0]["initializer"];
    assert_eq!(success["kind"], "logical_and");
    for (side, index, bytes) in [("left", "4", b"x86_64".as_slice()), ("right", "5", b"linux".as_slice())] {
        assert_eq!(success[side]["operator"], "equal");
        let window = &success[side]["left"];
        assert_eq!(window["kind"], "range_slice");
        assert_eq!(window["base"]["id"], 0);
        assert_eq!(window["start"]["base"]["id"], 2);
        assert_eq!(window["end"]["base"]["id"], 3);
        assert_eq!(window["start"]["index"]["value"], index);
        assert_eq!(window["end"]["index"]["value"], index);
        assert_eq!(success[side]["right"]["bytes"], json!(bytes));
    }
    assert_eq!(branch["else_branch"][0]["initializer"]["kind"], "logical_and");
    let changed = source.replace("&&", "||");
    assert_ne!(project(&changed)?.body_hash().map_err(validation)?, body.body_hash().map_err(validation)?);
    let unsupported = source.replace("..", "..=");
    assert!(project(&unsupported).is_err());
    Ok(())
}

#[test]
fn projector_compares_the_borrowed_source_signature_as_exact_bytes() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use syn::visit_mut::{self, VisitMut};

    #[derive(Default)]
    struct SignatureGuard(Option<syn::ExprBinary>);
    impl VisitMut for SignatureGuard {
        fn visit_expr_binary_mut(&mut self, expression: &mut syn::ExprBinary) {
            if matches!(&*expression.left, syn::Expr::Path(path) if path.path.is_ident("source_signature"))
                && matches!(expression.op, syn::BinOp::Ne(_))
                && matches!(&*expression.right, syn::Expr::Lit(lit)
                    if matches!(&lit.lit, syn::Lit::ByteStr(bytes) if bytes.value() == b"() -> U8"))
            {
                assert!(self.0.replace(expression.clone()).is_none());
            }
            visit_mut::visit_expr_binary_mut(self, expression);
        }
    }

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let row = &package.tables["functions"]["3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5"];
    let mut raw: syn::Block = syn::parse_str(row["canonical_body"].as_str().unwrap()).map_err(validation)?;
    let mut guard = SignatureGuard::default();
    guard.visit_block_mut(&mut raw);
    let guard = guard.0.expect("the shipped row checks the exact source signature");
    let source = quote::quote!({ #guard }).to_string();
    let project = |parameter, body: &str| {
        let signature = llmlang_spg::parse_function_signature(
            &package.manifest, &format!("(source_signature: {parameter}) -> Bool"),
        ).map_err(validation)?;
        callable_source::project_with_imports(&package, signature, body, &Default::default())?
            .body_hash().map_err(validation)
    };
    let hash = project("ByteSlice", &source)?;
    assert_eq!(hash, "cdcc9072d908ce490927d3719ca2343188e531cea5ebea6563a6290adfa0b967");
    assert_ne!(hash, project("ByteSlice", &source.replace("U8", "I8"))?);
    assert_ne!(hash, project("ByteSlice", &source.replace("!=", "=="))?);
    assert!(project("U8", &source).is_err());
    assert!(project("ByteSlice", &source.replace("!=", "<")).is_err());
    Ok(())
}

#[test]
fn projector_leaf_call_retains_the_exact_provider_and_shared_body() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use llmlang_spg::canonical_ast::BOOTSTRAP_LENGTH_CONTRACT;

    const LEAF: &str = "d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26";
    const OTHER: &str = "085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6";
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let row = &package.tables["functions"]["3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5"];
    let source = row["canonical_body"].as_str().expect("historical projector source");
    let call = format!(r#"return call("{LEAF}", "{BOOTSTRAP_LENGTH_CONTRACT}", body);"#);
    assert_eq!(source.matches(&call).count(), 1);
    let project = |parameter, call: &str| {
        let signature = llmlang_spg::parse_function_signature(
            &package.manifest, &format!("(body: {parameter}) -> ByteVec"),
        ).map_err(validation)?;
        callable_source::project_with_imports(&package, signature, &format!("{{ {call} }}"), &Default::default())?
            .body_hash().map_err(validation)
    };
    let hash = project("ByteSlice", &call)?;
    assert_eq!(hash, "3db2e0bd18f5d8b2c4d2e0edc09b37e270865dd3d3c0e3b3167878930fafd523");
    assert_ne!(hash, project("ByteSlice", &call.replace(LEAF, OTHER))?);
    assert!(project("ByteSlice", &call.replace(LEAF, &"0".repeat(64))).is_err());
    assert!(project("ByteSlice", &call.replace(BOOTSTRAP_LENGTH_CONTRACT, &"0".repeat(64))).is_err());
    assert!(project("U8", &call).is_err());
    Ok(())
}

#[test]
fn projector_borrows_its_four_byte_guard_array_exclusively() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use llmlang_spg::canonical_ast::{BOOTSTRAP_GUARD_OPERANDS, BOOTSTRAP_LENGTH_CONTRACT};

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let row = &package.tables["functions"]["3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5"];
    let source = row["canonical_body"].as_str().expect("historical projector source");
    let call = format!(r#"call("{BOOTSTRAP_GUARD_OPERANDS}", "{BOOTSTRAP_LENGTH_CONTRACT}", body, &mut operands[..])"#);
    assert_eq!(source.matches(&call).count(), 1);
    let signature = llmlang_spg::parse_function_signature(&package.manifest, "(body: ByteSlice) -> Bool")
        .map_err(validation)?;
    let project = |source: &str| {
        callable_source::project_with_imports(&package, signature.clone(), source, &Default::default())?
            .body_hash().map_err(validation)
    };
    let probe = format!("{{ let mut operands = [0_u8; 4]; {call} }}");
    assert_eq!(project(&probe)?, "5cc189dd4b97ac0fe1ab1c6743638d256f9e7013ce49c9961a4d05389f520a52");
    for (before, after) in [
        ("0_u8; 4", "0_u8; 3"),
        ("mut operands = ", "operands = "),
        ("&mut operands[..]", "&mut operands[1..]"),
        ("&mut operands[..]", "&mut operands[..3]"),
        ("&mut operands[..]", "&operands[..]"),
    ] {
        assert!(project(&probe.replace(before, after)).is_err(), "{after}");
    }
    let aliased = format!("{{ let mut operands = [0_u8; 4]; let body = &operands[0..4]; {call} }}");
    assert!(project(&aliased).is_err());
    Ok(())
}

#[test]
fn full_projector_keeps_every_frame_byte_after_the_guard() -> Result<()> {
    use super::{bootstrap_calls, native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let row = &package.tables["functions"]["3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5"];
    let source = row["canonical_body"].as_str().expect("historical projector source");
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let project = |source: &str| {
        callable_source::project_with_imports(&package, signature.clone(), source, &imports)?
            .body_hash().map_err(validation)
    };
    let full = callable_source::project_with_imports(&package, signature.clone(), source, &imports)?;
    let hash = full.body_hash().map_err(validation)?;
    assert_eq!(hash, "ff5fa6cedba43252e8e9256ded1e040798970635391f6559eb2026ef3920a63a",
               "{}", serde_json::to_string(&full)?);
    assert_ne!(hash, project(&source.replace("operands[0], operands[1]", "operands[1], operands[0]"))?);
    for (before, after) in [
        ("operands[3]", "operands[4]"),
        ("&[b'c', 0, 0, 0, operands[2]]", "&[b'c', 0, 0, operands[2]]"),
        ("&mut operands[..]", "&mut operands[1..]"),
    ] {
        assert!(project(&source.replace(before, after)).is_err(), "{after}");
    }
    Ok(())
}

#[test]
fn projector_keeps_the_link_window_as_the_right_operand() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let row = &package.tables["functions"]["3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5"];
    let source = row["canonical_body"].as_str().expect("historical projector source");
    let comparison = "implementation == &links[..64]";
    assert_eq!(source.matches(comparison).count(), 1);
    let signature = llmlang_spg::parse_function_signature(
        &package.manifest, "(implementation: ByteSlice, links: ByteSlice) -> Bool",
    ).map_err(validation)?;
    let project = |comparison: &str| {
        callable_source::project_with_imports(
            &package, signature.clone(), &format!("{{ {comparison} }}"), &Default::default(),
        )?.body_hash().map_err(validation)
    };
    let hash = project(comparison)?;
    assert_eq!(hash, "2c5457ed95a2afce1c93d082de39c2ca8903dedb6ddbe14cf93beefcbb5f49af");
    assert_eq!(project("&links[..64] == implementation")?,
               "0db3821591a629215b3f063add8dd2fe58236bd42053fd7358b8da8175e689a6");
    assert_ne!(hash, project("implementation == &links[..63]")?);
    assert!(project("implementation < &links[..64]").is_err());
    assert!(project("implementation == &links[..=63]").is_err());
    Ok(())
}

pub(super) const SEARCH: &str = "39f16c96899a3bc4e62b6244e69dcf4cc3a2b264e86d516ed3d883c6cb0c23fa";

/// Match the full historically emitted search before hashing its typed reference.
fn check_search_emission(item: &syn::ItemFn) -> Result<()> {
    let [search, cmp] = [SEARCH, ORDER].map(native::source_symbol);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #search(signatures: &[u8], key: &[u8]) -> bool {
            let mut low: Usize = 0;
            let mut high = <[_]>::len(&(signatures)[..]) / 64;
            while low < high {
                let middle = low + (high - low) / 2;
                let start = middle * 64;
                let order = #cmp(&signatures[start..start + 64], key);
                if order < 0 {
                    low = middle + 1;
                } else if order > 0 {
                    high = middle;
                } else {
                    return true;
                }
            }
            false
        }
    };
    if expected.to_token_stream().to_string() != item.to_token_stream().to_string() {
        return Err(validation(format!("changed signature search emission: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Encode the search from the checked emission, including the shared loan and interval measure.
fn search_reference() -> serde_json::Value {
    use serde_json::{json, Value};

    let binding = |id| json!({"kind":"binding","id":id});
    let word = |n: &str| json!({"kind":"integer","ty":"usize","value":n});
    let arithmetic = |op: &str, left: Value, right: Value| {
        json!({"kind":"checked_arithmetic","operator":op,"left":left,"right":right})
    };
    let compare = |op: &str, left: Value, right: Value| {
        json!({"kind":"compare","operator":op,"left":left,"right":right})
    };
    let variable = |id, ty: &str, initializer: Value| {
        json!({"kind":"let","id":id,"ty":ty,"initializer":initializer})
    };
    let assign = |id, value: Value| json!({"kind":"assign","place":{"kind":"local","id":id},"value":value});
    let returning = |value| json!({"kind":"return","value":{"kind":"bool","value":value}});
    let zero = json!({"kind":"integer","ty":"i32","value":"0"});
    json!({"encoding_version":1,"body":{
        "parameters":["Sequence<U8>","Sequence<U8>"], "result":"bool",
        "statements":[
            variable(2, "usize", word("0")),
            variable(3, "usize", arithmetic("divide", json!({"kind":"slice_len","operand":binding(0)}), word("64"))),
            {"kind":"while","condition":compare("less", binding(2), binding(3)),
             "measure":{"counter":2,"bound":binding(3),"direction":"shrink_midpoint_interval"},
             "body":[
                variable(4, "usize", arithmetic("add", binding(2),
                    arithmetic("divide", arithmetic("subtract", binding(3), binding(2)), word("2")))),
                variable(5, "usize", arithmetic("multiply", binding(4), word("64"))),
                variable(6, "i32", json!({"kind":"direct_call",
                    "reference":{"impl_hash":ORDER,"required_contract_hash":CONTRACT},
                    "signature":{"parameters":["Sequence<U8>","Sequence<U8>"],"argument_roles":["shared","shared"],"result":"i32"},
                    "arguments":[{"kind":"range_slice","base":binding(0),"start":binding(5),
                        "end":arithmetic("add", binding(5), word("64"))},binding(1)]
                })),
                {"kind":"if","condition":compare("less", binding(6), zero.clone()),
                 "then_branch":[assign(2, arithmetic("add", binding(4), word("1")))],
                 "else_branch":[{"kind":"if","condition":compare("greater", binding(6), zero),
                    "then_branch":[assign(3, binding(4))],"else_branch":[returning(true)]}]}
             ]},
            returning(false)
        ]
    }})
}

/// Compare the shipped search through its published entry and original call edges.
pub(super) fn compare_search(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package,
        bootstrap,
        framing_projection::OWNER,
        SEARCH,
        "(signatures: ByteSlice, key: ByteSlice) -> Bool",
        1,
        1,
    )?;
    if !direct(bootstrap, &bootstrap.root, CONTENT_CALLER)
        || !direct(bootstrap, CONTENT_CALLER, SEARCH)
        || !direct(bootstrap, SEARCH, ORDER)
    {
        return Err(validation("changed entry path or comparator pin for signature search"));
    }
    let item = framing_projection::emitted(file, native::source_symbol(SEARCH))?;
    check_search_emission(item)?;
    let historical = llmlang_spg::semantic_identity::body_hash(&search_reference()).map_err(validation)?;
    let row = &package.tables["functions"][SEARCH];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing signature search source"))?;
    let candidate = callable_source::project_with_imports(package, signature, source, &Default::default())?
        .body_hash().map_err(validation)?;
    Ok((historical, candidate))
}

#[test]
fn exact_framing_binary_search_projects_the_shared_window_and_loop_measure() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(
        &std::path::Path::new(PACKAGES).join(framing_projection::ARCHIVE),
    )?.0.package();
    let row = &package.tables["functions"][SEARCH];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"].as_str().expect("historical search source");
    let project = |source: &str| callable_source::project_with_imports(
        &package, signature.clone(), source, &Default::default(),
    );
    let projected = project(source)?;
    let actual = serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
        encoding_version: 1, body: projected.clone(),
    })?;
    assert_eq!(actual, search_reference());
    for changed in [
        source.replace(CONTRACT, &"00".repeat(32)),
        source.replace("start + 64", "start + 63"),
        source.replace("low = middle + 1", "low = middle"),
    ] {
        assert!(project(&changed).is_err());
    }
    let changed = project(&source.replace("order < 0", "order <= 0"))?;
    assert_ne!(changed.body_hash().map_err(validation)?, projected.body_hash().map_err(validation)?);

    let bootstrap = framing_projection::lower_entry(framing_projection::OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (historical, candidate) = compare_search(&package, &bootstrap, &file)?;
    assert_eq!(historical, candidate);
    let item = framing_projection::emitted(&file, native::source_symbol(SEARCH))?;
    let emitted = item.to_token_stream().to_string();
    for (old, new) in [
        ("start + 64", "start + 63"),
        ("order < 0", "order <= 0"),
        ("low = middle + 1", "low = middle"),
    ] {
        let changed = emitted.replace(old, new);
        assert_ne!(emitted, changed);
        let changed = syn::parse_str(&changed).map_err(validation)?;
        assert!(check_search_emission(&changed).is_err(), "{new}");
    }
    Ok(())
}
