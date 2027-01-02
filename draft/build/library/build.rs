fn main() -> Result<(), Box<dyn std::error::Error>> {
    const SCHEMAS: [&str; 2] = ["proto/storage.proto", "proto/spg.proto"];
    const SPG: &str = ".llmlang.spg.storage.v7";
    for schema in SCHEMAS {
        println!("cargo:rerun-if-changed={schema}");
    }
    let mut config = prost_build::Config::new();
    config.protoc_executable(protoc_bin_vendored::protoc_bin_path()?);
    config.btree_map([
        format!("{SPG}.SyscallBoundary.legacy_builtin_implementations"),
        format!("{SPG}.SyscallCommandGroup.commands"),
        format!("{SPG}.ExactLayoutDescriptor.fields"),
    ]);
    for message in [
        "SyscallBoundary",
        "RecordedSyscall",
        "RevokedSyscall",
        "SyscallOutcome",
        "SyscallContinuation",
        "SyscallCommandGroup",
        "SyscallDeclaration",
        "SyscallClause",
        "SyscallErrors",
    ] {
        config.type_attribute(
            format!("{SPG}.{message}"),
            "#[derive(serde::Deserialize, serde::Serialize)] #[serde(deny_unknown_fields)]",
        );
    }
    config.field_attribute(format!("{SPG}.SyscallBoundary.entry"), "#[serde(skip)]");
    for field in [
        "max_success",
        "min_success",
        "meaning",
        "can_fail",
        "count_parameter",
        "buffer_parameter",
        "buffer_access",
        "mode",
        "selector",
        "outside_profile",
        "continuation",
        "availability",
    ] {
        config.field_attribute(
            format!("{SPG}.SyscallOutcome.{field}"),
            r#"#[serde(skip_serializing_if = "Option::is_none")]"#,
        );
    }
    config.field_attribute(
        format!("{SPG}.SyscallContinuation.trap_implementation_hash"),
        r#"#[serde(skip_serializing_if = "Option::is_none")]"#,
    );
    for field in [
        "SyscallOutcome.errno",
        "SyscallOutcome.groups",
        "SyscallOutcome.evidence",
        "SyscallDeclaration.qualifications",
        "SyscallBoundary.legacy_builtin_implementations",
    ] {
        config.field_attribute(format!("{SPG}.{field}"), "#[serde(default)]");
    }
    for field in [
        "SyscallOutcome.errno",
        "SyscallOutcome.groups",
        "SyscallOutcome.evidence",
        "SyscallDeclaration.qualifications",
    ] {
        config.field_attribute(
            format!("{SPG}.{field}"),
            r#"#[serde(skip_serializing_if = "Vec::is_empty")]"#,
        );
    }
    config.compile_protos(&SCHEMAS, &["proto"])?;
    Ok(())
}
