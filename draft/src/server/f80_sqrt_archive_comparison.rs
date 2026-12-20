//! Compare the exact normalized archived F80 restoring square-root helpers.

use super::{
    changes, framing_projection::emitted, native, native_projection, obligations,
    stdlib_projection::require_item, validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::f80_sqrt_archive::{Band, EVEN, EVEN_CONTRACT, ODD, ODD_CONTRACT},
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};
use syn::{parse_quote, Block, ItemFn};

const OWNER: &str = "libm";
const SNAPSHOT: &str = "0f114326d0c4d601298b6083612279e7232c2c0b34e98f2e974a88cb1daef253";
const BUILTIN: &str = "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f";
const CALLER: &str = "fa63d5a6d86aa364261c2cc0c272322ffcb0219d0046211f5d234cde1b401e67";
const SIGNATURE: &str = "b65fd1635dec46f443e384fed5fcbaaa4882fe871392c916b3746eb6d806b984";
const BANDS: [(&str, &str, &str, Band); 2] = [
    ("libm.archive_sqrt_odd", ODD, ODD_CONTRACT, Band::Odd),
    ("libm.archive_sqrt_even", EVEN, EVEN_CONTRACT, Band::Even),
];

fn lower(package: &Package) -> Result<native::Output> {
    let program = native_projection::shipped(OWNER, package)?;
    if super::snapshot_id(&program)? != SNAPSHOT {
        return Err(validation("changed archived libm snapshot"));
    }
    let root = super::tests::private_state_directory();
    let mut server = Server::open(root.path())?;
    let (builtin, id) =
        Server::load_snapshot(&Path::new(native_projection::PACKAGES).join("builtin"))?;
    if id != BUILTIN {
        return Err(validation("changed archived libm builtin dependency"));
    }
    server.state.snapshots.insert(id, builtin);
    let linked = server.validate(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let target = native::LINUX_X86_64;
    let exports = BANDS
        .map(|(name, pin, _, _)| (name.into(), pin.into()))
        .into_iter()
        .collect();
    let output = native::lower(
        OWNER,
        &linked,
        &exports,
        &bindings,
        &server.native_owners(&program, &linked)?,
        target,
        None,
        None,
        None,
    )?;
    if output.executable
        || !output.imports.is_empty()
        || output.calls.len() != BANDS.len()
        || output.exports
            != json!({
                "libm.archive_sqrt_odd":native::source_symbol(ODD).to_string(),
                "libm.archive_sqrt_even":native::source_symbol(EVEN).to_string(),
            })
    {
        return Err(validation(
            "changed isolated archived F80 square-root closure",
        ));
    }

    let caller_edges = native::resolved_calls(
        OWNER,
        &linked,
        &package.tables["functions"][CALLER],
        &bindings,
    )?;
    let archived = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == CALLER)
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if obligations::rows(
        &linked,
        &BTreeMap::from([(CALLER.into(), caller_edges.clone())]),
    )? != archived
    {
        return Err(validation(
            "changed archived public F80 square-root call obligations",
        ));
    }
    for (_, implementation, contract, _) in BANDS {
        let row = &package.tables["functions"][implementation];
        let signature = package.function_signature(row).map_err(validation)?.typed;
        if row["function_signature_hash"] != SIGNATURE
            || row["provided_contract_hash"] != contract
            || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
            || changes::function_identity(&signature, &row["canonical_body"], contract, ("", ""))?
                != implementation
            || package.tables["bindings"]
                .values()
                .any(|binding| binding["impl_hash"] == implementation)
            || !output
                .calls
                .get(implementation)
                .is_some_and(|edges| edges.is_empty())
            || !caller_edges.iter().any(|edge| {
                edge.callee_impl_hash == implementation
                    && edge.required_contract_hash == contract
                    && edge.binding.is_none()
            })
        {
            return Err(validation(
                "changed archived F80 square-root body or direct pin",
            ));
        }
    }
    Ok(output)
}

fn historical(item: &ItemFn, implementation: &str, band: Band) -> Result<Value> {
    let symbol = native::source_symbol(implementation);
    let signature: syn::Signature = parse_quote!(fn #symbol(value: F80) -> F80);
    if !matches!(item.vis, syn::Visibility::Public(_))
        || !item.attrs.is_empty()
        || signature.to_token_stream().to_string() != item.sig.to_token_stream().to_string()
    {
        return Err(validation(format!(
            "changed archived F80 square-root prototype: {}",
            item.sig.to_token_stream()
        )));
    }
    band.project_emitted(&item.block).map_err(validation)
}

fn comparison_only(body: &Value, contract: &str) -> Result<()> {
    let mut changed = body.clone();
    changed["body"]["trials"]["bit_to"] = json!(1);
    if body_hash(&changed).is_ok() {
        return Err(validation(
            "archived F80 square-root accepted an omitted step",
        ));
    }
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .map_err(validation)?;
    let function =
        SemanticFunction::new(SIGNATURE, body.clone(), contract, "", "").map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let storage = llmlang_spg::unified_record_proto_json(
        &package.manifest,
        "functions",
        &function.impl_hash,
        &row,
    );
    package
        .tables
        .get_mut("functions")
        .expect("unified function table")
        .insert(function.impl_hash, row);
    for result in [
        storage.map(|_| ()),
        llmlang_spg::Graph::from_named_package(&package, Some(OWNER)).map(|_| ()),
        llmlang_spg::Graph::from_linked_package(&package, Some(OWNER)).map(|_| ()),
    ] {
        if !result.is_err_and(|error| {
            error
                .to_string()
                .contains("archived F80 square-root helper is available only for comparison")
        }) {
            return Err(validation(
                "archived F80 square-root reached storage or graph admission",
            ));
        }
    }
    Ok(())
}

/// Compare the full named and emitted helpers under the immutable direct caller pins.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let native = lower(package)?;
    let file = syn::parse_file(&native.source).map_err(validation)?;
    require_item(
        &file.items,
        quote!(
            #[repr(transparent)]
            #[derive(Clone, Copy, Debug)]
            pub struct F80([u8; 10]);
        ),
    )?;
    BANDS
        .into_iter()
        .map(|(_, implementation, contract, band)| {
            let source = package.tables["functions"][implementation]["canonical_body"]
                .as_str()
                .expect("pinned F80 source");
            for (original, replacement) in [
                ("rem0 = radix - root0", "rem0 = radix + root0"),
                (
                    "(twice34 | trial_offset) - trial34",
                    "(twice34 | trial_offset) + trial34",
                ),
                ("(root66 << 1u32) + 0x1u128", "(root66 << 1u32) + 0x2u128"),
                ("guard && sticky_or_odd", "guard || sticky_or_odd"),
            ] {
                let changed = source.replace(original, replacement);
                let syntax: Block = syn::parse_str(&changed).map_err(validation)?;
                if changed == source || band.project(&syntax).is_ok() {
                    return Err(validation(format!(
                        "archived F80 square-root accepted a changed operation: {original}"
                    )));
                }
            }
            let named = band
                .project(&syn::parse_str(source).map_err(validation)?)
                .map_err(validation)?;
            let previous = historical(
                emitted(&file, native::source_symbol(implementation))?,
                implementation,
                band,
            )?;
            comparison_only(&named, contract)?;
            if named != previous {
                return Err(validation(
                    "changed archived F80 square-root comparison identity",
                ));
            }
            Ok((
                implementation.to_owned(),
                (
                    body_hash(&previous).map_err(validation)?,
                    body_hash(&named).map_err(validation)?,
                ),
            ))
        })
        .collect()
}

/// Compare the two compiled archive helpers to independent x87 sqrt on both normalized bands.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_f80_sqrt_matches_x87_in_both_normalized_bands() -> Result<()> {
    use std::{fs, process::Command};

    let package = Server::load_snapshot(&Path::new(native_projection::PACKAGES).join(OWNER))?
        .0
        .package();
    let native = lower(&package)?;
    let file = syn::parse_file(&native.source).map_err(validation)?;
    let [odd, even] = [ODD, EVEN].map(native::source_symbol);
    for (_, implementation, _, band) in BANDS {
        let item = emitted(&file, native::source_symbol(implementation))?;
        historical(item, implementation, band)?;
        let original = item.block.to_token_stream().to_string();
        let altered = original.replace(
            &quote!(let diff34 = (twice34 | trial_offset) - trial34;).to_string(),
            &quote!(let diff34 = (twice34 | trial_offset) + trial34;).to_string(),
        );
        assert_ne!(altered, original);
        let mut changed = item.clone();
        changed.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
        assert!(historical(&changed, implementation, band).is_err());
    }

    let driver = quote! {
        // FNSAVE selects extended precision and ties-to-even, then
        // FRSTOR restores the incoming x87 control/status and stack.
        fn reference(input: F80) -> F80 {
            let mut saved = core::mem::MaybeUninit::<[u8; 108]>::uninit();
            let mut result = F80([0; 10]);
            unsafe {
                core::arch::asm!(
                    "fnsave [{saved}]",
                    "fld tbyte ptr [{input}]",
                    "fsqrt",
                    "fstp tbyte ptr [{result}]",
                    "frstor [{saved}]",
                    saved = in(reg) saved.as_mut_ptr(),
                    input = in(reg) input.0.as_ptr(),
                    result = in(reg) result.0.as_mut_ptr(),
                    options(nostack, preserves_flags),
                );
            }
            result
        }

        fn main() {
            let limit = 1u64 << 63;
            let mut values = vec![limit, limit + 1, u64::MAX - 1, u64::MAX];
            for bit in 0..63 {
                let boundary = limit | (1u64 << bit);
                values.extend([boundary - 1, boundary, boundary + 1]);
            }
            for boundary in [0xa000_0000_0000_0000, 0xc000_0000_0000_0000, 0xe000_0000_0000_0000] {
                values.extend([boundary - 1, boundary, boundary + 1]);
            }
            let mut state = 0x0978_25df_9907_7811u64;
            for _ in 0..256 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                values.push(state | limit);
            }
            values.sort_unstable();
            values.dedup();
            for mantissa in values {
                for (exponent, sqrt) in [(0x3fff, #even as fn(F80) -> F80), (0x4000, #odd)] {
                    let input = F80::from_canonical_words(exponent, mantissa);
                    assert_eq!(sqrt(input).words(), reference(input).words(), "{exponent:x}:{mantissa:x}");
                }
            }
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("f80_sqrt_archive.rs");
    let binary = directory.path().join("f80_sqrt_archive");
    fs::write(&source, format!("{}\n{driver}", native.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in ["opt-level=0", "opt-level=3"] {
        let compiled = Command::new(&rustc)
            .args(["--edition=2021", "-C", "overflow-checks=yes", "-C", level])
            .arg(&source)
            .arg("-o")
            .arg(&binary)
            .output()?;
        assert!(
            compiled.status.success(),
            "{level}: {}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let observed = Command::new(&binary).output()?;
        assert!(
            observed.status.success(),
            "{level}: {}",
            String::from_utf8_lossy(&observed.stderr)
        );
    }
    Ok(())
}
