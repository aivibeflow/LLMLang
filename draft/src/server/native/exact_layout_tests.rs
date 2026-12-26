// Keep this test out of native.rs, whose source is part of the runtime identity.
#[path = "cleanup_exit.rs"]
mod cleanup_exit;

use super::*;
use llmlang_spg::structure::Declaration;
use llmlang_spg::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};

fn insert(package: &mut Package, table: &str, hash: &str, row: Value) {
    package
        .tables
        .get_mut(table)
        .unwrap()
        .insert(hash.into(), row);
}

fn stage_declaration(package: &mut Package, declaration: &Declaration) -> String {
    let row = exact_declaration_row(declaration, |pin| {
        Ok(package.tables["structures"][pin]["identity_hash"]
            .as_str()
            .unwrap()
            .into())
    })
    .unwrap();
    let hash = row["struct_impl_hash"].as_str().unwrap().to_owned();
    insert(package, "structures", &hash, row);
    hash
}

#[test]
fn exact_record_lowering_exchanges_encoded_fields_with_independent_c() {
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    });
    let packet = serde_json::from_value(json!({
        "name": "packet.Wire", "parents": [], "copy_policy": "copyable",
        "fields": [{"name": "tag", "type": "U8"}, {"name": "port", "type": "U16"},
                   {"name": "mask", "type": "U32"}, {"name": "serial", "type": "U64"}],
    }))
    .unwrap();
    let packet_hash = stage_declaration(&mut package, &packet);
    let abi = TargetAbiProfile {
        abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
        version: 1,
    };
    let packet = ExactLayout::derive_record(
        &packet_hash, &packet, abi.clone(),
        serde_json::from_value(json!({
            "port": {"byte_order": "net"}, "mask": {"byte_order": "be"}, "serial": {"byte_order": "le"},
        })).unwrap(),
        |_| None,
    ).unwrap();
    insert(
        &mut package,
        "structure_layouts",
        packet.layout_hash(),
        serde_json::to_value(&packet).unwrap(),
    );
    let wrapper = serde_json::from_value(json!({
        "name": "packet.Container", "parents": [], "copy_policy": "copyable",
        "fields": [{"name": "packet", "type": {"struct_impl_hash": packet_hash}}, {"name": "state", "type": "U16"}],
    })).unwrap();
    let wrapper_hash = stage_declaration(&mut package, &wrapper);
    let wrapper = ExactLayout::derive_record(
        &wrapper_hash,
        &wrapper,
        abi,
        serde_json::from_value(json!({"packet": {"layout_hash": packet.layout_hash()}})).unwrap(),
        |hash| (hash == packet.layout_hash()).then_some(&packet),
    )
    .unwrap();
    let wrapper_type = wrapper.type_hash().unwrap();
    insert(
        &mut package,
        "structure_layouts",
        wrapper.layout_hash(),
        serde_json::to_value(&wrapper).unwrap(),
    );
    insert(
        &mut package,
        "structure_types",
        &wrapper_type,
        json!({
            "type_hash": wrapper_type, "layout_hash": wrapper.layout_hash(),
        }),
    );

    let mut roots = native_record::Reachable::default();
    roots.add_exact_signature(
        &json!({"parameters": [
        {"name": "value", "type": {"borrow": "exclusive", "type": {"type_hash": wrapper_type}}},
    ], "result": "Unit"}),
        "packet.fixture",
    );
    let (definitions, requires_state_verification) =
        native_record::emit(&package, roots, Vec::new(), &BTreeMap::new()).unwrap();
    assert!(!requires_state_verification);
    let packet_name = native_record::symbol(&packet.type_hash().unwrap());
    let wrapper_name = native_record::symbol(&wrapper_type);
    let wrappers = quote! {
        #[no_mangle]
        pub unsafe extern "C" fn fixture_init(out: *mut #wrapper_name) {
            let packet = #packet_name::__llmlang_new(29, 0x1234, 0x11223344, 0x0102030405060708);
            unsafe { out.write(#wrapper_name::__llmlang_new(packet, 0x4546)) };
        }

        #[no_mangle]
        pub unsafe extern "C" fn fixture_set_port(out: *mut #wrapper_name) {
            unsafe { &mut *out }.packet.__llmlang_set_port(0xabcd);
        }

        #[no_mangle]
        pub unsafe extern "C" fn fixture_verify(input: *const #wrapper_name) -> bool {
            let input = unsafe { &*input };
            input.packet.tag == 29 && input.state == 0x4546
                && input.packet.__llmlang_get_port() == 0xface
                && input.packet.__llmlang_get_mask() == 0x01020304
                && input.packet.__llmlang_get_serial() == 0x1122334455667788
        }
    };
    let output = Output {
        managed_protocol_checks: Default::default(),
        record_cleanups: Default::default(),
        scalar_runtime_free: false,
        source: definitions + &wrappers.to_string(),
        executable: false,
        freestanding: false,
        exports: json!({}),
        calls: BTreeMap::new(),
        words: BTreeMap::new(),
        file_closes: BTreeMap::new(),
        file_opens: BTreeMap::new(),
        file_seeks: BTreeMap::new(),
        stdio_forwards: BTreeMap::new(),
        ordinary_validator: Default::default(),
        reserved_renderers: Default::default(),
        ordinary_frames: Default::default(),
        ordinary_helpers: Default::default(),
        ordinary_launchers: Default::default(),
        bootstrap_package_entry: None,
        imports: BTreeMap::new(),
        native_slots: BTreeMap::new(),
        native_resolutions: BTreeMap::new(),
        local_tasks: false,
        stackful: false,
        pinned_heavy_policy: false,
        requires_state_verification: false,
        hosted_errno: false,
        host_threads: false,
    };
    let temporary = tempfile::tempdir().unwrap();
    let c_source = temporary.path().join("client.c");
    fs::write(
        &c_source,
        r#"
#include <arpa/inet.h>
#include <assert.h>
#include <stddef.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

struct packet { uint8_t tag; uint16_t port; uint32_t mask; uint64_t serial; };
struct wrapper { struct packet packet; uint16_t state; };
extern void fixture_init(struct wrapper *);
extern void fixture_set_port(struct wrapper *);
extern bool fixture_verify(const struct wrapper *);

int main(void) {
    struct wrapper pair[2];
    memset(pair, 0xaa, sizeof(pair));
    fixture_init(&pair[1]);
    const unsigned char *first = (const unsigned char *)&pair[0];
    for (size_t i = 0; i < sizeof(pair[0]); ++i) assert(first[i] == 0xaa);
    struct wrapper *value = &pair[1];
    assert(value->packet.tag == 29 && value->state == 0x4546);
    assert(memcmp(&value->packet.port, (uint8_t[]){0x12, 0x34}, 2) == 0);
    assert(memcmp(&value->packet.mask, (uint8_t[]){0x11, 0x22, 0x33, 0x44}, 4) == 0);
    assert(memcmp(&value->packet.serial, (uint8_t[]){8, 7, 6, 5, 4, 3, 2, 1}, 8) == 0);

    unsigned char before[sizeof(*value)];
    memcpy(before, value, sizeof(before));
    fixture_set_port(value);
    const size_t field = offsetof(struct wrapper, packet) + offsetof(struct packet, port);
    const unsigned char *bytes = (const unsigned char *)value;
    assert(memcmp(before, bytes, field) == 0);
    assert(memcmp(bytes + field, (uint8_t[]){0xab, 0xcd}, 2) == 0);
    assert(memcmp(before + field + 2, bytes + field + 2, sizeof(before) - field - 2) == 0);

    value->packet.port = htons(0xface);
    value->packet.mask = htonl(0x01020304);
    memcpy(&value->packet.serial, (uint8_t[]){0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11}, 8);
    assert(fixture_verify(value));
}
"#,
    )
    .unwrap();
    for (level, optimize) in [("-O0", false), ("-O3", true)] {
        let artifact = temporary.path().join(format!("layout{level}.so"));
        compile(&output, &artifact, LINUX_X86_64, true, optimize, None).unwrap();
        let executable = temporary.path().join(format!("client{level}"));
        let c_result = crate::run_timing::measure("compiler", "exact-layout C client", || {
            Command::new("cc")
                .args(["-std=c17", "-Wall", "-Wextra", "-Werror", level])
                .arg(&c_source)
                .arg(&artifact)
                .arg("-o")
                .arg(&executable)
                .output()
        })
        .unwrap();
        assert!(
            c_result.status.success(),
            "{}",
            String::from_utf8_lossy(&c_result.stderr)
        );
        let status = crate::run_timing::measure("process", "exact-layout C client", || {
            Command::new(&executable).status()
        })
        .unwrap();
        assert!(status.success(), "C client {level} exited with {status}");
    }
}
