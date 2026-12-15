//! U124 conformance evidence for consumers of the builtin interface.
//!
//! The historical channel starts at a trusted ADR-059 declaration and the
//! native wrapper decoder. The candidate channel parses the input syntax and
//! resolves ordinary package calls against the converted provider. Neither
//! channel authorizes a new catalog or extends the PC-9 production grammar.

use super::*;
use llmlang_spg::{
    canonical_ast::PackageCall,
    semantic_identity::{interface_hash, SemanticFunction, UnifiedInterface},
    unified_imports::{resolve_qualified_interface, Import, ImportType},
};
use syn::{
    ext::IdentExt,
    parse::{Parse, ParseStream},
    Ident, LitInt, Token,
};
use syscall_contracts::projection::{historical, Witness};

mod words;
use words::Word;

const SCHEMA: &str = "llmlang-syscall-consumer-projection/v1";

/// There is no operation named after an individual syscall. The first
/// operand of the ordinary package call is an unsigned literal. The other
/// six operands include the adapter's trailing zeroes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Projection {
    call: PackageCall,
    number_operand: u16,
    words: Vec<Word>,
    transfer: Transfer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Transfer {
    Return,
    RestoreSignalContext { on_return: PackageCall },
    SharedStackChild,
    ReturnProbeTrampoline,
}

impl Projection {
    fn digest(&self) -> Result<String> {
        self.call.validate().map_err(validation)?;
        if let Transfer::RestoreSignalContext { on_return } = &self.transfer {
            on_return.validate().map_err(validation)?;
        }
        if self.words.len() != 6 {
            return Err(validation("expected exactly six ABI word operands"));
        }
        // Separate from the adopted BodyHash domain. These bytes cannot
        // admit a consumer in the production verifier or package reader.
        hash(&json!([SCHEMA, self]))
    }
}

fn field<'a>(row: &'a Value, key: &str) -> Result<&'a str> {
    row[key]
        .as_str()
        .ok_or_else(|| validation(format!("missing {key}")))
}

fn exactly_one<T>(mut rows: impl Iterator<Item = T>, what: &str) -> Result<T> {
    let first = rows
        .next()
        .ok_or_else(|| validation(format!("missing {what}")))?;
    if rows.next().is_some() {
        return Err(validation(format!("ambiguous {what}")));
    }
    Ok(first)
}

// The historical resolver starts with an exact implementation pin. Derive
// the required v2 prototype without consulting the converted catalog.
fn retained(builtin: &Package, implementation: &str) -> Result<PackageCall> {
    let binding = exactly_one(
        builtin.tables["bindings"]
            .values()
            .filter(|row| row["impl_hash"] == implementation),
        "historical binding",
    )?;
    let interface = builtin.tables["interfaces"]
        .get(field(binding, "interface_hash")?)
        .ok_or_else(|| validation("historical binding lost its interface"))?;
    let function = builtin.tables["functions"]
        .get(implementation)
        .ok_or_else(|| validation("historical binding lost its function"))?;
    let name = field(interface, "name")?;
    let contract = field(interface, "public_contract_hash")?;
    let signature = field(function, "function_signature_hash")?;
    Ok(PackageCall {
        package_slot: BUILTIN.into(),
        qualified_interface: name.into(),
        required_interface_hash: interface_hash(name, contract, signature).map_err(validation)?,
        required_contract_hash: contract.into(),
        function_signature_hash: signature.into(),
    })
}

fn legacy(builtin: &Package, witness: &Witness) -> Result<Projection> {
    let transfer = match (witness.mode, &witness.trap) {
        ("ordinary", None) => Transfer::Return,
        ("rt_sigreturn", Some(pin)) => Transfer::RestoreSignalContext {
            on_return: retained(builtin, pin)?,
        },
        ("vfork", None) => Transfer::SharedStackChild,
        ("uretprobe", None) => Transfer::ReturnProbeTrampoline,
        _ => return Err(validation("invalid historical transfer or trap pin")),
    };
    Ok(Projection {
        call: retained(builtin, &witness.primitive)?,
        number_operand: witness.number,
        words: words::historical(&witness.parameters)?,
        transfer,
    })
}

struct Provider {
    imports: [Import; 1],
    names: Vec<(String, String)>,
    references: BTreeMap<String, PackageCall>,
    // Evidence only. Selection never enters the consumer's call identity.
    selected: BTreeMap<String, String>,
}

impl Provider {
    fn from_program(program: &Program) -> Result<Self> {
        if program.name != BUILTIN
            || !program.unified
            || program.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        {
            return Err(validation("expected an adopted unified builtin provider"));
        }
        let version = Server::unified_version_hash(program)?;
        let mut provider = Self {
            imports: [Import {
                library: BUILTIN.into(),
                kind: ImportType::NativePackage,
                version: Some(version.into()),
            }],
            names: vec![],
            references: BTreeMap::new(),
            selected: BTreeMap::new(),
        };
        for (name, registration, arch, os) in [
            ("builtin.syscall", "builtin__syscall", "x86_64", "linux"),
            ("builtin.trap", "builtin__trap", "", ""),
        ] {
            let (key, row) = exactly_one(
                program.tables["interfaces"]
                    .iter()
                    .filter(|(_, row)| row["name"] == name),
                name,
            )?;
            let interface = UnifiedInterface::from_row(key, row).map_err(validation)?;
            let binding = exactly_one(
                program.tables["bindings"]
                    .values()
                    .filter(|row| row["interface_hash"] == *key),
                "unified binding",
            )?;
            let pin = field(binding, "impl_hash")?;
            let body = program.tables["functions"]
                .get(pin)
                .ok_or_else(|| validation("unbound builtin"))?;
            let function = SemanticFunction::from_row(pin, body).map_err(validation)?;
            if binding["arch"] != arch
                || binding["os"] != os
                || function.arch != arch
                || function.os != os
                || function.function_signature_hash != interface.function_signature_hash
                || interface.public_contract_hash != function.provided_contract_hash
                || unified_source::primitive_name(body)? != Some(registration)
            {
                return Err(validation(
                    "converted binding does not implement the required builtin prototype",
                ));
            }
            provider.names.push((BUILTIN.into(), name.into()));
            provider.references.insert(
                name.into(),
                PackageCall {
                    package_slot: BUILTIN.into(),
                    qualified_interface: interface.name,
                    required_interface_hash: interface.interface_hash,
                    required_contract_hash: interface.public_contract_hash,
                    function_signature_hash: interface.function_signature_hash,
                },
            );
            provider.selected.insert(name.into(), pin.into());
        }
        Ok(provider)
    }

    fn resolve(&self, authored: &str) -> Result<PackageCall> {
        let (_, interface) = resolve_qualified_interface(authored, &self.imports, &self.names)
            .map_err(validation)?;
        self.references
            .get(interface)
            .cloned()
            .ok_or_else(|| validation("missing exact prototype"))
    }
}

fn parameters(signature: &Value) -> Result<Vec<(String, String)>> {
    signature["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing parameters"))?
        .iter()
        .map(|p| Ok((field(p, "name")?.into(), field(p, "type")?.into())))
        .collect()
}

// Parse the exact call grammar directly. Five shipped declarations use
// "type" as a local name. Rust expression syntax would reject that name,
// while a global substitution could also rewrite an interface or a literal.
struct Calls {
    main: String,
    number: u16,
    args: Vec<Ident>,
    fallback: Option<String>,
}

impl Parse for Calls {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        fn path(stream: ParseStream<'_>) -> syn::Result<String> {
            let slot: Ident = stream.parse()?;
            stream.parse::<Token![::]>()?;
            let interface: Ident = stream.parse()?;
            Ok(format!("{slot}::{interface}"))
        }
        let block;
        syn::braced!(block in input);
        let main = path(&block)?;
        let operands;
        syn::parenthesized!(operands in block);
        let literal: LitInt = operands.parse()?;
        if !literal.to_string().bytes().all(|c| c.is_ascii_digit()) {
            return Err(syn::Error::new(
                literal.span(),
                "expected an unsigned decimal number",
            ));
        }
        let number = literal.base10_parse()?;
        let mut args = Vec::new();
        while !operands.is_empty() {
            operands.parse::<Token![,]>()?;
            args.push(operands.call(Ident::parse_any)?);
        }
        let fallback = if block.is_empty() {
            None
        } else {
            block.parse::<Token![;]>()?;
            let name = path(&block)?;
            let empty;
            syn::parenthesized!(empty in block);
            if !empty.is_empty() || !block.is_empty() {
                return Err(block.error("expected a single nullary fallback"));
            }
            Some(name)
        };
        Ok(Self {
            main,
            number,
            args,
            fallback,
        })
    }
}

fn candidate(provider: &Provider, signature: &Value, source: &str) -> Result<Projection> {
    let params = parameters(signature)?;
    let Calls {
        main,
        number: number_operand,
        args,
        fallback,
    } = syn::parse_str(source).map_err(validation)?;
    let call = provider.resolve(&main)?;
    if call.qualified_interface != "builtin.syscall" || args.len() != params.len() {
        return Err(validation(
            "invalid builtin.syscall prototype or argument count",
        ));
    }
    for (arg, (name, _)) in args.iter().zip(&params) {
        if arg != name.as_str() {
            return Err(validation("argument is not the next declared parameter"));
        }
    }
    // A continuation is not implied by the result type. In particular,
    // vfork has the same result surface as a returning wrapper.
    let transfer = match (
        number_operand,
        field(signature, "result")?,
        params.len(),
        fallback,
    ) {
        (15, "Never", 0, Some(trap)) => {
            let on_return = provider.resolve(&trap)?;
            if on_return.qualified_interface != "builtin.trap" {
                return Err(validation("restore signal context must trap on return"));
            }
            Transfer::RestoreSignalContext { on_return }
        }
        (58, "AbiResult", 0, None) => Transfer::SharedStackChild,
        (335, "NativeContinuation", 0, None) => Transfer::ReturnProbeTrampoline,
        (15 | 58 | 335, _, _, _) => return Err(validation("wrong dedicated continuation shape")),
        (_, "AbiResult", _, None) => Transfer::Return,
        _ => return Err(validation("invalid response or unexpected fallback")),
    };
    Ok(Projection {
        call,
        number_operand,
        words: words::project(&params)?,
        transfer,
    })
}

fn compare(expected: &Projection, projected: &Projection) -> Result<String> {
    let expected_hash = expected.digest()?;
    let actual = projected.digest()?;
    if expected_hash != actual || expected != projected {
        return Err(validation(
            "the historical and candidate syscall projections differ",
        ));
    }
    Ok(actual)
}

fn load_publication(name: &str) -> Result<(Program, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let (program, id) = Server::load_snapshot(&root.join(name))?;
    if program.name != name || program.unified {
        return Err(validation("wrong source publication"));
    }
    Ok((program, id))
}

/// Exercise the real offline conversion and load its result. Only the
/// provider is converted. RF-15 still blocks publication of the consumer.
fn convert_provider(old_id: &str) -> Result<(Program, Value)> {
    let directory = tests::private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json)?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/builtin");
    let receipt = server.import(&source)?;
    if receipt["snapshot_id"] != old_id {
        return Err(validation("imported another builtin snapshot"));
    }
    let original = &server.state.snapshots[old_id];
    let destination = server.package_path(original)?;
    fs::create_dir_all(destination.parent().unwrap())?;
    upgrade::copy_package_entry(&source, &destination)?;
    write_atomic(&directory.path().join("state.json"), &server.state)?;
    drop(server);
    let converted = Server::migrate_unified_copy(directory.path(), None, None)?;
    let new_id = field(&converted["snapshot_ids"], old_id)?;
    let reopened = Server::open_with_store(directory.path(), StateStore::Json)?;
    let provider = reopened
        .state
        .snapshots
        .get(new_id)
        .ok_or_else(|| validation("missing converted provider"))?
        .clone();
    let mapping: Value = read_json(&directory.path().join("migration-mapping.json"))?;
    Ok((provider, mapping))
}

fn check_selection(provider: &Provider, mapping: &Value, name: &str, old: &str) -> Result<()> {
    let rows = mapping["packages"][0]["functions"]
        .as_array()
        .ok_or_else(|| validation("unavailable provider mapping"))?;
    let pair = exactly_one(
        rows.iter().filter(|row| row["old_impl_hash"] == old),
        "provider migration",
    )?;
    if provider.selected.get(name).map(String::as_str) != Some(field(pair, "new_impl_hash")?) {
        return Err(validation(
            "the migrated implementation differs from the selected binding",
        ));
    }
    Ok(())
}

#[test]
fn all_shipped_syscall_consumers_agree_with_the_registered_boundaries() -> Result<()> {
    let (original, builtin_id) = load_publication(BUILTIN)?;
    let (program, syscalls_id) = load_publication("syscalls")?;
    let package = program.package();
    let builtin = original.package();
    let witnesses = historical(&package, &builtin)?;
    let (converted, mapping) = convert_provider(&builtin_id)?;
    let provider = Provider::from_program(&converted)?;
    let mut rows = BTreeMap::new();
    let mut modes = BTreeMap::new();
    let mut numbers = BTreeSet::new();
    let catalog = syscall_contracts::migration_literal(&package.tables["contract_rules"])?
        .ok_or_else(|| validation("expected the trusted historical catalog gate"))?;
    for (id, row) in &package.tables["functions"] {
        let witness = witnesses
            .get(id)
            .ok_or_else(|| validation("missing historical evidence"))?;
        let typed = package.function_signature(row).map_err(validation)?.typed;
        let expected = legacy(&builtin, witness).map_err(|error| {
            validation(format!(
                "{} ({id}) {:?}: {error}",
                witness.syscall, witness.parameters
            ))
        })?;
        let projected = candidate(&provider, &typed, field(row, "canonical_body")?)
            .map_err(|error| validation(format!("{} ({id}): {error}", witness.syscall)))?;
        let digest = compare(&expected, &projected)
            .map_err(|error| validation(format!("{} ({id}): {error}", witness.syscall)))?;
        check_selection(&provider, &mapping, "builtin.syscall", &witness.primitive)?;
        if let Some(trap) = &witness.trap {
            check_selection(&provider, &mapping, "builtin.trap", trap)?;
        }
        assert!(
            numbers.insert(witness.number),
            "duplicate number {}",
            witness.number
        );
        *modes.entry(witness.mode).or_insert(0usize) += 1;
        rows.insert(id, json!({
            "name": witness.syscall, "number": witness.number, "mode": witness.mode,
            "projection": projected, "projection_digest": digest, "outcome_digest": hash(&witness.outcome)?,
            "outcome_class": witness.outcome["kind"],
            "signature": row["function_signature_hash"], "contract": row["provided_contract_hash"],
        }));
    }
    assert_eq!(rows.len(), witnesses.len());
    assert_eq!(rows.len(), 358);
    assert_eq!(
        modes,
        BTreeMap::from([
            ("ordinary", 355),
            ("rt_sigreturn", 1),
            ("vfork", 1),
            ("uretprobe", 1)
        ])
    );
    let report = json!({
        "schema": SCHEMA, "historical_catalog": catalog, "modes": modes,
        "package_snapshot": syscalls_id, "historical_provider_snapshot": builtin_id,
        "provider_version": Server::unified_version_hash(&converted)?,
        "selected_implementations": provider.selected, "rows": rows,
    });
    eprintln!(
        "U124 consumer projections: {} rows, digest {}",
        rows.len(),
        hash(&report)?
    );
    if let Some(path) = std::env::var_os("LLMLANG_SYSCALL_PROJECTION_REPORT") {
        write_atomic(Path::new(&path), &report)?;
    }
    Ok(())
}

#[test]
fn candidate_distinguishes_adapter_changes_and_rejects_noncanonical_transfers() -> Result<()> {
    let (_, builtin_id) = load_publication(BUILTIN)?;
    let (mut converted, mapping) = convert_provider(&builtin_id)?;
    let provider = Provider::from_program(&converted)?;
    let socket = json!({"parameters":[
        {"name":"family","type":"I32"}, {"name":"type","type":"I32"}, {"name":"protocol","type":"I32"}
    ], "result":"AbiResult"});
    let input = "{ builtin::syscall(41, family, type, protocol) }";
    let original = candidate(&provider, &socket, input)?;
    let mut renamed = socket.clone();
    renamed["parameters"][1]["name"] = json!("kind");
    let variant = candidate(
        &provider,
        &renamed,
        "{ /* type */ builtin::syscall(41, family, kind, protocol) }",
    )?;
    compare(&original, &variant)?;
    for invalid in [
        "{ builtin::syscall(41, type, family, protocol) }",
        "{ builtin::syscall(41, family, family, protocol) }",
        "{ builtin::syscall(41, family, type, protocol + 1) }",
        "{ builtin::syscall(41_u16, family, type, protocol) }",
        "{ builtin::syscall(41, family, type, protocol); builtin::trap() }",
        "{ builtin__syscall(41, family, type, protocol) }",
        "{ other::syscall(41, family, type, protocol) }",
        "{ builtin::syscall(58, family, type, protocol) }",
    ] {
        assert!(candidate(&provider, &socket, invalid).is_err(), "{invalid}");
    }
    let different_number = candidate(&provider, &socket, &input.replace("41", "42"))?;
    assert!(compare(&original, &different_number).is_err());
    let mut unsigned = socket.clone();
    unsigned["parameters"][0]["type"] = json!("U32");
    assert!(compare(&original, &candidate(&provider, &unsigned, input)?).is_err());
    let mut stale = original.clone();
    stale.call.required_contract_hash = "1".repeat(64);
    assert!(compare(&original, &stale).is_err());
    let mut unexpected_word = original.clone();
    unexpected_word.words[5] = unexpected_word.words[1].clone();
    assert!(compare(&original, &unexpected_word).is_err());

    let nullary = |result: &str| json!({"parameters":[],"result":result});
    for (result, source) in [
        ("Never", "{ builtin::syscall(15) }"),
        ("Never", "{ builtin::syscall(15); builtin::trap(0) }"),
        ("Never", "{ builtin::syscall(15); builtin::syscall() }"),
        ("AbiResult", "{ builtin::syscall(335) }"),
        ("NativeContinuation", "{ builtin::syscall(58) }"),
        ("AbiResult", "{ builtin::syscall(15); builtin::trap() }"),
    ] {
        assert!(
            candidate(&provider, &nullary(result), source).is_err(),
            "{source}"
        );
    }
    let child = candidate(&provider, &nullary("AbiResult"), "{ builtin::syscall(58) }")?;
    let mut lost_transfer = child.clone();
    lost_transfer.transfer = Transfer::Return;
    assert!(compare(&child, &lost_transfer).is_err());

    // A provider with the same public contract still has to implement the
    // selected interface, and the conversion record must pin that function.
    let index = mapping["packages"][0]["functions"]
        .as_array()
        .unwrap()
        .iter()
        .position(|row| row["new_impl_hash"] == provider.selected["builtin.syscall"])
        .unwrap();
    let old = field(&mapping["packages"][0]["functions"][index], "old_impl_hash")?;
    check_selection(&provider, &mapping, "builtin.syscall", old)?;
    let mut forged = mapping.clone();
    forged["packages"][0]["functions"][index]["new_impl_hash"] = json!("0".repeat(64));
    assert!(check_selection(&provider, &forged, "builtin.syscall", old).is_err());
    let target = &provider.selected["builtin.syscall"];
    let replacement = &provider.selected["builtin.trap"];
    let binding = converted
        .tables
        .get_mut("bindings")
        .unwrap()
        .values_mut()
        .find(|row| row["impl_hash"] == *target)
        .unwrap();
    binding["impl_hash"] = json!(replacement);
    assert!(Provider::from_program(&converted).is_err());
    Ok(())
}
