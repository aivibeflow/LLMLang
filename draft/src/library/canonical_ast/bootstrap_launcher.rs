//! Closed comparison of the shipped Linux bootstrap launcher's complete command path.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "bootstrap_launcher_comparison";
const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const READ_CONTRACT: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";
const CLONE_CONTRACT: &str = "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f";
const APPEND_CONTRACT: &str = "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c";
const ROW_PROJECTOR: &str = "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5";
const STDOUT: &str = "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb";
const GUARD_DISPATCH: &str = "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0";
const FRAME: &str = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45";
const CLONE: &str = "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832";
const CALL_PROJECTOR: &str = "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0";
const COMBINED: &str = "6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3";
const HELPER: &str = "71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0";
const APPEND: &str = "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1";
const SPAN_HELPER: &str = "747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868";
const READ: &str = "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc";
const WRITE_ALL: &str = "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504";
const STDIN: &str = "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1";
const READ_OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const IO_ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const PORTABLE_FIELD: &str = "d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc";
const PORTABLE_JOIN: &str = "abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338";

const CALLS: [(&str, &str); 13] = [
    (ROW_PROJECTOR, EMPTY),
    (STDOUT, EMPTY),
    (GUARD_DISPATCH, EMPTY),
    (FRAME, EMPTY),
    (CLONE, CLONE_CONTRACT),
    (CALL_PROJECTOR, EMPTY),
    (COMBINED, EMPTY),
    (HELPER, EMPTY),
    (APPEND, APPEND_CONTRACT),
    (SPAN_HELPER, EMPTY),
    (READ, READ_CONTRACT),
    (WRITE_ALL, EMPTY),
    (STDIN, EMPTY),
];

/// Encode the checked launcher operations in their source order and bind the exact call closure.
pub fn comparison_body(calls: &[DirectCall]) -> Result<Value> {
    if calls.len() != CALLS.len()
        || calls
            .iter()
            .zip(CALLS)
            .any(|(call, (implementation, contract))| {
                call.impl_hash != implementation || call.required_contract_hash != contract
            })
    {
        return Err(invalid(
            "archived bootstrap launcher requires its exact call closure",
        ));
    }
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "target": {"arch": "x86_64", "os": "linux"},
            "parameters": ["LaunchArgs"],
            "result": "ExitStatus",
            "calls": calls,
            "dispatch": {
                "arms": [
                    {"argc": 0, "mode": 0},
                    {"argc": 1, "argument_0": "project-call", "mode": 1},
                    {"argc": 4, "argument_0": "project-guard", "mode": 2},
                    {"argc": 4, "argument_0": "project-helper", "mode": 3},
                    {"argc": 8, "argument_0": "project-frame", "mode": 4},
                    {"argc": 8, "argument_0": "project-span-helper", "mode": 5},
                    {"argc": 12, "argument_0": "project-validator", "mode": 6},
                    {"argc": 6, "argument_0": "project-emitter", "mode": 7},
                    {"argc": 5, "argument_0": "project-launch", "mode": 8},
                    {"argc": 6, "argument_0": "project-projector", "mode": 9},
                    {"argc": 6, "argument_0": "project-validator-projector", "mode": 10},
                    {"argc": 6, "argument_0": "project-launcher-projector", "mode": 11}
                ],
                "otherwise": {"return": 1}
            },
            "mode_zero": {"call": FRAME, "return": "u8_to_i32"},
            "input": {
                "acquire": {"call": STDIN, "error": {"return": 2}},
                "allocation": {"type": "u8", "count": 98305, "initial": 0},
                "limit": {"cases": [[[11], 98305], [[9, 10], 16385], [[7], 12289], [[6, 8], 8193]], "otherwise": 1285},
                "read": {
                    "call": READ,
                    "borrow": "exclusive_input_and_buffer_used_to_limit",
                    "initial_used": 0,
                    "outcome": READ_OUTCOME,
                    "bytes": "add_count_as_usize_then_return_1_at_limit",
                    "eof": "break",
                    "error": IO_ERROR,
                    "Interrupted": "retry",
                    "otherwise": {"return": 2}
                },
                "projected_bytes": "shared_buffer_prefix_used",
                "legacy_no_callee": {"type": "u8", "value": 255}
            },
            "projection": {
                "extended": {
                    "minimum_mode": 4,
                    "links": {"clone": CLONE, "initial": [], "index": 4, "argument_size": 64, "error": {"return": 1}, "append": APPEND},
                    "source_mode": {"cases": [[8, 4], [7, 3], [6, 2]], "otherwise": 1},
                    "portable": {"mode": 9, "argument": 1, "pins": [PORTABLE_FIELD, PORTABLE_JOIN]},
                    "selector": [
                        {"when": "mode_10_11_or_portable", "call": COMBINED, "args": ["bytes", 1, 2, 3, "links", "mode_11_or_portable"]},
                        {"when": "mode_9", "call": GUARD_DISPATCH, "args": ["bytes", 1, 2, 3, "links"]},
                        {"otherwise": ROW_PROJECTOR, "args": ["bytes", 1, 2, 3, "source_mode", "links"]}
                    ],
                    "postprocess": {"mode": 5, "call": SPAN_HELPER, "args": ["projected", 1, 2]}
                },
                "guard_or_helper": {
                    "modes": [2, 3], "call": ROW_PROJECTOR, "args": ["bytes", 1, 2, 3, "zero_u8", "empty_bytes"],
                    "postprocess": {"mode": 3, "call": HELPER, "args": ["projected", 1, 2]}
                },
                "otherwise": {"call": CALL_PROJECTOR, "args": ["bytes"]}
            },
            "output": {
                "reject_empty": {"return": 1},
                "acquire": {"call": STDOUT, "error": {"return": 2}},
                "write": {"call": WRITE_ALL, "args": ["exclusive_stdout", "shared_output"], "ok": 0, "error": 2}
            }
        }
    }))
}

/// Check each archived statement and operand before projecting the launcher operations.
pub fn project(source: &str, calls: &[DirectCall]) -> Result<Value> {
    let parsed = syn::parse_str(source).map_err(|_| invalid("invalid archived bootstrap launcher source"))?;
    check_source(&parsed, &format_ident!("Usize"), LinkForm::Historical, COMMAND_WINDOW)?;
    comparison_body(calls)
}

/// Match the stock source using the ordinary Linux word type spelling.
pub fn check_ordinary_source(parsed: &Block) -> Result<()> {
    check_source(parsed, &format_ident!("USize"), LinkForm::Historical, COMMAND_WINDOW)
}

pub const LINK_BYTES: u64 = 512;
pub const LINK_WIDTH: u64 = 64;
pub const COMMAND_WINDOW: u64 = 98_305;
/// A 128 KiB framed row plus one sentinel byte for the full-buffer exit.
pub const LARGE_COMMAND_WINDOW: u64 = 131_073;
/// A 192 KiB bootstrap source frame plus a full-buffer sentinel.
pub const OWNED_COMMAND_WINDOW: u64 = 196_609;
/// A 256 KiB compiler frame plus a full-buffer sentinel.
pub const FLOW_COMMAND_WINDOW: u64 = 262_145;

pub(super) fn use_flow_command_window(block: &mut Block) -> Result<()> {
    check_ordinary_launch_source(block)?;
    let old = proc_macro2::Literal::u64_unsuffixed(OWNED_COMMAND_WINDOW);
    let new = proc_macro2::Literal::u64_unsuffixed(FLOW_COMMAND_WINDOW);
    let stock_buffer: syn::Stmt = parse_quote!(let mut buffer = [0_u8; #old];);
    let stock_limit: syn::Stmt = parse_quote! {
        let limit: USize = match mode { 11 => #old, 9 | 10 => 16385, 7 => 12289, 6 | 8 => 8193, _ => 1285 };
    };
    let mut buffer = false;
    let mut limit = false;
    for statement in &mut block.stmts {
        if statement.to_token_stream().to_string() == stock_buffer.to_token_stream().to_string() {
            *statement = parse_quote!(let mut buffer = [0_u8; #new];);
            buffer = true;
        } else if statement.to_token_stream().to_string() == stock_limit.to_token_stream().to_string() {
            *statement = parse_quote! {
                let limit: USize = match mode { 11 => #new, 9 | 10 => 16385, 7 => 12289, 6 | 8 => 8193, _ => 1285 };
            };
            limit = true;
        }
    }
    if !buffer || !limit { return Err(invalid("flow launcher requires the checked owned receive prefix")); }
    Ok(())
}

pub(super) fn use_owned_command_window(block: &mut Block) {
    let limit = proc_macro2::Literal::u64_unsuffixed(OWNED_COMMAND_WINDOW);
    block.stmts[3] = parse_quote!(let mut buffer = [0_u8; #limit];);
    block.stmts[4] = parse_quote! {
        let limit: USize = match mode { 11 => #limit, 9 | 10 => 16385, 7 => 12289, 6 | 8 => 8193, _ => 1285 };
    };
}

/// Match the modern command continuation with owned stack storage and named calls.
pub fn check_ordinary_bounded_source(parsed: &Block) -> Result<()> {
    check_source(parsed, &format_ident!("USize"), LinkForm::Bounded, COMMAND_WINDOW)
}

pub fn check_ordinary_launch_source(parsed: &Block) -> Result<()> {
    ordinary_launch_window(parsed).map(|_| ())
}

pub fn ordinary_launch_window(parsed: &Block) -> Result<u64> {
    let mut parsed = parsed.clone();
    let flow = super::bootstrap_callable::take(&mut parsed)?.is_some_and(|branch| branch.flow.is_some() || branch.vector.is_some() || branch.owner.is_some() || branch.hosted.is_some());
    let profile = super::bootstrap_source_tokens::take(&mut parsed)?;
    let owned = super::owned_linux_projection::split(&mut parsed)?;
    let word = format_ident!("USize");
    if flow && profile.is_some() {
        check_source(&parsed, &word, LinkForm::CallerOwned, FLOW_COMMAND_WINDOW)?;
        return Ok(FLOW_COMMAND_WINDOW);
    }
    if check_source(&parsed, &word, LinkForm::CallerOwned, COMMAND_WINDOW).is_ok() {
        return Ok(COMMAND_WINDOW);
    }
    let large = check_source(&parsed, &word, LinkForm::CallerOwned, LARGE_COMMAND_WINDOW);
    if large.is_ok() {
        return Ok(LARGE_COMMAND_WINDOW);
    }
    if owned.is_empty() && profile.is_none() {
        return large.map(|()| LARGE_COMMAND_WINDOW);
    }
    check_source(&parsed, &word, LinkForm::CallerOwned, OWNED_COMMAND_WINDOW)?;
    Ok(OWNED_COMMAND_WINDOW)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LinkForm { Historical, Bounded, CallerOwned }

/// The ordinary interface names in first occurrence order.
pub const COMMAND_INTERFACES: [&str; 6] = [
    "bootstrap_rust_compiller.command_dispatch", "bootstrap_rust_compiller.guard_dispatch",
    "bootstrap_rust_compiller.row_projector", "bootstrap_rust_compiller.rewrite_prefix",
    "bootstrap_rust_compiller.project_helper", "bootstrap_rust_compiller.project_call",
];

fn check_source(parsed: &Block, word: &syn::Ident, form: LinkForm, window: u64) -> Result<()> {
    let bounded = form != LinkForm::Historical;
    let outcome = format_ident!("Constant_{READ_OUTCOME}");
    let error = format_ident!("Constant_{IO_ERROR}");
    let portable_field =
        syn::LitByteStr::new(PORTABLE_FIELD.as_bytes(), proc_macro2::Span::call_site());
    let portable_join =
        syn::LitByteStr::new(PORTABLE_JOIN.as_bytes(), proc_macro2::Span::call_site());
    let width = proc_macro2::Literal::u64_unsuffixed(LINK_WIDTH);
    let capacity = proc_macro2::Literal::u64_unsuffixed(LINK_BYTES);
    let window = proc_macro2::Literal::u64_unsuffixed(window);
    let (storage, append, links) = if bounded {
        (quote::quote! { let mut links = [0_u8; #capacity]; let mut written: #word = 0; },
         quote::quote! {
             let mut offset: #word = 0;
             while offset < #width {
                 links[written + offset] = pin[offset];
                 offset += 1;
             }
             written += #width;
         }, quote::quote! { &links[..written] })
    } else {
        (quote::quote! { let mut links = stdlib::to_vec(b""); },
         quote::quote! { stdlib::extend_from_slice(links, pin); }, quote::quote! { &links[..] })
    };
    let projector_references = command_projectors();
    let [combined, guard, row, span, helper, project_call] = projector_references
        .each_ref().map(|reference| reference.impl_hash.as_str());
    let operands = [
        quote::quote! { bytes, &args[1][..], &args[2][..], &args[3][..], #links, mode == 11 || portable_leaf },
        quote::quote! { bytes, &args[1][..], &args[2][..], &args[3][..], #links },
        quote::quote! { bytes, &args[1][..], &args[2][..], &args[3][..], source_mode, #links },
        quote::quote! { &projected[..], &args[1][..], &args[2][..] },
        if form == LinkForm::CallerOwned {
            quote::quote! { &projected[..], implementation, contract, &mut owner }
        } else { quote::quote! { &projected[..], &args[1][..], &args[2][..] } },
        quote::quote! { bytes },
        quote::quote! { bytes, &args[1][..], &args[2][..], &args[3][..], 0_u8, b"" },
    ];
    let [combined, guard, row, span, helper, project_call, row_short] = [combined, guard, row, span, helper, project_call, row]
        .into_iter().zip(COMMAND_INTERFACES.into_iter().chain([COMMAND_INTERFACES[2]]))
        .zip(operands).map(|((pin, name), args)| -> Result<_> {
            if bounded {
                let path: syn::Path = syn::parse_str(&name.replace('.', "::"))
                    .map_err(|error| invalid(error.to_string()))?;
                Ok(quote::quote!(#path(#args)))
            } else {
                Ok(quote::quote!(call(#pin, #EMPTY, #args)))
            }
        }).collect::<Result<Vec<_>>>()?.try_into()
        .map_err(|_| invalid("wrong number of stock launcher call sites"))?;
    let helper = match form {
        LinkForm::CallerOwned => {
            let minimum = proc_macro2::Literal::u64_unsuffixed(super::byte_renderer_source::reserved::MAX_ADDITIONAL + super::ordinary_project_helper::FIXED_BYTES);
            quote::quote!({
                if !bootstrap_rust_compiller::validator(&projected[..], no_callee) { return 1; }
                let implementation = &args[1][..];
                let contract = &args[2][..];
                let limit: USize = 9223372036854775807;
                let mut needed: USize = #minimum;
                if slice::len(implementation) > limit - needed { return 2; }
                needed += slice::len(implementation);
                if slice::len(contract) > limit - needed { return 2; }
                needed += slice::len(contract);
                let reservation: Option<Allocation<U8>> = allocation::try_values(needed);
                let mut owner = match reservation { Some(owner) => owner, None => return 2 };
                let status = #helper;
                if status != 0 { return status as I32; }
                allocation::into_values(owner)
            })
        }
        LinkForm::Bounded => quote::quote! {
            match #helper { Ok(owner) => allocation::into_values(owner), Err(status) => return status as I32, }
        },
        LinkForm::Historical => helper,
    };
    let expected: Block = parse_quote!({
        let mode: U8 = match slice::len(args) {
            0 => 0,
            1 if &args[0][..] == b"project-call" => 1,
            4 if &args[0][..] == b"project-guard" => 2,
            4 if &args[0][..] == b"project-helper" => 3,
            8 if &args[0][..] == b"project-frame" => 4,
            8 if &args[0][..] == b"project-span-helper" => 5,
            12 if &args[0][..] == b"project-validator" => 6,
            6 if &args[0][..] == b"project-emitter" => 7,
            5 if &args[0][..] == b"project-launch" => 8,
            6 if &args[0][..] == b"project-projector" => 9,
            6 if &args[0][..] == b"project-validator-projector" => 10,
            6 if &args[0][..] == b"project-launcher-projector" => 11,
            _ => return 1,
        };
        if mode == 0 { return bootstrap_rust_compiller::run_frame() as I32; }
        let mut input = match stdlib::io::stdin() { Ok(file) => file, Err(_) => return 2, };
        let mut buffer = [0_u8; #window];
        let limit: #word = match mode { 11 => #window, 9 | 10 => 16385, 7 => 12289, 6 | 8 => 8193, _ => 1285 };
        let mut used: #word = 0;
        loop {
            match stdlib::io::read(&mut input, &mut buffer[used..limit]) {
                Ok(#outcome::Bytes(count)) => {
                    used += count as #word;
                    if used == limit { return 1; }
                }
                Ok(#outcome::Eof) => break,
                Err(#error::Interrupted) => continue,
                _ => return 2,
            }
        }
        let bytes = &buffer[..used];
        let no_callee = 255_u8;
        let output = if mode >= 4 {
            #storage
            let mut argument: #word = 4;
            let argc = slice::len(args);
            while argument < argc {
                let pin = &args[argument][..];
                if slice::len(pin) != #width { return 1; }
                #append
                argument += 1;
            }
            let source_mode = match mode { 8 => 4_u8, 7 => 3_u8, 6 => 2_u8, _ => 1_u8 };
            let portable_leaf = mode == 9 && (&args[1][..] == #portable_field || &args[1][..] == #portable_join);
            let projected = if mode == 10 || mode == 11 || portable_leaf {
                #combined
            } else if mode == 9 {
                #guard
            } else {
                #row
            };
            if mode == 5 {
                #span
            } else {
                projected
            }
        } else if mode == 2 || mode == 3 {
            let projected = #row_short;
            if mode == 3 {
                #helper
            } else {
                projected
            }
        } else {
            #project_call
        };
        if slice::len(&output[..]) == 0 { return 1; }
        let mut stdout = match stdlib::io::stdout() { Ok(file) => file, Err(_) => return 2, };
        match stdlib::io::write_all(&mut stdout, &output[..]) {
            Ok(()) => 0,
            Err(_) => 2,
        }
    });
    if parsed.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived bootstrap launcher source"));
    }
    Ok(())
}

/// First occurrence order of the direct projector references in the source.
pub fn command_projectors() -> [DirectCall; 6] {
    [COMBINED, GUARD_DISPATCH, ROW_PROJECTOR, SPAN_HELPER, HELPER, CALL_PROJECTOR].map(|implementation| DirectCall {
        impl_hash: implementation.into(),
        required_contract_hash: EMPTY.into(),
    })
}

/// Rebuild the comparison encoding and reject changed operations or provider pins.
pub(crate) fn canonical_body(ast: &Value) -> Result<Value> {
    let calls: Vec<DirectCall> = serde_json::from_value(ast["body"]["calls"].clone())?;
    let canonical = comparison_body(&calls)?;
    if canonical != *ast {
        return Err(invalid(
            "noncanonical archived bootstrap launcher comparison",
        ));
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        canonical_ast::{decode_body, encode_body},
        semantic_identity::SemanticFunction,
        Graph, Package,
    };

    /// Compare exact effectful startup without admitting it as a hosted function.
    #[test]
    fn archived_bootstrap_launcher_is_comparison_only() -> Result<()> {
        let calls = CALLS.map(|(implementation, contract)| DirectCall {
            impl_hash: implementation.into(),
            required_contract_hash: contract.into(),
        });
        let body = comparison_body(&calls)?;
        assert_eq!(decode_body(&encode_body(&body)?)?, body);
        let mut swapped = calls.clone();
        swapped.swap(0, 1);
        assert!(comparison_body(&swapped).is_err());

        let mut changed = body.clone();
        changed["body"]["input"]["read"]["Interrupted"] = json!("break");
        assert!(encode_body(&changed).is_err());
        let mut changed = body.clone();
        changed["body"]["dispatch"]["arms"][11]["argc"] = json!(5);
        assert!(encode_body(&changed).is_err());

        let manifest = super::super::file_acquisition::manifest();
        let mut package = Package::empty(manifest.clone()).as_unified_profile()?;
        let signature =
            crate::parse_function_signature(&manifest, "(args: LaunchArgs) -> ExitStatus")?;
        let pin = package.stage_function_signature(&signature.typed)?;
        let function = SemanticFunction::new(&pin, body, EMPTY, "x86_64", "linux")?;
        let row = function.to_row()?;
        let storage =
            crate::unified_record_proto_json(&manifest, "functions", &function.impl_hash, &row);
        package
            .tables
            .get_mut("functions")
            .expect("unified function table")
            .insert(function.impl_hash, row);
        for result in [
            storage.map(|_| ()),
            Graph::from_named_package(&package, Some("bootstrap_rust_compiller")).map(|_| ()),
            Graph::from_linked_package(&package, Some("bootstrap_rust_compiller")).map(|_| ()),
        ] {
            assert!(result.is_err_and(|error| error.to_string().contains("only for comparison")));
        }
        Ok(())
    }
}
