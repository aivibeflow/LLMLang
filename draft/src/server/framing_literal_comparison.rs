//! U018 comparison for the archived signed and unsigned literal renderer.
use super::{
    bootstrap_calls,
    bootstrap_path::{check_private, requirement, EXTEND, PUSH, TO_VEC},
    callable_source,
    framing_projection::{self, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use quote::{quote, ToTokens};
use syn::{Expr, Stmt};

pub(super) const LITERAL: &str = "af528ad2a9d1134944965f1a5040bfc6db6fd4438b9e45e8567ccc2b98d6d2fb";
// Reproduce with tests/framing_literal_reference.py.
const REFERENCE_HASH: &str = "eb1651b65b90820d5c6c2390b5322135efb685124430efa0f53883a13ceb0147";

/// Check every emitted guard, payload shift, sign and decimal output site.
fn historical(item: &syn::ItemFn) -> Result<()> {
    let [name, clone, append, push] = [LITERAL, TO_VEC, EXTEND, PUSH].map(native::source_symbol);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(payload: &[u8]) -> Vec<u8> {
            let length = <[_]>::len(&(payload)[..]);
            if length < 6 || length > 10 || payload[0] != 10 || (payload[1] as Usize) != length - 2
                || payload[2] != 8 {
                return #clone(&(&b""[..])[..]);
            }
            let signed = payload[3] == 4 && payload[4] == 24;
            if !signed && (payload[3] != 7 || payload[4] != 32) {
                return #clone(&(&b""[..])[..]);
            }
            let mut scalar: u64 = 0;
            let mut i: Usize = 5;
            while i < length {
                let byte = payload[i];
                if (i + 1 == length) == (byte >= 128) || (i > 5 && i + 1 == length && byte == 0) {
                    return #clone(&(&b""[..])[..]);
                }
                scalar |= ((byte & 127) as u64) << ((i - 5) * 7);
                i += 1;
            }
            if (signed && scalar > 4294967295) || (!signed && scalar > 65535) {
                return #clone(&(&b""[..])[..]);
            }
            let mut declaration = #clone(&(&b"{\"kind\":\"literal\",\"type\":\""[..])[..]);
            if signed { #append(&mut (declaration), &(b"I32")[..]); }
            else { #append(&mut (declaration), &(b"U16")[..]); }
            #append(&mut (declaration), &(b"\",\"value\":\"")[..]);
            let mut magnitude = if signed { scalar >> 1 } else { scalar };
            if signed && scalar & 1 != 0 {
                #push(&mut (declaration), b'-');
                magnitude += 1;
            }
            let mut digits = [0_u8; 20];
            let mut used: Usize = 0;
            loop {
                digits[used] = b'0' + ((magnitude % 10) as u8);
                used += 1;
                magnitude /= 10;
                if magnitude == 0 { break; }
            }
            while used != 0 {
                used -= 1;
                #push(&mut (declaration), digits[used]);
            }
            #append(&mut (declaration), &(b"\"}")[..]);
            declaration
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived literal renderer: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Expose the fixed OR update and the pure unsigned initial magnitude to the projector.
fn candidate(package: &Package, source: &str) -> Result<llmlang_spg::canonical_ast::ScalarBody> {
    let row = &package.tables["functions"][LITERAL];
    let signature = package.function_signature(row).map_err(validation)?;
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let Some(Stmt::Expr(Expr::While(decode), None)) = block.stmts.get_mut(6) else {
        return Err(validation("changed literal decode loop"));
    };
    let [_, _, Stmt::Expr(update, Some(_)), _] = decode.body.stmts.as_mut_slice() else {
        return Err(validation("changed literal decode updates"));
    };
    let Expr::Binary(or_assign) = update else {
        return Err(validation("missing literal accumulator"));
    };
    let Expr::Binary(shift) = or_assign.right.as_ref() else {
        return Err(validation("missing literal accumulator shift"));
    };
    if !or_assign.attrs.is_empty() || !shift.attrs.is_empty()
        || !matches!(or_assign.op, syn::BinOp::BitOrAssign(_))
        || !matches!(shift.op, syn::BinOp::Shl(_))
        || or_assign.left.to_token_stream().to_string() != "scalar"
        || shift.left.to_token_stream().to_string() != quote!(((byte & 127) as U64)).to_string()
    {
        return Err(validation("changed literal accumulator operation"));
    }
    let count = &shift.right;
    *update = syn::parse_quote!(scalar = scalar | (((byte & 127u8) as U64) << (#count as U64)));
    let Some(magnitude) = block.stmts.get_mut(11) else {
        return Err(validation("missing initial decimal magnitude"));
    };
    if magnitude.to_token_stream().to_string() != quote!(let mut magnitude = if signed { scalar >> 1 } else { scalar };).to_string() {
        return Err(validation("changed initial decimal magnitude"));
    }
    *magnitude = syn::parse_quote!(let mut magnitude = scalar;);
    block.stmts.insert(12, syn::parse_quote!(if signed { magnitude = scalar >> 1; }));
    let Some(Stmt::Expr(Expr::While(output), None)) = block.stmts.get_mut(17) else {
        return Err(validation("changed literal digit output loop"));
    };
    if !output.attrs.is_empty() || output.label.is_some()
        || output.cond.to_token_stream().to_string() != quote!(used != 0).to_string()
    {
        return Err(validation("changed literal digit output guard"));
    }
    let [decrement, push] = output.body.stmts.as_slice() else {
        return Err(validation("changed literal digit output statements"));
    };
    if push.to_token_stream().to_string() != quote!(stdlib::push_value(declaration, digits[used]);).to_string() {
        return Err(validation("changed literal digit output operand"));
    }
    block.stmts[17] = syn::parse_quote! {
        loop {
            if used == 0 { break; }
            #decrement
            let next_digit = digits[used];
            stdlib::push_value(declaration, next_digit);
        }
    };
    callable_source::project_with_imports(package, signature, &block.to_token_stream().to_string(),
        &bootstrap_calls::verification_vectors(package)?)
}

/// Verify the archived helper scope, vector requirements and complete lowering.
fn check_archive(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<()> {
    check_private(package, bootstrap, OWNER, LITERAL, "(payload: ByteSlice) -> ByteVec", 1, 3)?;
    if !native::slice_len_is_intrinsic(&package.manifest.language_version, &bootstrap.bindings.interfaces[LITERAL]) {
        return Err(validation("changed literal renderer length intrinsic"));
    }
    let imports = bootstrap_calls::verification_vectors(package)?;
    for (id, name, prototype) in [
        (TO_VEC, "stdlib.to_vec", "<T>(value: CloneSequence<T>) -> Vector<T>"),
        (PUSH, "stdlib.push_value", "<T>(output: MutVector<T>, value: T) -> Unit"),
        (EXTEND, "stdlib.extend_from_slice", "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit"),
    ] {
        if requirement(bootstrap, LITERAL, id, name, prototype)? != imports[name] {
            return Err(validation("changed literal renderer vector requirement"));
        }
    }
    historical(framing_projection::emitted(file, native::source_symbol(LITERAL))?)
}

/// Compare the complete archived renderer and the independently encoded body.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    check_archive(package, bootstrap, file)?;
    let source = package.tables["functions"][LITERAL]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing historical literal renderer source"))?;
    Ok((REFERENCE_HASH.into(), candidate(package, source)?.body_hash().map_err(validation)?))
}

/// Verify that the shifts, bounds, divisor and digit read remain observable.
#[test]
fn archived_literal_renderer_keeps_checked_payload_and_digit_order() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    check_archive(&package, &bootstrap, &file)?;
    let source = package.tables["functions"][LITERAL]["canonical_body"].as_str().unwrap();
    assert_eq!(candidate(&package, source)?.body_hash().map_err(validation)?, REFERENCE_HASH);
    for (before, after) in [("(i - 5) * 7", "(i - 5) * 6"), ("scalar > 65535", "scalar > 65534"), ("magnitude % 10", "magnitude % 9")] {
        let changed = source.replace(before, after);
        assert_ne!(source, changed);
        assert_ne!(candidate(&package, &changed)?.body_hash().map_err(validation)?, REFERENCE_HASH);
    }
    for (before, after) in [("magnitude % 10", "magnitude % 0"), ("digits[used]", "digits[0]")] {
        let changed = source.replace(before, after);
        assert_ne!(source, changed);
        assert!(candidate(&package, &changed).is_err());
    }
    Ok(())
}

/// Run the exact emitted helper against independently encoded wire values and fixed JSON output.
#[test]
fn archived_literal_renderer_matches_wire_and_decimal_examples() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use std::{path::Path, process::Command};
    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let renderer = native::source_symbol(LITERAL);
    let driver = quote! {
        fn literal_wire(signed: bool, mut wire: u64) -> Vec<u8> {
            let mut payload = if signed { vec![10, 0, 8, 4, 24] } else { vec![10, 0, 8, 7, 32] };
            while wire >= 128 {
                payload.push((wire as u8 & 127) | 128);
                wire >>= 7;
            }
            payload.push(wire as u8);
            payload[1] = (payload.len() - 2) as u8;
            payload
        }

        #[test]
        fn literal_renderer_vectors() {
            for value in [i32::MIN, -100, -1, 0, 1, 127, 128, 10000, i32::MAX] {
                let zigzag = u64::from(((value << 1) ^ (value >> 31)) as u32);
                let payload = literal_wire(true, zigzag);
                let expected = format!("{{\"kind\":\"literal\",\"type\":\"I32\",\"value\":\"{value}\"}}");
                assert_eq!(#renderer(&payload), expected.as_bytes());
                for boundary in 0..payload.len() {
                    assert!(#renderer(&payload[..boundary]).is_empty());
                }
            }
            for value in [0, 1, 127, 128, 16383, 16384, 65535] {
                let expected = format!("{{\"kind\":\"literal\",\"type\":\"U16\",\"value\":\"{value}\"}}");
                assert_eq!(#renderer(&literal_wire(false, value)), expected.as_bytes());
            }
            for payload in [
                literal_wire(true, 1u64 << 32), literal_wire(false, 65536),
                vec![10, 5, 8, 7, 32, 128, 0], vec![10, 4, 8, 7, 32, 128],
                vec![10, 4, 8, 7, 24, 0], vec![10, 5, 8, 7, 32, 0],
            ] {
                assert!(#renderer(&payload).is_empty(), "{payload:?}");
            }
        }
    };
    let dir = super::tests::private_state_directory();
    let source = dir.path().join("framing-literal.rs");
    let executable = dir.path().join("framing-literal");
    std::fs::write(&source, format!("{}\n{driver}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&executable).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&executable).arg("literal_renderer_vectors").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
