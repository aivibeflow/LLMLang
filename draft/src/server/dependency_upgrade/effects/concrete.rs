//! Closed, synchronous aggregate roots. Reuse the checked projections, not
//! spelling or an inferred effect from the result type. Descendants of a
//! sum call still pass through the ordinary scalar closure.
use super::*;
use llmlang_spg::{
    canonical_ast::BodyType,
    constant::Declaration,
    named_function_text::record_call::{Body as Forward, Reference},
    named_function_text::{
        parent_record::Pod,
        record_mutation::{self as syntax, Read, Step},
    },
    structure::{receiver_type, MemberType},
    structure_layout::TargetAbiProfile,
    target_word::{uses_words, WordReceipt},
};

type Features = BTreeSet<&'static str>;

fn unsupported() -> ServerError {
    ServerError::new(
        "UnsupportedProfile",
        "unclassified concrete layout, operation or cleanup",
    )
}

pub(super) fn scalar(kind: &str, features: &mut Features) -> Result<()> {
    match kind {
        "IWord" | "UWord" => {
            let abi =
                TargetAbiProfile::for_native_target(native::LINUX_X86_64).map_err(validation)?;
            scalar(
                llmlang_spg::target_word::record_scalar(&abi, kind).map_err(validation)?,
                features,
            )?;
        }
        "I64" => {
            features.insert("lang.type.i64");
        }
        "U64" | "USize" => {
            features.insert("lang.type.u64");
        }
        "Unit" | "Bool" | "U8" | "I8" | "U16" | "I16" | "U32" | "I32" => (),
        _ => return Err(unsupported()),
    }
    Ok(())
}

pub(super) fn layout(
    package: &Package,
    pin: &str,
    seen: &mut BTreeSet<String>,
    features: &mut Features,
) -> Result<()> {
    if !seen.insert(pin.into()) {
        return Ok(());
    }
    let decl = native_record::declaration(package, pin)?;
    if decl.resource.is_some() || decl.variants.is_some() {
        return Err(unsupported());
    }
    for parent in decl.parents {
        layout(package, &parent.struct_impl_hash, seen, features)?;
    }
    for field in decl.fields {
        match field.kind {
            MemberType::Scalar(kind) => scalar(&kind, features)?,
            MemberType::Structure { struct_impl_hash } => {
                layout(package, &struct_impl_hash, seen, features)?
            }
            MemberType::Constant { constant_hash } => {
                let Declaration::Enum { variants, .. } =
                    native_constant::declaration(package, &constant_hash)?
                else {
                    return Err(unsupported());
                };
                for variant in variants {
                    for payload in variant.payload {
                        scalar(&payload, features)?;
                    }
                }
            }
            MemberType::FixedArray { .. } => return Err(unsupported()),
        }
    }
    Ok(())
}

// Conversions and literal widths can be absent from the nominal layout.
fn read(expr: &Read, features: &mut Features) -> Result<()> {
    match expr {
        Read::I64(_) => scalar("I64", features)?,
        Read::Pod(Pod::U64(_)) => scalar("U64", features)?,
        Read::Pod(Pod::I64AsIWord(_)) => scalar("I64", features)?,
        Read::Pod(Pod::U64AsUWord(_)) => scalar("U64", features)?,
        Read::WordCast { value, target } | Read::FixedCast { value, target, .. } => {
            scalar(target, features)?;
            read(value, features)?;
        }
        Read::Binary { left, right, .. } => {
            read(left, features)?;
            read(right, features)?;
        }
        Read::Payload { values, .. } => {
            for value in values {
                read(value, features)?;
            }
        }
        Read::Select { arms, .. } => {
            for arm in arms {
                read(&arm.result, features)?;
            }
        }
        Read::Pod(_)
        | Read::Bool(_)
        | Read::Slot(_)
        | Read::OkOwner(_)
        | Read::Error(_)
        | Read::Path(_)
        | Read::At { .. }
        | Read::Field { .. }
        | Read::Variant { .. }
        | Read::Unit => (),
    }
    Ok(())
}

pub(super) enum Subject {
    Record,
    Constructor,
    Release,
    Owned {
        sequence: Value,
        early: bool,
        transfer: bool,
    },
    Forward(Reference),
    SharedForward(Reference),
    Word(WordReceipt),
    CheckedInteger,
    ByteSearch,
    NominalForward(String),
    NominalPackage(Reference),
    Observer(Reference),
    Sum(Value),
}

mod checked_integer;
mod leaf;
pub(super) use leaf::prove as prove_leaf;
pub(in crate::dependency_upgrade) use leaf::prove_sequence_leaf;

fn search_shape(row: &Value) -> bool {
    row["canonical_body"]["body"]["result"] == "Option<Usize>"
        && row["canonical_body"]["body"]["parameters"] == json!(["Sequence<U8>", "u8"])
}

// Include the classifier even for unsupported bodies. A future expansion
// must invalidate incomplete summaries of the same signature as well.
pub(super) fn leaf_context(row: &Value) -> Option<&'static str> {
    if llmlang_spg::named_function_text::record_call::method_tail(&row["canonical_body"]) {
        Some("adr-076/direct-record-method/v1")
    } else if sum_call::covers(row)
        && llmlang_spg::named_function_text::sum_call::observer_call(&row["canonical_body"])
    {
        Some("adr-076/direct-observer-call/v1")
    } else if crate::shared_forward::covers(row) {
        Some("adr-076/direct-shared-forward/v1")
    } else if search_shape(row) {
        Some("adr-076/direct-byte-search/v1")
    } else if checked_integer::shape(row) {
        Some("adr-076/direct-checked-integer/v1")
    } else {
        None
    }
}

pub(super) fn direct(
    owner: &str,
    package: &Package,
    row: &Value,
    features: &mut Features,
) -> Result<Option<Subject>> {
    let record = row["canonical_body"]["body"]["kind"] == syntax::KIND;
    let sum = structural_result::proof::signature(package, row)?;
    let projected = row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parent_record::KIND
        && row["canonical_body"]["body"]["initializer"]["projected"].is_object()
        && package.tables["contract_rules"].values().any(|r| r["contract_hash"] == row["provided_contract_hash"] && record_result::is_record_result(r));
    let constructor = projected || row["named_text"]["record_constructor_type_hash"].is_string();
    let forward = record_call::covers(row);
    let word = uses_words(&row["canonical_body"]);
    let checked_integer = checked_integer::covers(package, row)?;
    let search = search_shape(row);
    let shared = unified_source::shared_forward(package, row)?;
    if shared.is_none() && !search && !checked_integer && !record && sum.is_none()
        && !constructor && !forward && !word
    {
        return Ok(None);
    }
    let typed = package.function_signature(row).map_err(validation)?;
    if typed.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || native::requires_unsafe_call(&package.manifest.language_version, &typed.typed, row)
        || !unified_source::is_unified_row(package, row)
        || unified_source::is_foreign_row(package, row)
        || typed.typed.get("type_parameters").is_some()
    {
        return Err(unsupported());
    }
    if let Some(call) = shared {
        // Only the copied operands and result are direct effects. The selected
        // operation gets its own projection and evidence in the closure walk.
        fn add(ty: &BodyType, features: &mut Features) -> Result<()> {
            use llmlang_spg::canonical_ast::BorrowRole;
            match ty {
                BodyType::Sequence { role: BorrowRole::Shared, element } => add(element, features),
                BodyType::Option(item) => add(item, features),
                BodyType::Result(ok, err) => {
                    add(ok, features)?;
                    add(err, features)
                }
                BodyType::Scalar(_) => scalar(&ty.unified_annotation().map_err(validation)?, features),
                _ => Err(unsupported()),
            }
        }
        let body = unified_source::decode_row(package, row)?.body;
        for ty in body.parameters.iter().chain([&body.result]) {
            add(ty, features)?;
        }
        return Ok(Some(Subject::SharedForward(Reference::Package(call))));
    }
    if search {
        if !crate::byte_search::covers(&typed.typed) {
            return Err(unsupported());
        }
        crate::byte_search::check_row(package, row, &typed.typed)?;
        // ADR-080 USize scan bounds, induction variable and Option payload.
        scalar("U64", features)?;
        return Ok(Some(Subject::ByteSearch));
    }
    if checked_integer {
        checked_integer::effects(&row["canonical_body"]["body"], features)?;
        return Ok(Some(Subject::CheckedInteger));
    }
    if let Some(signature) = sum {
        if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::nominal::KIND {
            let (body, variants) = structural_result::nominal::checked(package, row)?;
            for ty in body.parameters.iter().chain([&body.result]).filter_map(Value::as_str) {
                scalar(ty, features)?;
            }
            for ty in variants.values().flatten().flat_map(|v| &v.payload) {
                scalar(ty, features)?;
            }
        }
        if let Some(header) = llmlang_spg::named_function_text::parametric_sum::concrete_header(&signature) {
            // The scalar proof view deliberately hides a sum result's
            // payloads. Both alternatives still enter the native profile.
            fn add(ty: &BodyType, features: &mut Features) -> Result<()> {
                match ty {
                    BodyType::Option(item) => add(item, features),
                    BodyType::Result(ok, err) => {
                        add(ok, features)?;
                        add(err, features)
                    }
                    BodyType::Scalar(_) => scalar(&ty.unified_annotation().map_err(validation)?, features),
                    _ => Err(unsupported()),
                }
            }
            for ty in header.parameters.iter().chain([&header.result]) {
                add(ty, features)?;
            }
            if sum_call::covers(row) && structural_result::observer::covers(row, &signature) {
                // The retained signature and explicit substitution suffice
                // for direct effects. Replay the selection in the closure walk.
                sum_call::check_declaration(package, owner, row)?;
                let call = &row["canonical_body"]["body"]["call"];
                let reference = serde_json::from_value(call["reference"].clone())?;
                return Ok(Some(Subject::Observer(reference)));
            }
        } else if (sum_call::covers(row) && record_call::external(row)?.is_some())
            || signature["parameters"]
            .as_array()
            .ok_or_else(unsupported)?
            .iter()
            .any(|p| p["type"] == "ByteVec")
        {
            return Err(unsupported());
        }
        let (_, body) = structural_result::proof::project(package, row, &signature)?;
        if let Some(edge) = structural_result::nominal::external(row)? {
            return Ok(Some(Subject::NominalPackage(Reference::Package(edge))));
        }
        if structural_result::nominal::forwarding(row) {
            let reference = &row["canonical_body"]["body"]["operation"]["forward"]["reference"];
            return Ok(Some(Subject::NominalForward(reference["impl_hash"].as_str().ok_or_else(unsupported)?.into())));
        }
        return Ok(Some(Subject::Sum(body)));
    }
    if constructor || forward {
        if llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64 {
            return Err(unsupported());
        }
        let mut seen = BTreeSet::new();
        let params = typed.typed["parameters"]
            .as_array()
            .ok_or_else(unsupported)?;
        for ty in params
            .iter()
            .map(|p| &p["type"])
            .chain([&typed.typed["result"]])
        {
            if let Some((pin, _)) = receiver_type(ty) {
                layout(package, pin, &mut seen, features)?;
            } else {
                scalar(ty.as_str().ok_or_else(unsupported)?, features)?;
            }
        }
        if forward {
            // A method is a typed statement with a separate receiver,
            // so recheck its local selection before decoding forwarding envelopes.
            if llmlang_spg::named_function_text::record_call::method_tail(&row["canonical_body"]) {
                record_call::check_declaration(package, owner, row)?;
                let call = record_call::checked(package, row)?.call;
                return Ok(Some(Subject::Forward(Reference::Direct(llmlang_spg::canonical_ast::DirectCall {
                    impl_hash: call.callee_impl_hash,
                    required_contract_hash: call.required_contract_hash,
                }))));
            }
            // Imported implementations are resolved only by the selected walk.
            let body: Forward = serde_json::from_value(row["canonical_body"]["body"].clone())?;
            if body.ast().map_err(validation)? != row["canonical_body"] {
                return Err(unsupported());
            }
            return Ok(Some(Subject::Forward(body.call.reference)));
        }
        structural_result::checked_row(package, row)?.ok_or_else(unsupported)?;
        if projected {
            parent_record::checked(package,row)?;
            return Ok(Some(Subject::Constructor));
        }
        let ast = unified_source::decode_row(package, row)?;
        state_verification::unified_construction(&ast.body, params).ok_or_else(unsupported)?;
        for stmt in ast.body.statements {
            use llmlang_spg::canonical_ast::{BodyType, Statement};
            if let Statement::Let {
                ty: ty @ BodyType::Scalar(_),
                ..
            } = stmt
            {
                scalar(&ty.unified_annotation().map_err(validation)?, features)?;
            }
        }
        return Ok(Some(Subject::Constructor));
    }
    if word && !record {
        return word_subject(package, row, features).map(Some);
    }
    let (_, job) = record_mutation::checked(package, row)?;
    let body: syntax::Body = serde_json::from_value(row["canonical_body"]["body"].clone())?;
    let mut seen = BTreeSet::new();
    for ty in body.parameters.iter().chain([&body.result]) {
        if ty["result"] == json!([body.parameters[0], "I32"]) && job["early_error"].is_number() {
            continue;
        }
        if let Some((pin, _)) = receiver_type(ty) {
            layout(package, pin, &mut seen, features)?;
        } else {
            scalar(ty.as_str().ok_or_else(unsupported)?, features)?;
        }
    }
    for step in &body.steps {
        match step {
            Step::ParentWrite { .. } => scalar("I64", features)?,
            Step::Bind(v)
            | Step::WriteAt { value: v, .. }
            | Step::WritePath { value: v, .. }
            | Step::ReturnIf { value: v, .. }
            | Step::Write { value: v, .. } => read(v, features)?,
        }
    }
    read(&body.returned, features)?;
    if job["cleanup_provider"] == true {
        return Ok(Some(Subject::Release));
    }
    if job["selected_cleanups"]
        .as_array()
        .is_some_and(|rows| !rows.is_empty())
    {
        if job["owner_exit"] != "destroy"
            && !(job["owner_exit"] == "transfer" && job["early_error"].is_number())
        {
            return Err(unsupported());
        }
        features.insert("lang.cleanup");
        return Ok(Some(Subject::Owned {
            sequence: job["selected_cleanups"].clone(),
            early: job["early_exit_after"].is_number(),
            transfer: job["owner_exit"] == "transfer",
        }));
    }
    Ok(Some(Subject::Record))
}

// Keep a single direct index only when every admitted ABI gives the same
// feature set. Every portable instance still needs its own proof.
fn word_subject(package: &Package, row: &Value, features: &mut Features) -> Result<Subject> {
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    let mut selected = None;
    for target in [native::LINUX_X86_64, native::LINUX_I686] {
        if !llmlang_spg::target_matches(scope, target) {
            continue;
        }
        let abi = TargetAbiProfile::for_word_target(target).map_err(validation)?;
        let receipt = WordReceipt::derive(
            row["impl_hash"].as_str().ok_or_else(unsupported)?,
            &row["canonical_body"],
            &abi,
        )
        .map_err(validation)?;
        let mut signature = scalar_source::proof_signature(package, row)
            .map_err(validation)?
            .typed;
        receipt
            .specialize_signature(&mut signature)
            .map_err(validation)?;
        let (params, result) = scalar_backend::signature(&signature)?;
        let mut direct = Features::new();
        for ty in params.iter().map(|(_, t)| *t).chain([result]) {
            scalar(&scalar_backend::contract_type(ty)?, &mut direct)?;
        }
        let mut body = unified_source::scalar_ir(package, row)?;
        receipt.specialize_ir(&mut body).map_err(validation)?;
        intermediates(&body, &mut direct)?;
        if target == native::LINUX_X86_64 {
            selected = Some(Subject::Word(receipt));
            *features = direct;
        } else if direct != *features {
            return Err(unsupported());
        }
    }
    selected.ok_or_else(unsupported)
}

pub(super) fn forward_target<'a>(
    server: &'a Server,
    owner: &'a Program,
    root: &str,
    reference: &Reference,
    target: native::Target<'_>,
    links: &mut BTreeMap<(String, PackageCall), String>,
) -> Result<(&'a Program, String)> {
    match reference {
        Reference::Direct(edge) => Ok((owner, edge.impl_hash.clone())),
        Reference::Package(edge) => {
            let (_, provider) = server
                .active_unified(&edge.package_slot)?
                .ok_or_else(unsupported)?;
            if native_pins(owner)?
                .get(&edge.package_slot)
                .and_then(Option::as_deref)
                != Some(Server::unified_version_hash(provider)?)
            {
                return Err(validation("stale forwarding provider pin"));
            }
            let selection = publication::select_package_binding(
                provider,
                edge,
                &edge.qualified_interface,
                target,
            )?;
            let id = selection.implementation_hash;
            let caller = &owner.tables["functions"][root];
            if sum_call::covers(caller) {
                if sum_call::covers(&provider.tables["functions"][id]) {
                    return Err(unsupported());
                }
                super::super::selected::record_obligation(
                    owner, provider, root, caller, edge, &selection, target, &provider.publication_inputs()?,
                )?;
                links.insert((root.into(), edge.clone()), id.into());
                return Ok((provider, id.into()));
            }
            let nominal = structural_result::nominal::external(caller)?;
            if let Some(reference) = &nominal {
                if reference != edge {
                    return Err(unsupported());
                }
                structural_result::nominal::selected_provider(&provider.package(), id, edge, &selection.pin)?;
            } else if selection.pin.interface_hash != edge.required_interface_hash
                || selection.pin.required_contract_hash != edge.required_contract_hash
            {
                return Err(unsupported());
            }
            let binding =
                selection.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
            let resolved = obligations::ResolvedCall {
                callee_impl_hash: id.into(),
                required_contract_hash: edge.required_contract_hash.clone(),
                binding: Some(binding),
            };
            let contract = &edge.required_contract_hash;
            let (caller_contract, provider_contract) = if nominal.is_some() {
                (caller["provided_contract_hash"].as_str().ok_or_else(unsupported)?,
                 provider.tables["functions"][id]["provided_contract_hash"].as_str().ok_or_else(unsupported)?)
            } else { (contract.as_str(), contract.as_str()) };
            let (key, expected) = obligations::compatibility_row(
                &owner.manifest,
                root,
                caller_contract,
                provider_contract,
                &resolved,
            )?;
            if owner.tables["verification_obligations"].get(&key) != Some(&expected) {
                return Err(validation("changed forwarding call obligation"));
            }
            links.insert((root.into(), edge.clone()), id.into());
            Ok((provider, id.into()))
        }
    }
}

pub(super) fn local_observer(
    owner: &Program,
    package: &Package,
    caller: &Value,
    target: native::Target<'_>,
) -> Result<obligations::ResolvedCall> {
    let [edge]: [_; 1] = sum_call::replay(package, caller, None)?
        .select(package, &Server::native_catalog(owner)?, target)?
        .try_into()
        .map_err(|_| unsupported())?;
    Ok(edge)
}

// A closed observer can only test tags and return declared scalar
// bindings. Exact application replay proves a permutation of the entire
// specialized signature, including inactive and nested payload types.
pub(super) fn observer_instance(
    server: &Server,
    owner: &Program,
    root: &str,
    reference: &Reference,
    provider: &Program,
    pin: &str,
    target: native::Target<'_>,
    specialized: &Features,
    features: &mut Features,
) -> Result<llmlang_spg::capabilities::Summary> {
    let caller = &owner.tables["functions"][root];
    let package = provider.package();
    let row = &package.tables["functions"][pin];
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if sum_call::covers(row)
        || !structural_result::observer::covers(row, &signature)
        || !unified_source::is_unified_row(&package, row)
    {
        return Err(unsupported());
    }
    match reference {
        Reference::Package(call) => {
            if provider.name != call.package_slot {
                return Err(unsupported());
            }
            super::super::selected::record_plan(server, owner, provider, caller, call, pin, target)?;
        }
        Reference::Direct(call) => {
            if owner.name != provider.name || call.impl_hash != pin {
                return Err(unsupported());
            }
            let edge = local_observer(owner, &package, caller, target)?;
            let required = caller["provided_contract_hash"].as_str().ok_or_else(unsupported)?;
            let provided = row["provided_contract_hash"].as_str().ok_or_else(unsupported)?;
            if edge.callee_impl_hash != pin || edge.required_contract_hash != call.required_contract_hash
                || required != call.required_contract_hash || provided != required
            {
                return Err(unsupported());
            }
            let (key, expected) = obligations::sum_instance(
                &owner.manifest, caller, root, required, provided, &edge,
            )?;
            if owner.tables["verification_obligations"].get(&key) != Some(&expected) {
                return Err(validation("changed local observer obligation"));
            }
        }
    }
    let (_, ir) = structural_result::proof::project(&package, row, &signature)?;
    features.extend(specialized);
    intermediates(&ir, features)?;
    let args = llmlang_spg::named_function_text::sum_call::checked_arguments(&caller["canonical_body"])
        .map_err(validation)?;
    Ok(llmlang_spg::capabilities::Summary {
        impl_hash: pin.into(),
        analysis_context_digest: hash(&(
            "adr-076/observer-instance/v1", target, analysis_context(provider, pin, row)?,
            analysis_context(owner, root, caller)?, owner.publication_inputs()?,
            provider.publication_inputs()?, reference, args, &ir,
        ))?,
        status: "complete".into(),
        direct_features: Some(features.iter().copied().map(String::from).collect()),
        diagnostics: vec![],
    })
}

pub(super) fn prove(
    server: &Server,
    owner: &Program,
    root: &str,
    public: &str,
    deps: &BTreeMap<String, &Program>,
    subject: &Subject,
) -> Result<Value> {
    if matches!(subject, Subject::Sum(_) | Subject::NominalForward(_) | Subject::NominalPackage(_) | Subject::Observer(_)) {
        return super::super::prove_provider_in(server, owner, root, public, deps);
    }
    if matches!(subject, Subject::CheckedInteger | Subject::ByteSearch) {
        return Err(unsupported());
    }
    if let Subject::SharedForward(reference) = subject {
        let Reference::Package(call) = reference else { return Err(unsupported()) };
        if public != call.required_contract_hash {
            return Err(unsupported());
        }
        let provider = deps.values().copied()
            .find(|dep| dep.name == call.package_slot).ok_or_else(unsupported)?;
        let target = native::LINUX_X86_64;
        let selected = publication::select_package_binding(
            provider, call, &call.qualified_interface, target,
        )?;
        let mut proof = json!({});
        super::super::prove_shared_forward(
            server, owner, root, call, provider, selected.implementation_hash, target, &mut proof,
        )?;
        return Ok(proof);
    }
    if let Subject::Word(receipt) = subject {
        let package = server.combine_selected(owner, deps)?;
        let plan = server.prepare_selected_backend(
            "verify",
            owner,
            &package,
            Some(&BTreeSet::from([root])),
            deps,
            true,
        )?;
        let result = server.check_plan(
            "verify",
            &plan,
            &package,
            owner,
            &plan.unsupported.iter().collect::<Vec<_>>(),
        )?;
        let report = &result["report"];
        let provided = &owner.tables["functions"][root]["provided_contract_hash"];
        let checks = report["word_checks"].as_array().ok_or_else(unsupported)?;
        if result["ok"] != true
            || report["status"] != "VERIFIED"
            || !provider_admission::verified_exact_provider(report, root, provided, public)
            || !checks.iter().any(|c| c["inputs"][root] == json!(receipt))
            || checks.iter().any(|c| {
                c["status"] != "VERIFIED"
                    || !c["boogie_source_sha256"].is_string()
                    || !c["checks"].as_array().is_some_and(|rows| {
                        !rows.is_empty()
                            && rows
                                .iter()
                                .all(|r| r["body"] == "verified" && r["refinement"] == "verified")
                    })
            })
        {
            return Err(unsupported());
        }
        let instances = checks
            .iter()
            .map(|c| (&c["inputs"], &c["boogie_source_sha256"]))
            .collect::<Vec<_>>();
        return Ok(json!({"word_instances":instances,"tools":report["tools"]}));
    }
    // Only identical provided and public contracts yield reflexive
    // refinement. Functional record claims get separate solver jobs.
    let row = &owner.tables["functions"][root];
    if row["provided_contract_hash"] != public {
        return Err(unsupported());
    }
    let rules = owner.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == public)
        .collect::<Vec<_>>();
    let claim = match rules.as_slice() {
        [] => None,
        [rule]
            if matches!(subject, Subject::Constructor | Subject::Record | Subject::Forward(_))
                && record_result::is_record_result(rule) =>
        {
            Some(*rule)
        }
        _ => return Err(unsupported()),
    };
    let package = server.combine_selected(owner, deps)?;
    let mut callee = None;
    let mut provider_proof = Value::Null;
    if let Subject::Forward(reference) = subject {
        let (provider, id) = forward_target(
            server,
            owner,
            root,
            reference,
            native::LINUX_X86_64,
            &mut BTreeMap::new(),
        )?;
        let checked = record_call::checked(&package, row)?;
        if checked.call.callee_impl_hash != id || checked.call.required_contract_hash != public {
            return Err(unsupported());
        }
        provider_proof = prove(
            server,
            provider,
            &id,
            public,
            &BTreeMap::new(),
            if provider.tables["functions"][&id]["canonical_body"]["body"]["kind"]
                == llmlang_spg::named_function_text::parent_record::KIND {
                &Subject::Constructor
            } else { &Subject::Record },
        )?;
        callee = Some(id);
    }
    // Generated Drop calls are not explicit scalar call edges. Include
    // the same release implementations as the native verification roots.
    let mut roots = BTreeSet::from([root]);
    if let Subject::Owned { sequence, .. } = subject {
        for op in sequence.as_array().ok_or_else(unsupported)? {
            roots.insert(op["callee_impl_hash"].as_str().ok_or_else(unsupported)?);
        }
    }
    let plan =
        server.prepare_selected_backend("verify", owner, &package, Some(&roots), deps, false)?;
    let unsupported_rows = plan.unsupported.iter().collect::<Vec<_>>();
    let result = server.check_plan("verify", &plan, &package, owner, &unsupported_rows)?;
    let report = &result["report"];
    if let Some(rule) = claim {
        let results = report["record_result_checks"]
            .as_array()
            .ok_or_else(unsupported)?;
        if !results.iter().any(|r| r["implementation_hash"] == root && r["kind"] == "body_conformance")
            || callee.as_ref().is_some_and(|id| !results.iter().any(|r|
                r["implementation_hash"] == *id && r["kind"] == "call_refinement"))
            || results.iter().any(|r| {
                r["status"] != "VERIFIED"
                    || (r["implementation_hash"] != root && !callee.as_ref().is_some_and(|id| r["implementation_hash"] == *id))
                    || (r["implementation_hash"] == root && r["public_result_call"]["callee_impl_hash"].as_str() != callee.as_deref())
                    || r["contract_hash"] != public
                    || r["rule_hash"] != rule["rule_hash"]
            })
        {
            return Err(unsupported());
        }
    }
    let construction = matches!(subject, Subject::Constructor);
    let section = if construction {
        "state_construction_checks"
    } else {
        "state_mutation_checks"
    };
    let checks = report[section].as_array().ok_or_else(unsupported)?;
    let selected = checks
        .iter()
        .filter(|c| c["implementation_hash"] == root)
        .collect::<Vec<_>>();
    if result["ok"] != true
        || report["status"] != "VERIFIED"
        || selected.is_empty()
        || checks.iter().any(|c| c["status"] != "VERIFIED")
        || selected.iter().any(|c| {
            if construction {
                if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parent_record::KIND {
                    return c["root_type_hash"] != row["canonical_body"]["body"]["type_hash"]
                        || c["projected_input_digest"].as_str().is_none()
                        || c["type_hash"].as_str().and_then(|t| package.tables["structure_types"].get(t))
                            .is_none_or(|t| t["layout_hash"] != c["layout_hash"]);
                }
                let pin = &row["named_text"]["record_constructor_type_hash"];
                c["type_hash"] != *pin
                    || c["layout_hash"]
                        != package.tables["structure_types"][pin.as_str().unwrap()]["layout_hash"]
            } else {
                c["callee_impl_hash"].as_str() != callee.as_deref()
            }
        })
    {
        return Err(ServerError::new(
            "VerificationFailed",
            "missing exact concrete state proof",
        ));
    }
    if let Subject::Owned {
        sequence,
        early,
        transfer,
    } = subject
    {
        // Every selected provider must itself discharge its state jobs.
        for op in sequence.as_array().ok_or_else(unsupported)? {
            if op["required_contract_hash"] != public
                || !checks.iter().any(|c| {
                    c["implementation_hash"] == op["callee_impl_hash"] && c["status"] == "VERIFIED"
                })
            {
                return Err(unsupported());
            }
        }
        if *early
            && ["early", "normal"]
                .iter()
                .any(|exit| !selected.iter().any(|c| c["exit"] == *exit))
        {
            return Err(unsupported());
        }
        for check in &selected {
            let moves = *transfer && check["exit"] == "normal";
            if check["selected_cleanups"] != *sequence
                || if moves {
                    check["owner_exit"] != "transfer" || check.get("cleanup_sequence").is_some()
                } else {
                    check["owner_exit"] != "destroy" || check["cleanup_sequence"] != *sequence
                }
            {
                return Err(unsupported());
            }
        }
    }
    let mut proof =
        json!({"contract":public,"solver":report["state_solver"],"request":hash(&plan.request)?});
    if callee.is_some() {
        proof["provider"] = provider_proof;
    }
    Ok(proof)
}

// Inventory known_features alone intentionally omits unclassified rows.
// Compare every selected owner and analysis context with the independent
// typed walk before using that inventory as a closed set.
pub(super) fn complete(
    owner: &Program,
    dependencies: &BTreeMap<String, &Program>,
    graph: &Value,
    facts: &SourceEffects,
) -> Result<bool> {
    let mut contexts = BTreeMap::new();
    let root = format!("{}[candidate]", owner.name);
    let selected = std::iter::once((root, owner)).chain(
        dependencies
            .iter()
            .map(|(key, p)| (format!("{}[{key}]", p.name), *p)),
    );
    for (key, program) in selected {
        if facts.publication_inputs.get(&program.name) != Some(&program.publication_inputs()?) {
            return Ok(false);
        }
        let rows = graph["inventory"]["owners"][key]["functions"]
            .as_object()
            .ok_or_else(|| validation("missing selected provider functions"))?;
        for (id, row) in rows {
            if let Some(instance) = facts.instances.get(&identity(program, id)) {
                if row["status"] != "incomplete" || !row["direct_features"].is_null()
                    || instance.impl_hash != *id || instance.status != "complete"
                    || !instance.direct_features.as_ref().is_some_and(|names|
                        names.iter().all(|name| facts.features.contains(name.as_str())))
                {
                    return Ok(false);
                }
            } else if row["status"] != "complete" || !row["direct_features"].is_array() {
                return Ok(false);
            }
            let digest = row["analysis_context_digest"]
                .as_str()
                .ok_or_else(|| validation("missing selected feature digest"))?;
            contexts.insert(identity(program, id), digest.to_owned());
        }
    }
    Ok(contexts == facts.analysis_contexts)
}

// Derive expected layout receipts from the checked source independently of
// the emitted unit, including nested records reached by generated releases.
pub(super) fn verify_layouts(
    package: &Package,
    output: &native::Output,
    target: native::Target<'_>,
) -> Result<()> {
    let abi = TargetAbiProfile::for_native_target(target).map_err(validation)?;
    let mut receipts = BTreeMap::new();
    for id in output.calls.keys() {
        let row = &package.tables["functions"][id];
        let projection = structural_result::checked_row(package, row)?.ok_or_else(unsupported)?;
        if projection
            .layouts
            .values()
            .any(|l| l.target_abi_profile() != &abi)
        {
            return Err(unsupported());
        }
        if projection
            .layouts
            .keys()
            .any(|pin| parent_record::word_fields(&package.tables["structures"][pin]))
        {
            let layouts = projection
                .layouts
                .iter()
                .map(|(pin, l)| (pin.clone(), l.layout_hash().into()))
                .collect();
            receipts.insert(
                id.clone(),
                WordReceipt::record(id, &row["canonical_body"], &abi, layouts)
                    .map_err(validation)?,
            );
        }
    }
    if receipts != output.words {
        return Err(validation(
            "emitted record word receipts differ from verified layouts",
        ));
    }
    Ok(())
}
