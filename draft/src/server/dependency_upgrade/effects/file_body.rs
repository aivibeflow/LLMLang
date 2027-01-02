//! Direct effects of the closed Linux descriptor operations. Their package
//! calls and the selected cleanup implementation remain separate graph nodes.
use super::*;
use llmlang_spg::{
    canonical_ast::{
        file_acquisition::FileAcquisition,
        file_release::FileRelease,
        file_transfer::{FileTransfer, Mode},
        file_write_all::FileWriteAll,
    },
    constant::Declaration,
    semantic_identity::SemanticFunction,
    structure::{receiver_type, CopyPolicy, MemberType, ReceiverMode, ResourceProfile},
};

type Features = BTreeSet<&'static str>;

pub(super) fn covers(row: &Value) -> bool {
    matches!(
        row["canonical_body"]["body"]["kind"].as_str(),
        Some("file_acquisition" | "file_release" | "file_read" | "file_write" | "file_write_all")
    )
}

fn unsupported() -> ServerError {
    validation("unclassified descriptor operation, owner or declaration")
}

fn variants(package: &Package, pin: &str, flags: &mut Features) -> Result<()> {
    let Declaration::Enum { variants, .. } = native_constant::declaration(package, pin)? else {
        return Err(unsupported());
    };
    for variant in variants {
        for ty in variant.payload {
            concrete::scalar(&ty, flags)?;
        }
    }
    Ok(())
}

// A loan does not itself schedule a destructor. Check the representation
// of the actual descriptor and its access enum independently of the loan.
fn descriptor(
    package: &Package,
    pin: &str,
    access: Option<&str>,
    flags: &mut Features,
) -> Result<String> {
    let decl = native_record::declaration(package, pin)?;
    let resource = decl.resource.ok_or_else(unsupported)?;
    if resource.profile != ResourceProfile::LinuxFileDescriptor
        || decl.copy_policy != CopyPolicy::Forbidden
        || decl.cleanup.is_none()
        || !decl.parents.is_empty()
        || decl.variants.is_some()
        || !decl.fields.iter().any(|f| {
            f.name == resource.field && matches!(&f.kind, MemberType::Scalar(s) if s == "I32")
        })
        || access.is_some_and(|expected| {
            !decl.fields.iter().any(|f| {
                f.name == "access"
                    && matches!(
                        &f.kind,
                        MemberType::Constant { constant_hash } if constant_hash == expected
                    )
            })
        })
    {
        return Err(unsupported());
    }
    for field in decl.fields {
        match field.kind {
            MemberType::Scalar(ty) => concrete::scalar(&ty, flags)?,
            MemberType::Constant { constant_hash } => variants(package, &constant_hash, flags)?,
            _ => return Err(unsupported()),
        }
    }
    Ok(resource.field)
}

pub(super) fn direct(package: &Package, id: &str, row: &Value, flags: &mut Features) -> Result<()> {
    let function = SemanticFunction::from_row(id, row).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if !unified_source::is_unified_row(package, row)
        || signature["safety"] != "safe"
        || signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
    {
        return Err(unsupported());
    }
    let ast = &function.canonical_body;
    let source = &function.named_text.as_ref().ok_or_else(unsupported)?.text;
    match ast["body"]["kind"].as_str() {
        Some("file_acquisition") => {
            let op = FileAcquisition::from_body(ast).map_err(validation)?;
            let checked =
                native_resource::stdio_shape::check_acquisition(package, &signature, source)?;
            if checked["record_impl_hash"] != op.record_impl_hash
                || checked["error_constant_hash"] != op.error_constant_hash
                || checked["access_constant_hash"] != op.access_constant_hash
                || checked["duplicate_operands"][0] != op.standard_descriptor
            {
                return Err(unsupported());
            }
            descriptor(
                package,
                &op.record_impl_hash,
                Some(&op.access_constant_hash),
                flags,
            )?;
            variants(package, &op.error_constant_hash, flags)?;
            // Duplicate and flag queries use a U64 argument and signed I64
            // status. Failed post-acquisition checks dispose the duplicate.
            flags.extend(["lang.type.u64", "lang.type.i64", "lang.cleanup"]);
        }
        Some("file_release") => {
            let op = FileRelease::from_body(ast).map_err(validation)?;
            if signature["parameters"].as_array().map(Vec::len) != Some(1)
                || signature["parameters"][0]["name"] != "self"
                || signature["result"] != "Unit"
                || receiver_type(&signature["parameters"][0]["type"])
                    != Some((&op.record_impl_hash, ReceiverMode::Exclusive))
                || descriptor(package, &op.record_impl_hash, None, flags)? != op.field
            {
                return Err(unsupported());
            }
            native_resource::stdio_shape::check_cleanup(source, &op.close)?;
            // The explicit close discards a signed I64. Automatic cleanup
            // belongs to the owning exit that invokes this operation.
            flags.insert("lang.type.i64");
        }
        Some("file_read" | "file_write") => {
            let op = FileTransfer::from_body(ast).map_err(validation)?;
            if llmlang_spg::canonical_ast::file_transfer::project_source(
                &signature,
                source,
                op.call.clone(),
            )
            .map_err(validation)?
            .1 != op
            {
                return Err(unsupported());
            }
            descriptor(
                package,
                &op.record_impl_hash,
                Some(&op.access_constant_hash),
                flags,
            )?;
            variants(package, &op.error_constant_hash, flags)?;
            if let Some(outcome) = op.outcome_constant_hash {
                variants(package, &outcome, flags)?;
            }
            // Both transfer modes use a USize length, signed I64 status
            // and U64 byte count. Neither takes ownership of the receiver.
            flags.extend(["lang.type.i64", "lang.type.u64"]);
        }
        Some("file_write_all") => {
            let op = FileWriteAll::from_body(ast).map_err(validation)?;
            if llmlang_spg::canonical_ast::file_write_all::project_source(&signature, source, None)
                .map_err(validation)?
                .1
                != op
            {
                return Err(unsupported());
            }
            let writer = package.tables["functions"]
                .get(&op.writer.impl_hash)
                .ok_or_else(unsupported)?;
            SemanticFunction::from_row(&op.writer.impl_hash, writer).map_err(validation)?;
            let transfer =
                FileTransfer::from_body(&writer["canonical_body"]).map_err(validation)?;
            if writer["provided_contract_hash"] != op.writer.required_contract_hash
                || llmlang_spg::target_scope(writer).map_err(validation)? != native::LINUX_X86_64
                || transfer.mode() != Mode::Write
                || transfer.record_impl_hash != op.file
                || transfer.error_constant_hash != op.cause
                || Mode::from_signature(
                    &package
                        .function_signature(writer)
                        .map_err(validation)?
                        .typed,
                ) != Some(Mode::Write)
            {
                return Err(unsupported());
            }
            descriptor(
                package,
                &op.file,
                Some(&transfer.access_constant_hash),
                flags,
            )?;
            write_all::transfer_layout(package, &op.error, &op.cause)?;
            // The suffix cursor and transferred count are unsigned. Signed
            // syscall status is consumed inside the separate writer node.
            flags.insert("lang.type.u64");
        }
        _ => return Err(unsupported()),
    }
    Ok(())
}
