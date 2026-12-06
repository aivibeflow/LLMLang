fn main() -> Result<(), Box<dyn std::error::Error>> {
    const SCHEMAS: &[&str] = &["proto/spg.proto", "proto/syscall_contracts.proto"];
    for schema in SCHEMAS {
        println!("cargo:rerun-if-changed={schema}");
    }
    const SYSCALLS: &str = ".llmlang.spg.syscalls.v1";
    let mut config = prost_build::Config::new();
    config.protoc_executable(protoc_bin_vendored::protoc_bin_path()?);
    config.btree_map([SYSCALLS]);
    for message in [
        "Recorded",
        "Outcome",
        "Continuation",
        "CommandGroup",
        "Declaration",
        "Clause",
        "Errors",
    ] {
        config.type_attribute(
            format!("{SYSCALLS}.{message}"),
            "#[derive(serde::Serialize)]",
        );
    }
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
            format!("{SYSCALLS}.Outcome.{field}"),
            r#"#[serde(skip_serializing_if = "Option::is_none")]"#,
        );
    }
    config.field_attribute(
        format!("{SYSCALLS}.Continuation.trap_implementation_hash"),
        r#"#[serde(skip_serializing_if = "Option::is_none")]"#,
    );
    for field in [
        "Outcome.errno",
        "Outcome.groups",
        "Outcome.evidence",
        "Declaration.qualifications",
    ] {
        config.field_attribute(
            format!("{SYSCALLS}.{field}"),
            r#"#[serde(skip_serializing_if = "Vec::is_empty")]"#,
        );
    }
    config.compile_protos(SCHEMAS, &["proto"])?;
    Ok(())
}
