//! Independent syntax check for U150. Ignore only optional punctuation and
//! literal escapes. Preserve every identifier, reference, operand and group.
use llmlang_spg::named_function_text::NamedFunctionText;
use quote::ToTokens;
use std::{cell::RefCell, collections::{BTreeMap, BTreeSet, VecDeque}};
use syn::{visit_mut::{self, VisitMut}, Block, Lit};

struct Normalize;

impl VisitMut for Normalize {
    fn visit_lit_mut(&mut self, value: &mut Lit) {
        let span = value.span();
        match value {
            Lit::ByteStr(bytes) if bytes.suffix().is_empty() =>
                *bytes = syn::LitByteStr::new(&bytes.value(), span),
            Lit::Byte(byte) if byte.suffix().is_empty() =>
                *byte = syn::LitByte::new(byte.value(), span),
            Lit::Str(text) if text.suffix().is_empty() =>
                *text = syn::LitStr::new(&text.value(), span),
            _ => {}
        }
    }

    fn visit_arm_mut(&mut self, arm: &mut syn::Arm) {
        visit_mut::visit_arm_mut(self, arm);
        arm.comma = Some(Default::default());
    }

    fn visit_expr_tuple_mut(&mut self, tuple: &mut syn::ExprTuple) {
        visit_mut::visit_expr_tuple_mut(self, tuple);
        if tuple.elems.len() > 1 {
            tuple.elems.pop_punct();
        }
    }

    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        visit_mut::visit_expr_call_mut(self, call);
        call.args.pop_punct();
    }

    fn visit_expr_array_mut(&mut self, array: &mut syn::ExprArray) {
        visit_mut::visit_expr_array_mut(self, array);
        array.elems.pop_punct();
    }

    fn visit_expr_struct_mut(&mut self, record: &mut syn::ExprStruct) {
        visit_mut::visit_expr_struct_mut(self, record);
        record.fields.pop_punct();
    }
}

pub(super) fn normalized(mut body: Block) -> String {
    Normalize.visit_block_mut(&mut body);
    body.into_token_stream().to_string()
}

pub(super) fn round_trip(id: &str, source: &str) -> String {
    let parse = |text| syn::parse_str::<Block>(text).unwrap_or_else(|error| panic!("{id}: {error}"));
    let render = |syntax: &Block| NamedFunctionText::render_frame_validator_candidate(syntax)
        .unwrap_or_else(|error| panic!("{id}: {error}"));
    let original = parse(source);
    let text = render(&original);
    let restored = parse(&text);
    assert_eq!(render(&restored), text, "unstable named output for {id}");
    assert_eq!(normalized(original), normalized(restored), "changed named syntax for {id}");
    text
}

/// Check the entire source roster beyond the primitive and syscall adapters,
/// which have dedicated typed readers in the shipped-row comparison.
#[test]
fn named_lowering_catalog() -> crate::Result<()> {
    use crate::{changes, native, validation, Server};

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = crate::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    let mut programs = Vec::new();
    for parent in ["packages", "examples"] {
        for entry in std::fs::read_dir(root.join(parent)).unwrap() {
            let entry = entry.unwrap();
            // Keep the historical inventory on the same snapshots as native
            // projection when a live package migrates to unified storage.
            let path = if parent == "packages" {
                crate::native_projection::archive_path(entry.file_name().to_str().expect("package name"))
            } else {
                entry.path()
            };
            if !path.join("functions.json").is_file() {
                continue;
            }
            let (program, id) = Server::load_snapshot(&path)?;
            if parent == "packages" {
                assert!(server.state.snapshots.insert(id, program.clone()).is_none());
            }
            programs.push(program);
        }
    }
    let inventory: serde_json::Value = serde_json::from_str(include_str!(
        "../../build/server/tests/fixtures/package_equivalence_snapshot.json"
    )).unwrap();
    let mut expected = BTreeSet::new();
    let mut identities = BTreeSet::new();
    for row in inventory["rows"].as_array().unwrap() {
        let owner = row["package"].as_str().unwrap().split_once('/').unwrap().1;
        assert!(identities.insert((owner, row["impl_hash"].as_str().unwrap())));
        if !matches!(owner, "darwin_io" | "syscalls" | "builtin") {
            assert!(expected.insert((owner, row["impl_hash"].as_str().unwrap())));
        }
    }
    assert_eq!(expected.len(), 322);
    for program in &programs {
        let package = server.combined_package(program)?;
        let bindings = server.native_catalogs(program)?;
        let owners = server.native_owners(program, &package)?;
        for (id, row) in &program.tables["functions"] {
            let key = (program.name.as_str(), id.as_str());
            assert!(identities.remove(&key), "{id}");
            let scope = llmlang_spg::target_scope(row).map_err(validation)?;
            let signature = package.function_signature(row).map_err(validation)?;
            let contract = row["provided_contract_hash"].as_str().unwrap();
            // Reproduce the archived key from the original bytes, even
            // when the current typed frontend must refuse the program.
            if let Some(import) = package.c_import(row).map_err(validation)? {
                assert_eq!(program.name, "darwin_io");
                assert_eq!(changes::foreign_identity(
                    &signature.typed, import, contract, row.get("c_import").is_some(),
                )?, *id);
                continue;
            }
            let authored = changes::function_identity(&signature.typed, &row["canonical_body"], contract, scope)?;
            if matches!(program.name.as_str(), "syscalls" | "builtin") {
                if authored != *id {
                    assert_eq!(native::implementation_identity(
                        &program.name, &package, row, &bindings.interfaces[id],
                    )?, *id);
                }
                continue;
            }
            assert!(expected.remove(&key), "{id}");
            assert_eq!(authored, *id);
            let rendered = round_trip(id, row["canonical_body"].as_str().unwrap());
            let target = if scope == ("", "") { native::LINUX_X86_64 } else { scope };
            native::replay_named_body(&package, row, &rendered, &bindings, &owners, target)
                .unwrap_or_else(|error| panic!("{} {id}: {error}", program.name));
        }
    }
    assert!(identities.is_empty(), "{identities:?}");
    assert!(expected.is_empty(), "{expected:?}");
    Ok(())
}

// Keep the second native comparison local to this test thread. The
// publisher, package tables and historical identity checks always see the
// original bytes. Only the lowering input is varied, after authentication.
struct Replay {
    inputs: BTreeMap<String, (String, String)>,
    lowered: BTreeSet<String>,
}

thread_local! {
    static REPLAY: RefCell<Option<Replay>> = const { RefCell::new(None) };
}

pub(super) fn replay_native<T>(
    package: &crate::Package, ids: impl Iterator<Item = String>, compare: impl FnOnce() -> T,
) -> (T, BTreeSet<String>) {
    let inputs = ids.map(|id| {
        let source = package.tables["functions"][&id]["canonical_body"].as_str().unwrap();
        let printed = round_trip(&id, source);
        (id, (source.to_owned(), printed))
    }).collect();
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            REPLAY.take();
        }
    }
    assert!(REPLAY.replace(Some(Replay { inputs, lowered: BTreeSet::new() })).is_none());
    let _reset = Reset;
    let pairs = compare();
    (pairs, REPLAY.take().unwrap().lowered)
}

pub(super) fn lowering_input(row: &serde_json::Value) -> Option<serde_json::Value> {
    REPLAY.with_borrow_mut(|state| {
        let replay = state.as_mut()?;
        let id = row["impl_hash"].as_str()?;
        let (source, printed) = replay.inputs.get(id)?;
        assert_eq!(row["canonical_body"], *source);
        replay.lowered.insert(id.to_owned());
        let mut candidate = row.clone();
        candidate["canonical_body"] = printed.clone().into();
        Some(candidate)
    })
}

/// Several historical readers pin the emitted token stream down to
/// optional commas and literal escapes. Compare the entire independently
/// lowered tree first, then copy only these spelling choices for those
/// readers. Never change a source input, name, grouping or operand.
pub(super) fn match_emitted_format(mut original: Block, candidate: &mut Block) {
    if original.to_token_stream().to_string() == candidate.to_token_stream().to_string() {
        return;
    }
    assert_eq!(normalized(original.clone()), normalized(candidate.clone()));
    let mut format = Format::default();
    format.visit_block_mut(&mut original);
    format.replaying = true;
    format.visit_block_mut(candidate);
    assert!(format.commas.is_empty() && format.literals.is_empty());
    assert_eq!(original.to_token_stream().to_string(), candidate.to_token_stream().to_string());
}

#[derive(Default)]
struct Format {
    replaying: bool,
    commas: VecDeque<bool>,
    literals: VecDeque<Lit>,
}

impl Format {
    fn punctuation<T>(&mut self, items: &mut syn::punctuated::Punctuated<T, syn::Token![,]>) {
        if self.replaying {
            let comma = self.commas.pop_front().unwrap();
            if comma && !items.trailing_punct() {
                items.push_punct(Default::default());
            } else if !comma {
                items.pop_punct();
            }
        } else {
            self.commas.push_back(items.trailing_punct());
        }
    }
}

impl VisitMut for Format {
    fn visit_lit_mut(&mut self, lit: &mut Lit) {
        if matches!(lit, Lit::Byte(_) | Lit::ByteStr(_) | Lit::Str(_)) {
            if self.replaying {
                *lit = self.literals.pop_front().unwrap();
            } else {
                self.literals.push_back(lit.clone());
            }
        }
    }

    fn visit_arm_mut(&mut self, arm: &mut syn::Arm) {
        if self.replaying {
            arm.comma = self.commas.pop_front().unwrap().then(Default::default);
        } else {
            self.commas.push_back(arm.comma.is_some());
        }
        visit_mut::visit_arm_mut(self, arm);
    }

    fn visit_expr_tuple_mut(&mut self, tuple: &mut syn::ExprTuple) {
        if tuple.elems.len() > 1 {
            self.punctuation(&mut tuple.elems);
        }
        visit_mut::visit_expr_tuple_mut(self, tuple);
    }

    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        self.punctuation(&mut call.args);
        visit_mut::visit_expr_call_mut(self, call);
    }

    fn visit_expr_array_mut(&mut self, array: &mut syn::ExprArray) {
        self.punctuation(&mut array.elems);
        visit_mut::visit_expr_array_mut(self, array);
    }

    fn visit_expr_struct_mut(&mut self, record: &mut syn::ExprStruct) {
        self.punctuation(&mut record.fields);
        visit_mut::visit_expr_struct_mut(self, record);
    }
}
