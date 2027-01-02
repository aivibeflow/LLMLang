//! Owning-version resolution shared by ordinary size-query native and proof lowering.
use super::{
    changes, native, native_record, provider_admission, publication, validation, Program, Result,
    Server,
};
use llmlang_spg::{
    canonical_ast::{AstEnvelope, Expression, Statement},
    named_function_text::ScalarReference,
    semantic_identity::SemanticFunction,
    structure_layout::ExactLayout,
    Relation, LINUX_X86_64_C_ABI,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["statements"]
        .as_array()
        .is_some_and(|statements| {
            matches!(statements.as_slice(), [statement]
            if statement["kind"] == "return" && statement["value"]["kind"] == "layout_query")
        })
        && row["canonical_body"]["body"].get("callable_form").is_none()
}

/// Recover the name-preserving declaration and independently projected exact layout type.
fn checked_site(implementation: &str, row: &Value) -> Result<(SemanticFunction, String, String)> {
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let envelope: AstEnvelope = serde_json::from_value(function.canonical_body.clone())?;
    let [Statement::Return {
        value: Expression::LayoutQuery { reference },
    }] = envelope.body.statements.as_slice()
    else {
        return Err(validation("missing the exact ordinary layout size query"));
    };
    let text = function
        .named_text
        .as_ref()
        .ok_or_else(|| validation("missing named layout size source"))?;
    let [ScalarReference::LayoutSize {
        declaration_hash,
        reference: named,
    }] = text.scalar_references.as_slice()
    else {
        return Err(validation("missing named layout size reference"));
    };
    if reference != named
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
    {
        return Err(validation(
            "layout size query does not match its named source or target",
        ));
    }
    let declaration_hash = declaration_hash.clone();
    Ok((function, declaration_hash, reference.type_hash.clone()))
}

pub(super) fn check_reference_ir(row: &Value) -> Result<()> {
    let id = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing layout size implementation"))?;
    checked_site(id, row).map(|_| ())
}

pub(super) struct CheckedSize {
    implementation: String,
    body_hash: String,
    provided: String,
    public: BTreeSet<String>,
    owner: String,
    fields: Vec<(String, String)>,
    version: String,
    type_hash: String,
    pub(super) layout: ExactLayout,
}

impl CheckedSize {
    /// Resolve the closed size query against its own stamped graph and ABI selection.
    pub(super) fn resolve<'a>(
        server: &Server,
        owners: impl IntoIterator<Item = &'a Program>,
        implementation: &str,
        row: &Value,
        target: native::Target<'_>,
    ) -> Result<Self> {
        let (function, declaration_hash, type_hash) = checked_site(implementation, row)?;
        let mut owners = owners
            .into_iter()
            .filter(|owner| owner.tables["functions"].contains_key(implementation));
        let owner = owners
            .next()
            .ok_or_else(|| validation("missing layout size owner"))?;
        if owners.next().is_some()
            || !owner.unified
            || target != native::LINUX_X86_64
            || owner.tables["functions"].get(implementation) != Some(row)
            || owner.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        {
            return Err(validation(
                "layout size requires its exact Linux x86-64 owning package",
            ));
        }
        let version = Server::unified_version_hash(owner)?;
        let graph = publication::publication_view(server, owner)?;
        let declaration = owner.tables["structures"]
            .get(&declaration_hash)
            .ok_or_else(|| validation("missing local size-query declaration"))?;
        let name = declaration["canonical_declaration"]["name"]
            .as_str()
            .filter(|name| name.rsplit_once('.').is_some_and(|(module, _)| module == owner.name))
            .ok_or_else(|| validation("layout size declaration must belong to the owning package"))?;
        let selected = graph
            .get(
                "structure_bindings",
                &[version, name, LINUX_X86_64_C_ABI, "1"],
            )
            .ok_or_else(|| validation("missing owning-version record layout selection"))?;
        let mut selected_types = selected
            .outgoing()
            .filter(|(edge, _)| *edge == Relation::StructureType);
        if !selected_types
            .next()
            .is_some_and(|(_, checked)| checked.object().storage_key == type_hash)
            || selected_types.next().is_some()
        {
            return Err(validation(
                "layout size TypeHash differs from the owning selection",
            ));
        }
        let (_, layout) = graph
            .exact_structure_type(&type_hash)
            .ok_or_else(|| validation("missing exact layout size record type"))?;
        if layout.declaration_hash() != declaration_hash
            || layout.target_abi_profile().abi != LINUX_X86_64_C_ABI
            || layout.target_abi_profile().version != 1
        {
            return Err(validation(
                "layout size source declaration or ABI differs from the selected type",
            ));
        }
        graph
            .check_exact_type_layouts([(type_hash.as_str(), implementation.to_owned())])
            .map_err(validation)?;
        let layout_row = owner.tables["structure_layouts"]
            .get(layout.layout_hash())
            .ok_or_else(|| validation("missing local size-query layout"))?;
        let layout = changes::checked_record_layout(
            &declaration_hash,
            &declaration["canonical_declaration"],
            layout_row,
            &type_hash,
            layout.target_abi_profile(),
        )?;
        let mut public = BTreeSet::from([function.provided_contract_hash.clone()]);
        for binding in owner.tables["bindings"].values().filter(|binding| {
            binding["version_hash"] == version && binding["impl_hash"] == implementation
        }) {
            let scope = llmlang_spg::target_scope(binding).map_err(validation)?;
            if !llmlang_spg::target_matches(scope, target) {
                continue;
            }
            let interface = binding["interface_hash"]
                .as_str()
                .ok_or_else(|| validation("missing layout size interface"))?;
            let contract = owner.tables["interfaces"]
                .get(interface)
                .and_then(|row| row["public_contract_hash"].as_str())
                .ok_or_else(|| validation("missing layout size public contract"))?;
            public.insert(contract.into());
        }
        use quote::ToTokens;
        let fields = native_record::declaration(&owner.package(), &declaration_hash)?
            .fields.into_iter().map(|field| {
                let llmlang_spg::structure::MemberType::Scalar(kind) = field.kind else {
                    return Err(validation("expected scalar layout size member"));
                };
                let ty = native_record::scalar_member_type(&owner.manifest.language_version, &kind, Some(&layout))?;
                Ok((native_record::field_ident(&field.name)?.to_string(), ty.to_token_stream().to_string()))
            }).collect::<Result<_>>()?;
        Ok(Self {
            owner: owner.name.clone(),
            fields,
            implementation: implementation.into(),
            body_hash: function.body_hash,
            provided: function.provided_contract_hash,
            public,
            version: version.into(),
            type_hash,
            layout,
        })
    }

    pub(super) fn lower(&self, row: &Value, target: native::Target<'_>) -> Result<syn::Block> {
        if row["impl_hash"] != self.implementation
            || row["body_hash"] != self.body_hash
            || target != native::LINUX_X86_64
        {
            return Err(validation(
                "native size query differs from its checked layout plan",
            ));
        }
        let record = native_record::symbol(self.layout.declaration_hash());
        Ok(syn::parse_quote!({ Ok(core::mem::size_of::<#record>() as u64) }))
    }

    /// Replay the assembled scalar ABI, body, record and target geometry assertions.
    pub(super) fn check_assembled(&self, file: &syn::File, public: bool) -> Result<()> {
        use quote::{quote, ToTokens};
        use syn::Item;
        let symbol = native::source_symbol(&self.implementation);
        let record = native_record::symbol(self.layout.declaration_hash());
        let mut items = file.items.iter().collect::<Vec<_>>();
        let mut functions = Vec::new();
        let mut definitions = Vec::new();
        let mut assertions = Vec::new();
        while let Some(item) = items.pop() {
            match item {
                Item::Mod(module) => {
                    if let Some((_, inner)) = &module.content {
                        items.extend(inner);
                    }
                }
                Item::Fn(function) if function.sig.ident == symbol => functions.push(function),
                Item::Struct(definition) if definition.ident == record => {
                    definitions.push(definition)
                }
                Item::Const(assertion) if assertion.ident == "_" => assertions.push(assertion),
                _ => {}
            }
        }
        let ([function], [definition]) = (functions.as_slice(), definitions.as_slice()) else {
            return Err(validation(
                "native layout size requires one assembled function and record",
            ));
        };
        let expected_signature = quote!(fn #symbol() -> core::result::Result<u64, LlmlangError>);
        if function.sig.to_token_stream().to_string() != expected_signature.to_string()
            || function.block.to_token_stream().to_string()
                != quote!({ Ok(core::mem::size_of::<#record>() as u64) }).to_string()
            || matches!(&function.vis, syn::Visibility::Public(_)) != public
        {
            return Err(validation(
                "assembled layout size changed its ordinary ABI or exact selected record query",
            ));
        }
        let repr = quote!(#[repr(C)]).to_string();
        let syn::Fields::Named(actual) = &definition.fields else {
            return Err(validation(
                "assembled layout size record requires named fields",
            ));
        };
        if !definition
            .attrs
            .iter()
            .any(|attribute| attribute.to_token_stream().to_string() == repr)
            || actual.named.len() != self.fields.len()
            || !actual
                .named
                .iter()
                .zip(&self.fields)
                .all(|(field, (name, word))| {
                    field.ident.as_ref().is_some_and(|ident| ident == name.as_str())
                        && field.ty.to_token_stream().to_string() == *word
                })
        {
            return Err(validation(
                "assembled layout size record differs from its checked C declaration",
            ));
        }
        let geometry = native_record::check_geometry(
            &record,
            actual.named.iter().filter_map(|field| field.ident.as_ref()),
            self.layout.geometry(),
        )
        .to_string();
        if !assertions
            .iter()
            .any(|assertion| assertion.to_token_stream().to_string() == geometry)
        {
            return Err(validation(
                "missing geometry assertions for the selected layout size record",
            ));
        }
        Ok(())
    }

    pub(super) fn proof_body(&self) -> (Value, Vec<Value>) {
        (
            json!([["return", ["u64", self.layout.geometry().size]]]),
            vec![self.premise()],
        )
    }

    pub(super) fn premise(&self) -> Value {
        json!({"abi": self.layout.target_abi_profile().abi, "version": self.layout.target_abi_profile().version,
            "owner": self.owner, "owner_version_hash": self.version, "implementation_hash": self.implementation,
            "body_hash": self.body_hash, "type_hash": self.type_hash, "layout_hash": self.layout.layout_hash(),
            "declaration_hash": self.layout.declaration_hash(), "geometry": self.layout.geometry()})
    }

    pub(super) fn verified(&self, report: &Value) -> bool {
        self.public.iter().all(|contract| {
            provider_admission::verified_exact_provider(
                report,
                &self.implementation,
                &json!(self.provided),
                contract,
            )
        })
    }
}

pub(super) fn plans<'a>(
    server: &Server,
    program: &'a Program,
    dependencies: &BTreeMap<String, &'a Program>,
    functions: impl IntoIterator<Item = (&'a str, &'a Value)>,
    target: native::Target<'_>,
) -> Result<BTreeMap<String, CheckedSize>> {
    functions
        .into_iter()
        .filter(|(_, row)| covers(row))
        .map(|(implementation, row)| {
            let plan = CheckedSize::resolve(
                server,
                std::iter::once(program).chain(dependencies.values().copied()),
                implementation,
                row,
                target,
            )?;
            Ok((implementation.to_owned(), plan))
        })
        .collect()
}
